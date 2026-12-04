//! `Auth` extractor: identifies the caller by API token (`Authorization: Bearer`)
//! or session cookie, and applies the CSRF protection of sessions.

use axum::{
  extract::FromRequestParts,
  http::{HeaderMap, Method, header, request::Parts},
};
use chrono::Duration;
use entity::{api_tokens, enums::TokenScope, sessions, users};
use sea_orm::{
  ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter, Set, prelude::DateTimeWithTimeZone,
};

use super::{cookie, service::now, token};
use crate::{
  config::Config,
  error::{AppError, AppResult},
  state::AppState,
};

/// How the caller authenticated.
#[derive(Debug, Clone)]
pub enum Credential {
  /// Console session; `token_hash` identifies the current session.
  Session {
    token_hash: String,
  },
  Token {
    scope: TokenScope,
  },
}

/// Authenticated caller. Put it in a handler's arguments to require a login.
#[derive(Debug, Clone)]
pub struct Auth {
  pub user: users::Model,
  pub credential: Credential,
}

impl Auth {
  /// Requires write access (session, or token with the `write` scope).
  pub fn require_write(&self) -> AppResult<()> {
    match &self.credential {
      Credential::Session { .. } => Ok(()),
      Credential::Token { scope } if *scope == TokenScope::Write => Ok(()),
      Credential::Token { .. } => Err(AppError::Forbidden),
    }
  }

  /// Requires a console session (account and token management) and returns its hash.
  pub fn require_session(&self) -> AppResult<&str> {
    match &self.credential {
      Credential::Session { token_hash } => Ok(token_hash),
      Credential::Token { .. } => Err(AppError::Forbidden),
    }
  }
}

/// CSRF protection: on a state-changing request, if the browser sends an `Origin`
/// header, it must designate this server (`Host` header) or the configured CORS origin.
/// Complements `SameSite=Lax`; clients without `Origin` (curl, scripts) are not affected.
pub fn check_origin(headers: &HeaderMap, config: &Config) -> AppResult<()> {
  let Some(origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) else {
    return Ok(());
  };
  if config.cors_origin.as_deref() == Some(origin) {
    return Ok(());
  }
  let host = headers.get(header::HOST).and_then(|v| v.to_str().ok());
  let authority = origin.split_once("://").map(|(_, rest)| rest);
  if host.is_some() && host == authority {
    return Ok(());
  }
  Err(AppError::Forbidden)
}

fn is_safe_method(method: &Method) -> bool {
  matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS)
}

fn bearer(headers: &HeaderMap) -> Option<&str> {
  let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
  let (scheme, token) = value.split_once(' ')?;
  scheme
    .eq_ignore_ascii_case("bearer")
    .then_some(token.trim())
}

/// Avoids a database write on every request: `last_used_at` is refreshed at most once per hour.
fn is_stale(last_used: Option<DateTimeWithTimeZone>, now: DateTimeWithTimeZone) -> bool {
  last_used.is_none_or(|t| now - t > Duration::hours(1))
}

impl FromRequestParts<AppState> for Auth {
  type Rejection = AppError;

  async fn from_request_parts(
    parts: &mut Parts,
    state: &AppState,
  ) -> Result<Self, Self::Rejection> {
    if let Some(raw) = bearer(&parts.headers) {
      return from_api_token(state, raw).await;
    }
    if let Some(raw) = cookie::read_session_cookie(&parts.headers) {
      if !is_safe_method(&parts.method) {
        check_origin(&parts.headers, &state.config)?;
      }
      return from_session(state, &raw).await;
    }
    Err(AppError::Unauthorized)
  }
}

/// Whether the request carries a valid console session (its cookie): used outside the API, where a session only changes
/// something for its owner (the theme preview, `site::preview`), never what content is visible.
pub async fn has_session(state: &AppState, headers: &HeaderMap) -> bool {
  match cookie::read_session_cookie(headers) {
    Some(raw) => from_session(state, &raw).await.is_ok(),
    None => false,
  }
}

async fn from_session(state: &AppState, raw: &str) -> AppResult<Auth> {
  let hash = token::hash(raw);
  let session = sessions::Entity::find_by_id(hash.clone())
    .one(&state.db)
    .await?
    .ok_or(AppError::Unauthorized)?;
  let now = now();
  if session.expires_at <= now {
    sessions::Entity::delete_by_id(hash).exec(&state.db).await?;
    return Err(AppError::Unauthorized);
  }
  let user = users::Entity::find_by_id(session.user_id)
    .one(&state.db)
    .await?
    .ok_or(AppError::Unauthorized)?;
  if is_stale(session.last_used_at, now) {
    sessions::ActiveModel {
      token_hash: Set(hash.clone()),
      last_used_at: Set(Some(now)),
      ..Default::default()
    }
    .update(&state.db)
    .await?;
  }
  Ok(Auth {
    user,
    credential: Credential::Session { token_hash: hash },
  })
}

async fn from_api_token(state: &AppState, raw: &str) -> AppResult<Auth> {
  let hash = token::hash(raw);
  let record = api_tokens::Entity::find()
    .filter(api_tokens::Column::TokenHash.eq(hash))
    .one(&state.db)
    .await?
    .ok_or(AppError::Unauthorized)?;
  let now = now();
  if record.expires_at.is_some_and(|t| t <= now) {
    return Err(AppError::Unauthorized);
  }
  let user = users::Entity::find_by_id(record.user_id)
    .one(&state.db)
    .await?
    .ok_or(AppError::Unauthorized)?;
  if is_stale(record.last_used_at, now) {
    api_tokens::ActiveModel {
      id: Set(record.id),
      last_used_at: Set(Some(now)),
      ..Default::default()
    }
    .update(&state.db)
    .await?;
  }
  Ok(Auth {
    user,
    credential: Credential::Token {
      scope: record.scope,
    },
  })
}

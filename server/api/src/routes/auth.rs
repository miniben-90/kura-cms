use axum::{
  Json,
  extract::State,
  http::{HeaderMap, StatusCode, header},
  response::IntoResponse,
};
use entity::sessions;
use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter, Set};
use serde::Deserialize;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{
  auth::{Auth, ClientIp, check_origin, cookie, password, service, token},
  dto::UserDto,
  error::{AppError, AppResult, ErrorBody},
  extract::AppJson,
  serde_helpers::double_option,
  state::AppState,
};

pub fn routes() -> OpenApiRouter<AppState> {
  OpenApiRouter::new()
    .routes(routes!(login, logout))
    .routes(routes!(me, patch_me))
    .routes(routes!(change_password))
}

#[derive(Deserialize, ToSchema)]
pub struct LoginRequest {
  email: String,
  password: String,
}

/// Opens a session and sets the `kura_cms_session` cookie (HttpOnly).
#[utoipa::path(
    post, path = "/sessions", tag = "auth", request_body = LoginRequest,
    responses(
        (status = 200, body = UserDto, description = "Logged in; session cookie set"),
        (status = 401, body = ErrorBody, description = "Invalid credentials"),
        (status = 429, body = ErrorBody, description = "Too many recent failures: try again after the Retry-After header delay")
    )
)]
async fn login(
  State(state): State<AppState>,
  ClientIp(ip): ClientIp,
  headers: HeaderMap,
  AppJson(body): AppJson<LoginRequest>,
) -> AppResult<impl IntoResponse> {
  check_origin(&headers, &state.config)?;
  // Counted before the password check (atomic reservation, see `auth/throttle.rs`).
  let attempt = state
    .throttle
    .begin(&ip, &body.email)
    .map_err(AppError::TooManyAttempts)?;

  let user = match service::authenticate(&state.db, &body.email, &body.password).await {
    Ok(user) => user,
    Err(e) => {
      if matches!(e, AppError::InvalidCredentials) {
        attempt.failed();
      }
      // Other errors: the attempt is released when dropped.
      return Err(e);
    }
  };
  attempt.succeeded();

  let user_agent = headers
    .get(header::USER_AGENT)
    .and_then(|v| v.to_str().ok())
    .map(str::to_owned);
  let ttl = state.config.session_ttl_days;
  let (plain, _) = service::create_session(&state.db, user.id, ttl, user_agent).await?;
  let cookie = cookie::session_cookie(&plain, ttl * 86_400, state.config.cookie_secure);
  Ok(([(header::SET_COOKIE, cookie)], Json(UserDto::from(user))))
}

/// Closes the current session (idempotent) and clears the cookie.
#[utoipa::path(delete, path = "/sessions", tag = "auth", responses((status = 204)))]
async fn logout(State(state): State<AppState>, headers: HeaderMap) -> AppResult<impl IntoResponse> {
  check_origin(&headers, &state.config)?;
  if let Some(raw) = cookie::read_session_cookie(&headers) {
    sessions::Entity::delete_by_id(token::hash(&raw))
      .exec(&state.db)
      .await?;
  }
  Ok((
    StatusCode::NO_CONTENT,
    [(
      header::SET_COOKIE,
      cookie::clear_cookie(state.config.cookie_secure),
    )],
  ))
}

/// Logged-in user.
#[utoipa::path(
    get, path = "/me", tag = "auth",
    responses((status = 200, body = UserDto), (status = 401, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn me(auth: Auth) -> Json<UserDto> {
  Json(auth.user.into())
}

#[derive(Deserialize, ToSchema)]
pub struct PatchMe {
  /// Login address.
  pub email: Option<String>,
  #[serde(default, deserialize_with = "double_option")]
  #[schema(value_type = Option<String>)]
  pub first_name: Option<Option<String>>,
  #[serde(default, deserialize_with = "double_option")]
  #[schema(value_type = Option<String>)]
  pub last_name: Option<Option<String>>,
  /// Name shown publicly (site profile).
  #[serde(default, deserialize_with = "double_option")]
  #[schema(value_type = Option<String>)]
  pub public_first_name: Option<Option<String>>,
  #[serde(default, deserialize_with = "double_option")]
  #[schema(value_type = Option<String>)]
  pub public_last_name: Option<Option<String>>,
  /// `first`, `last` or `both`: which part of the public name is shown.
  pub public_display: Option<String>,
  #[serde(default, deserialize_with = "double_option")]
  #[schema(value_type = Option<String>)]
  pub public_email: Option<Option<String>>,
}

fn plausible_email(e: &str) -> bool {
  let Some((local, domain)) = e.split_once('@') else {
    return false;
  };
  e.len() <= 254
    && !local.is_empty()
    && domain.contains('.')
    && !domain.starts_with('.')
    && !domain.ends_with('.')
    && !e.contains(char::is_whitespace)
}

fn clean_name(label: &str, v: Option<Option<String>>) -> AppResult<Option<Option<String>>> {
  match v {
    None => Ok(None),
    Some(None) => Ok(Some(None)),
    Some(Some(s)) => {
      let s = s.trim().to_owned();
      if s.chars().count() > 100 {
        return Err(AppError::BadRequest(format!(
          "{label}: 100 characters at most"
        )));
      }
      Ok(Some((!s.is_empty()).then_some(s)))
    }
  }
}

/// Updates the logged-in user's profile (identity, login address, public name). The password has its own route.
/// Changing `email` requires a console session (403 with an API token).
#[utoipa::path(
    patch, path = "/me", tag = "auth", request_body = PatchMe,
    responses(
        (status = 200, body = UserDto), (status = 400, body = ErrorBody),
        (status = 403, body = ErrorBody, description = "`email` changed with an API token"),
        (status = 409, body = ErrorBody)
    ),
    security(("session" = []), ("bearer" = []))
)]
async fn patch_me(
  State(state): State<AppState>,
  auth: Auth,
  AppJson(body): AppJson<PatchMe>,
) -> AppResult<Json<UserDto>> {
  auth.require_write()?;
  let mut am: entity::users::ActiveModel = auth.user.clone().into();
  if let Some(email) = body.email {
    // The login address is an account setting (like the password): a stolen API token must not be able to
    // change it (it would then take over the account through a password reset).
    auth.require_session()?;
    let email = email.trim().to_lowercase();
    if !plausible_email(&email) {
      return Err(AppError::BadRequest("email: invalid address".into()));
    }
    if let Some(other) = service::find_user_by_email(&state.db, &email).await?
      && other.id != auth.user.id
    {
      return Err(AppError::Conflict(
        "this e-mail address is already in use".into(),
      ));
    }
    am.email = Set(email);
  }
  if let Some(v) = clean_name("first_name", body.first_name)? {
    am.first_name = Set(v);
  }
  if let Some(v) = clean_name("last_name", body.last_name)? {
    am.last_name = Set(v);
  }
  if let Some(v) = clean_name("public_first_name", body.public_first_name)? {
    am.public_first_name = Set(v);
  }
  if let Some(v) = clean_name("public_last_name", body.public_last_name)? {
    am.public_last_name = Set(v);
  }
  if let Some(v) = body.public_email {
    match v.map(|e| e.trim().to_lowercase()) {
      None => am.public_email = Set(None),
      Some(e) if e.is_empty() => am.public_email = Set(None),
      Some(e) if plausible_email(&e) => am.public_email = Set(Some(e)),
      Some(_) => {
        return Err(AppError::BadRequest("public_email: invalid address".into()));
      }
    }
  }
  if let Some(d) = body.public_display {
    if !["first", "last", "both"].contains(&d.as_str()) {
      return Err(AppError::BadRequest(
        "public_display: first, last or both".into(),
      ));
    }
    am.public_display = Set(d);
  }
  am.modified_at = Set(service::now());
  Ok(Json(am.update(&state.db).await?.into()))
}

#[derive(Deserialize, ToSchema)]
pub struct ChangePasswordRequest {
  current_password: String,
  new_password: String,
}

/// Changes the password (10 characters minimum) and closes the other sessions. Session required.
/// The current password is checked like a login (same function, same throttle): a stolen session cannot guess it.
#[utoipa::path(
    put, path = "/me/password", tag = "auth", request_body = ChangePasswordRequest,
    responses(
        (status = 204), (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody, description = "Wrong current password (`invalid_credentials`) or no session"),
        (status = 429, body = ErrorBody, description = "Too many recent failures: try again after the Retry-After header delay")
    ),
    security(("session" = []))
)]
async fn change_password(
  State(state): State<AppState>,
  ClientIp(ip): ClientIp,
  auth: Auth,
  AppJson(body): AppJson<ChangePasswordRequest>,
) -> AppResult<StatusCode> {
  let current_session = auth.require_session()?.to_owned();
  let attempt = state
    .throttle
    .begin(&ip, &auth.user.email)
    .map_err(AppError::TooManyAttempts)?;
  match service::authenticate(&state.db, &auth.user.email, &body.current_password).await {
    Ok(_) => attempt.succeeded(),
    Err(e) => {
      if matches!(e, AppError::InvalidCredentials) {
        attempt.failed();
      }
      return Err(e);
    }
  }
  service::validate_password(&body.new_password)?;

  let hash = password::hash_password_async(body.new_password).await?;
  service::set_password_hash(&state.db, auth.user.id, hash).await?;
  sessions::Entity::delete_many()
    .filter(sessions::Column::UserId.eq(auth.user.id))
    .filter(sessions::Column::TokenHash.ne(current_session))
    .exec(&state.db)
    .await?;
  Ok(StatusCode::NO_CONTENT)
}

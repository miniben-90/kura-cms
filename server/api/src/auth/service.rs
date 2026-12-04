//! Account and session operations (outside HTTP).

use chrono::{Duration, Utc};
use entity::{sessions, users};
use sea_orm::{
  ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, Set,
  prelude::DateTimeWithTimeZone,
  sea_query::{Expr, ExprTrait, Func},
};

use super::{
  password::{self, Verification},
  token,
};
use crate::error::{AppError, AppResult};

pub fn now() -> DateTimeWithTimeZone {
  Utc::now().fixed_offset()
}

/// Finds a user by e-mail, case-insensitively.
pub async fn find_user_by_email<C: ConnectionTrait>(
  db: &C,
  email: &str,
) -> AppResult<Option<users::Model>> {
  Ok(
    users::Entity::find()
      .filter(
        Expr::expr(Func::lower(Expr::col(users::Column::Email))).eq(email.trim().to_lowercase()),
      )
      .one(db)
      .await?,
  )
}

pub fn validate_password(password: &str) -> AppResult<()> {
  if password.chars().count() < password::MIN_PASSWORD_LEN {
    return Err(AppError::BadRequest(format!(
      "the password must be at least {} characters long",
      password::MIN_PASSWORD_LEN
    )));
  }
  Ok(())
}

/// Creates an account (e-mail normalized to lowercase, password hashed with argon2id).
pub async fn create_user<C: ConnectionTrait>(
  db: &C,
  email: &str,
  password: &str,
) -> AppResult<users::Model> {
  let email = email.trim().to_lowercase();
  if !email.contains('@') || email.len() > 254 {
    return Err(AppError::BadRequest("invalid e-mail address".into()));
  }
  validate_password(password)?;
  if find_user_by_email(db, &email).await?.is_some() {
    return Err(AppError::BadRequest(
      "this e-mail address is already in use".into(),
    ));
  }
  let hash = password::hash_password_async(password.to_string()).await?;
  Ok(
    users::ActiveModel {
      internal_id: Set(token::internal_id()?),
      email: Set(email),
      password_hash: Set(hash),
      public_display: Set("both".into()),
      ..Default::default()
    }
    .insert(db)
    .await?,
  )
}

/// Replaces a user's hash (new password or migration from an old format).
pub async fn set_password_hash<C: ConnectionTrait>(
  db: &C,
  user_id: i32,
  hash: String,
) -> AppResult<()> {
  users::ActiveModel {
    id: Set(user_id),
    password_hash: Set(hash),
    modified_at: Set(now()),
    ..Default::default()
  }
  .update(db)
  .await?;
  Ok(())
}

/// Opens a session: returns the plain token (for the cookie) and its expiry.
pub async fn create_session<C: ConnectionTrait>(
  db: &C,
  user_id: i32,
  ttl_days: i64,
  user_agent: Option<String>,
) -> AppResult<(String, DateTimeWithTimeZone)> {
  let (plain, hash) = token::generate("pcs_")?;
  let expires_at = now() + Duration::days(ttl_days);
  sessions::ActiveModel {
    token_hash: Set(hash),
    user_id: Set(user_id),
    expires_at: Set(expires_at),
    user_agent: Set(user_agent.map(|ua| ua.chars().take(255).collect())),
    ..Default::default()
  }
  .insert(db)
  .await?;
  // Opportunistic cleanup of expired sessions.
  sessions::Entity::delete_many()
    .filter(sessions::Column::ExpiresAt.lt(now()))
    .exec(db)
    .await?;
  Ok((plain, expires_at))
}

/// Checks an e-mail and a password. Same answer (and same computation time) whether the e-mail exists or not.
pub async fn authenticate<C: ConnectionTrait>(
  db: &C,
  email: &str,
  password: &str,
) -> AppResult<users::Model> {
  let user = find_user_by_email(db, email).await?;
  let verification = match &user {
    Some(u) => password::verify_password_async(password.to_owned(), u.password_hash.clone()).await,
    None => {
      password::verify_dummy_async(password.to_owned()).await;
      Verification::Invalid
    }
  };
  let (Some(user), Verification::Valid) = (user, verification) else {
    return Err(AppError::InvalidCredentials);
  };
  Ok(user)
}

use axum::{
  Json,
  extract::{Path, State},
  http::StatusCode,
};
use chrono::Duration;
use entity::{api_tokens, enums::TokenScope};
use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter, QueryOrder, Set};
use serde::Deserialize;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{
  auth::{Auth, service, token},
  dto::{ApiTokenDto, CreatedToken},
  error::{AppError, AppResult, ErrorBody},
  extract::AppJson,
  state::AppState,
};

pub fn routes() -> OpenApiRouter<AppState> {
  OpenApiRouter::new()
    .routes(routes!(list, create))
    .routes(routes!(revoke))
}

/// API tokens of the user (without the secrets). Session required.
#[utoipa::path(
    get, path = "/tokens", tag = "tokens",
    responses((status = 200, body = Vec<ApiTokenDto>), (status = 401, body = ErrorBody)),
    security(("session" = []))
)]
async fn list(State(state): State<AppState>, auth: Auth) -> AppResult<Json<Vec<ApiTokenDto>>> {
  auth.require_session()?;
  let tokens = api_tokens::Entity::find()
    .filter(api_tokens::Column::UserId.eq(auth.user.id))
    .order_by_desc(api_tokens::Column::CreatedAt)
    .all(&state.db)
    .await?;
  Ok(Json(tokens.into_iter().map(ApiTokenDto::from).collect()))
}

#[derive(Deserialize, ToSchema)]
pub struct CreateToken {
  name: String,
  #[serde(default)]
  scope: TokenScope,
  /// Validity in days; missing = no expiry.
  expires_in_days: Option<i64>,
}

/// Creates an API token. The secret is only returned here, once. Session required.
#[utoipa::path(
    post, path = "/tokens", tag = "tokens", request_body = CreateToken,
    responses((status = 201, body = CreatedToken), (status = 400, body = ErrorBody), (status = 401, body = ErrorBody)),
    security(("session" = []))
)]
async fn create(
  State(state): State<AppState>,
  auth: Auth,
  AppJson(body): AppJson<CreateToken>,
) -> AppResult<(StatusCode, Json<CreatedToken>)> {
  auth.require_session()?;
  let name = body.name.trim();
  if name.is_empty() || name.chars().count() > 100 {
    return Err(AppError::BadRequest(
      "the name must be between 1 and 100 characters long".into(),
    ));
  }
  if body
    .expires_in_days
    .is_some_and(|d| !(1..=3650).contains(&d))
  {
    return Err(AppError::BadRequest(
      "expires_in_days must be between 1 and 3650".into(),
    ));
  }
  let (plain, hash) = token::generate("pct_")?;
  let record = api_tokens::ActiveModel {
    user_id: Set(auth.user.id),
    name: Set(name.to_owned()),
    token_hash: Set(hash),
    scope: Set(body.scope),
    expires_at: Set(
      body
        .expires_in_days
        .map(|d| service::now() + Duration::days(d)),
    ),
    ..Default::default()
  }
  .insert(&state.db)
  .await?;
  Ok((
    StatusCode::CREATED,
    Json(CreatedToken {
      token: plain,
      api_token: record.into(),
    }),
  ))
}

/// Revokes an API token. Session required.
#[utoipa::path(
    delete, path = "/tokens/{id}", tag = "tokens",
    params(("id" = i32, Path, description = "Token id")),
    responses((status = 204), (status = 404, body = ErrorBody)),
    security(("session" = []))
)]
async fn revoke(
  State(state): State<AppState>,
  auth: Auth,
  Path(id): Path<i32>,
) -> AppResult<StatusCode> {
  auth.require_session()?;
  let result = api_tokens::Entity::delete_many()
    .filter(api_tokens::Column::Id.eq(id))
    .filter(api_tokens::Column::UserId.eq(auth.user.id))
    .exec(&state.db)
    .await?;
  if result.rows_affected == 0 {
    return Err(AppError::NotFound);
  }
  Ok(StatusCode::NO_CONTENT)
}

//! System information and maintenance: version, database status, image cache size, cache flushing.

use axum::{Json, extract::State, http::StatusCode};
use entity::{albums, photos};
use sea_orm::{ColumnTrait, EntityTrait, PaginatorTrait, QueryFilter};
use serde::Serialize;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{
  auth::Auth,
  error::{AppError, AppResult, ErrorBody},
  state::AppState,
};

pub fn routes() -> OpenApiRouter<AppState> {
  OpenApiRouter::new()
    .routes(routes!(system_info))
    .routes(routes!(purge_image_cache))
    .routes(routes!(purge_page_cache))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SystemInfo {
  /// Server version.
  pub version: String,
  /// The database answers.
  pub database: bool,
  /// Configured public address (`PUBLIC_URL`), if any.
  pub public_url: Option<String>,
  /// License of kura-cms (SPDX identifier).
  pub license: String,
  /// Where to get the source code of this version (`SOURCE_URL`), if configured.
  pub source_url: Option<String>,
  /// Photos not deleted.
  pub photos: u64,
  /// Collections not deleted.
  pub albums: u64,
  /// Files and size of the derived image cache (recreated on demand).
  pub image_cache_files: u64,
  pub image_cache_bytes: u64,
  /// The public page cache is enabled.
  pub page_cache: bool,
}

/// Server status, for the "System" settings page.
#[utoipa::path(
    get, path = "/system", tag = "system",
    responses((status = 200, body = SystemInfo), (status = 401, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn system_info(State(state): State<AppState>, _auth: Auth) -> AppResult<Json<SystemInfo>> {
  let database = state.db.ping().await.is_ok();
  let photos = photos::Entity::find()
    .filter(photos::Column::DeletedAt.is_null())
    .count(&state.db)
    .await?;
  let albums = albums::Entity::find()
    .filter(albums::Column::DeletedAt.is_null())
    .count(&state.db)
    .await?;
  let (image_cache_files, image_cache_bytes) = state
    .media
    .storage
    .derivatives_stats()
    .await
    .map_err(|e| AppError::Internal(e.into()))?;
  Ok(Json(SystemInfo {
    version: env!("CARGO_PKG_VERSION").to_owned(),
    database,
    public_url: state.config.public_url.clone(),
    license: env!("CARGO_PKG_LICENSE").to_owned(),
    source_url: state.config.source_url.clone(),
    photos,
    albums,
    image_cache_files,
    image_cache_bytes,
    page_cache: state.page_cache.enabled(),
  }))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PurgeResult {
  pub files: u64,
  pub bytes: u64,
}

/// Deletes every derived image (thumbnails, site sizes). Originals are untouched; derivatives are recreated on demand,
/// with the current quality settings: use it after changing them.
#[utoipa::path(
    post, path = "/maintenance/image-cache/purge", tag = "system",
    responses((status = 200, body = PurgeResult), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn purge_image_cache(
  State(state): State<AppState>,
  auth: Auth,
) -> AppResult<Json<PurgeResult>> {
  auth.require_write()?;
  let (files, bytes) = state
    .media
    .storage
    .purge_all_derivatives()
    .await
    .map_err(|e| AppError::Internal(e.into()))?;
  state.page_cache.invalidate_all();
  Ok(Json(PurgeResult { files, bytes }))
}

/// Empties the public page cache (pages are recomputed on demand).
#[utoipa::path(
    post, path = "/maintenance/page-cache/purge", tag = "system",
    responses((status = 204), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn purge_page_cache(State(state): State<AppState>, auth: Auth) -> AppResult<StatusCode> {
  auth.require_write()?;
  state.page_cache.invalidate_all();
  Ok(StatusCode::NO_CONTENT)
}

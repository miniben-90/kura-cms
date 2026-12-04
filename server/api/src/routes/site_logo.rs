//! Site logo administration: `GET /api/site/logo`, `POST|DELETE /api/site/logo/{variant}` (`site/logo.rs`,
//! `docs/THEMES.md` "Site logo").

use axum::{
  Json,
  extract::{DefaultBodyLimit, Multipart, Path, State},
  http::StatusCode,
};
use entity::settings;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};
use serde::Serialize;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{settings::upsert_setting, site_icon::read_file};
use crate::{
  auth::Auth,
  error::{AppError, AppResult, ErrorBody},
  site::{
    logo::{self, FORMAT_MESSAGE, LogoImage, MAX_BYTES, Variant},
    upload::UploadError,
  },
  state::AppState,
};

pub fn routes() -> OpenApiRouter<AppState> {
  OpenApiRouter::new()
    .routes(routes!(get_logo))
    .routes(routes!(upload_logo, delete_logo))
    .layer(DefaultBodyLimit::max(MAX_BYTES + 64 * 1024))
}

/// The site logo and its variant for dark mode.
#[derive(Debug, Serialize, ToSchema)]
pub struct SiteLogoDto {
  /// The logo; missing without one (themes then show the site title).
  #[serde(skip_serializing_if = "Option::is_none")]
  pub light: Option<LogoImage>,
  /// Shown instead when the visitor's system is in dark mode; ignored by the site while there is no `light` logo.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub dark: Option<LogoImage>,
}

/// Multipart form of `POST /api/site/logo/{variant}`.
#[derive(ToSchema)]
#[allow(dead_code)]
pub struct UploadLogo {
  /// PNG, JPEG or WebP, 5 MB at most, at least 48 px high (192 px or more recommended), at most 12 times wider than
  /// high. SVG is refused. A transparent PNG suits every background.
  #[schema(format = Binary, content_media_type = "application/octet-stream")]
  file: String,
}

fn variant(name: &str) -> AppResult<Variant> {
  Variant::parse(name).ok_or(AppError::NotFound)
}

async fn dto(state: &AppState) -> AppResult<SiteLogoDto> {
  let rows = settings::Entity::find()
    .filter(settings::Column::Key.is_in(Variant::ALL.map(Variant::key)))
    .all(&state.db)
    .await?;
  let image = |v: Variant| {
    let row = rows.iter().find(|r| r.key == v.key()).map(|r| &r.value);
    logo::installed(state, v, row).map(|i| i.image(v))
  };
  Ok(SiteLogoDto {
    light: image(Variant::Light),
    dark: image(Variant::Dark),
  })
}

/// The site logo.
#[utoipa::path(
    get, path = "/site/logo", tag = "settings",
    responses((status = 200, body = SiteLogoDto), (status = 401, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn get_logo(State(state): State<AppState>, _auth: Auth) -> AppResult<Json<SiteLogoDto>> {
  Ok(Json(dto(&state).await?))
}

/// Uploads the logo (`light`) or its variant for dark mode (`dark`), replacing the current one. Every height is made
/// at once. Requires a console session (not an API token).
#[utoipa::path(
    post, path = "/site/logo/{variant}", tag = "settings",
    params(("variant" = String, Path, description = "`light` (the logo) or `dark` (for dark mode)")),
    request_body(content = UploadLogo, content_type = "multipart/form-data"),
    responses(
        (status = 200, body = SiteLogoDto),
        (status = 400, body = ErrorBody), (status = 403, body = ErrorBody, description = "API token (a session is required)"),
        (status = 404, body = ErrorBody, description = "Unknown variant"),
        (status = 413, body = ErrorBody), (status = 415, body = ErrorBody, description = "Not PNG, JPEG or WebP (SVG included)"),
        (status = 422, body = ErrorBody, description = "Unreadable image, too small or too wide")
    ),
    security(("session" = []))
)]
async fn upload_logo(
  State(state): State<AppState>,
  auth: Auth,
  Path(name): Path<String>,
  multipart: Multipart,
) -> AppResult<Json<SiteLogoDto>> {
  auth.require_session()?;
  let variant = variant(&name)?;
  let bytes = read_file(&state, multipart, MAX_BYTES).await?;
  let generated = state
    .media
    .blocking(move || logo::generate(&bytes))
    .await?
    .map_err(|e| match e {
      UploadError::Format => AppError::UnsupportedMedia(FORMAT_MESSAGE.into()),
      UploadError::Unusable(m) => AppError::Unprocessable(m),
    })?;
  let storage = state.config.storage_dir.clone();
  let installed = logo::install(&storage, variant, generated)
    .await
    .map_err(|e| AppError::Internal(e.into()))?;
  upsert_setting(&state.db, variant.key(), installed.setting_value()).await?;
  logo::remove_others(&storage, variant, Some(&installed.version)).await;
  Ok(Json(dto(&state).await?))
}

/// Removes the logo or its dark variant. Requires a console session.
#[utoipa::path(
    delete, path = "/site/logo/{variant}", tag = "settings",
    params(("variant" = String, Path, description = "`light` (the logo) or `dark` (for dark mode)")),
    responses((status = 204), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody, description = "Unknown variant, or none uploaded")),
    security(("session" = []))
)]
async fn delete_logo(
  State(state): State<AppState>,
  auth: Auth,
  Path(name): Path<String>,
) -> AppResult<StatusCode> {
  auth.require_session()?;
  let variant = variant(&name)?;
  let deleted = settings::Entity::delete_by_id(variant.key().to_owned())
    .exec(&state.db)
    .await?;
  logo::remove_others(&state.config.storage_dir, variant, None).await;
  if deleted.rows_affected == 0 {
    return Err(AppError::NotFound);
  }
  Ok(StatusCode::NO_CONTENT)
}

//! Site icon (favicon) administration: `GET|POST|DELETE /api/site/icon` (`site/icon.rs`, `docs/THEMES.md` "Site icon").

use axum::{
  Json,
  extract::{DefaultBodyLimit, Multipart, State},
  http::StatusCode,
};
use entity::settings;
use sea_orm::EntityTrait;
use serde::Serialize;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{
  photos::{idle, multipart_error},
  settings::upsert_setting,
};
use crate::{
  auth::Auth,
  error::{AppError, AppResult, ErrorBody},
  site::icon::{self, IconError, IconFile, MAX_BYTES, Source},
  state::AppState,
  urls,
};

pub fn routes() -> OpenApiRouter<AppState> {
  OpenApiRouter::new()
    .routes(routes!(get_icon, upload_icon, delete_icon))
    .layer(
      // The image is read whole (5 MB at most) and checked while it streams in.
      DefaultBodyLimit::max(MAX_BYTES + 64 * 1024),
    )
}

/// Where the current icon comes from.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum IconSource {
  /// Uploaded from the backoffice.
  Uploaded,
  /// The theme's own (`assets/icons/`; the bundled theme ships the kura icon).
  Theme,
  /// No icon at all.
  None,
}

/// URLs of the current icon (versioned: they change with it).
#[derive(Debug, Serialize, ToSchema)]
pub struct SiteIconUrls {
  /// `favicon.ico` (16, 32, 48 px).
  pub ico: String,
  pub png_32: String,
  /// Apple touch icon.
  pub png_180: String,
  pub png_192: String,
  pub png_512: String,
}

/// Site icon (favicon).
#[derive(Debug, Serialize, ToSchema)]
pub struct SiteIconDto {
  pub source: IconSource,
  /// Missing without an icon.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub urls: Option<SiteIconUrls>,
}

/// Multipart form of `POST /api/site/icon`.
#[derive(ToSchema)]
#[allow(dead_code)]
pub struct UploadIcon {
  /// PNG, JPEG, WebP or GIF, 5 MB at most, at least 64 px (512×512 recommended). SVG is refused.
  #[schema(format = Binary, content_media_type = "application/octet-stream")]
  file: String,
}

fn dto(source: Option<Source>) -> SiteIconDto {
  let Some(source) = source else {
    return SiteIconDto {
      source: IconSource::None,
      urls: None,
    };
  };
  let v = source.version();
  SiteIconDto {
    source: if source.is_uploaded() {
      IconSource::Uploaded
    } else {
      IconSource::Theme
    },
    urls: Some(SiteIconUrls {
      ico: urls::site_icon(IconFile::Ico, &v),
      png_32: urls::site_icon(IconFile::Png(32), &v),
      png_180: urls::site_icon(IconFile::Png(180), &v),
      png_192: urls::site_icon(IconFile::Png(192), &v),
      png_512: urls::site_icon(IconFile::Png(512), &v),
    }),
  }
}

/// The current site icon.
#[utoipa::path(
    get, path = "/site/icon", tag = "settings",
    responses((status = 200, body = SiteIconDto), (status = 401, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn get_icon(State(state): State<AppState>, _auth: Auth) -> AppResult<Json<SiteIconDto>> {
  Ok(Json(dto(icon::current_for(&state).await?)))
}

/// Reads the `file` field of the form, whole (at most `max_bytes`); other fields are refused. Also used by the logo.
pub(super) async fn read_file(
  state: &AppState,
  mut multipart: Multipart,
  max_bytes: usize,
) -> AppResult<Vec<u8>> {
  let timeout = state.config.upload_idle_timeout;
  let max_mb = (max_bytes / (1024 * 1024)) as u64;
  let mut file: Option<Vec<u8>> = None;
  while let Some(mut field) = idle(timeout, multipart.next_field())
    .await?
    .map_err(|e| multipart_error(e, max_mb))?
  {
    if field.name() != Some("file") || file.is_some() {
      return Err(AppError::BadRequest(
        "a single \"file\" field expected".into(),
      ));
    }
    let mut buf = Vec::new();
    while let Some(chunk) = idle(timeout, field.chunk())
      .await?
      .map_err(|e| multipart_error(e, max_mb))?
    {
      if buf.len() + chunk.len() > max_bytes {
        return Err(AppError::PayloadTooLarge(max_mb));
      }
      buf.extend_from_slice(&chunk);
    }
    file = Some(buf);
  }
  match file {
    Some(bytes) if !bytes.is_empty() => Ok(bytes),
    Some(_) => Err(AppError::BadRequest("the uploaded file is empty".into())),
    None => Err(AppError::BadRequest("missing \"file\" field".into())),
  }
}

/// Uploads the site icon (replaces the current one). Every size is made at once; a non-square image is fitted,
/// whole, on a transparent square. Requires a console session (not an API token).
#[utoipa::path(
    post, path = "/site/icon", tag = "settings",
    request_body(content = UploadIcon, content_type = "multipart/form-data"),
    responses(
        (status = 200, body = SiteIconDto),
        (status = 400, body = ErrorBody), (status = 403, body = ErrorBody, description = "API token (a session is required)"),
        (status = 413, body = ErrorBody), (status = 415, body = ErrorBody, description = "Not PNG, JPEG, WebP or GIF (SVG included)"),
        (status = 422, body = ErrorBody, description = "Unreadable, too small or too large image")
    ),
    security(("session" = []))
)]
async fn upload_icon(
  State(state): State<AppState>,
  auth: Auth,
  multipart: Multipart,
) -> AppResult<Json<SiteIconDto>> {
  auth.require_session()?;
  let bytes = read_file(&state, multipart, MAX_BYTES).await?;
  let files = state
    .media
    .blocking(move || icon::generate(&bytes))
    .await?
    .map_err(|e| match e {
      IconError::Format => AppError::UnsupportedMedia(e.to_string()),
      IconError::Unusable(m) => AppError::Unprocessable(m),
    })?;
  let storage = state.config.storage_dir.clone();
  let version = icon::install(&storage, files)
    .await
    .map_err(|e| AppError::Internal(e.into()))?;
  upsert_setting(&state.db, icon::KEY, icon::setting_value(&version)).await?;
  icon::remove_others(&storage, Some(&version)).await;
  Ok(Json(dto(Some(Source::Uploaded(version)))))
}

/// Removes the uploaded icon: the theme's own applies again. Requires a console session.
#[utoipa::path(
    delete, path = "/site/icon", tag = "settings",
    responses((status = 204), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody, description = "No uploaded icon")),
    security(("session" = []))
)]
async fn delete_icon(State(state): State<AppState>, auth: Auth) -> AppResult<StatusCode> {
  auth.require_session()?;
  let deleted = settings::Entity::delete_by_id(icon::KEY.to_owned())
    .exec(&state.db)
    .await?;
  icon::remove_others(&state.config.storage_dir, None).await;
  if deleted.rows_affected == 0 {
    return Err(AppError::NotFound);
  }
  Ok(StatusCode::NO_CONTENT)
}

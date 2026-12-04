use std::time::Duration;

use axum::{
  Json,
  extract::{DefaultBodyLimit, Multipart, Path, Query, State},
  http::StatusCode,
};
use chrono::{DateTime, FixedOffset};
use entity::{
  album_photos, albums, categories,
  enums::{MaxDownload, Visibility},
  photos, tags,
};
use sea_orm::{
  ActiveModelTrait, ColumnTrait, EntityTrait, IntoActiveModel, ModelTrait, Order, QueryFilter,
  QueryOrder, QuerySelect, Set, TransactionTrait,
  sea_query::{Expr, ExprTrait, Func},
};
use serde::Deserialize;
use tokio::io::AsyncWriteExt;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

use super::shared::{SetCategories, SetTags};
use crate::{
  auth::{Auth, service::now},
  dto::{ArchiveBy, CategoryDto, ExifDto, PhotoDetail, PhotoDto},
  error::{AppError, AppResult, ErrorBody},
  extract::AppJson,
  links,
  media::service::{FocalPoint, Ingest, TmpFile},
  pagination::{Page, PageParams, check_len, contains_ci, fetch_page, parse_sort},
  redirects,
  serde_helpers::double_option,
  slug,
  state::AppState,
  urls,
  visibility::{Viewer, album_condition, photo_condition, visible_album_ids},
};

pub fn routes() -> OpenApiRouter<AppState> {
  OpenApiRouter::new()
    // File uploads exceed the default JSON limit: the size is checked
    // while reading the stream (`MAX_UPLOAD_MB`).
    .merge(
      OpenApiRouter::new()
        .routes(routes!(list_photos, create_photo))
        .layer(DefaultBodyLimit::disable()),
    )
    .routes(routes!(get_photo_exif))
    .routes(routes!(photo_archive))
    .routes(routes!(get_photo, patch_photo, delete_photo))
    .routes(routes!(move_featured_photos))
    .routes(routes!(set_photo_tags))
    .routes(routes!(set_photo_categories))
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PhotoFilter {
  pub slug: Option<String>,
  /// Ignored for an anonymous visitor (who only sees public content).
  pub visibility: Option<Visibility>,
  /// Tag name (case ignored).
  pub tag: Option<String>,
  /// Category slug.
  pub category: Option<String>,
  pub featured: Option<bool>,
  pub favorite: Option<bool>,
  /// Captured from this date (RFC 3339).
  pub captured_after: Option<DateTime<FixedOffset>>,
  /// Captured before this date (RFC 3339).
  pub captured_before: Option<DateTime<FixedOffset>>,
  /// Published from this date (RFC 3339).
  pub published_after: Option<DateTime<FixedOffset>>,
  /// Published before this date (RFC 3339).
  pub published_before: Option<DateTime<FixedOffset>>,
  /// Uploaded from this date (RFC 3339): finds the latest import.
  pub uploaded_after: Option<DateTime<FixedOffset>>,
  /// Search in the title and the caption.
  pub q: Option<String>,
  /// `captured_at` (default, descending; without a capture date, the upload date), `uploaded_at`, `published_at`, `modified_at`, `title`; `-` prefix for descending.
  /// `featured`: the order of featured photos on the site (manual order, see `POST /photos/featured/move`).
  pub sort: Option<String>,
}

/// List of the photos visible to the caller. A photo's visibility only depends on itself.
#[utoipa::path(
    get, path = "/photos", tag = "photos",
    params(PageParams, PhotoFilter),
    responses((status = 200, body = Page<PhotoDto>), (status = 400, body = ErrorBody)),
    security((), ("session" = []), ("bearer" = []))
)]
async fn list_photos(
  State(state): State<AppState>,
  viewer: Viewer,
  Query(page): Query<PageParams>,
  Query(f): Query<PhotoFilter>,
) -> AppResult<Json<Page<PhotoDto>>> {
  let mut sel = photos::Entity::find().filter(photo_condition(viewer));
  if let Some(s) = &f.slug {
    sel = sel.filter(photos::Column::Slug.eq(s.as_str()));
  }
  if let Some(v) = f.visibility {
    sel = sel.filter(photos::Column::Visibility.eq(v));
  }
  if let Some(tag) = &f.tag {
    sel = sel
      .inner_join(tags::Entity)
      .filter(Expr::expr(Func::lower(Expr::col(tags::Column::Name))).eq(tag.to_lowercase()));
  }
  if let Some(cat) = &f.category {
    sel = sel
      .inner_join(categories::Entity)
      .filter(categories::Column::Slug.eq(cat.as_str()));
  }
  if let Some(v) = f.featured {
    sel = sel.filter(photos::Column::Featured.eq(v));
  }
  if let Some(v) = f.favorite {
    sel = sel.filter(photos::Column::Favorite.eq(v));
  }
  if let Some(d) = f.captured_after {
    sel = sel.filter(photos::Column::CapturedAt.gte(d));
  }
  if let Some(d) = f.captured_before {
    sel = sel.filter(photos::Column::CapturedAt.lt(d));
  }
  if let Some(d) = f.published_after {
    sel = sel.filter(photos::Column::PublishedAt.gte(d));
  }
  if let Some(d) = f.published_before {
    sel = sel.filter(photos::Column::PublishedAt.lt(d));
  }
  if let Some(d) = f.uploaded_after {
    sel = sel.filter(photos::Column::UploadedAt.gte(d));
  }
  if let Some(q) = f.q.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
    sel = sel.filter(
      sea_orm::Condition::any()
        .add(contains_ci(photos::Column::Title, q))
        .add(contains_ci(photos::Column::Caption, q)),
    );
  }
  if f.sort.as_deref() == Some("featured") {
    let sel = crate::queries::featured_photos_order(sel);
    return Ok(Json(
      fetch_page(sel, &state.db, &page, |m| PhotoDto::new(m, viewer)).await?,
    ));
  }
  let order = parse_sort(
    f.sort.as_deref(),
    &[
      ("captured_at", photos::Column::CapturedAt),
      ("uploaded_at", photos::Column::UploadedAt),
      ("published_at", photos::Column::PublishedAt),
      ("modified_at", photos::Column::ModifiedAt),
      ("title", photos::Column::Title),
    ],
    (photos::Column::CapturedAt, Order::Desc),
  )?;
  let sel = crate::queries::order_photos_by(sel, order.0, order.1).order_by_asc(photos::Column::Id);
  Ok(Json(
    fetch_page(sel, &state.db, &page, |m| PhotoDto::new(m, viewer)).await?,
  ))
}

/// Moves featured photos in the manual featured order (home, `/featured`); every featured photo is renumbered, so
/// the caller does not need the whole list. 400 if a photo is not featured (or in the trash).
#[utoipa::path(
    post, path = "/photos/featured/move", tag = "photos", request_body = super::shared::MoveFeatured,
    responses((status = 204), (status = 400, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn move_featured_photos(
  State(state): State<AppState>,
  auth: Auth,
  AppJson(body): AppJson<super::shared::MoveFeatured>,
) -> AppResult<StatusCode> {
  auth.require_write()?;
  crate::featured::move_photos(&state.db, &body.ids, body.before_id).await?;
  Ok(StatusCode::NO_CONTENT)
}

async fn load_visible(state: &AppState, viewer: Viewer, id: i32) -> AppResult<photos::Model> {
  photos::Entity::find_by_id(id)
    .filter(photo_condition(viewer))
    .one(&state.db)
    .await?
    .ok_or(AppError::NotFound)
}

async fn load_for_write(state: &AppState, id: i32) -> AppResult<photos::Model> {
  photos::Entity::find_by_id(id)
    .filter(photos::Column::DeletedAt.is_null())
    .one(&state.db)
    .await?
    .ok_or(AppError::NotFound)
}

/// Photo detail, with its tags, categories and albums.
#[utoipa::path(
    get, path = "/photos/{id}", tag = "photos",
    params(("id" = i32, Path, description = "Photo id")),
    responses((status = 200, body = PhotoDetail), (status = 404, body = ErrorBody)),
    security((), ("session" = []), ("bearer" = []))
)]
async fn get_photo(
  State(state): State<AppState>,
  viewer: Viewer,
  Path(id): Path<i32>,
) -> AppResult<Json<PhotoDetail>> {
  let photo = load_visible(&state, viewer, id).await?;
  let db = &state.db;
  let tag_names = photo
    .find_related(tags::Entity)
    .order_by_asc(tags::Column::Name)
    .all(db)
    .await?
    .into_iter()
    .map(|t| t.name)
    .collect();
  let cats = photo
    .find_related(categories::Entity)
    .order_by_asc(categories::Column::Title)
    .all(db)
    .await?
    .into_iter()
    .map(CategoryDto::from)
    .collect();
  let mut album_sel = albums::Entity::find()
    .inner_join(album_photos::Entity)
    .filter(album_photos::Column::PhotoId.eq(photo.id))
    .filter(album_condition(viewer));
  if let Some(ids) = visible_album_ids(db, viewer).await? {
    album_sel = album_sel.filter(albums::Column::Id.is_in(ids));
  }
  let album_ids: Vec<i32> = album_sel
    .select_only()
    .column(albums::Column::Id)
    .order_by_asc(albums::Column::Id)
    .into_tuple()
    .all(db)
    .await?;
  Ok(Json(PhotoDetail {
    photo: PhotoDto::new(photo, viewer),
    tags: tag_names,
    categories: cats,
    album_ids,
  }))
}

/// Partial update: a missing field is kept, a `null` field is cleared.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PatchPhoto {
  #[serde(default, deserialize_with = "double_option")]
  #[schema(value_type = Option<String>)]
  pub title: Option<Option<String>>,
  pub slug: Option<String>,
  #[serde(default, deserialize_with = "double_option")]
  #[schema(value_type = Option<String>)]
  pub caption: Option<Option<String>>,
  pub visibility: Option<Visibility>,
  pub max_download: Option<MaxDownload>,
  /// `all` or `x,y` (x: `y`/`n`, y: `y`/`s`/`n`).
  pub license: Option<String>,
  pub featured: Option<bool>,
  pub favorite: Option<bool>,
  #[serde(default, deserialize_with = "double_option")]
  #[schema(value_type = Option<String>, format = DateTime)]
  pub captured_at: Option<Option<DateTime<FixedOffset>>>,
  #[serde(default, deserialize_with = "double_option")]
  #[schema(value_type = Option<String>, format = DateTime)]
  pub published_at: Option<Option<DateTime<FixedOffset>>>,
  #[serde(default, deserialize_with = "double_option")]
  #[schema(value_type = Option<FocalPoint>)]
  pub focal_point: Option<Option<FocalPoint>>,
}

fn valid_license(l: &str) -> bool {
  let b = l.as_bytes();
  l == "all"
    || (b.len() == 3
      && matches!(b[0], b'y' | b'n')
      && b[1] == b','
      && matches!(b[2], b'y' | b's' | b'n'))
}

/// Updates a photo's metadata.
#[utoipa::path(
    patch, path = "/photos/{id}", tag = "photos", request_body = PatchPhoto,
    params(("id" = i32, Path, description = "Photo id")),
    responses((status = 200, body = PhotoDto), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn patch_photo(
  State(state): State<AppState>,
  auth: Auth,
  Path(id): Path<i32>,
  AppJson(body): AppJson<PatchPhoto>,
) -> AppResult<Json<PhotoDto>> {
  auth.require_write()?;
  let photo = load_for_write(&state, id).await?;
  check_len("title", body.title.as_ref().and_then(|t| t.as_deref()), 255)?;
  if body.focal_point.flatten().is_some_and(|f| !f.is_valid()) {
    return Err(AppError::BadRequest(
      "focal_point: x and y must be between 0 and 100".into(),
    ));
  }
  if body.license.as_deref().is_some_and(|l| !valid_license(l)) {
    return Err(AppError::BadRequest(
      "license: \"all\" or \"x,y\" (x: y/n, y: y/s/n)".into(),
    ));
  }
  let before = photo.clone();
  let mut am = photo.into_active_model();
  if let Some(s) = body.slug.as_deref() {
    am.slug = Set(
      slug::resolve::<photos::Entity, _>(
        &state.db,
        photos::Column::Slug,
        photos::Column::Id,
        Some(s),
        None,
        Some(id),
      )
      .await?,
    );
  }
  if let Some(v) = body.title {
    am.title = Set(v);
  }
  if let Some(v) = body.caption {
    am.caption = Set(v);
  }
  if let Some(v) = body.visibility {
    am.visibility = Set(v);
  }
  if let Some(v) = body.max_download {
    am.max_download = Set(v);
  }
  if let Some(v) = body.license {
    am.license = Set(v);
  }
  if let Some(v) = body.featured {
    am.featured = Set(v);
    am.featured_at = Set(super::shared::featured_since(
      before.featured,
      before.featured_at,
      v,
    ));
    if v != before.featured {
      am.featured_order = Set(None);
    }
  }
  if let Some(v) = body.favorite {
    am.favorite = Set(v);
  }
  if let Some(v) = body.captured_at {
    // The offset given is the camera's time zone: kept apart (PostgreSQL only keeps the instant).
    am.captured_offset = Set(v.as_ref().map(photos::offset_of));
    am.captured_at = Set(v);
  }
  if let Some(v) = body.published_at {
    am.published_at = Set(v);
  }
  let focal_changed = body.focal_point.is_some();
  if let Some(v) = body.focal_point {
    am.focal_point = Set(v.map(FocalPoint::to_json));
    // Like Koken: the image cache is emptied and the URL version changes.
    am.file_modified_at = Set(Some(now()));
  }
  am.modified_at = Set(now());
  let updated = am.update(&state.db).await?;
  if let (Some(old), Some(new)) = (&before.slug, &updated.slug) {
    // Old link: 301 to the new one (SEO).
    redirects::record_move(&state.db, &urls::photo(old), &urls::photo(new)).await?;
  }
  if focal_changed {
    state.media.purge_derivatives(&before).await?;
  }
  Ok(Json(PhotoDto::new(updated, Viewer::Authenticated)))
}

/// Deletes a photo (soft delete: it disappears from lists but stays in the database).
#[utoipa::path(
    delete, path = "/photos/{id}", tag = "photos",
    params(("id" = i32, Path, description = "Photo id")),
    responses((status = 204), (status = 404, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn delete_photo(
  State(state): State<AppState>,
  auth: Auth,
  Path(id): Path<i32>,
) -> AppResult<StatusCode> {
  auth.require_write()?;
  let photo = load_for_write(&state, id).await?;
  let mut am = photo.into_active_model();
  am.deleted_at = Set(Some(now()));
  am.modified_at = Set(now());
  am.update(&state.db).await?;
  Ok(StatusCode::NO_CONTENT)
}

/// Replaces the tags of a photo.
#[utoipa::path(
    put, path = "/photos/{id}/tags", tag = "photos", request_body = SetTags,
    params(("id" = i32, Path, description = "Photo id")),
    responses((status = 204), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn set_photo_tags(
  State(state): State<AppState>,
  auth: Auth,
  Path(id): Path<i32>,
  AppJson(body): AppJson<SetTags>,
) -> AppResult<StatusCode> {
  auth.require_write()?;
  load_for_write(&state, id).await?;
  let tx = state.db.begin().await?;
  links::set_tags(&tx, "photo_tags", "photo_id", id, &body.tags).await?;
  tx.commit().await?;
  Ok(StatusCode::NO_CONTENT)
}

/// Replaces the categories of a photo.
#[utoipa::path(
    put, path = "/photos/{id}/categories", tag = "photos", request_body = SetCategories,
    params(("id" = i32, Path, description = "Photo id")),
    responses((status = 204), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn set_photo_categories(
  State(state): State<AppState>,
  auth: Auth,
  Path(id): Path<i32>,
  AppJson(body): AppJson<SetCategories>,
) -> AppResult<StatusCode> {
  auth.require_write()?;
  load_for_write(&state, id).await?;
  let tx = state.db.begin().await?;
  links::set_categories(&tx, "photo_categories", "photo_id", id, &body.category_ids).await?;
  tx.commit().await?;
  Ok(StatusCode::NO_CONTENT)
}

/// Fields of the upload form (`multipart/form-data`).
#[derive(Debug, ToSchema)]
#[allow(dead_code)]
pub struct UploadPhoto {
  /// Image: JPEG, PNG, TIFF, GIF, WebP, or camera RAW (embedded JPEG preview).
  #[schema(value_type = String, format = Binary)]
  file: Vec<u8>,
  /// Title; otherwise the IPTC title, otherwise the file name.
  title: Option<String>,
  /// Caption; otherwise the IPTC caption.
  caption: Option<String>,
  /// `public`, `unlisted` or `private` (default: `private`).
  visibility: Option<Visibility>,
  /// Appends the photo to the end of this album.
  album_id: Option<i32>,
}

struct Upload {
  tmp: TmpFile,
  original_name: String,
  size: u64,
  title: Option<String>,
  caption: Option<String>,
  visibility: Option<Visibility>,
  album_id: Option<i32>,
}

pub(crate) fn multipart_error(
  e: axum::extract::multipart::MultipartError,
  max_mb: u64,
) -> AppError {
  if e.status() == axum::http::StatusCode::PAYLOAD_TOO_LARGE {
    AppError::PayloadTooLarge(max_mb)
  } else {
    AppError::BadRequest(format!("invalid multipart form: {}", e.body_text()))
  }
}

/// Cap of a **text** field of the form (title, caption…). The file itself is limited by `MAX_UPLOAD_MB`;
/// without this cap, a giant text field would fill memory (the default body limit is disabled here).
const MAX_TEXT_FIELD: usize = 64 * 1024;

/// Margin allowed beyond `MAX_UPLOAD_MB` for the form fields and their multipart headers.
const FORM_OVERHEAD: u64 = 1024 * 1024;

async fn read_text(
  field: &mut axum::extract::multipart::Field<'_>,
  max_mb: u64,
  timeout: Duration,
) -> AppResult<String> {
  let mut buf = Vec::new();
  while let Some(chunk) = idle(timeout, field.chunk())
    .await?
    .map_err(|e| multipart_error(e, max_mb))?
  {
    if buf.len() + chunk.len() > MAX_TEXT_FIELD {
      return Err(AppError::BadRequest(format!(
        "form field too long ({} KB maximum)",
        MAX_TEXT_FIELD / 1024
      )));
    }
    buf.extend_from_slice(&chunk);
  }
  String::from_utf8(buf).map_err(|_| AppError::BadRequest("form field: UTF-8 expected".into()))
}

/// Waits for the next piece of the form, at most `timeout` (`UPLOAD_IDLE_TIMEOUT_SECS`): a client that stops
/// sending is disconnected (408) instead of holding a connection and a temporary file forever.
pub(crate) async fn idle<T>(timeout: Duration, next: impl Future<Output = T>) -> AppResult<T> {
  tokio::time::timeout(timeout, next).await.map_err(|_| {
    AppError::RequestTimeout(format!(
      "upload stalled: nothing received for {} s",
      timeout.as_secs()
    ))
  })
}

/// Maximum number of fields of an upload form (`file`, `title`, `caption`, `visibility`, `album_id` and a few unknown ones).
const MAX_FIELDS: usize = 16;

/// Reads and discards a field, with the [`MAX_TEXT_FIELD`] cap.
async fn skip_field(
  field: &mut axum::extract::multipart::Field<'_>,
  max_mb: u64,
  timeout: Duration,
) -> AppResult<()> {
  let mut size = 0usize;
  while let Some(chunk) = idle(timeout, field.chunk())
    .await?
    .map_err(|e| multipart_error(e, max_mb))?
  {
    size += chunk.len();
    if size > MAX_TEXT_FIELD {
      return Err(AppError::BadRequest(format!(
        "form field too long ({} KB maximum)",
        MAX_TEXT_FIELD / 1024
      )));
    }
  }
  Ok(())
}

/// Reads the form, writing the file to disk as it streams in (never in memory, block by block).
/// The temporary file is protected by a guard: deleted on error **and** if the client aborts.
async fn read_upload(state: &AppState, mut multipart: Multipart) -> AppResult<Upload> {
  let timeout = state.config.upload_idle_timeout;
  let max = state.media.max_upload_bytes();
  let max_mb = max / (1024 * 1024);
  let tmp_dir = state.media.storage.temp_dir();
  tokio::fs::create_dir_all(&tmp_dir)
    .await
    .map_err(|e| AppError::Internal(e.into()))?;

  let mut file: Option<(TmpFile, String, u64)> = None;
  let (mut title, mut caption, mut album_id) = (None, None, None);
  let mut visibility: Option<Visibility> = None;

  let mut fields = 0usize;
  while let Some(mut field) = idle(timeout, multipart.next_field())
    .await?
    .map_err(|e| multipart_error(e, max_mb))?
  {
    fields += 1;
    if fields > MAX_FIELDS {
      return Err(AppError::BadRequest(format!(
        "too many form fields ({MAX_FIELDS} maximum)"
      )));
    }
    let name = field.name().unwrap_or_default().to_owned();
    match name.as_str() {
      "file" => {
        if file.is_some() {
          return Err(AppError::BadRequest("only one file per upload".into()));
        }
        let original = field.file_name().unwrap_or("photo").to_owned();
        let guard =
          TmpFile::new(tmp_dir.join(format!("upload-{}", crate::auth::token::internal_id()?)));
        let mut out = tokio::fs::File::create(guard.path())
          .await
          .map_err(|e| AppError::Internal(e.into()))?;
        // The guard exists as soon as the file is created: any early exit (`?`) deletes it.
        let mut size = 0u64;
        file = Some((guard, original, 0));
        while let Some(chunk) = idle(timeout, field.chunk())
          .await?
          .map_err(|e| multipart_error(e, max_mb))?
        {
          size += chunk.len() as u64;
          if size > max {
            return Err(AppError::PayloadTooLarge(max_mb));
          }
          out
            .write_all(&chunk)
            .await
            .map_err(|e| AppError::Internal(e.into()))?;
        }
        out
          .flush()
          .await
          .map_err(|e| AppError::Internal(e.into()))?;
        if let Some(entry) = file.as_mut() {
          entry.2 = size;
        }
      }
      "title" => title = Some(read_text(&mut field, max_mb, timeout).await?),
      "caption" => caption = Some(read_text(&mut field, max_mb, timeout).await?),
      "visibility" => {
        let text = read_text(&mut field, max_mb, timeout).await?;
        visibility = serde_json::from_value(serde_json::Value::String(text.trim().to_owned()))
          .map_err(|_| AppError::BadRequest("visibility: public, unlisted or private".into()))?;
      }
      "album_id" => {
        let text = read_text(&mut field, max_mb, timeout).await?;
        album_id = Some(
          text
            .trim()
            .parse::<i32>()
            .map_err(|_| AppError::BadRequest("album_id: integer expected".into()))?,
        );
      }
      // Unknown fields: ignored, but read under the same cap as text fields (the body limit is disabled
      // on this route: otherwise a chunked body could stream without end).
      _ => skip_field(&mut field, max_mb, timeout).await?,
    }
  }

  let Some((tmp, original_name, size)) = file else {
    return Err(AppError::BadRequest("missing \"file\" field".into()));
  };
  if size == 0 {
    return Err(AppError::BadRequest("the uploaded file is empty".into()));
  }
  Ok(Upload {
    tmp,
    original_name,
    size,
    title,
    caption,
    visibility,
    album_id,
  })
}

/// Uploads a photo (`multipart/form-data`, `file` field). The original is kept as is;
/// title, caption, keywords, capture date and dimensions are read from the file.
/// The file is received **as a stream**: the maximum size is `MAX_UPLOAD_MB`, and an upload whose announced size
/// (`Content-Length`) exceeds it is rejected before anything is read.
#[utoipa::path(
    post, path = "/photos", tag = "photos",
    request_body(content = UploadPhoto, content_type = "multipart/form-data"),
    responses(
        (status = 201, body = PhotoDto),
        (status = 400, body = ErrorBody),
        (status = 408, body = ErrorBody, description = "Upload stalled (UPLOAD_IDLE_TIMEOUT_SECS) or too long (UPLOAD_MAX_SECS)"),
        (status = 413, body = ErrorBody, description = "File larger than MAX_UPLOAD_MB"),
        (status = 415, body = ErrorBody, description = "Unsupported format"),
        (status = 422, body = ErrorBody, description = "Corrupt or truncated file, or too many pixels")
    ),
    security(("session" = []), ("bearer" = []))
)]
async fn create_photo(
  State(state): State<AppState>,
  auth: Auth,
  headers: axum::http::HeaderMap,
  multipart: Multipart,
) -> AppResult<(axum::http::StatusCode, Json<PhotoDto>)> {
  auth.require_write()?;
  let max = state.media.max_upload_bytes();
  let declared = headers
    .get(axum::http::header::CONTENT_LENGTH)
    .and_then(|v| v.to_str().ok())
    .and_then(|v| v.parse::<u64>().ok());
  if declared.is_some_and(|n| n > max.saturating_add(FORM_OVERHEAD)) {
    return Err(AppError::PayloadTooLarge(max / (1024 * 1024)));
  }
  // Total cap (`UPLOAD_MAX_SECS`) on top of the idle timeout: a client trickling one byte at a time is cut too.
  let total = state.config.upload_max_duration;
  let up = tokio::time::timeout(total, read_upload(&state, multipart))
    .await
    .map_err(|_| AppError::RequestTimeout(format!("upload longer than {} s", total.as_secs())))??;
  let photo = state
    .media
    .ingest(
      &state.db,
      Ingest {
        tmp: up.tmp,
        original_name: up.original_name,
        size: up.size,
        title: up.title,
        caption: up.caption,
        visibility: up.visibility,
        album_id: up.album_id,
      },
    )
    .await?;
  Ok((
    axum::http::StatusCode::CREATED,
    Json(PhotoDto::new(photo, Viewer::Authenticated)),
  ))
}

/// EXIF/IPTC metadata read from the original file (the GPS position is reserved to logged-in users).
#[utoipa::path(
    get, path = "/photos/{id}/exif", tag = "photos",
    params(("id" = i32, Path, description = "Photo id")),
    responses((status = 200, body = ExifDto), (status = 404, body = ErrorBody)),
    security((), ("session" = []), ("bearer" = []))
)]
async fn get_photo_exif(
  State(state): State<AppState>,
  viewer: Viewer,
  Path(id): Path<i32>,
) -> AppResult<Json<ExifDto>> {
  let photo = load_visible(&state, viewer, id).await?;
  let meta = state.media.read_metadata(&photo).await?;
  Ok(Json(ExifDto::new(meta, viewer)))
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ArchiveQuery {
  /// `published` (default), `captured` or `uploaded`.
  pub by: Option<ArchiveBy>,
}

#[derive(Debug, serde::Serialize, ToSchema)]
pub struct ArchiveMonth {
  /// 1 to 12.
  pub month: u32,
  pub count: u64,
}

#[derive(Debug, serde::Serialize, ToSchema)]
pub struct ArchiveYear {
  pub year: i32,
  pub count: u64,
  /// Most recent first.
  pub months: Vec<ArchiveMonth>,
}

/// Number of photos (not deleted) per year and month, to browse the library. Photos without a date are not counted.
/// Months are in UTC.
#[utoipa::path(
    get, path = "/photos/archive", tag = "photos", params(ArchiveQuery),
    responses((status = 200, body = Vec<ArchiveYear>), (status = 401, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn photo_archive(
  State(state): State<AppState>,
  _auth: Auth,
  Query(q): Query<ArchiveQuery>,
) -> AppResult<Json<Vec<ArchiveYear>>> {
  use chrono::Datelike;
  use std::collections::BTreeMap;

  let by = q.by.unwrap_or_default();
  let column = match by {
    ArchiveBy::Published => photos::Column::PublishedAt,
    ArchiveBy::Captured => photos::Column::CapturedAt,
    ArchiveBy::Uploaded => photos::Column::UploadedAt,
  };
  // Aggregation in Rust: independent of the DBMS (date functions differ between PostgreSQL and SQLite).
  let dates: Vec<(Option<DateTime<FixedOffset>>, Option<i16>)> = photos::Entity::find()
    .filter(photos::Column::DeletedAt.is_null())
    .select_only()
    .column(column)
    .column(photos::Column::CapturedOffset)
    .into_tuple()
    .all(&state.db)
    .await?;
  let mut years: BTreeMap<i32, BTreeMap<u32, u64>> = BTreeMap::new();
  for (d, offset) in dates {
    // Capture dates: month in the camera's time zone (a photo of 1 March 00:30 +02:00 belongs to March).
    // Other dates: UTC.
    let local = match by {
      ArchiveBy::Captured => d.and_then(|d| photos::with_offset(d, offset)),
      _ => d.map(|d| d.with_timezone(&chrono::Utc).fixed_offset()),
    };
    let Some(local) = local else { continue };
    *years
      .entry(local.year())
      .or_default()
      .entry(local.month())
      .or_default() += 1;
  }
  Ok(Json(
    years
      .into_iter()
      .rev()
      .map(|(year, months)| ArchiveYear {
        year,
        count: months.values().sum(),
        months: months
          .into_iter()
          .rev()
          .map(|(month, count)| ArchiveMonth { month, count })
          .collect(),
      })
      .collect(),
  ))
}

#[cfg(test)]
mod tests {
  use super::valid_license;

  #[test]
  fn license_format() {
    for ok in ["all", "y,y", "n,s", "y,n"] {
      assert!(valid_license(ok), "{ok}");
    }
    for bad in ["", "ALL", "y;y", "x,y", "y,x", "y,yy"] {
      assert!(!valid_license(bad), "{bad}");
    }
  }
}

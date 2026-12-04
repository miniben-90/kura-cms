//! Translations of photos, albums and categories (`docs/I18N.md`): per-language overrides of the base columns,
//! which hold the content in the default language of the site. Texts are translated differently
//! (one text per language, see `routes/texts.rs`).

use axum::{
  Json,
  extract::{Path, State},
  http::StatusCode,
};
use chrono::{DateTime, FixedOffset};
use entity::{
  album_translations, albums, categories, category_translations, photo_translations, photos,
};
use sea_orm::{
  ActiveModelTrait, ColumnTrait, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder, Set,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{
  auth::{Auth, service::now},
  error::{AppError, AppResult, ErrorBody},
  extract::AppJson,
  i18n::Languages,
  pagination::check_len,
  state::AppState,
  visibility::{Viewer, album_condition, photo_condition},
};

pub fn routes() -> OpenApiRouter<AppState> {
  OpenApiRouter::new()
    .routes(routes!(list_photo_translations))
    .routes(routes!(put_photo_translation, delete_photo_translation))
    .routes(routes!(list_album_translations))
    .routes(routes!(put_album_translation, delete_album_translation))
    .routes(routes!(list_category_translations))
    .routes(routes!(
      put_category_translation,
      delete_category_translation
    ))
}

/// Title of a category in one language. `null` falls back to the title of the default language.
#[derive(Debug, Serialize, ToSchema)]
pub struct CategoryTranslationDto {
  pub locale: String,
  pub title: Option<String>,
  pub modified_at: DateTime<FixedOffset>,
}

impl From<category_translations::Model> for CategoryTranslationDto {
  fn from(m: category_translations::Model) -> Self {
    Self {
      locale: m.locale,
      title: m.title,
      modified_at: m.modified_at,
    }
  }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CategoryTranslationBody {
  pub title: Option<String>,
}

async fn ensure_category(state: &AppState, id: i32) -> AppResult<()> {
  if categories::Entity::find_by_id(id).count(&state.db).await? == 0 {
    return Err(AppError::NotFound);
  }
  Ok(())
}

/// Translations of a category, by language (administration: a category's page and chips show them on the site).
#[utoipa::path(
    get, path = "/categories/{id}/translations", tag = "categories",
    params(("id" = i32, Path, description = "Category id")),
    responses((status = 200, body = Vec<CategoryTranslationDto>), (status = 401, body = ErrorBody), (status = 404, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn list_category_translations(
  State(state): State<AppState>,
  _auth: Auth,
  Path(id): Path<i32>,
) -> AppResult<Json<Vec<CategoryTranslationDto>>> {
  ensure_category(&state, id).await?;
  let rows = category_translations::Entity::find()
    .filter(category_translations::Column::CategoryId.eq(id))
    .order_by_asc(category_translations::Column::Locale)
    .all(&state.db)
    .await?;
  Ok(Json(rows.into_iter().map(Into::into).collect()))
}

/// Creates or replaces the title of a category in a language (enabled, not the default one).
#[utoipa::path(
    put, path = "/categories/{id}/translations/{locale}", tag = "categories", request_body = CategoryTranslationBody,
    params(("id" = i32, Path, description = "Category id"), ("locale" = String, Path, description = "Language code")),
    responses((status = 200, body = CategoryTranslationDto), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn put_category_translation(
  State(state): State<AppState>,
  auth: Auth,
  Path((id, locale)): Path<(i32, String)>,
  AppJson(body): AppJson<CategoryTranslationBody>,
) -> AppResult<Json<CategoryTranslationDto>> {
  auth.require_write()?;
  ensure_category(&state, id).await?;
  writable_locale(&state, &locale).await?;
  check_len("title", body.title.as_deref(), 255)?;
  let exists = category_translations::Entity::find_by_id((id, locale.clone()))
    .one(&state.db)
    .await?
    .is_some();
  let am = category_translations::ActiveModel {
    category_id: Set(id),
    locale: Set(locale),
    title: Set(body.title),
    modified_at: Set(now()),
  };
  let saved = if exists {
    am.update(&state.db).await?
  } else {
    am.insert(&state.db).await?
  };
  Ok(Json(saved.into()))
}

/// Deletes the title of a category in a language (the default language's title applies again).
#[utoipa::path(
    delete, path = "/categories/{id}/translations/{locale}", tag = "categories",
    params(("id" = i32, Path, description = "Category id"), ("locale" = String, Path, description = "Language code")),
    responses((status = 204), (status = 404, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn delete_category_translation(
  State(state): State<AppState>,
  auth: Auth,
  Path((id, locale)): Path<(i32, String)>,
) -> AppResult<StatusCode> {
  auth.require_write()?;
  let result = category_translations::Entity::delete_by_id((id, locale))
    .exec(&state.db)
    .await?;
  if result.rows_affected == 0 {
    return Err(AppError::NotFound);
  }
  Ok(StatusCode::NO_CONTENT)
}

/// Translation of a photo in one language. A missing (`null`) field falls back to the base column.
#[derive(Debug, Serialize, ToSchema)]
pub struct PhotoTranslationDto {
  pub locale: String,
  pub title: Option<String>,
  pub caption: Option<String>,
  pub modified_at: DateTime<FixedOffset>,
}

impl From<photo_translations::Model> for PhotoTranslationDto {
  fn from(m: photo_translations::Model) -> Self {
    Self {
      locale: m.locale,
      title: m.title,
      caption: m.caption,
      modified_at: m.modified_at,
    }
  }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PhotoTranslationBody {
  pub title: Option<String>,
  pub caption: Option<String>,
}

/// Translation of an album or a set in one language. A missing (`null`) field falls back to the base column.
#[derive(Debug, Serialize, ToSchema)]
pub struct AlbumTranslationDto {
  pub locale: String,
  pub title: Option<String>,
  pub summary: Option<String>,
  pub description: Option<String>,
  pub modified_at: DateTime<FixedOffset>,
}

impl From<album_translations::Model> for AlbumTranslationDto {
  fn from(m: album_translations::Model) -> Self {
    Self {
      locale: m.locale,
      title: m.title,
      summary: m.summary,
      description: m.description,
      modified_at: m.modified_at,
    }
  }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AlbumTranslationBody {
  pub title: Option<String>,
  pub summary: Option<String>,
  pub description: Option<String>,
}

/// A translation is written in an enabled language other than the default one
/// (the default language lives in the base columns).
async fn writable_locale(state: &AppState, locale: &str) -> AppResult<()> {
  let languages = Languages::load(&state.db).await?;
  languages.require_enabled(locale)?;
  if locale == languages.default {
    return Err(AppError::BadRequest(format!(
      "locale: \"{locale}\" is the default language: edit the base fields instead"
    )));
  }
  Ok(())
}

async fn ensure_photo(state: &AppState, id: i32, viewer: Viewer) -> AppResult<()> {
  let n = photos::Entity::find_by_id(id)
    .filter(photo_condition(viewer))
    .count(&state.db)
    .await?;
  if n == 0 {
    return Err(AppError::NotFound);
  }
  Ok(())
}

async fn ensure_album(state: &AppState, id: i32, viewer: Viewer) -> AppResult<()> {
  let n = albums::Entity::find_by_id(id)
    .filter(album_condition(viewer))
    .count(&state.db)
    .await?;
  if n == 0 {
    return Err(AppError::NotFound);
  }
  Ok(())
}

/// Translations of a photo, by language.
#[utoipa::path(
    get, path = "/photos/{id}/translations", tag = "photos",
    params(("id" = i32, Path, description = "Photo id")),
    responses((status = 200, body = Vec<PhotoTranslationDto>), (status = 404, body = ErrorBody)),
    security((), ("session" = []), ("bearer" = []))
)]
async fn list_photo_translations(
  State(state): State<AppState>,
  viewer: Viewer,
  Path(id): Path<i32>,
) -> AppResult<Json<Vec<PhotoTranslationDto>>> {
  ensure_photo(&state, id, viewer).await?;
  let rows = photo_translations::Entity::find()
    .filter(photo_translations::Column::PhotoId.eq(id))
    .order_by_asc(photo_translations::Column::Locale)
    .all(&state.db)
    .await?;
  Ok(Json(rows.into_iter().map(Into::into).collect()))
}

/// Creates or replaces the translation of a photo in a language (enabled, not the default one).
#[utoipa::path(
    put, path = "/photos/{id}/translations/{locale}", tag = "photos", request_body = PhotoTranslationBody,
    params(("id" = i32, Path, description = "Photo id"), ("locale" = String, Path, description = "Language code")),
    responses((status = 200, body = PhotoTranslationDto), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn put_photo_translation(
  State(state): State<AppState>,
  auth: Auth,
  Path((id, locale)): Path<(i32, String)>,
  AppJson(body): AppJson<PhotoTranslationBody>,
) -> AppResult<Json<PhotoTranslationDto>> {
  auth.require_write()?;
  ensure_photo(&state, id, Viewer::Authenticated).await?;
  writable_locale(&state, &locale).await?;
  check_len("title", body.title.as_deref(), 255)?;
  check_len("caption", body.caption.as_deref(), 10_000)?;
  let exists = photo_translations::Entity::find_by_id((id, locale.clone()))
    .one(&state.db)
    .await?
    .is_some();
  let am = photo_translations::ActiveModel {
    photo_id: Set(id),
    locale: Set(locale),
    title: Set(body.title),
    caption: Set(body.caption),
    modified_at: Set(now()),
  };
  let saved = if exists {
    am.update(&state.db).await?
  } else {
    am.insert(&state.db).await?
  };
  Ok(Json(saved.into()))
}

/// Deletes the translation of a photo in a language (the base columns apply again).
#[utoipa::path(
    delete, path = "/photos/{id}/translations/{locale}", tag = "photos",
    params(("id" = i32, Path, description = "Photo id"), ("locale" = String, Path, description = "Language code")),
    responses((status = 204), (status = 404, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn delete_photo_translation(
  State(state): State<AppState>,
  auth: Auth,
  Path((id, locale)): Path<(i32, String)>,
) -> AppResult<StatusCode> {
  auth.require_write()?;
  let result = photo_translations::Entity::delete_by_id((id, locale))
    .exec(&state.db)
    .await?;
  if result.rows_affected == 0 {
    return Err(AppError::NotFound);
  }
  Ok(StatusCode::NO_CONTENT)
}

/// Translations of an album or a set, by language.
#[utoipa::path(
    get, path = "/albums/{id}/translations", tag = "albums",
    params(("id" = i32, Path, description = "Album id")),
    responses((status = 200, body = Vec<AlbumTranslationDto>), (status = 404, body = ErrorBody)),
    security((), ("session" = []), ("bearer" = []))
)]
async fn list_album_translations(
  State(state): State<AppState>,
  viewer: Viewer,
  Path(id): Path<i32>,
) -> AppResult<Json<Vec<AlbumTranslationDto>>> {
  ensure_album(&state, id, viewer).await?;
  let rows = album_translations::Entity::find()
    .filter(album_translations::Column::AlbumId.eq(id))
    .order_by_asc(album_translations::Column::Locale)
    .all(&state.db)
    .await?;
  Ok(Json(rows.into_iter().map(Into::into).collect()))
}

/// Creates or replaces the translation of an album in a language (enabled, not the default one).
#[utoipa::path(
    put, path = "/albums/{id}/translations/{locale}", tag = "albums", request_body = AlbumTranslationBody,
    params(("id" = i32, Path, description = "Album id"), ("locale" = String, Path, description = "Language code")),
    responses((status = 200, body = AlbumTranslationDto), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn put_album_translation(
  State(state): State<AppState>,
  auth: Auth,
  Path((id, locale)): Path<(i32, String)>,
  AppJson(body): AppJson<AlbumTranslationBody>,
) -> AppResult<Json<AlbumTranslationDto>> {
  auth.require_write()?;
  ensure_album(&state, id, Viewer::Authenticated).await?;
  writable_locale(&state, &locale).await?;
  check_len("title", body.title.as_deref(), 255)?;
  check_len("summary", body.summary.as_deref(), 255)?;
  check_len("description", body.description.as_deref(), 10_000)?;
  let exists = album_translations::Entity::find_by_id((id, locale.clone()))
    .one(&state.db)
    .await?
    .is_some();
  let am = album_translations::ActiveModel {
    album_id: Set(id),
    locale: Set(locale),
    title: Set(body.title),
    summary: Set(body.summary),
    description: Set(body.description),
    modified_at: Set(now()),
  };
  let saved = if exists {
    am.update(&state.db).await?
  } else {
    am.insert(&state.db).await?
  };
  Ok(Json(saved.into()))
}

/// Deletes the translation of an album in a language (the base columns apply again).
#[utoipa::path(
    delete, path = "/albums/{id}/translations/{locale}", tag = "albums",
    params(("id" = i32, Path, description = "Album id"), ("locale" = String, Path, description = "Language code")),
    responses((status = 204), (status = 404, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn delete_album_translation(
  State(state): State<AppState>,
  auth: Auth,
  Path((id, locale)): Path<(i32, String)>,
) -> AppResult<StatusCode> {
  auth.require_write()?;
  let result = album_translations::Entity::delete_by_id((id, locale))
    .exec(&state.db)
    .await?;
  if result.rows_affected == 0 {
    return Err(AppError::NotFound);
  }
  Ok(StatusCode::NO_CONTENT)
}

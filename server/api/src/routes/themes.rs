//! Theme administration: list, settings, activation, installation from a zip and removal (`theme/install.rs`,
//! docs/THEMES.md "Installing a theme").

use axum::{
  Json,
  extract::{DefaultBodyLimit, Multipart, Path, Query, State},
  http::{StatusCode, header},
  response::{IntoResponse, Response},
};
use entity::theme_settings;
use sea_orm::{ActiveModelTrait, EntityTrait, Set};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{settings::upsert_setting, site_icon::read_file};
use crate::{
  auth::{Auth, service::now},
  dto::{ThemeDetail, ThemeInfo},
  error::{AppError, AppResult, ErrorBody},
  extract::AppJson,
  i18n::{Languages, is_valid_locale},
  state::AppState,
  theme::{
    Manifest, ThemeError, ThemeOrigin,
    install::{self, InstallError, InstallReport, MAX_ARCHIVE_BYTES},
  },
};

pub fn routes() -> OpenApiRouter<AppState> {
  OpenApiRouter::new()
    .routes(routes!(list_themes))
    .routes(routes!(get_theme))
    .routes(routes!(put_theme_settings, delete_theme_settings))
    .routes(routes!(activate_theme))
    .routes(routes!(installation))
    .routes(routes!(delete_theme))
    .routes(routes!(rollback_theme))
    .routes(routes!(download_theme))
    .routes(routes!(start_preview, stop_preview))
    .routes(routes!(install_upload, discard_upload))
    .merge(
      OpenApiRouter::new()
        .routes(routes!(upload_theme))
        .layer(DefaultBodyLimit::max(MAX_ARCHIVE_BYTES + 64 * 1024)),
    )
}

/// Language of the setting labels in a theme detail (`docs/THEMES.md`, "Settings").
#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct LabelsQuery {
  /// Language of the setting labels: the administration's own interface language (`fr`, `pt-BR`…); English when
  /// missing or not a valid code. Not the site's languages.
  pub lang: Option<String>,
}

impl LabelsQuery {
  fn locale(&self) -> &str {
    self
      .lang
      .as_deref()
      .filter(|l| is_valid_locale(l))
      .unwrap_or("en")
  }
}

/// 404 if the theme does not exist; 422 if it exists but cannot be used (with the reason).
fn theme_error(e: ThemeError) -> AppError {
  match e {
    ThemeError::Missing(_) => AppError::NotFound,
    other => AppError::Unprocessable(other.to_string()),
  }
}

/// Name of the theme actually shown (`site.theme` setting, falling back to `default`).
async fn active_name(state: &AppState) -> AppResult<String> {
  let requested = entity::settings::Entity::find_by_id("site.theme")
    .one(&state.db)
    .await?
    .and_then(|r| r.value.as_str().map(str::to_owned));
  Ok(state.themes.active(requested.as_deref())?.name.clone())
}

fn info(
  state: &AppState,
  manifest: Option<&Manifest>,
  name: &str,
  active: &str,
  error: Option<String>,
) -> ThemeInfo {
  ThemeInfo {
    origin: state
      .themes
      .locate(name)
      .map_or(ThemeOrigin::System, |(_, origin)| origin),
    name: name.to_owned(),
    version: manifest.map(|m| m.version.clone()),
    author: manifest.and_then(|m| m.author.clone()),
    description: manifest.and_then(|m| m.description.clone()),
    api_version: manifest.map(|m| m.api_version),
    parent: manifest.and_then(|m| m.parent.clone()),
    active: name == active,
    valid: error.is_none(),
    error,
    previous_version: install::previous_version(&state.themes, name),
  }
}

async fn detail(state: &AppState, name: &str, labels: &LabelsQuery) -> AppResult<ThemeDetail> {
  let theme = state.themes.get(name).map_err(theme_error)?;
  let active = active_name(state).await?;
  let row = theme_settings::Entity::find_by_id(name.to_owned())
    .one(&state.db)
    .await?;
  let (stored, translations) = match row {
    Some(r) => (Some(r.values), r.translations),
    None => (None, None),
  };
  Ok(ThemeDetail {
    info: info(state, Some(theme.manifest()), name, &active, None),
    schema: theme.schema.labelled(&theme.messages, labels.locale()),
    values: theme.settings(stored.as_ref()),
    stored,
    translations,
  })
}

/// Installed themes, valid or not (a broken theme is listed with the reason, never silently ignored).
#[utoipa::path(
    get, path = "/themes", tag = "themes",
    responses((status = 200, body = Vec<ThemeInfo>), (status = 401, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn list_themes(
  State(state): State<AppState>,
  _auth: Auth,
) -> AppResult<Json<Vec<ThemeInfo>>> {
  let active = active_name(&state).await?;
  Ok(Json(
    state
      .themes
      .list_all()
      .into_iter()
      .map(|(name, result)| match result {
        Ok(m) => info(&state, Some(&m), &name, &active, None),
        Err(e) => info(&state, None, &name, &active, Some(e)),
      })
      .collect(),
  ))
}

/// Theme detail: manifest, settings schema and values.
#[utoipa::path(
    get, path = "/themes/{name}", tag = "themes",
    params(("name" = String, Path, description = "Theme name (folder)"), LabelsQuery),
    responses((status = 200, body = ThemeDetail), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn get_theme(
  State(state): State<AppState>,
  _auth: Auth,
  Path(name): Path<String>,
  Query(labels): Query<LabelsQuery>,
) -> AppResult<Json<ThemeDetail>> {
  Ok(Json(detail(&state, &name, &labels).await?))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ThemeSettingsBody {
  /// Setting values, according to the theme's schema. Replaces all stored values:
  /// a missing key gets its default value back.
  #[schema(value_type = Object)]
  pub values: Map<String, Value>,
  /// Texts of the `translatable` fields in the other languages: `{"en": {"tagline": "…"}}` (`values` holds the
  /// default language). Replaces the stored translations of the enabled languages (those of a language no longer
  /// enabled are kept); missing: everything is kept as it is.
  #[serde(default)]
  #[schema(value_type = Option<Object>)]
  pub translations: Option<Map<String, Value>>,
}

/// Saves a theme's settings. Any unknown key or invalid value is rejected (400, all errors
/// at once) and **nothing** is saved. Translations: only of `translatable` fields, in an enabled language other
/// than the default one; an empty text is dropped (the default language's value shows).
#[utoipa::path(
    put, path = "/themes/{name}/settings", tag = "themes", request_body = ThemeSettingsBody,
    params(("name" = String, Path, description = "Theme name"), LabelsQuery),
    responses((status = 200, body = ThemeDetail), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn put_theme_settings(
  State(state): State<AppState>,
  auth: Auth,
  Path(name): Path<String>,
  Query(labels): Query<LabelsQuery>,
  AppJson(body): AppJson<ThemeSettingsBody>,
) -> AppResult<Json<ThemeDetail>> {
  auth.require_write()?;
  let theme = state.themes.get(&name).map_err(theme_error)?;
  // Values and translations are checked together: every error at once, nothing saved if there is one.
  let (values, mut errors) = match theme.schema.validate(&body.values) {
    Ok(clean) => (clean, Vec::new()),
    Err(e) => (Map::new(), e),
  };
  let existing = theme_settings::Entity::find_by_id(name.clone())
    .one(&state.db)
    .await?;
  let translations = match &body.translations {
    Some(t) => {
      let languages = Languages::load(&state.db).await?;
      match theme.schema.validate_translations(t, &languages) {
        Ok(mut clean) => {
          // A language no longer enabled keeps its texts (never shown, back if it is enabled again): the
          // client cannot send them, so the replacement only covers the enabled languages.
          let stored = existing.as_ref().and_then(|r| r.translations.as_ref());
          for (code, texts) in stored.and_then(Value::as_object).into_iter().flatten() {
            if !languages.is_enabled(code) {
              clean.insert(code.clone(), texts.clone());
            }
          }
          Some((!clean.is_empty()).then_some(Value::Object(clean)))
        }
        Err(e) => {
          errors.extend(e);
          None
        }
      }
    }
    None => None,
  };
  if !errors.is_empty() {
    return Err(AppError::BadRequest(errors.join(" ; ")));
  }
  let values = Value::Object(values);
  match existing {
    Some(existing) => {
      let mut am: theme_settings::ActiveModel = existing.into();
      am.values = Set(values);
      if let Some(t) = translations {
        am.translations = Set(t);
      }
      am.modified_at = Set(now());
      am.update(&state.db).await?;
    }
    None => {
      theme_settings::ActiveModel {
        theme: Set(name.clone()),
        values: Set(values),
        translations: Set(translations.flatten()),
        modified_at: Set(now()),
      }
      .insert(&state.db)
      .await?;
    }
  }
  Ok(Json(detail(&state, &name, &labels).await?))
}

/// Resets all settings of a theme to their default values.
#[utoipa::path(
    delete, path = "/themes/{name}/settings", tag = "themes",
    params(("name" = String, Path, description = "Theme name")),
    responses((status = 204), (status = 404, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn delete_theme_settings(
  State(state): State<AppState>,
  auth: Auth,
  Path(name): Path<String>,
) -> AppResult<StatusCode> {
  auth.require_write()?;
  state.themes.get(&name).map_err(theme_error)?;
  theme_settings::Entity::delete_by_id(name)
    .exec(&state.db)
    .await?;
  Ok(StatusCode::NO_CONTENT)
}

/// Activates a theme on the public site. The theme is first **fully checked** (manifest, contract
/// version, inheritance, compilation of all its templates): a theme that would not render is never activated.
#[utoipa::path(
    post, path = "/themes/{name}/activate", tag = "themes",
    params(("name" = String, Path, description = "Theme name"), LabelsQuery),
    responses((status = 200, body = ThemeDetail), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn activate_theme(
  State(state): State<AppState>,
  auth: Auth,
  Path(name): Path<String>,
  Query(labels): Query<LabelsQuery>,
) -> AppResult<Json<ThemeDetail>> {
  auth.require_write()?;
  state.themes.check(&name).map_err(theme_error)?;
  upsert_setting(&state.db, "site.theme", json!(name)).await?;
  Ok(Json(detail(&state, &name, &labels).await?))
}

// ---------------------------------------------------------------------------
// Installation (theme/install.rs)
// ---------------------------------------------------------------------------

fn install_error(e: InstallError) -> AppError {
  match e {
    InstallError::Refused(m) => AppError::Unprocessable(m),
    InstallError::Disabled | InstallError::Unwritable(..) | InstallError::Conflict(_) => {
      AppError::Conflict(e.to_string())
    }
    InstallError::UnknownUpload | InstallError::Missing(_) => AppError::NotFound,
    InstallError::Io(e) => AppError::Internal(e.into()),
  }
}

/// Runs an installation step on a blocking thread (unpacking, compiling templates, moving folders).
async fn blocking<T: Send + 'static>(
  f: impl FnOnce() -> Result<T, InstallError> + Send + 'static,
) -> AppResult<T> {
  tokio::task::spawn_blocking(f)
    .await
    .map_err(|e| AppError::Internal(e.into()))?
    .map_err(install_error)
}

/// Whether themes can be installed from the administration.
#[derive(Debug, Serialize, ToSchema)]
pub struct InstallationInfo {
  /// `false`: disabled on this server (`THEME_INSTALL=false`).
  pub enabled: bool,
  /// Largest archive accepted, in bytes.
  pub max_archive_bytes: usize,
}

/// Whether themes can be installed from the administration, and the size limit of an archive.
#[utoipa::path(
    get, path = "/themes/installation", tag = "themes",
    responses((status = 200, body = InstallationInfo), (status = 401, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn installation(State(state): State<AppState>, _auth: Auth) -> Json<InstallationInfo> {
  Json(InstallationInfo {
    enabled: state.themes.installed_dir().is_some(),
    max_archive_bytes: MAX_ARCHIVE_BYTES,
  })
}

/// Multipart form of `POST /api/themes/uploads`.
#[derive(ToSchema)]
#[allow(dead_code)]
pub struct UploadTheme {
  /// Zip archive of the theme (20 MB at most): its files at the root, or in a single folder.
  #[schema(format = Binary, content_media_type = "application/octet-stream")]
  file: String,
}

/// Uploads a theme archive: it is unpacked and fully checked, **not installed**. The answer describes it (files,
/// scripts, what it replaces); `POST /api/themes/uploads/{token}/install` installs it. Requires a console session: a
/// theme is code that runs on the site.
#[utoipa::path(
    post, path = "/themes/uploads", tag = "themes",
    request_body(content = UploadTheme, content_type = "multipart/form-data"),
    responses(
        (status = 200, body = InstallReport),
        (status = 400, body = ErrorBody), (status = 403, body = ErrorBody, description = "API token (a session is required)"),
        (status = 409, body = ErrorBody, description = "Installation disabled, or its folder cannot be written"),
        (status = 413, body = ErrorBody),
        (status = 422, body = ErrorBody, description = "Archive or theme refused, with the reason")
    ),
    security(("session" = []))
)]
async fn upload_theme(
  State(state): State<AppState>,
  auth: Auth,
  multipart: Multipart,
) -> AppResult<Json<InstallReport>> {
  auth.require_session()?;
  if state.themes.installed_dir().is_none() {
    return Err(install_error(InstallError::Disabled));
  }
  let bytes = read_file(&state, multipart, MAX_ARCHIVE_BYTES).await?;
  let themes = state.themes.clone();
  Ok(Json(
    blocking(move || install::stage(&themes, &bytes)).await?,
  ))
}

/// Installs an uploaded theme (or updates the installed theme of the same name), checked again first. It is not
/// activated. Requires a console session.
#[utoipa::path(
    post, path = "/themes/uploads/{token}/install", tag = "themes",
    params(("token" = String, Path, description = "Token of the upload (`POST /api/themes/uploads`)")),
    responses(
        (status = 200, body = ThemeInfo),
        (status = 403, body = ErrorBody), (status = 404, body = ErrorBody, description = "Unknown or expired upload"),
        (status = 409, body = ErrorBody), (status = 422, body = ErrorBody, description = "No longer valid (its parent changed)")
    ),
    security(("session" = []))
)]
async fn install_upload(
  State(state): State<AppState>,
  auth: Auth,
  Path(token): Path<String>,
) -> AppResult<Json<ThemeInfo>> {
  auth.require_session()?;
  let themes = state.themes.clone();
  let name = blocking(move || install::install(&themes, &token)).await?;
  let active = active_name(&state).await?;
  let manifest = state
    .themes
    .get(&name)
    .map_err(theme_error)?
    .manifest()
    .clone();
  Ok(Json(info(&state, Some(&manifest), &name, &active, None)))
}

/// Drops an uploaded theme without installing it.
#[utoipa::path(
    delete, path = "/themes/uploads/{token}", tag = "themes",
    params(("token" = String, Path, description = "Token of the upload")),
    responses((status = 204), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)),
    security(("session" = []))
)]
async fn discard_upload(
  State(state): State<AppState>,
  auth: Auth,
  Path(token): Path<String>,
) -> AppResult<StatusCode> {
  auth.require_session()?;
  let themes = state.themes.clone();
  blocking(move || install::discard(&themes, &token)).await?;
  Ok(StatusCode::NO_CONTENT)
}

/// Restores the version of an installed theme that its last update replaced (checked first, like an upload); the
/// replaced version is kept in turn. Its settings are kept. Requires a console session.
#[utoipa::path(
    post, path = "/themes/{name}/rollback", tag = "themes",
    params(("name" = String, Path, description = "Theme name")),
    responses(
        (status = 200, body = ThemeInfo), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody, description = "No previous version, or a theme of the server's folder"),
        (status = 422, body = ErrorBody, description = "The previous version no longer works (its parent or a child changed)")
    ),
    security(("session" = []))
)]
async fn rollback_theme(
  State(state): State<AppState>,
  auth: Auth,
  Path(name): Path<String>,
) -> AppResult<Json<ThemeInfo>> {
  auth.require_session()?;
  let themes = state.themes.clone();
  let restored = name.clone();
  blocking(move || install::rollback(&themes, &restored)).await?;
  let active = active_name(&state).await?;
  let manifest = state
    .themes
    .get(&name)
    .map_err(theme_error)?
    .manifest()
    .clone();
  Ok(Json(info(&state, Some(&manifest), &name, &active, None)))
}

/// Shows the public site with this theme, **to the logged-in owner only**, for an hour (`site/preview.rs`): sets the
/// preview cookie after a full check of the theme. Visitors keep the active theme. Requires a console session.
#[utoipa::path(
    post, path = "/themes/{name}/preview", tag = "themes",
    params(("name" = String, Path, description = "Theme name")),
    responses(
        (status = 204, description = "Preview cookie set: open the site"),
        (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)
    ),
    security(("session" = []))
)]
async fn start_preview(
  State(state): State<AppState>,
  auth: Auth,
  Path(name): Path<String>,
) -> AppResult<Response> {
  auth.require_session()?;
  state.themes.check(&name).map_err(theme_error)?;
  let cookie = crate::site::preview::cookie(&name, state.config.cookie_secure);
  Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response())
}

/// Ends a theme preview (whatever the theme named in the path). Requires a console session.
#[utoipa::path(
    delete, path = "/themes/{name}/preview", tag = "themes",
    params(("name" = String, Path, description = "Theme name")),
    responses((status = 204, description = "Preview cookie cleared"), (status = 403, body = ErrorBody)),
    security(("session" = []))
)]
async fn stop_preview(
  State(state): State<AppState>,
  auth: Auth,
  Path(_name): Path<String>,
) -> AppResult<Response> {
  auth.require_session()?;
  let cookie = crate::site::preview::clear_cookie(state.config.cookie_secure);
  Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response())
}

/// The theme packed as a zip (`<name>-<version>.zip`): its own files, as an upload accepts them, so that it installs
/// again (a backup, or the starting point of a theme of one's own). Any theme, `default` included.
#[utoipa::path(
    get, path = "/themes/{name}/archive", tag = "themes",
    params(("name" = String, Path, description = "Theme name")),
    responses(
        (status = 200, content_type = "application/zip", body = Vec<u8>, description = "The zip archive"),
        (status = 401, body = ErrorBody), (status = 404, body = ErrorBody)
    ),
    security(("session" = []), ("bearer" = []))
)]
async fn download_theme(
  State(state): State<AppState>,
  _auth: Auth,
  Path(name): Path<String>,
) -> AppResult<Response> {
  let themes = state.themes.clone();
  let archive = blocking(move || install::export(&themes, &name)).await?;
  Ok(
    (
      [
        (header::CONTENT_TYPE, "application/zip".to_owned()),
        (
          header::CONTENT_DISPOSITION,
          format!("attachment; filename=\"{}\"", archive.file_name),
        ),
        (header::CACHE_CONTROL, "private, no-store".to_owned()),
      ],
      archive.bytes,
    )
      .into_response(),
  )
}

/// Removes an installed theme and its settings. Refused for a theme shipped with the server (`default`), the
/// active theme and a theme others inherit from. Requires a console session.
#[utoipa::path(
    delete, path = "/themes/{name}", tag = "themes",
    params(("name" = String, Path, description = "Theme name")),
    responses(
        (status = 204), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody, description = "Theme shipped with the server, active theme, or inherited from")
    ),
    security(("session" = []))
)]
async fn delete_theme(
  State(state): State<AppState>,
  auth: Auth,
  Path(name): Path<String>,
) -> AppResult<StatusCode> {
  auth.require_session()?;
  let active = active_name(&state).await?;
  let themes = state.themes.clone();
  let removed = name.clone();
  blocking(move || install::uninstall(&themes, &removed, &active)).await?;
  theme_settings::Entity::delete_by_id(name)
    .exec(&state.db)
    .await?;
  Ok(StatusCode::NO_CONTENT)
}

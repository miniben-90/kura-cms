use axum::{
  Json,
  extract::{Path, State},
  http::StatusCode,
};
use entity::{enums::TextKind, settings, texts};
use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter, QueryOrder, Set};
use serde::Deserialize;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{
  auth::{Auth, service::now},
  dto::SettingDto,
  error::{AppError, AppResult, ErrorBody},
  extract::AppJson,
  i18n::{self, Languages},
  state::AppState,
  urls,
  visibility::Viewer,
};

/// Settings whose key starts with this prefix are public; the others are reserved to logged-in users.
pub const PUBLIC_PREFIX: &str = "site.";
const MAX_VALUE_BYTES: usize = 64 * 1024;

pub fn routes() -> OpenApiRouter<AppState> {
  OpenApiRouter::new()
    .routes(routes!(list_settings))
    .routes(routes!(get_setting, put_setting, delete_setting))
}

/// Creates or replaces a setting.
pub(crate) async fn upsert_setting(
  db: &sea_orm::DatabaseConnection,
  key: &str,
  value: serde_json::Value,
) -> AppResult<settings::Model> {
  Ok(
    match settings::Entity::find_by_id(key.to_owned()).one(db).await? {
      Some(existing) => {
        let mut am: settings::ActiveModel = existing.into();
        am.value = Set(value);
        am.modified_at = Set(now());
        am.update(db).await?
      }
      None => {
        settings::ActiveModel {
          key: Set(key.to_owned()),
          value: Set(value),
          modified_at: Set(now()),
        }
        .insert(db)
        .await?
      }
    },
  )
}

/// Code run on every public page (`site.code`): changed only from a console session, never with an API token
/// (a stolen token must not be able to add a script to the site).
fn guard_code(auth: &Auth, key: &str) -> AppResult<()> {
  if key == crate::site::code::KEY {
    auth.require_session()?;
  }
  Ok(())
}

/// Checks the settings the application knows; other keys stay free (for extensions).
pub(crate) fn validate_known(key: &str, value: &serde_json::Value) -> Result<(), String> {
  use serde_json::Value;
  let text = |max: usize| match value {
    Value::String(s) if s.chars().count() <= max => Ok(()),
    _ => Err(format!("{key}: text of at most {max} characters expected")),
  };
  let int_between = |min: i64, max: i64| match value.as_i64() {
    Some(n) if (min..=max).contains(&n) => Ok(()),
    _ => Err(format!("{key}: integer between {min} and {max} expected")),
  };
  let one_of = |allowed: &[&str]| match value.as_str() {
    Some(s) if allowed.contains(&s) => Ok(()),
    _ => Err(format!("{key}: one of {} expected", allowed.join(", "))),
  };
  match key {
    // Written by `/api/site/icon` only (it points to files it made).
    crate::site::icon::KEY => Err(format!("{key}: written by POST /api/site/icon")),
    // Written by `/api/site/logo/{variant}` only (they point to files it made).
    k if crate::site::logo::Variant::is_key(k) => {
      Err(format!("{key}: written by POST /api/site/logo"))
    }
    "site.title" => text(120),
    "site.description" => text(300),
    "site.copyright" => text(200),
    "site.language" => match value.as_str() {
      Some(l) if crate::i18n::is_valid_locale(l) => Ok(()),
      _ => Err("site.language: language code expected (fr, en-GB, pt-BR…)".into()),
    },
    "site.languages" => match value.as_array() {
      Some(list)
        if !list.is_empty()
          && list.len() <= crate::i18n::MAX_LANGUAGES
          && list.iter().enumerate().all(|(i, v)| {
            v.as_str().is_some_and(crate::i18n::is_valid_locale) && !list[..i].contains(v)
          }) =>
      {
        Ok(())
      }
      _ => Err(format!(
        "site.languages: list of 1 to {} distinct language codes expected (fr, en-GB, pt-BR…)",
        crate::i18n::MAX_LANGUAGES
      )),
    },
    "site.seo" => crate::i18n::validate_seo(value),
    crate::site::code::KEY => crate::site::code::SiteCode::parse(value).map(|_| ()),
    "image.jpeg_quality" | "image.webp_quality" => int_between(10, 100),
    "import.visibility" | "import.collection_visibility" => {
      one_of(&["public", "unlisted", "private"])
    }
    "import.max_download" => one_of(&[
      "none",
      "original",
      "huge",
      "xlarge",
      "large",
      "medium_large",
      "medium",
    ]),
    "import.license" => match value.as_str() {
      Some(l) if crate::defaults::is_valid_license(l) => Ok(()),
      _ => Err("import.license: unknown license".into()),
    },
    "import.published_from_capture" => match value {
      Value::Bool(_) => Ok(()),
      _ => Err(format!("{key}: boolean expected")),
    },
    _ => Ok(()),
  }
}

fn valid_key(key: &str) -> bool {
  !key.is_empty()
    && key.len() <= 100
    && key
      .chars()
      .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-'))
}

/// Site settings. An anonymous visitor only gets the `site.*` keys.
#[utoipa::path(
    get, path = "/settings", tag = "settings",
    responses((status = 200, body = Vec<SettingDto>)),
    security((), ("session" = []), ("bearer" = []))
)]
async fn list_settings(
  State(state): State<AppState>,
  viewer: Viewer,
) -> AppResult<Json<Vec<SettingDto>>> {
  let mut sel = settings::Entity::find().order_by_asc(settings::Column::Key);
  if !viewer.is_authenticated() {
    sel = sel.filter(settings::Column::Key.starts_with(PUBLIC_PREFIX));
  }
  Ok(Json(
    sel
      .all(&state.db)
      .await?
      .into_iter()
      .map(SettingDto::from)
      .collect(),
  ))
}

/// A setting.
#[utoipa::path(
    get, path = "/settings/{key}", tag = "settings",
    params(("key" = String, Path, description = "Setting key, e.g. site.title")),
    responses((status = 200, body = SettingDto), (status = 404, body = ErrorBody)),
    security((), ("session" = []), ("bearer" = []))
)]
async fn get_setting(
  State(state): State<AppState>,
  viewer: Viewer,
  Path(key): Path<String>,
) -> AppResult<Json<SettingDto>> {
  if !viewer.is_authenticated() && !key.starts_with(PUBLIC_PREFIX) {
    return Err(AppError::NotFound);
  }
  let row = settings::Entity::find_by_id(key)
    .one(&state.db)
    .await?
    .ok_or(AppError::NotFound)?;
  Ok(Json(row.into()))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SettingBody {
  /// Any JSON value (64 KB maximum).
  #[schema(value_type = Object)]
  pub value: serde_json::Value,
}

/// Creates or replaces a setting.
#[utoipa::path(
    put, path = "/settings/{key}", tag = "settings", request_body = SettingBody,
    params(("key" = String, Path, description = "Key: lowercase letters, digits, `.`, `_`, `-`")),
    responses(
        (status = 200, body = SettingDto), (status = 400, body = ErrorBody),
        (status = 403, body = ErrorBody, description = "`site.code` changed with an API token (a session is required)")
    ),
    security(("session" = []), ("bearer" = []))
)]
async fn put_setting(
  State(state): State<AppState>,
  auth: Auth,
  Path(key): Path<String>,
  AppJson(body): AppJson<SettingBody>,
) -> AppResult<Json<SettingDto>> {
  auth.require_write()?;
  guard_code(&auth, &key)?;
  if !valid_key(&key) {
    return Err(AppError::BadRequest(
      "invalid key: lowercase letters, digits, \".\", \"_\" and \"-\" (100 max)".into(),
    ));
  }
  if body.value.to_string().len() > MAX_VALUE_BYTES {
    return Err(AppError::BadRequest(
      "value too large (64 KB maximum)".into(),
    ));
  }
  validate_known(&key, &body.value).map_err(AppError::BadRequest)?;
  if key == "site.language" || key == "site.languages" {
    check_language_segments(&state, &key, &body.value).await?;
  }
  let saved = upsert_setting(&state.db, &key, body.value).await?;
  Ok(Json(saved.into()))
}

/// A language other than the default one prefixes the URLs with its segment (`/en/…`, `docs/I18N.md`): that segment
/// must not be a reserved section (`/api`…) nor the slug of a page of the default language (which lives at the root).
async fn check_language_segments(
  state: &AppState,
  key: &str,
  value: &serde_json::Value,
) -> AppResult<()> {
  let current = settings::Entity::find()
    .filter(settings::Column::Key.is_in(["site.language", "site.languages"]))
    .all(&state.db)
    .await?;
  let get = |k: &str| {
    if k == key {
      Some(value)
    } else {
      current.iter().find(|r| r.key == k).map(|r| &r.value)
    }
  };
  let languages = Languages::from_settings(get("site.language"), get("site.languages"));
  for code in languages
    .enabled
    .iter()
    .filter(|c| **c != languages.default)
  {
    let segment = i18n::url_segment(code);
    if urls::is_reserved(&segment) {
      return Err(AppError::BadRequest(format!(
        "{key}: \"{code}\" would hide the /{segment} section of the site"
      )));
    }
    let clash = texts::Entity::find()
      .filter(texts::Column::Kind.eq(TextKind::Page))
      .filter(texts::Column::Locale.eq(languages.default.as_str()))
      .filter(texts::Column::Slug.eq(segment.as_str()))
      .one(&state.db)
      .await?;
    if clash.is_some() {
      return Err(AppError::Conflict(format!(
        "{key}: the page /{segment} would be hidden by the URLs of \"{code}\": change its slug first"
      )));
    }
  }
  Ok(())
}

/// Deletes a setting.
#[utoipa::path(
    delete, path = "/settings/{key}", tag = "settings",
    params(("key" = String, Path, description = "Setting key")),
    responses((status = 204), (status = 403, body = ErrorBody, description = "`site.code` deleted with an API token"), (status = 404, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn delete_setting(
  State(state): State<AppState>,
  auth: Auth,
  Path(key): Path<String>,
) -> AppResult<StatusCode> {
  auth.require_write()?;
  guard_code(&auth, &key)?;
  if key == crate::site::icon::KEY {
    return Err(AppError::BadRequest(format!(
      "{key}: removed by DELETE /api/site/icon"
    )));
  }
  if crate::site::logo::Variant::is_key(&key) {
    return Err(AppError::BadRequest(format!(
      "{key}: removed by DELETE /api/site/logo"
    )));
  }
  let res = settings::Entity::delete_by_id(key).exec(&state.db).await?;
  if res.rows_affected == 0 {
    return Err(AppError::NotFound);
  }
  Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
  use super::valid_key;

  #[test]
  fn setting_keys() {
    for ok in ["site.title", "theme.default-color_1"] {
      assert!(valid_key(ok), "{ok}");
    }
    for bad in ["", "Site.Title", "a b", "a/b", &"x".repeat(101)] {
      assert!(!valid_key(bad), "{bad}");
    }
  }
}

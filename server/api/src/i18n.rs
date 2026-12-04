//! Languages of the site (see `docs/I18N.md`).
//!
//! - `site.language`: default language (content of the base columns, URLs without prefix);
//! - `site.languages`: enabled languages. The effective list always starts with the default language.

use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter};

use entity::settings;

use crate::error::{AppError, AppResult};

/// Language of the public page being rendered, set by `site::locale::layer` for prefixed URLs
/// (`/en/photos`). Absent = default language, no prefix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiteLocale {
  /// Language code (`pt-BR`).
  pub code: String,
  /// First URL segment (`pt-br`).
  pub segment: String,
}

tokio::task_local! {
  static CURRENT: Option<SiteLocale>;
}

/// Language of the current public request (`None`: default language or outside a public page).
pub fn current() -> Option<SiteLocale> {
  CURRENT.try_with(Clone::clone).ok().flatten()
}

/// Runs `fut` as a request in `locale` (URLs built by `urls` get its prefix).
pub async fn scope<F: Future>(locale: SiteLocale, fut: F) -> F::Output {
  CURRENT.scope(Some(locale), fut).await
}

/// Same as [`scope`] for synchronous code; `None` = default language (no prefix), even inside a prefixed request.
pub fn sync_scope<R>(locale: Option<SiteLocale>, f: impl FnOnce() -> R) -> R {
  CURRENT.sync_scope(locale, f)
}

/// Languages of the template being rendered: page language and default language of the site. Set by
/// `site::render::render_html` for the theme functions (`t`, `format_date`) called where the page context is not visible
/// (imported macros).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderLanguages {
  pub locale: String,
  pub default: String,
}

tokio::task_local! {
  static RENDER: RenderLanguages;
}

/// Runs `f` (a template rendering) with its languages.
pub fn with_render_languages<R>(languages: RenderLanguages, f: impl FnOnce() -> R) -> R {
  RENDER.sync_scope(languages, f)
}

/// Languages of the template being rendered, if any.
pub fn render_languages() -> Option<RenderLanguages> {
  RENDER.try_with(Clone::clone).ok()
}

/// URL segment of a language: the code in lowercase (`pt-BR` → `pt-br`).
pub fn url_segment(code: &str) -> String {
  code.to_ascii_lowercase()
}

/// Default language when `site.language` is not set.
pub const DEFAULT_LOCALE: &str = "en";

/// Maximum number of enabled languages.
pub const MAX_LANGUAGES: usize = 20;

/// BCP 47 subset, in canonical case: `ll`/`lll`, then optionally `-Ssss` (script) and `-RR`/`-999` (region).
/// `fr`, `en-GB`, `pt-BR`, `zh-Hant`, `zh-Hant-TW`, `es-419`.
pub fn is_valid_locale(code: &str) -> bool {
  let mut parts = code.split('-');
  let Some(lang) = parts.next() else {
    return false;
  };
  if !(2..=3).contains(&lang.len()) || !lang.bytes().all(|b| b.is_ascii_lowercase()) {
    return false;
  }
  let mut rest: Vec<&str> = parts.collect();
  if rest.len() > 2 {
    return false;
  }
  let is_script = |s: &str| {
    s.len() == 4
      && s.as_bytes()[0].is_ascii_uppercase()
      && s.bytes().skip(1).all(|b| b.is_ascii_lowercase())
  };
  let is_region = |s: &str| {
    (s.len() == 2 && s.bytes().all(|b| b.is_ascii_uppercase()))
      || (s.len() == 3 && s.bytes().all(|b| b.is_ascii_digit()))
  };
  if rest.first().is_some_and(|s| is_script(s)) {
    rest.remove(0);
  }
  match rest.as_slice() {
    [] => true,
    [region] => is_region(region),
    _ => false,
  }
}

/// Languages of the site, read from the settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Languages {
  /// Default language.
  pub default: String,
  /// Enabled languages, the default one first, without duplicates.
  pub enabled: Vec<String>,
}

impl Languages {
  /// Builds the effective list from the raw values of the settings (invalid values are ignored).
  pub fn from_settings(
    language: Option<&serde_json::Value>,
    languages: Option<&serde_json::Value>,
  ) -> Self {
    let default = language
      .and_then(|v| v.as_str())
      .map(str::trim)
      .filter(|s| is_valid_locale(s))
      .unwrap_or(DEFAULT_LOCALE)
      .to_owned();
    let mut enabled = vec![default.clone()];
    for code in languages
      .and_then(|v| v.as_array())
      .into_iter()
      .flatten()
      .filter_map(|v| v.as_str())
    {
      if is_valid_locale(code)
        && !enabled.iter().any(|c| c == code)
        && enabled.len() < MAX_LANGUAGES
      {
        enabled.push(code.to_owned());
      }
    }
    Self { default, enabled }
  }

  pub async fn load<C: ConnectionTrait>(db: &C) -> AppResult<Self> {
    let rows = settings::Entity::find()
      .filter(settings::Column::Key.is_in(["site.language", "site.languages"]))
      .all(db)
      .await?;
    let get = |key: &str| rows.iter().find(|r| r.key == key).map(|r| &r.value);
    Ok(Self::from_settings(
      get("site.language"),
      get("site.languages"),
    ))
  }

  pub fn is_enabled(&self, code: &str) -> bool {
    self.enabled.iter().any(|c| c == code)
  }

  /// Enabled language whose URL segment is `segment` (`pt-br` → `pt-BR`).
  pub fn by_segment(&self, segment: &str) -> Option<&str> {
    self
      .enabled
      .iter()
      .find(|c| url_segment(c) == segment)
      .map(String::as_str)
  }

  /// Locale of the URLs of `code` (`None` for the default language: no prefix).
  pub fn site_locale(&self, code: &str) -> Option<SiteLocale> {
    (code != self.default).then(|| SiteLocale {
      code: code.to_owned(),
      segment: url_segment(code),
    })
  }

  /// New content can only be written in an enabled language.
  pub fn require_enabled(&self, code: &str) -> AppResult<()> {
    if !is_valid_locale(code) {
      return Err(AppError::BadRequest(format!(
        "locale: language code expected (fr, en-GB, pt-BR…), got \"{code}\""
      )));
    }
    if !self.is_enabled(code) {
      return Err(AppError::BadRequest(format!(
        "locale: the language \"{code}\" is not enabled for the site (setting site.languages)"
      )));
    }
    Ok(())
  }
}

/// Open Graph locale of a language: `language_TERRITORY` (`fr` → `fr_FR`, `en` → `en_US`, `pt-BR` → `pt_BR`),
/// the territory being the most likely one (ICU "likely subtags"). `None` if ICU knows no territory.
pub fn og_locale(code: &str) -> Option<String> {
  let mut id: icu_locale::LanguageIdentifier = code.parse().ok()?;
  icu_locale::LocaleExpander::new_common().maximize(&mut id);
  let region = id.region?;
  Some(format!("{}_{}", id.language, region))
}

/// Language of `available` best matching an `Accept-Language` header (`fr-CH, fr;q=0.9, en;q=0.8`): by decreasing
/// quality, the exact code (case ignored), then its base language (`fr-CH` → `fr`). `None` if nothing matches.
pub fn negotiate(accept_language: &str, available: &[&str]) -> Option<String> {
  let mut wanted: Vec<(f32, usize, &str)> = accept_language
    .split(',')
    .take(32)
    .enumerate()
    .filter_map(|(i, item)| {
      let mut parts = item.split(';');
      let tag = parts.next()?.trim();
      let q = parts
        .find_map(|p| p.trim().strip_prefix("q="))
        .map_or(Some(1.0), |q| q.trim().parse::<f32>().ok())?;
      (!tag.is_empty() && tag != "*" && q > 0.0).then_some((q, i, tag))
    })
    .collect();
  wanted.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
  let find = |tag: &str| {
    available
      .iter()
      .find(|a| a.eq_ignore_ascii_case(tag))
      .map(|a| (*a).to_owned())
  };
  wanted.iter().find_map(|(_, _, tag)| {
    find(tag).or_else(|| tag.split_once('-').and_then(|(base, _)| find(base)))
  })
}

/// Name of common languages in themselves (CLDR), for language switchers. ICU's display names are still
/// experimental: this table covers the languages offered by the backoffice (`features/settings/languages.ts`).
const AUTONYMS: &[(&str, &str)] = &[
  ("ar", "العربية"),
  ("ca", "Català"),
  ("cs", "Čeština"),
  ("da", "Dansk"),
  ("de", "Deutsch"),
  ("el", "Ελληνικά"),
  ("en", "English"),
  ("en-GB", "English (UK)"),
  ("en-US", "English (US)"),
  ("es", "Español"),
  ("fi", "Suomi"),
  ("fr", "Français"),
  ("he", "עברית"),
  ("it", "Italiano"),
  ("ja", "日本語"),
  ("ko", "한국어"),
  ("nb", "Norsk bokmål"),
  ("nl", "Nederlands"),
  ("pl", "Polski"),
  ("pt", "Português"),
  ("pt-BR", "Português (Brasil)"),
  ("pt-PT", "Português (Portugal)"),
  ("ru", "Русский"),
  ("sv", "Svenska"),
  ("tr", "Türkçe"),
  ("uk", "Українська"),
  ("zh-Hans", "简体中文"),
  ("zh-Hant", "繁體中文"),
];

/// Name of a language in itself (`fr` → `Français`); a regional variant not in the table takes the name of its base
/// language followed by its code; otherwise the code.
pub fn autonym(code: &str) -> String {
  let find = |c: &str| AUTONYMS.iter().find(|(k, _)| *k == c).map(|(_, n)| *n);
  if let Some(name) = find(code) {
    return name.to_owned();
  }
  match code.split_once('-').and_then(|(base, _)| find(base)) {
    Some(name) => format!("{name} ({code})"),
    None => code.to_owned(),
  }
}

/// Fields of a language in the `site.seo` setting, with their maximum length.
const SEO_FIELDS: [(&str, usize); 3] = [("title", 120), ("description", 300), ("keywords", 300)];

/// `site.seo`: `{"fr": {"title": "…", "description": "…", "keywords": "…"}, "en": {…}}` (every field optional).
pub fn validate_seo(value: &serde_json::Value) -> Result<(), String> {
  let Some(languages) = value.as_object() else {
    return Err("site.seo: object by language expected ({\"fr\": {\"title\": …}})".into());
  };
  if languages.len() > MAX_LANGUAGES {
    return Err(format!("site.seo: {MAX_LANGUAGES} languages maximum"));
  }
  for (code, fields) in languages {
    if !is_valid_locale(code) {
      return Err(format!(
        "site.seo: \"{code}\" is not a language code (fr, en-GB, pt-BR…)"
      ));
    }
    let Some(fields) = fields.as_object() else {
      return Err(format!("site.seo.{code}: object expected"));
    };
    for (name, v) in fields {
      let Some(max) = SEO_FIELDS.iter().find(|(f, _)| f == name).map(|(_, m)| *m) else {
        return Err(format!(
          "site.seo.{code}: unknown field \"{name}\" (title, description, keywords)"
        ));
      };
      match v {
        serde_json::Value::String(t) if t.chars().count() <= max => {}
        serde_json::Value::Null => {}
        _ => {
          return Err(format!(
            "site.seo.{code}.{name}: text of at most {max} characters expected"
          ));
        }
      }
    }
  }
  Ok(())
}

/// Site title, description and keywords of a language (`site.seo`), each field falling back to the default
/// language, then to the old `site.title` / `site.description` settings. Empty values count as missing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SiteSeo {
  pub title: Option<String>,
  pub description: Option<String>,
  pub keywords: Option<String>,
}

impl SiteSeo {
  pub fn resolve(
    seo: Option<&serde_json::Value>,
    legacy_title: Option<&serde_json::Value>,
    legacy_description: Option<&serde_json::Value>,
    locale: &str,
    default: &str,
  ) -> Self {
    let text = |v: Option<&serde_json::Value>| {
      v.and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
    };
    let field = |name: &str, legacy: Option<&serde_json::Value>| {
      [locale, default]
        .iter()
        .find_map(|l| text(seo.and_then(|s| s.get(*l)).and_then(|f| f.get(name))))
        .or_else(|| text(legacy))
    };
    Self {
      title: field("title", legacy_title),
      description: field("description", legacy_description),
      keywords: field("keywords", None),
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;

  #[test]
  fn locale_codes() {
    for ok in [
      "fr",
      "en",
      "en-GB",
      "pt-BR",
      "zh-Hant",
      "zh-Hant-TW",
      "es-419",
      "ast",
    ] {
      assert!(is_valid_locale(ok), "{ok}");
    }
    for bad in [
      "", "f", "FR", "en-gb", "en_GB", "english", "en-", "-en", "zh-hant", "en-GB-x", "en-1234",
      "fr-FR-FR",
    ] {
      assert!(!is_valid_locale(bad), "{bad}");
    }
  }

  #[test]
  fn accept_language_negotiation() {
    let available = ["en", "fr", "pt-BR"];
    assert_eq!(
      negotiate("fr-CH, fr;q=0.9, en;q=0.8", &available).as_deref(),
      Some("fr")
    );
    assert_eq!(
      negotiate("de, en;q=0.5, fr;q=0.7", &available).as_deref(),
      Some("fr"),
      "by quality"
    );
    assert_eq!(
      negotiate("pt-br", &available).as_deref(),
      Some("pt-BR"),
      "case ignored"
    );
    assert_eq!(
      negotiate("en-GB", &available).as_deref(),
      Some("en"),
      "base language"
    );
    assert_eq!(negotiate("de, *;q=0.1", &available), None);
    assert_eq!(negotiate("fr;q=0", &available), None);
    assert_eq!(negotiate("", &available), None);
  }

  #[test]
  fn language_names() {
    assert_eq!(autonym("fr"), "Français");
    assert_eq!(autonym("pt-BR"), "Português (Brasil)");
    assert_eq!(autonym("fr-CA"), "Français (fr-CA)");
    assert_eq!(autonym("xyz"), "xyz");
  }

  #[test]
  fn open_graph_locales() {
    assert_eq!(og_locale("fr").as_deref(), Some("fr_FR"));
    assert_eq!(og_locale("en").as_deref(), Some("en_US"));
    assert_eq!(og_locale("en-GB").as_deref(), Some("en_GB"));
    assert_eq!(og_locale("pt-BR").as_deref(), Some("pt_BR"));
    assert_eq!(og_locale("zh-Hant").as_deref(), Some("zh_TW"));
  }

  #[test]
  fn seo_setting_is_validated_and_resolved_per_language() {
    let seo = json!({
      "fr": {"title": "Ciel profond", "description": "Astrophotographie", "keywords": "ciel, étoiles"},
      "en": {"title": "Deep sky", "description": ""}
    });
    assert!(validate_seo(&seo).is_ok());
    for bad in [
      json!("x"),
      json!({"FR": {}}),
      json!({"fr": "x"}),
      json!({"fr": {"subtitle": "x"}}),
      json!({"fr": {"title": 3}}),
      json!({"fr": {"title": "x".repeat(121)}}),
    ] {
      assert!(validate_seo(&bad).is_err(), "{bad}");
    }
    let en = SiteSeo::resolve(
      Some(&seo),
      Some(&json!("Old")),
      Some(&json!("Old desc")),
      "en",
      "fr",
    );
    assert_eq!(en.title.as_deref(), Some("Deep sky"));
    assert_eq!(
      en.description.as_deref(),
      Some("Astrophotographie"),
      "empty: default language"
    );
    assert_eq!(en.keywords.as_deref(), Some("ciel, étoiles"));
    let legacy = SiteSeo::resolve(None, Some(&json!("Old")), Some(&json!(" ")), "en", "fr");
    assert_eq!(legacy.title.as_deref(), Some("Old"));
    assert_eq!(legacy.description, None);
  }

  #[test]
  fn effective_languages_start_with_the_default() {
    let l = Languages::from_settings(
      Some(&json!("fr")),
      Some(&json!(["en", "fr", "bad code", "de", "en"])),
    );
    assert_eq!(l.default, "fr");
    assert_eq!(l.enabled, ["fr", "en", "de"]);
    let none = Languages::from_settings(None, None);
    assert_eq!(none.enabled, [DEFAULT_LOCALE]);
    let invalid = Languages::from_settings(Some(&json!("French")), Some(&json!("en")));
    assert_eq!(invalid.enabled, [DEFAULT_LOCALE]);
    assert!(l.require_enabled("de").is_ok());
    assert!(l.require_enabled("it").is_err());
    assert!(l.require_enabled("EN").is_err());
  }
}

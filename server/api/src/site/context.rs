//! Context shared by every page: site information, author, navigation, language, theme and its settings; SEO
//! metadata and language versions of a page.

use axum::http::HeaderMap;
use entity::{enums::TextKind, settings, texts, theme_settings, users};
use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, QueryOrder};

use serde::Serialize;
use serde_json::{Map, Value};

use crate::{
  error::AppResult,
  i18n::{self, Languages},
  state::AppState,
  theme::{Theme, messages::Arg},
  urls,
  visibility::{Viewer, text_condition},
};

use super::{code, icon, logo};

#[derive(Debug, Serialize)]
pub(super) struct SiteInfo {
  /// Per language: `site.seo` (`docs/SETTINGS.md`), otherwise `site.title` / `site.description`.
  pub(super) title: String,
  pub(super) description: Option<String>,
  /// `site.seo.<language>.keywords` (comma-separated).
  pub(super) keywords: Option<String>,
  pub(super) language: String,
  /// Public URL of the site, without a trailing slash.
  pub(super) base_url: String,
  pub(super) copyright: String,
  /// Author of the photos: the public name of the site owner (`author.name`, otherwise the site title) and their public
  /// e-mail (`author.email`, `null` if none). Credit and copyright of every photo.
  pub(super) author: SiteAuthor,
  /// URL of the site icon at 512 px (uploaded, otherwise the theme's), `None` without one. Its `<link>` tags are added
  /// to every page by the server: a template only needs this to show the icon in the page.
  pub(super) icon: Option<String>,
  /// Site logo (`site/logo.rs`): `src`, `srcset`, `width`, `height`, `dark` (same fields for dark mode, or `None`);
  /// `None` without a logo. How a theme uses it is its own choice (the default theme: its `header_brand` setting).
  pub(super) logo: Option<logo::SiteLogo>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct SiteAuthor {
  pub name: String,
  pub email: Option<String>,
}

/// Public name of an account, as its `public_display` asks (`first`, `last`, `both`); whichever part exists otherwise.
fn public_name(u: &users::Model) -> Option<String> {
  fn part(s: &Option<String>) -> Option<&str> {
    s.as_deref().map(str::trim).filter(|s| !s.is_empty())
  }
  let (first, last) = (part(&u.public_first_name), part(&u.public_last_name));
  let name = match (u.public_display.as_str(), first, last) {
    ("first", Some(f), _) => f.to_owned(),
    ("last", _, Some(l)) => l.to_owned(),
    (_, Some(f), Some(l)) => format!("{f} {l}"),
    (_, Some(one), None) | (_, None, Some(one)) => one.to_owned(),
    (_, None, None) => return None,
  };
  Some(name)
}

/// The site owner is the first account created (kura-cms is a one-photographer site).
async fn site_author(
  db: &DatabaseConnection,
  site_title: &str,
) -> Result<SiteAuthor, sea_orm::DbErr> {
  let owner = users::Entity::find()
    .order_by_asc(users::Column::Id)
    .one(db)
    .await?;
  Ok(SiteAuthor {
    name: owner
      .as_ref()
      .and_then(public_name)
      .unwrap_or_else(|| site_title.to_owned()),
    email: owner
      .and_then(|u| u.public_email)
      .filter(|e| !e.trim().is_empty()),
  })
}

#[derive(Debug, Serialize)]
pub(super) struct NavItem {
  pub(super) title: String,
  pub(super) url: String,
}

pub(crate) struct Common {
  pub(super) site: SiteInfo,
  /// Language of the page (`i18n::current`, otherwise the default language).
  pub(super) locale: String,
  pub(super) languages: Languages,
  pub(super) nav: Vec<NavItem>,
  pub(super) theme: std::sync::Arc<Theme>,
  pub(super) settings: Map<String, Value>,
  /// Code and resources added to public pages (`site.code`, `site/code.rs`); never to the editor canvas.
  pub(super) code: Option<code::SiteCode>,
  /// Site icon (uploaded, otherwise the theme's), `site/icon.rs`.
  pub(super) icon: Option<icon::Source>,
  /// Alternative text of a photo without title nor caption (`photo` in the theme catalogs).
  pub(super) photo_alt: String,
  /// Theme previewed by the logged-in owner (`site/preview.rs`): the page gets a banner.
  pub(super) preview: Option<String>,
}

impl Common {
  pub(super) fn abs(&self, path: &str) -> String {
    format!("{}{path}", self.site.base_url)
  }
  /// Numeric theme setting, bounded.
  pub(super) fn number(&self, key: &str, default: u64, min: u64, max: u64) -> u64 {
    self
      .settings
      .get(key)
      .and_then(Value::as_u64)
      .unwrap_or(default)
      .clamp(min, max)
  }
  pub(super) fn flag(&self, key: &str, default: bool) -> bool {
    self
      .settings
      .get(key)
      .and_then(Value::as_bool)
      .unwrap_or(default)
  }
  /// Interface text of the active theme in the page language (see [`theme_text`]).
  pub(super) fn t(&self, key: &str) -> String {
    theme_text(
      &self.theme,
      &self.locale,
      &self.languages.default,
      key,
      vec![],
    )
  }
  /// Title of a list page: `key` on page 1, then "Photos — page 2" (`title-page`).
  pub(super) fn paged_title(&self, key: &str, page: u64) -> String {
    let title = self.t(key);
    if page <= 1 {
      return title;
    }
    theme_text(
      &self.theme,
      &self.locale,
      &self.languages.default,
      "title-page",
      vec![
        ("title".into(), Arg::Text(title)),
        ("page".into(), Arg::Number(page as f64)),
      ],
    )
  }
}

/// Interface text that the server writes itself (page titles, feeds, alternative texts), from the theme catalogs
/// like `t()` in templates: page language, then the site's default language, then English; the key if none has it.
/// The theme chain always ends with `default`, whose catalogs have every key used here.
pub(super) fn theme_text(
  theme: &Theme,
  locale: &str,
  default: &str,
  key: &str,
  args: Vec<(String, Arg)>,
) -> String {
  theme
    .messages
    .format(&[locale, default], key, &args)
    .unwrap_or_else(|| key.to_owned())
}

/// Public URL: `PUBLIC_URL`, otherwise derived from the request. `X-Forwarded-Proto` / `X-Forwarded-Host` are only
/// read behind a trusted proxy (`TRUST_PROXY=true`): otherwise any client could choose the host of the canonical
/// links, sitemap and feeds (and poison a cache in front of the server).
pub(crate) fn base_url(state: &AppState, headers: &HeaderMap) -> String {
  if let Some(url) = &state.config.public_url {
    return url.clone();
  }
  let header_str = |name: &str| {
    headers
      .get(name)
      .and_then(|v| v.to_str().ok())
      .map(|v| v.split(',').next().unwrap_or("").trim().to_owned())
  };
  let forwarded = |name: &str| state.config.trust_proxy.then(|| header_str(name)).flatten();
  // Native HTTPS: every request of the main port is HTTPS (the redirect port only redirects).
  let scheme = match forwarded("x-forwarded-proto").as_deref() {
    _ if state.config.tls.is_some() => "https",
    Some("https") => "https",
    _ => "http",
  };
  let host = forwarded("x-forwarded-host")
    .or_else(|| header_str("host"))
    .filter(|h| {
      !h.is_empty()
        && h
          .bytes()
          .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b':' | b'[' | b']'))
    })
    .unwrap_or_else(|| "localhost".to_owned());
  format!("{scheme}://{host}")
}

pub(super) async fn common(state: &AppState, headers: &HeaderMap) -> AppResult<Common> {
  let rows = settings::Entity::find()
    .filter(settings::Column::Key.starts_with("site."))
    .all(&state.db)
    .await?;
  let get = |key: &str| {
    rows
      .iter()
      .find(|r| r.key == key)
      .and_then(|r| r.value.as_str())
      .map(str::trim)
      .filter(|s| !s.is_empty())
      .map(str::to_owned)
  };
  // The owner previewing a theme sees it instead of the active one (`site/preview.rs`).
  let preview = super::preview::theme_for(state, headers).await;
  let theme = state
    .themes
    .active(preview.as_deref().or(get("site.theme").as_deref()))?;
  let stored = theme_settings::Entity::find_by_id(theme.name.clone())
    .one(&state.db)
    .await?;
  let languages = Languages::from_settings(
    rows
      .iter()
      .find(|r| r.key == "site.language")
      .map(|r| &r.value),
    rows
      .iter()
      .find(|r| r.key == "site.languages")
      .map(|r| &r.value),
  );
  let locale = i18n::current().map_or_else(|| languages.default.clone(), |l| l.code);
  // Translatable texts in the page language (`docs/I18N.md`, "Theme settings").
  let settings = theme.settings_in(
    stored.as_ref().map(|r| &r.values),
    stored.as_ref().and_then(|r| r.translations.as_ref()),
    &locale,
  );
  let row = |k: &str| rows.iter().find(|r| r.key == k).map(|r| &r.value);
  let seo = i18n::SiteSeo::resolve(
    row("site.seo"),
    row("site.title"),
    row("site.description"),
    &locale,
    &languages.default,
  );
  let nav = texts::Entity::find()
    .filter(text_condition(Viewer::Anonymous))
    .filter(texts::Column::Locale.eq(locale.as_str()))
    .filter(texts::Column::Kind.eq(TextKind::Page))
    .filter(texts::Column::Slug.is_not_null())
    .order_by_asc(texts::Column::Title)
    .all(&state.db)
    .await?
    .into_iter()
    .filter_map(|t| {
      Some(NavItem {
        title: t.title.clone()?,
        url: urls::page(t.slug.as_deref()?),
      })
    })
    .collect();
  let icon = icon::current(state, row(icon::KEY), &theme);
  let text = |key: &str| theme_text(&theme, &locale, &languages.default, key, vec![]);
  let photo_alt = text("photo");
  let title = seo.title.unwrap_or_else(|| text("default-site-title"));
  let author = site_author(&state.db, &title).await?;
  Ok(Common {
    site: SiteInfo {
      title,
      author,
      description: seo.description,
      keywords: seo.keywords,
      language: languages.default.clone(),
      base_url: base_url(state, headers),
      copyright: get("site.copyright").unwrap_or_else(|| "".into()),
      icon: icon
        .as_ref()
        .map(|s| urls::site_icon(icon::IconFile::Png(512), &s.version())),
      logo: logo::current(state, |k| row(k).cloned()),
    },
    locale,
    languages,
    nav,
    theme,
    settings,
    code: code::SiteCode::from_setting(row(code::KEY)),
    icon,
    photo_alt,
    preview,
  })
}

/// SEO metadata of a page (`<title>` tags, canonical, Open Graph, pagination…).
#[derive(Debug, Default, Serialize)]
pub(super) struct Seo {
  /// Page title, without the site name (the template adds it).
  pub(super) title: Option<String>,
  pub(super) description: Option<String>,
  /// Absolute canonical URL.
  pub(super) canonical: Option<String>,
  /// Ex. `noindex,follow`.
  pub(super) robots: Option<String>,
  pub(super) og_type: &'static str,
  pub(super) og_image: Option<String>,
  pub(super) og_image_width: Option<i32>,
  pub(super) og_image_height: Option<i32>,
  pub(super) prev: Option<String>,
  pub(super) next: Option<String>,
  /// Structured data (JSON), ready to be placed in `<script type="application/ld+json">`.
  pub(super) json_ld: Option<String>,
  /// The page in the other enabled languages (`hreflang`), the current one included. `None`: the same path in every
  /// language (photos, albums, lists); texts give only the languages they exist in.
  pub(super) alternates: Option<Vec<Alternate>>,
  /// `og:locale` of the page (`fr_FR`) and of its other language versions (`og:locale:alternate`).
  pub(super) og_locale: Option<String>,
  pub(super) og_locale_alternates: Vec<String>,
  /// Path of the page as visited, when it differs from the canonical one (a photo seen in an album): the language switcher
  /// keeps it (the visitor stays in the album), while `canonical` and `alternates` keep the URL to index. Not given to templates.
  #[serde(skip)]
  pub(super) switch_path: Option<String>,
}

/// A language version of a page.
#[derive(Debug, Clone, Serialize)]
pub(super) struct Alternate {
  pub(super) locale: String,
  /// Absolute URL.
  pub(super) url: String,
}

/// Language version of the current request URL, `path` being a path of the current language (`/en/photos?page=2`).
pub(super) fn alternates_of(c: &Common, path: &str) -> Vec<Alternate> {
  let bare = urls::unlocalize(path);
  c.languages
    .enabled
    .iter()
    .map(|code| Alternate {
      locale: code.clone(),
      url: c.abs(&i18n::sync_scope(c.languages.site_locale(code), || {
        urls::localize(&bare)
      })),
    })
    .collect()
}

/// Entry of the language switcher: the page in that language, otherwise the home of that language.
#[derive(Debug, Serialize)]
pub(super) struct LanguageLink {
  pub(super) code: String,
  /// Name of the language in itself (`Français`).
  pub(super) name: String,
  pub(super) url: String,
  pub(super) current: bool,
  /// The page exists in this language (otherwise `url` is the home of the language).
  pub(super) available: bool,
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn public_name_follows_public_display() {
    let user = |first: Option<&str>, last: Option<&str>, display: &str| users::Model {
      id: 1,
      internal_id: "u".into(),
      email: "a@b.c".into(),
      password_hash: String::new(),
      first_name: None,
      last_name: None,
      public_first_name: first.map(Into::into),
      public_last_name: last.map(Into::into),
      public_display: display.into(),
      public_email: None,
      created_at: chrono::Utc::now().fixed_offset(),
      modified_at: chrono::Utc::now().fixed_offset(),
    };
    let name = |f, l, d| public_name(&user(f, l, d));
    assert_eq!(
      name(Some("Ada"), Some("Lovelace"), "both").as_deref(),
      Some("Ada Lovelace")
    );
    assert_eq!(
      name(Some("Ada"), Some("Lovelace"), "first").as_deref(),
      Some("Ada")
    );
    assert_eq!(
      name(Some("Ada"), Some("Lovelace"), "last").as_deref(),
      Some("Lovelace")
    );
    // The asked part is missing: the other one.
    assert_eq!(
      name(None, Some("Lovelace"), "first").as_deref(),
      Some("Lovelace")
    );
    assert_eq!(
      name(Some(" Ada "), Some("  "), "both").as_deref(),
      Some("Ada")
    );
    assert_eq!(name(None, None, "both"), None);
  }
}

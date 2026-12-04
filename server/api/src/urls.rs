//! Canonical public URLs of the site. **Single source**: the sitemap, canonical tags,
//! theme functions and redirects all go through here.
//!
//! SEO rules:
//! - a single canonical URL per content item, **without a trailing slash** (the version with "/" redirects with 301);
//! - slugs are lowercase ASCII (see `slug.rs`); only tags may contain other characters
//!   (they are percent-encoded);
//! - a URL that changes always leaves a 301 redirect (see `redirects.rs`).
//!
//! | Content | URL |
//! |---|---|
//! | Home | `/` |
//! | All photos | `/photos` (`?page=2`) |
//! | Photo | `/photos/{slug}` |
//! | Photo in an album | `/albums/{album}/photos/{slug}` (canonical: `/photos/{slug}`; old form `/photos/{slug}?album={album}`: 301) |
//! | Albums | `/albums`, `/albums/{slug}` |
//! | Featured albums and photos | `/featured` (`?page=2`) |
//! | Essays | `/essays`, `/essays/{slug}` |
//! | Page | `/{slug}` (e.g. `/about`), never a reserved slug |
//! | Tag, category | `/tags/{name}`, `/categories/{slug}` |
//! | Feed, sitemap | `/feed.xml`, `/sitemap.xml`, `/robots.txt` |
//! | Site icon | `/favicon.ico`, `/apple-touch-icon.png`, `/site-icon/icon-{size}.png` (never prefixed; `site/icon.rs`) |
//! | Site logo | `/site-logo/{light,dark}-{height}.png` (never prefixed; `site/logo.rs`) |
//!
//! **Languages** (`docs/I18N.md`): the default language has no prefix; another enabled language prefixes every page URL
//! with its segment (`/en/photos/m31`, `/pt-br/about`, `/en` for the home). The prefix comes from the request being rendered
//! (`i18n::current`, set by `site::locale::layer`): page builders below add it by themselves; outside a public request
//! (API, redirects table) there is none. `/sitemap.xml` and `/robots.txt` are never prefixed.

use entity::enums::TextKind;

/// Reserved first URL segments: a page cannot use one of these slugs, otherwise it
/// would hide a section of the site (or be hidden by it).
const RESERVED: &[&str] = &[
  "api",
  "media",
  "themes",
  "assets",
  "static",
  "admin",
  "login",
  "logout",
  "search",
  "albums",
  "photos",
  "essays",
  "tags",
  "categories",
  "favorites",
  "featured",
  "feed",
  "feed.xml",
  "sitemap.xml",
  "robots.txt",
  "favicon.ico",
  "apple-touch-icon.png",
  "site-icon",
  "site-logo",
  "content",
  "pages",
  "home",
  "timeline",
  "date",
  "archive",
  "lightbox",
];

pub fn is_reserved(slug: &str) -> bool {
  RESERVED.contains(&slug.to_ascii_lowercase().as_str())
}

/// Encodes a URL segment (everything except `A-Za-z0-9-._~`).
pub fn encode_segment(s: &str) -> String {
  let mut out = String::with_capacity(s.len());
  for b in s.bytes() {
    if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
      out.push(char::from(b));
    } else {
      out.push_str(&format!("%{b:02X}"));
    }
  }
  out
}

/// Adds the language prefix of the current request to a page path (`/photos` → `/en/photos`, `/` → `/en`).
pub fn localize(path: &str) -> String {
  match crate::i18n::current() {
    Some(l) if path == "/" => format!("/{}", l.segment),
    Some(l) => format!("/{}{path}", l.segment),
    None => path.to_owned(),
  }
}

/// Removes the language prefix of the current request (inverse of [`localize`]).
pub fn unlocalize(path: &str) -> String {
  match crate::i18n::current() {
    Some(l) => match path.strip_prefix(&format!("/{}", l.segment)) {
      Some("") => "/".to_owned(),
      Some(rest) if rest.starts_with('/') => rest.to_owned(),
      _ => path.to_owned(),
    },
    None => path.to_owned(),
  }
}

pub fn home() -> String {
  localize("/")
}

pub fn photos() -> String {
  localize("/photos")
}

pub fn albums() -> String {
  localize("/albums")
}

pub fn essays() -> String {
  localize("/essays")
}

pub fn featured() -> String {
  localize("/featured")
}

/// File of the site logo (`light` or `dark`, its height in pixels), with its version (`site/logo.rs`). Never prefixed by
/// a language: one logo per site.
pub fn site_logo(variant: &str, height: u32, version: &str) -> String {
  format!("/site-logo/{variant}-{height}.png?v={version}")
}

/// File of the site icon, with its version (`site/icon.rs`). Never prefixed by a language: one icon per site.
pub fn site_icon(file: crate::site::icon::IconFile, version: &str) -> String {
  match file {
    crate::site::icon::IconFile::Ico => format!("/favicon.ico?v={version}"),
    other => format!("/site-icon/{}?v={version}", other.name()),
  }
}

pub fn feed() -> String {
  localize("/feed.xml")
}

pub fn essays_feed() -> String {
  localize("/feed/essays.xml")
}

pub fn photo(slug: &str) -> String {
  localize(&format!("/photos/{slug}"))
}

pub fn album(slug: &str) -> String {
  localize(&format!("/albums/{slug}"))
}

/// A photo seen in an album: previous / next in the album's order. Its canonical URL stays [`photo`].
pub fn album_photo(album: &str, photo: &str) -> String {
  localize(&format!(
    "/albums/{}/photos/{}",
    encode_segment(album),
    encode_segment(photo)
  ))
}

pub fn essay(slug: &str) -> String {
  localize(&format!("/essays/{slug}"))
}

pub fn page(slug: &str) -> String {
  localize(&format!("/{slug}"))
}

pub fn text(kind: TextKind, slug: &str) -> String {
  match kind {
    TextKind::Essay => essay(slug),
    TextKind::Page => page(slug),
  }
}

pub fn tag(name: &str) -> String {
  localize(&format!("/tags/{}", encode_segment(name)))
}

pub fn category(slug: &str) -> String {
  localize(&format!("/categories/{slug}"))
}

/// Canonical form of a path: without a trailing slash (except the root) nor duplicate "/".
pub fn normalize(path: &str) -> String {
  let mut out = String::with_capacity(path.len());
  let mut last_slash = false;
  for c in path.chars() {
    if c == '/' {
      if last_slash {
        continue;
      }
      last_slash = true;
    } else {
      last_slash = false;
    }
    out.push(c);
  }
  if out.len() > 1 && out.ends_with('/') {
    out.pop();
  }
  if out.is_empty() { "/".into() } else { out }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn canonical_urls() {
    assert_eq!(photo("andromede"), "/photos/andromede");
    assert_eq!(album("galaxies"), "/albums/galaxies");
    assert_eq!(
      album_photo("galaxies", "andromede"),
      "/albums/galaxies/photos/andromede"
    );
    assert_eq!(featured(), "/featured");
    assert_eq!(text(TextKind::Essay, "orion"), "/essays/orion");
    assert_eq!(text(TextKind::Page, "a-propos"), "/a-propos");
    assert_eq!(tag("ciel profond"), "/tags/ciel%20profond");
    assert_eq!(
      tag("nébuleuse/émission"),
      "/tags/n%C3%A9buleuse%2F%C3%A9mission"
    );
    assert_eq!(category("ciel-profond"), "/categories/ciel-profond");
  }

  #[test]
  fn language_prefix_comes_from_the_request() {
    let en = Some(crate::i18n::SiteLocale {
      code: "pt-BR".into(),
      segment: "pt-br".into(),
    });
    crate::i18n::sync_scope(en, || {
      assert_eq!(home(), "/pt-br");
      assert_eq!(photo("m31"), "/pt-br/photos/m31");
      assert_eq!(
        album_photo("deep-sky", "m31"),
        "/pt-br/albums/deep-sky/photos/m31"
      );
      assert_eq!(text(TextKind::Page, "about"), "/pt-br/about");
      assert_eq!(feed(), "/pt-br/feed.xml");
      assert_eq!(unlocalize("/pt-br/photos"), "/photos");
      assert_eq!(unlocalize("/pt-br"), "/");
      assert_eq!(unlocalize("/pt-bra"), "/pt-bra");
    });
    assert_eq!(home(), "/");
    assert_eq!(photo("m31"), "/photos/m31");
  }

  #[test]
  fn normalization() {
    for (input, expected) in [
      ("/", "/"),
      ("", "/"),
      ("/albums/x/", "/albums/x"),
      ("/albums//x///", "/albums/x"),
      ("//", "/"),
      ("/photos", "/photos"),
    ] {
      assert_eq!(normalize(input), expected, "{input:?}");
    }
  }

  #[test]
  fn reserved_slugs_are_case_insensitive() {
    for s in ["albums", "Albums", "API", "feed.xml", "sitemap.xml"] {
      assert!(is_reserved(s), "{s}");
    }
    for s in ["a-propos", "contact", "tarifs"] {
      assert!(!is_reserved(s), "{s}");
    }
  }
}

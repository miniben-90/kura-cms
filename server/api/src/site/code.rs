//! Code and external resources added to every public page (`site.code` setting, docs/THEMES.md "Site code").
//!
//! For analytics (Google Analytics, Plausible, Matomo…), web fonts or an extra stylesheet, without editing a theme:
//! ```json
//! { "head": "<script>…</script>", "body": "…",
//!   "resources": [{ "kind": "script", "url": "https://plausible.io/js/script.js", "defer": true,
//!                   "attributes": { "data-domain": "photos.example.com" } },
//!                 { "kind": "stylesheet", "url": "https://fonts.googleapis.com/css2?family=Inter" }] }
//! ```
//! - `head` / `body`: raw HTML inserted before `</head>` / `</body>`, **as written** (an administrator's trusted code,
//!   like a theme). Changing it requires a console session (`routes/settings.rs`): an API token cannot add a script
//!   to the public site.
//! - `resources`: structured `<script>` / `<link>` tags, built and escaped here (`https://` URLs only, attributes from
//!   an allow list: no event handler).
//! - Public pages only: never the text editor canvas nor its preview (strict CSP, and no tracking of the administrator),
//!   never the administration pages.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Setting key.
pub const KEY: &str = "site.code";
/// Maximum size of `head` and of `body` (characters).
pub const MAX_SNIPPET: usize = 32 * 1024;
/// Maximum number of resources.
pub const MAX_RESOURCES: usize = 30;
const MAX_URL: usize = 2048;
const MAX_ATTRIBUTES: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ResourceKind {
  /// `<script src>` (classic script).
  Script,
  /// `<script type="module" src>`.
  Module,
  /// `<link rel="stylesheet">` (e.g. Google Fonts CSS).
  Stylesheet,
  /// `<link rel="preconnect">` to a resource origin (e.g. `https://fonts.gstatic.com`).
  Preconnect,
  /// `<link rel="preload" as="font" crossorigin>` (a font file).
  Font,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Resource {
  pub kind: ResourceKind,
  pub url: String,
  #[serde(default, skip_serializing_if = "std::ops::Not::not")]
  pub defer: bool,
  #[serde(default, rename = "async", skip_serializing_if = "std::ops::Not::not")]
  pub is_async: bool,
  /// Extra attributes: `data-*`, `crossorigin`, `integrity`, `referrerpolicy`, `id`.
  #[serde(default, skip_serializing_if = "Vec::is_empty", with = "attributes")]
  pub attributes: Vec<(String, String)>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SiteCode {
  #[serde(default)]
  pub head: String,
  #[serde(default)]
  pub body: String,
  #[serde(default)]
  pub resources: Vec<Resource>,
}

/// `attributes` is a JSON object (`{"data-domain": "x"}`), kept in order.
mod attributes {
  use serde::{Deserialize, Deserializer, Serializer, ser::SerializeMap};

  pub fn serialize<S: Serializer>(v: &[(String, String)], s: S) -> Result<S::Ok, S::Error> {
    let mut m = s.serialize_map(Some(v.len()))?;
    for (k, val) in v {
      m.serialize_entry(k, val)?;
    }
    m.end()
  }

  pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<(String, String)>, D::Error> {
    let map = serde_json::Map::<String, serde_json::Value>::deserialize(d)?;
    map
      .into_iter()
      .map(|(k, v)| match v {
        serde_json::Value::String(s) => Ok((k, s)),
        _ => Err(serde::de::Error::custom(format!(
          "attribute \"{k}\": text value expected"
        ))),
      })
      .collect()
  }
}

/// Attribute names a structured resource may carry (no `on*` handler, no `src`/`href` override).
fn allowed_attribute(name: &str) -> bool {
  let data = name.strip_prefix("data-").is_some_and(|rest| {
    !rest.is_empty()
      && rest
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
  });
  data || matches!(name, "crossorigin" | "integrity" | "referrerpolicy" | "id")
}

fn valid_url(url: &str) -> bool {
  url.len() <= MAX_URL
    && url.starts_with("https://")
    && url.len() > "https://".len()
    && !url
      .chars()
      .any(|c| c.is_control() || c.is_whitespace() || matches!(c, '"' | '<' | '>' | '\\'))
}

impl SiteCode {
  /// Validated `site.code` value; the message names the faulty part.
  pub fn parse(value: &Value) -> Result<Self, String> {
    let code: SiteCode = serde_json::from_value(value.clone())
      .map_err(|e| format!("{KEY}: {{\"head\", \"body\", \"resources\"}} expected ({e})"))?;
    for (field, text) in [("head", &code.head), ("body", &code.body)] {
      if text.chars().count() > MAX_SNIPPET {
        return Err(format!("{KEY}.{field}: {} KB at most", MAX_SNIPPET / 1024));
      }
    }
    if code.resources.len() > MAX_RESOURCES {
      return Err(format!("{KEY}.resources: {MAX_RESOURCES} at most"));
    }
    for (i, r) in code.resources.iter().enumerate() {
      if !valid_url(&r.url) {
        return Err(format!(
          "{KEY}.resources[{i}].url: https:// address expected"
        ));
      }
      if r.attributes.len() > MAX_ATTRIBUTES {
        return Err(format!(
          "{KEY}.resources[{i}]: {MAX_ATTRIBUTES} attributes at most"
        ));
      }
      for (name, value) in &r.attributes {
        if !allowed_attribute(name) {
          return Err(format!(
            "{KEY}.resources[{i}]: attribute \"{name}\" not allowed (data-*, crossorigin, integrity, referrerpolicy, id)"
          ));
        }
        if value.len() > 512 || value.chars().any(char::is_control) {
          return Err(format!(
            "{KEY}.resources[{i}]: invalid value for \"{name}\""
          ));
        }
      }
      if (r.defer || r.is_async) && !matches!(r.kind, ResourceKind::Script | ResourceKind::Module) {
        return Err(format!(
          "{KEY}.resources[{i}]: defer/async only apply to scripts"
        ));
      }
    }
    Ok(code)
  }

  /// Stored value, if valid (an invalid stored value is ignored rather than breaking every page).
  pub fn from_setting(value: Option<&Value>) -> Option<Self> {
    let code = Self::parse(value?).ok()?;
    (!code.is_empty()).then_some(code)
  }

  pub fn is_empty(&self) -> bool {
    self.head.trim().is_empty() && self.body.trim().is_empty() && self.resources.is_empty()
  }

  /// Tags of the resources then the raw `head` snippet, for the end of `<head>`.
  pub fn head_html(&self) -> String {
    let mut out = String::new();
    for r in &self.resources {
      out.push_str(&resource_tag(r));
      out.push('\n');
    }
    if !self.head.trim().is_empty() {
      out.push_str(&self.head);
      out.push('\n');
    }
    out
  }

  /// Inserts the code into a page: resources and `head` before `</head>`, `body` before the last `</body>`.
  /// A page without these tags gets them appended (never lost silently).
  pub fn inject(&self, html: &str) -> String {
    let head = self.head_html();
    let body = if self.body.trim().is_empty() {
      String::new()
    } else {
      format!("{}\n", self.body)
    };
    let mut out = String::with_capacity(html.len() + head.len() + body.len());
    let (before_head, rest) = match html.find("</head>") {
      Some(i) => (&html[..i], &html[i..]),
      None => ("", html),
    };
    out.push_str(before_head);
    if html.contains("</head>") {
      out.push_str(&head);
    }
    match rest.rfind("</body>") {
      Some(i) => {
        out.push_str(&rest[..i]);
        out.push_str(&body);
        out.push_str(&rest[i..]);
      }
      None => {
        out.push_str(rest);
        out.push_str(&body);
      }
    }
    if !html.contains("</head>") {
      out.push_str(&head);
    }
    out
  }
}

fn escape_attr(v: &str) -> String {
  v.replace('&', "&amp;")
    .replace('"', "&quot;")
    .replace('<', "&lt;")
    .replace('>', "&gt;")
}

fn resource_tag(r: &Resource) -> String {
  let url = escape_attr(&r.url);
  let extra: String = r
    .attributes
    .iter()
    .map(|(k, v)| format!(r#" {k}="{}""#, escape_attr(v)))
    .collect();
  let flags = format!(
    "{}{}",
    if r.defer { " defer" } else { "" },
    if r.is_async { " async" } else { "" }
  );
  match r.kind {
    ResourceKind::Script => format!(r#"<script src="{url}"{flags}{extra}></script>"#),
    ResourceKind::Module => format!(r#"<script type="module" src="{url}"{flags}{extra}></script>"#),
    ResourceKind::Stylesheet => format!(r#"<link rel="stylesheet" href="{url}"{extra}>"#),
    ResourceKind::Preconnect => format!(r#"<link rel="preconnect" href="{url}"{extra}>"#),
    ResourceKind::Font => {
      let cors = if r.attributes.iter().any(|(k, _)| k == "crossorigin") {
        ""
      } else {
        " crossorigin"
      };
      format!(r#"<link rel="preload" as="font" href="{url}"{cors}{extra}>"#)
    }
  }
}

#[cfg(test)]
mod tests {
  use serde_json::json;

  use super::*;

  #[test]
  fn plausible_and_google_fonts() {
    let code = SiteCode::parse(&json!({
      "resources": [
        { "kind": "script", "url": "https://plausible.io/js/script.js", "defer": true, "attributes": { "data-domain": "photos.example.com" } },
        { "kind": "preconnect", "url": "https://fonts.gstatic.com", "attributes": { "crossorigin": "" } },
        { "kind": "stylesheet", "url": "https://fonts.googleapis.com/css2?family=Inter&display=swap" }
      ]
    }))
    .unwrap();
    let head = code.head_html();
    assert!(head.contains(r#"<script src="https://plausible.io/js/script.js" defer data-domain="photos.example.com"></script>"#), "{head}");
    assert!(
      head.contains(r#"<link rel="preconnect" href="https://fonts.gstatic.com" crossorigin="">"#),
      "{head}"
    );
    assert!(
      head.contains(r#"href="https://fonts.googleapis.com/css2?family=Inter&amp;display=swap""#),
      "{head}"
    );
  }

  #[test]
  fn raw_snippets_go_before_the_closing_tags() {
    let code = SiteCode::parse(
      &json!({ "head": "<script>gtag()</script>", "body": "<noscript>x</noscript>" }),
    )
    .unwrap();
    let page = code.inject("<html><head><title>t</title></head><body><p>a</p></body></html>");
    assert_eq!(
      page,
      "<html><head><title>t</title><script>gtag()</script>\n</head><body><p>a</p><noscript>x</noscript>\n</body></html>"
    );
    // Without the tags, appended rather than lost.
    assert!(code.inject("<p>bare</p>").contains("gtag()"));
  }

  #[test]
  fn structured_resources_cannot_smuggle_markup_or_handlers() {
    for (bad, why) in [
      (
        json!({ "resources": [{ "kind": "script", "url": "http://plain.example/x.js" }] }),
        "not https",
      ),
      (
        json!({ "resources": [{ "kind": "script", "url": "javascript:alert(1)" }] }),
        "scheme",
      ),
      (
        json!({ "resources": [{ "kind": "script", "url": "https://x.example/\"><script>alert(1)</script>" }] }),
        "quote",
      ),
      (
        json!({ "resources": [{ "kind": "script", "url": "https://x.example/a.js", "attributes": { "onload": "alert(1)" } }] }),
        "handler",
      ),
      (
        json!({ "resources": [{ "kind": "script", "url": "https://x.example/a.js", "attributes": { "src": "https://evil" } }] }),
        "src",
      ),
      (
        json!({ "resources": [{ "kind": "stylesheet", "url": "https://x.example/a.css", "defer": true }] }),
        "defer on css",
      ),
      (
        json!({ "resources": [{ "kind": "iframe", "url": "https://x.example" }] }),
        "kind",
      ),
      (json!({ "head": "x".repeat(MAX_SNIPPET + 1) }), "too long"),
      (json!({ "scripts": [] }), "unknown field"),
      (json!("text"), "not an object"),
    ] {
      assert!(SiteCode::parse(&bad).is_err(), "{why}");
    }
    // Attribute values are escaped, never raw.
    let code = SiteCode::parse(&json!({ "resources": [{ "kind": "script", "url": "https://x.example/a.js", "attributes": { "data-x": "\"><b>" } }] })).unwrap();
    assert!(code.head_html().contains(r#"data-x="&quot;&gt;&lt;b&gt;""#));
  }

  #[test]
  fn an_empty_or_invalid_stored_value_adds_nothing() {
    assert_eq!(SiteCode::from_setting(Some(&json!({ "head": "  " }))), None);
    assert_eq!(
      SiteCode::from_setting(Some(&json!({ "resources": "nope" }))),
      None
    );
    assert_eq!(SiteCode::from_setting(None), None);
  }
}

//! Rendering of a page by the active theme: HTML response and its headers (CSP hashes of inline styles), the editor
//! canvas, the 404 page, redirections.

use axum::{
  body::Body,
  http::{HeaderMap, StatusCode, Uri, header},
  response::{IntoResponse, Response},
};
use entity::{enums::TextKind, photos, tags, texts};
use sea_orm::{EntityTrait, ModelTrait, QueryFilter, QueryOrder};

use serde::Serialize;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::{
  error::AppResult,
  i18n::{self},
  redirects,
  state::AppState,
  urls,
  visibility::{Viewer, photo_condition},
};

use super::content::translate_photo;
use super::context::{Common, LanguageLink, Seo, alternates_of, common};
use super::icon;
use super::views::{PhotoView, TextView};

pub(super) fn to_value<T: Serialize>(v: &T) -> Value {
  serde_json::to_value(v).unwrap_or(Value::Null)
}

/// JSON for a `<script>` tag: `<` is escaped so that a `</script>` cannot close it.
pub(super) fn json_for_script(v: &Value) -> String {
  v.to_string().replace('<', "\\u003c")
}

fn html_response(status: StatusCode, body: String, request: &HeaderMap) -> Response {
  let mut res = Response::builder()
    .status(status)
    .header(header::CONTENT_TYPE, "text/html; charset=utf-8");
  if status == StatusCode::OK {
    let etag = format!(
      "\"{}\"",
      Sha256::digest(body.as_bytes())
        .iter()
        .take(12)
        .map(|b| format!("{b:02x}"))
        .collect::<String>()
    );
    let matches = request
      .get(header::IF_NONE_MATCH)
      .and_then(|v| v.to_str().ok())
      .is_some_and(|v| {
        v.split(',')
          .any(|t| t.trim().trim_start_matches("W/") == etag)
      });
    res = res
      .header(header::ETAG, &etag)
      .header(header::CACHE_CONTROL, "public, max-age=0, must-revalidate");
    if matches {
      return res
        .status(StatusCode::NOT_MODIFIED)
        .body(Body::empty())
        .unwrap_or_default();
    }
  } else {
    res = res.header(header::CACHE_CONTROL, "no-cache");
  }
  res.body(Body::from(body)).unwrap_or_default()
}

/// Renders a theme template with the common context and the page data.
pub(super) fn render(
  c: &Common,
  template: &str,
  status: StatusCode,
  seo: Seo,
  extra: Vec<(&str, Value)>,
  request: &HeaderMap,
) -> AppResult<Response> {
  let body = render_html(c, template, seo, extra)?;
  let body = match &c.icon {
    Some(source) => icon::inject(&body, source),
    None => body,
  };
  // Public pages only: the canvas and the preview of the text editor use `render_html` directly.
  let body = match &c.code {
    Some(code) => code.inject(&body),
    None => body,
  };
  let body = match &c.preview {
    Some(theme) => super::preview::inject_banner(&body, theme),
    None => body,
  };
  Ok(html_response(status, body, request))
}

/// HTML of a theme template (without HTTP headers).
fn render_html(
  c: &Common,
  template: &str,
  seo: Seo,
  extra: Vec<(&str, Value)>,
) -> AppResult<String> {
  let mut seo = seo;
  if seo.alternates.is_none()
    && let Some(canonical) = &seo.canonical
  {
    let path = canonical
      .strip_prefix(&c.site.base_url)
      .unwrap_or(canonical);
    seo.alternates = Some(alternates_of(c, path));
  }
  let alternates = seo.alternates.clone().unwrap_or_default();
  let switch = seo.switch_path.as_deref().map(|p| alternates_of(c, p));
  seo.og_locale = i18n::og_locale(&c.locale);
  seo.og_locale_alternates = alternates
    .iter()
    .filter(|a| a.locale != c.locale)
    .filter_map(|a| i18n::og_locale(&a.locale))
    .collect();
  let languages: Vec<LanguageLink> = c
    .languages
    .enabled
    .iter()
    .map(|code| {
      let found = switch
        .as_deref()
        .unwrap_or(&alternates)
        .iter()
        .find(|a| a.locale == *code);
      LanguageLink {
        code: code.clone(),
        name: i18n::autonym(code),
        url: found.map_or_else(
          || i18n::sync_scope(c.languages.site_locale(code), urls::home),
          |a| a.url.clone(),
        ),
        current: *code == c.locale,
        available: found.is_some(),
      }
    })
    .collect();
  let mut ctx = Map::new();
  ctx.insert("site".into(), to_value(&c.site));
  ctx.insert("locale".into(), Value::String(c.locale.clone()));
  ctx.insert("languages".into(), to_value(&languages));
  ctx.insert("nav".into(), to_value(&c.nav));
  ctx.insert(
    "theme".into(),
    json!({ "name": c.theme.name, "version": c.theme.manifest().version, "settings": c.settings }),
  );
  ctx.insert("seo".into(), to_value(&seo));
  for (k, v) in extra {
    ctx.insert(k.into(), v);
  }
  let languages = i18n::RenderLanguages {
    locale: c.locale.clone(),
    default: c.languages.default.clone(),
  };
  Ok(i18n::with_render_languages(languages, || {
    c.theme.render(
      template,
      minijinja::Value::from(minijinja::value::Serde(&ctx)),
    )
  })?)
}

/// SHA-256 hashes (base64) of the content of each `<style>…</style>` of the page, for the CSP `style-src` directive.
fn inline_style_hashes(html: &str) -> Vec<String> {
  use base64::{Engine, engine::general_purpose::STANDARD};
  let mut out = Vec::new();
  let mut rest = html;
  while let Some(start) = rest.find("<style") {
    let after = &rest[start..];
    let Some(open_end) = after.find('>') else {
      break;
    };
    let content = &after[open_end + 1..];
    let Some(close) = content.find("</style>") else {
      break;
    };
    out.push(STANDARD.encode(Sha256::digest(&content.as_bytes()[..close])));
    rest = &content[close..];
  }
  out
}

/// Stylesheet and script of the text editor canvas (files of the administration application).
const CANVAS_HEAD: &str = r#"<link rel="stylesheet" href="/admin/app-assets/canvas.css">"#;
const CANVAS_SCRIPT: &str = r#"<script src="/admin/app-assets/canvas.js"></script>"#;

/// Page of a text rendered by the **active theme**, with the given body: used by the editor (editable canvas, `edit`)
/// and by the draft preview. Reserved to logged-in users (the caller checks), never cached,
/// and only displayable inside a page of the same site.
pub(crate) async fn canvas_page(
  state: &AppState,
  headers: &HeaderMap,
  text: texts::Model,
  body: String,
  edit: bool,
) -> AppResult<Response> {
  let mut c = common(state, headers).await?;
  c.locale = text.locale.clone();
  let db = &state.db;
  let featured = match text.featured_image_id {
    Some(id) => {
      photos::Entity::find_by_id(id)
        .filter(photo_condition(Viewer::Authenticated))
        .one(db)
        .await?
    }
    None => None,
  };
  let tag_links: Vec<Value> = text
    .find_related(tags::Entity)
    .order_by_asc(tags::Column::Name)
    .all(db)
    .await?
    .into_iter()
    .map(|t| json!({ "name": t.name, "url": "#" }))
    .collect();
  let template = if text.kind == TextKind::Essay {
    "essay.html"
  } else {
    "page.html"
  };
  let seo = Seo {
    title: text.title.clone(),
    robots: Some("noindex".into()),
    og_type: "article",
    ..Default::default()
  };
  let body = if edit {
    format!(r#"<div data-kura-body>{body}</div>"#)
  } else {
    body
  };
  let mut html = render_html(
    &c,
    template,
    seo,
    vec![
      ("text", to_value(&TextView::with_body(text, body))),
      (
        "featured_photo",
        match featured {
          Some(p) => to_value(&PhotoView::new(translate_photo(db, p).await?, &c.photo_alt)),
          None => Value::Null,
        },
      ),
      ("tags", Value::Array(tag_links)),
    ],
  )?;
  if edit {
    html = match (html.find("</head>"), html.rfind("</body>")) {
      (Some(h), Some(b)) if h < b => format!(
        "{}{CANVAS_HEAD}{}{CANVAS_SCRIPT}{}",
        &html[..h],
        &html[h..b],
        &html[b..]
      ),
      _ => format!("{html}{CANVAS_HEAD}{CANVAS_SCRIPT}"),
    };
  }
  // No inline script; the theme's scripts and the canvas must come from the site. Framing: same site only.
  // Inline `<style>` produced by the theme (e.g. accent color) are allowed by their hash, not by `unsafe-inline`.
  let style_src: String = inline_style_hashes(&html)
    .into_iter()
    .map(|h| format!(" 'sha256-{h}'"))
    .collect();
  let csp = format!(
    "default-src 'none'; script-src 'self'; style-src 'self' https:{style_src}; img-src 'self' data: https:; \
         font-src 'self' data: https:; connect-src 'self'; frame-ancestors 'self'; base-uri 'none'; form-action 'none'"
  );
  Ok(
    Response::builder()
      .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
      .header(header::CACHE_CONTROL, "no-store")
      .header("content-security-policy", csp)
      .header("x-frame-options", "SAMEORIGIN")
      .header("x-content-type-options", "nosniff")
      .header("referrer-policy", "same-origin")
      .body(Body::from(html))
      .unwrap_or_default(),
  )
}

/// Theme 404 page (real 404 code, `noindex`).
pub(crate) async fn render_not_found(state: &AppState, headers: &HeaderMap) -> Response {
  let plain = || (StatusCode::NOT_FOUND, "Page not found").into_response();
  let Ok(c) = common(state, headers).await else {
    return plain();
  };
  let seo = Seo {
    title: Some(c.t("page-not-found")),
    robots: Some("noindex".into()),
    og_type: "website",
    ..Default::default()
  };
  render(&c, "404.html", StatusCode::NOT_FOUND, seo, vec![], headers).unwrap_or_else(|_| plain())
}

/// Missing content: possible redirect (renamed slug, manual redirect), otherwise 404.
pub(super) async fn missing(state: &AppState, headers: &HeaderMap, uri: &Uri) -> Response {
  let normalized = urls::normalize(uri.path());
  match redirects::resolve(&state.db, &normalized, uri.query()).await {
    Ok(Some(t)) => redirect(&t.location, t.status),
    _ => render_not_found(state, headers).await,
  }
}

pub(super) fn redirect(location: &str, status: StatusCode) -> Response {
  match axum::http::HeaderValue::from_str(location) {
    Ok(v) => Response::builder()
      .status(status)
      .header(header::LOCATION, v)
      .header(header::CACHE_CONTROL, "public, max-age=3600")
      .body(Body::empty())
      .unwrap_or_default(),
    Err(_) => (StatusCode::NOT_FOUND, "Page not found").into_response(),
  }
}

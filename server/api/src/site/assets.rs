//! Files of the themes (`/themes/{theme}/assets/…`).

use axum::{
  body::Body,
  extract::{Path, State},
  http::{StatusCode, Uri, header},
  response::{IntoResponse, Response},
};

use crate::state::AppState;

pub(crate) fn content_type(path: &str) -> &'static str {
  match path
    .rsplit_once('.')
    .map(|(_, e)| e.to_ascii_lowercase())
    .as_deref()
  {
    Some("css") => "text/css; charset=utf-8",
    Some("js" | "mjs") => "text/javascript; charset=utf-8",
    Some("json" | "map") => "application/json",
    Some("svg") => "image/svg+xml",
    Some("png") => "image/png",
    Some("jpg" | "jpeg") => "image/jpeg",
    Some("webp") => "image/webp",
    Some("gif") => "image/gif",
    Some("avif") => "image/avif",
    Some("ico") => "image/x-icon",
    Some("woff2") => "font/woff2",
    Some("woff") => "font/woff",
    Some("ttf") => "font/ttf",
    Some("otf") => "font/otf",
    Some("txt") => "text/plain; charset=utf-8",
    _ => "application/octet-stream",
  }
}

pub(super) async fn theme_asset(
  State(state): State<AppState>,
  uri: Uri,
  Path((theme, path)): Path<(String, String)>,
) -> Response {
  let not_found = || (StatusCode::NOT_FOUND, "File not found").into_response();
  let Some(file) = state.themes.asset(&theme, &path) else {
    return not_found();
  };
  let Ok(bytes) = tokio::fs::read(&file).await else {
    return not_found();
  };
  let versioned = uri
    .query()
    .is_some_and(|q| q.split('&').any(|p| p.starts_with("v=")));
  let mut response = Response::builder().header(header::CONTENT_TYPE, content_type(&path));
  // An SVG opened on its own is a document that can run scripts, with the site's origin (that of the administration):
  // sandboxed, it cannot. Shown through <img> or CSS, it is unaffected (scripts never run there).
  if content_type(&path) == "image/svg+xml" {
    response = response.header(header::CONTENT_SECURITY_POLICY, "sandbox");
  }
  response
    .header(
      header::CACHE_CONTROL,
      if versioned {
        "public, max-age=31536000, immutable"
      } else {
        "public, max-age=3600"
      },
    )
    .header("x-content-type-options", "nosniff")
    .body(Body::from(bytes))
    .unwrap_or_default()
}

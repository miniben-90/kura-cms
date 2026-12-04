//! Administration application (SolidJS), served under `/admin` **behind the session**.
//!
//! - `GET /admin` and `GET /admin/{path}`: without a session, redirect to `/admin/login?next=…`; with a session,
//!   the application's `index.html` (client-side routing: every path under `/admin` returns the same page).
//!   The server routes `/admin/login`, `/admin/logout` and `/admin/assets/…` take precedence.
//! - `GET /admin/app-assets/{file}`: built files (hashed names, immutable cache). Public: they contain no secret.
//! - If the application is not built (`ADMIN_DIR` without `index.html`), the fallback console is shown.
//!
//! The CSP only allows **same-site** scripts and styles: no inline script or style, no `eval`.

use axum::{
  body::Body,
  extract::{Path, State},
  http::{HeaderMap, HeaderValue, StatusCode, Uri, header},
  response::Response,
};

use super::{console, see_other, session_user};
use crate::{auth::Auth, error::AppError, site::content_type, state::AppState, urls};

const SPA_CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data: blob:; font-src 'self'; \
                       connect-src 'self'; frame-src 'self'; form-action 'self'; frame-ancestors 'none'; base-uri 'self'";

pub(super) async fn index(
  State(state): State<AppState>,
  headers: HeaderMap,
  uri: Uri,
  auth: Result<Auth, AppError>,
) -> Result<Response, AppError> {
  if session_user(&auth).is_none() {
    let next = uri.path_and_query().map_or("/admin", |p| p.as_str());
    return Ok(see_other(
      &format!("/admin/login?next={}", urls::encode_segment(next)),
      &[],
    ));
  }
  match tokio::fs::read(state.config.admin_dir.join("index.html")).await {
    Ok(bytes) => {
      let mut res = Response::builder()
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from(bytes))
        .unwrap_or_default();
      let h = res.headers_mut();
      for (name, value) in [
        ("content-security-policy", SPA_CSP),
        ("x-frame-options", "DENY"),
        ("referrer-policy", "same-origin"),
        ("x-content-type-options", "nosniff"),
        ("cross-origin-opener-policy", "same-origin"),
      ] {
        h.insert(
          header::HeaderName::from_static(name),
          HeaderValue::from_static(value),
        );
      }
      Ok(res)
    }
    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
      console(State(state), headers, auth).await
    }
    Err(e) => Err(AppError::Internal(e.into())),
  }
}

/// Built file: safe relative path, confined to the `app-assets` folder (symbolic links included).
pub(super) async fn asset(State(state): State<AppState>, Path(path): Path<String>) -> Response {
  let not_found = || {
    Response::builder()
      .status(StatusCode::NOT_FOUND)
      .body(Body::from("File not found"))
      .unwrap_or_default()
  };
  let safe = !path.is_empty()
    && !path.contains(['\\', '\0'])
    && path
      .split('/')
      .all(|s| !s.is_empty() && !s.starts_with('.'));
  if !safe {
    return not_found();
  }
  let Ok(base) = state.config.admin_dir.join("app-assets").canonicalize() else {
    return not_found();
  };
  let Ok(file) = base.join(&path).canonicalize() else {
    return not_found();
  };
  if !file.starts_with(&base) || !file.is_file() {
    return not_found();
  }
  // Built files carry a hash in their name (immutable); those of the text editor canvas
  // (`canvas.js`, `canvas.css`) keep a fixed name: they must be revalidated.
  let cache = if path.starts_with("canvas.") {
    "no-cache"
  } else {
    "public, max-age=31536000, immutable"
  };
  match tokio::fs::read(&file).await {
    Ok(bytes) => Response::builder()
      .header(header::CONTENT_TYPE, content_type(&path))
      .header(header::CACHE_CONTROL, cache)
      .header("x-content-type-options", "nosniff")
      .body(Body::from(bytes))
      .unwrap_or_default(),
    Err(_) => not_found(),
  }
}

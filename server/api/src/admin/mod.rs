//! Administration pages rendered **server-side**, without JavaScript: login, fallback console, logout.
//!
//! The login page is deliberately not a single-page application: a plain HTML form runs
//! no script (CSP `default-src 'none'`), depends neither on the active theme nor on any library, and cannot be
//! hijacked by injected code.
//!
//! The HTML comes from MiniJinja templates on disk (`{THEMES_DIR}/admin/templates`, see [`pages`]): this module only
//! prepares their variables. CSS sources (Tailwind): `themes/admin/theme.css` at the repository root.
//!
//! Protections :
//! - **CSRF**: random token in the `kura_cms_csrf` cookie (`HttpOnly`, `SameSite=Strict`, limited to `/admin`) **and** in a
//!   hidden field; both must match. The `Origin` header is checked as well.
//! - **Brute force**: failures are limited per account and per IP (see `auth/throttle.rs`), same as the API.
//! - **Open redirect**: `next` can only point to a page under `/admin`.
//! - **Account enumeration**: same message and same computation time whether the e-mail exists or not.
//! - **Session fixation**: new session on every login; the CSRF token is renewed.
//! - **Escaping**: automatic in templates (`.html`).
//! - Strict headers: CSP, `X-Frame-Options: DENY`, `Referrer-Policy: same-origin`, `Cache-Control: no-store`.
//!
//! Language of the pages (`docs/I18N.md`): `?lng=xx` (explicit choice, stored in the `kura_lang` cookie), otherwise that
//! cookie, otherwise `Accept-Language`, otherwise English; only languages that have a catalog (`admin/locales/*.ftl`).

use axum::{
  Form, Router,
  body::Body,
  extract::{Path, Query, State, rejection::FormRejection},
  http::{HeaderMap, HeaderValue, StatusCode, Uri, header},
  response::Response,
  routing::{get, post},
};
use entity::sessions;
use minijinja::{Value, context};
use sea_orm::EntityTrait;
use serde::Deserialize;
use subtle::ConstantTimeEq;

use crate::{
  auth::{Auth, ClientIp, Credential, check_origin, cookie, service, token},
  error::AppError,
  i18n,
  state::AppState,
  theme::messages::Arg,
  urls,
};

pub mod pages;
mod spa;

const CSRF_COOKIE: &str = "kura_cms_csrf";
/// Interface language chosen with `?lng=`. Not `HttpOnly`: harmless, and the backoffice may read it.
const LANG_COOKIE: &str = "kura_lang";

pub fn routes() -> Router<AppState> {
  Router::new()
    .route("/admin", get(spa::index))
    .route("/admin/{*path}", get(spa::index))
    .route("/admin/app-assets/{*path}", get(spa::asset))
    .route("/admin/login", get(login_form).post(login_submit))
    .route("/admin/logout", post(logout))
    .route("/admin/assets/{*path}", get(asset))
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Destination after login: only `/admin` or a page below it. Everything else (another site, another
/// section, `//host`, `\`, control characters) falls back to `/admin`.
fn safe_next(next: Option<&str>) -> String {
  const DEFAULT: &str = "/admin";
  let Some(n) = next.map(str::trim) else {
    return DEFAULT.into();
  };
  let under_admin = n == "/admin" || n.starts_with("/admin/") || n.starts_with("/admin?");
  let clean = !n.contains(['\\', '\0'])
    && !n.chars().any(char::is_control)
    && !n.contains("//")
    && !n.contains("/../");
  if under_admin && clean && n.len() <= 200 {
    n.to_owned()
  } else {
    DEFAULT.into()
  }
}

fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
  headers
    .get_all(header::COOKIE)
    .iter()
    .filter_map(|v| v.to_str().ok())
    .flat_map(|v| v.split(';'))
    .filter_map(|p| p.trim().split_once('='))
    .find(|(k, v)| *k == name && v.len() < 100)
    .map(|(_, v)| v.to_owned())
}

fn csrf_cookie_value(headers: &HeaderMap) -> Option<String> {
  cookie_value(headers, CSRF_COOKIE).filter(|v| v.starts_with("csrf_"))
}

/// Interface language of a page, and the cookie to set when it was just chosen.
struct Lang {
  locale: String,
  available: Vec<String>,
  set_cookie: Option<String>,
}

impl Lang {
  fn t(&self, state: &AppState, key: &str) -> String {
    state.admin_pages.t(&self.locale, key, &[])
  }
}

/// `?lng=` (stored in a cookie) → `kura_lang` cookie → `Accept-Language` → English, among the languages with a catalog.
fn language(state: &AppState, headers: &HeaderMap, requested: Option<&str>) -> Lang {
  let available = state.admin_pages.languages();
  let pick = |code: &str| {
    available
      .iter()
      .find(|a| a.eq_ignore_ascii_case(code.trim()))
      .cloned()
  };
  if let Some(code) = requested.and_then(pick) {
    let set_cookie = Some(format!(
      "{LANG_COOKIE}={code}; Path=/admin; SameSite=Lax; Max-Age=31536000{}",
      if state.config.cookie_secure {
        "; Secure"
      } else {
        ""
      }
    ));
    return Lang {
      locale: code,
      available,
      set_cookie,
    };
  }
  let refs: Vec<&str> = available.iter().map(String::as_str).collect();
  let locale = cookie_value(headers, LANG_COOKIE)
    .and_then(|c| pick(&c))
    .or_else(|| {
      headers
        .get(header::ACCEPT_LANGUAGE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| i18n::negotiate(v, &refs))
    })
    .unwrap_or_else(|| pages::FALLBACK_LANGUAGE.to_owned());
  Lang {
    locale,
    available,
    set_cookie: None,
  }
}

/// Language switcher of a page reachable by `GET here` (`here` may already have a query).
fn language_links(lang: &Lang, here: Option<&str>) -> Vec<Value> {
  let Some(here) = here else {
    return Vec::new();
  };
  if lang.available.len() < 2 {
    return Vec::new();
  }
  let sep = if here.contains('?') { '&' } else { '?' };
  lang
    .available
    .iter()
    .map(|code| {
      context! {
        code => code,
        name => i18n::autonym(code),
        url => format!("{here}{sep}lng={}", urls::encode_segment(code)),
        current => *code == lang.locale,
      }
    })
    .collect()
}

fn csrf_set_cookie(value: &str, secure: bool) -> String {
  format!(
    "{CSRF_COOKIE}={value}; Path=/admin; HttpOnly; SameSite=Strict; Max-Age=7200{}",
    if secure { "; Secure" } else { "" }
  )
}

/// The form token must equal the cookie token (constant-time comparison).
fn csrf_matches(cookie_value: Option<&str>, field: &str) -> bool {
  match cookie_value {
    Some(c) if !c.is_empty() && !field.is_empty() => c.as_bytes().ct_eq(field.as_bytes()).into(),
    _ => false,
  }
}

/// CSRF token to render: the cookie's one if present, otherwise a new one.
fn csrf_for(headers: &HeaderMap) -> Result<String, AppError> {
  match csrf_cookie_value(headers) {
    Some(v) => Ok(v),
    None => Ok(token::generate("csrf_")?.0),
  }
}

/// Renders the `template` template (`admin/templates` folder) in the language `lang`, with the security headers.
/// `title` is a catalog key; `here`: URL of the page for the language switcher (`None`: no switcher).
fn html(
  state: &AppState,
  lang: &Lang,
  status: StatusCode,
  template: &str,
  title: &str,
  here: Option<&str>,
  ctx: Value,
) -> Result<Response, AppError> {
  let languages = language_links(lang, here);
  let ctx = context! { languages, ..ctx };
  let page = state
    .admin_pages
    .render(template, &lang.locale, &lang.t(state, title), ctx)?;
  let mut res = secure(
    Response::builder()
      .status(status)
      .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
      .header(header::VARY, "Accept-Language, Cookie")
      .body(Body::from(page))
      .unwrap_or_default(),
  );
  if let Some(c) = &lang.set_cookie {
    res = with_cookie(res, c);
  }
  Ok(res)
}

/// Security headers of every administration response.
fn secure(mut res: Response) -> Response {
  let h = res.headers_mut();
  for (name, value) in [
    (
      "content-security-policy",
      "default-src 'none'; style-src 'self'; img-src 'self'; font-src 'self'; form-action 'self'; frame-ancestors 'none'; base-uri 'none'",
    ),
    ("x-frame-options", "DENY"),
    // `same-origin` rather than `no-referrer`: with `no-referrer`, Firefox sends `Origin: null` on a same-site form,
    // which the CSRF check rejects. Nothing is sent to other sites anyway.
    ("referrer-policy", "same-origin"),
    ("x-content-type-options", "nosniff"),
    ("cross-origin-opener-policy", "same-origin"),
    ("cache-control", "no-store"),
  ] {
    h.insert(
      header::HeaderName::from_static(name),
      HeaderValue::from_static(value),
    );
  }
  res
}

fn see_other(location: &str, cookies: &[String]) -> Response {
  let mut res = Response::builder()
    .status(StatusCode::SEE_OTHER)
    .header(header::LOCATION, location);
  for c in cookies {
    res = res.header(header::SET_COOKIE, c);
  }
  secure(res.body(Body::empty()).unwrap_or_default())
}

fn with_cookie(mut res: Response, cookie: &str) -> Response {
  if let Ok(v) = HeaderValue::from_str(cookie) {
    res.headers_mut().append(header::SET_COOKIE, v);
  }
  res
}

fn session_user(auth: &Result<Auth, AppError>) -> Option<&entity::users::Model> {
  match auth {
    Ok(a) if matches!(a.credential, Credential::Session { .. }) => Some(&a.user),
    _ => None,
  }
}

// ---------------------------------------------------------------------------
// Login
// ---------------------------------------------------------------------------

fn login_page(
  state: &AppState,
  lang: &Lang,
  status: StatusCode,
  csrf: &str,
  next: &str,
  email: &str,
  error: Option<&str>,
) -> Result<Response, AppError> {
  let here = format!("/admin/login?next={}", urls::encode_segment(next));
  html(
    state,
    lang,
    status,
    "login.html",
    "title-login",
    Some(&here),
    context! { csrf, next, email, error },
  )
}

#[derive(Debug, Deserialize)]
struct NextQuery {
  next: Option<String>,
  /// Interface language chosen by the visitor (stored in a cookie).
  lng: Option<String>,
}

async fn login_form(
  State(state): State<AppState>,
  headers: HeaderMap,
  Query(q): Query<NextQuery>,
  auth: Result<Auth, AppError>,
) -> Result<Response, AppError> {
  let next = safe_next(q.next.as_deref());
  let lang = language(&state, &headers, q.lng.as_deref());
  if session_user(&auth).is_some() {
    let cookies: Vec<String> = lang.set_cookie.into_iter().collect();
    return Ok(see_other(&next, &cookies));
  }
  let csrf = csrf_for(&headers)?;
  let res = login_page(&state, &lang, StatusCode::OK, &csrf, &next, "", None)?;
  Ok(with_cookie(
    res,
    &csrf_set_cookie(&csrf, state.config.cookie_secure),
  ))
}

#[derive(Debug, Default, Deserialize)]
struct LoginForm {
  #[serde(default)]
  email: String,
  #[serde(default)]
  password: String,
  #[serde(default)]
  csrf: String,
  #[serde(default)]
  next: String,
}

async fn login_submit(
  State(state): State<AppState>,
  ClientIp(ip): ClientIp,
  headers: HeaderMap,
  form: Result<Form<LoginForm>, FormRejection>,
) -> Result<Response, AppError> {
  let secure_cookies = state.config.cookie_secure;
  let lang = language(&state, &headers, None);
  let fresh_csrf = || -> Result<String, AppError> { Ok(token::generate("csrf_")?.0) };
  let retry_page =
    |status: StatusCode, next: &str, email: &str, message: &str| -> Result<Response, AppError> {
      let csrf = fresh_csrf()?;
      Ok(with_cookie(
        login_page(&state, &lang, status, &csrf, next, email, Some(message))?,
        &csrf_set_cookie(&csrf, secure_cookies),
      ))
    };

  if check_origin(&headers, &state.config).is_err() {
    return retry_page(
      StatusCode::FORBIDDEN,
      "/admin",
      "",
      &lang.t(&state, "error-origin"),
    );
  }
  let Ok(Form(form)) = form else {
    return retry_page(
      StatusCode::BAD_REQUEST,
      "/admin",
      "",
      &lang.t(&state, "error-invalid-form"),
    );
  };
  let next = safe_next(Some(&form.next));
  if !csrf_matches(csrf_cookie_value(&headers).as_deref(), &form.csrf) {
    return retry_page(
      StatusCode::FORBIDDEN,
      &next,
      &form.email,
      &lang.t(&state, "error-expired"),
    );
  }
  // Counted before the password check (atomic reservation, see `auth/throttle.rs`).
  let attempt = match state.throttle.begin(&ip, &form.email) {
    Ok(attempt) => attempt,
    Err(wait) => {
      let minutes = wait.div_ceil(60);
      let mut res = retry_page(
        StatusCode::TOO_MANY_REQUESTS,
        &next,
        "",
        &state.admin_pages.t(
          &lang.locale,
          "error-too-many-attempts",
          &[("minutes".to_owned(), Arg::Number(minutes as f64))],
        ),
      )?;
      res
        .headers_mut()
        .insert(header::RETRY_AFTER, HeaderValue::from(wait));
      return Ok(res);
    }
  };

  match service::authenticate(&state.db, &form.email, &form.password).await {
    Ok(user) => {
      attempt.succeeded();
      let user_agent = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
      let ttl = state.config.session_ttl_days;
      let (plain, _) = service::create_session(&state.db, user.id, ttl, user_agent).await?;
      Ok(see_other(
        &next,
        &[
          cookie::session_cookie(&plain, ttl * 86_400, secure_cookies),
          // New CSRF token on every login.
          csrf_set_cookie(&fresh_csrf()?, secure_cookies),
        ],
      ))
    }
    Err(AppError::InvalidCredentials) => {
      attempt.failed();
      tracing::warn!(%ip, "administration login failed");
      // Same message whether the e-mail exists or not; the password is never sent back.
      retry_page(
        StatusCode::UNAUTHORIZED,
        &next,
        &form.email,
        &lang.t(&state, "error-invalid-credentials"),
      )
    }
    // Other errors: the attempt is released when dropped.
    Err(e) => Err(e),
  }
}

// ---------------------------------------------------------------------------
// Fallback console and logout
// ---------------------------------------------------------------------------

async fn console(
  State(state): State<AppState>,
  headers: HeaderMap,
  auth: Result<Auth, AppError>,
) -> Result<Response, AppError> {
  let Some(user) = session_user(&auth) else {
    return Ok(see_other("/admin/login?next=/admin", &[]));
  };
  let csrf = csrf_for(&headers)?;
  let lang = language(&state, &headers, None);
  let res = html(
    &state,
    &lang,
    StatusCode::OK,
    "console.html",
    "title-console",
    None,
    context! { user_email => &user.email, csrf => &csrf },
  )?;
  Ok(with_cookie(
    res,
    &csrf_set_cookie(&csrf, state.config.cookie_secure),
  ))
}

#[derive(Debug, Default, Deserialize)]
struct LogoutForm {
  #[serde(default)]
  csrf: String,
}

async fn logout(
  State(state): State<AppState>,
  headers: HeaderMap,
  form: Result<Form<LogoutForm>, FormRejection>,
) -> Result<Response, AppError> {
  let csrf_ok =
    form.is_ok_and(|Form(f)| csrf_matches(csrf_cookie_value(&headers).as_deref(), &f.csrf));
  if check_origin(&headers, &state.config).is_err() || !csrf_ok {
    let lang = language(&state, &headers, None);
    let heading = lang.t(&state, "request-rejected");
    return html(
      &state,
      &lang,
      StatusCode::FORBIDDEN,
      "message.html",
      "title-rejected",
      None,
      context! { heading, back_url => "/admin" },
    );
  }
  if let Some(raw) = cookie::read_session_cookie(&headers) {
    sessions::Entity::delete_by_id(token::hash(&raw))
      .exec(&state.db)
      .await?;
  }
  Ok(see_other(
    "/admin/login",
    &[cookie::clear_cookie(state.config.cookie_secure)],
  ))
}

/// Files of `admin/assets` (stylesheet…), read from disk. With `?v=` (URL produced by the templates): long cache,
/// except in `THEME_RELOAD` mode.
async fn asset(State(state): State<AppState>, uri: Uri, Path(path): Path<String>) -> Response {
  let not_found = || {
    Response::builder()
      .status(StatusCode::NOT_FOUND)
      .body(Body::empty())
      .unwrap_or_default()
  };
  let Some(file) = state.admin_pages.asset(&path) else {
    return not_found();
  };
  let Ok(bytes) = tokio::fs::read(&file).await else {
    return not_found();
  };
  let content_type = match path.rsplit('.').next() {
    Some("css") => "text/css; charset=utf-8",
    Some("svg") => "image/svg+xml",
    Some("png") => "image/png",
    Some("woff2") => "font/woff2",
    _ => "application/octet-stream",
  };
  let versioned = uri
    .query()
    .is_some_and(|q| q.split('&').any(|p| p.starts_with("v=")));
  let cache = if versioned && !state.config.theme_reload {
    "public, max-age=31536000, immutable"
  } else {
    "no-cache"
  };
  Response::builder()
    .header(header::CONTENT_TYPE, content_type)
    .header(header::CACHE_CONTROL, cache)
    .header("x-content-type-options", "nosniff")
    .body(Body::from(bytes))
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn next_can_only_point_inside_the_admin() {
    for ok in [
      "/admin",
      "/admin/photos",
      "/admin/photos?page=2",
      "/admin/albums/3",
    ] {
      assert_eq!(safe_next(Some(ok)), ok);
    }
    for bad in [
      "https://evil.example",
      "//evil.example",
      "/\\evil.example",
      "/administrator",
      "/api/me",
      "/",
      "evil",
      "/admin//evil.example",
      "/admin/../api/me",
      "/admin\r\nSet-Cookie: x=1",
      "/admin\\x",
      "javascript:alert(1)",
      "",
    ] {
      assert_eq!(safe_next(Some(bad)), "/admin", "{bad:?}");
    }
    assert_eq!(safe_next(None), "/admin");
    assert_eq!(
      safe_next(Some(&format!("/admin/{}", "a".repeat(300)))),
      "/admin"
    );
  }

  #[test]
  fn csrf_comparison() {
    assert!(csrf_matches(Some("csrf_abc"), "csrf_abc"));
    for (c, f) in [
      (Some("csrf_abc"), "csrf_abd"),
      (Some("csrf_abc"), ""),
      (None, "csrf_abc"),
      (Some(""), ""),
      (Some("csrf_abc"), "csrf_abcd"),
    ] {
      assert!(!csrf_matches(c, f), "{c:?} {f:?}");
    }
  }
}

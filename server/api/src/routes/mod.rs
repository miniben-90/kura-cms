//! HTTP router. Each resource has its module and declares its routes with their OpenAPI documentation.

pub(crate) mod albums;
mod auth;
mod health;
pub(crate) mod media;
mod photos;
mod redirects;
mod settings;
mod shared;
mod site_icon;
mod site_logo;
mod system;
mod taxonomy;
mod texts;
mod themes;
mod tokens;
mod translations;
mod trash;

use axum::{
  Json, Router,
  body::Body,
  extract::State,
  http::{StatusCode, Uri, header},
  response::{IntoResponse, Response},
  routing::get,
};
use serde_json::json;
use tower_http::{
  catch_panic::CatchPanicLayer,
  cors::{Any, CorsLayer},
  request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
  set_header::SetResponseHeaderLayer,
  trace::TraceLayer,
};
use utoipa::OpenApi;
use utoipa_axum::router::OpenApiRouter;

use crate::{openapi::ApiDoc, redirects as redirect_table, state::AppState, urls};

/// API routes (stateless) and their OpenAPI specification, both prefixed with `/api`.
fn build() -> (Router<AppState>, utoipa::openapi::OpenApi) {
  OpenApiRouter::with_openapi(ApiDoc::openapi())
    .nest(
      "/api",
      OpenApiRouter::new()
        .merge(health::routes())
        .merge(auth::routes())
        .merge(tokens::routes())
        .merge(albums::routes())
        .merge(photos::routes())
        .merge(texts::routes())
        .merge(taxonomy::routes())
        .merge(settings::routes())
        .merge(site_icon::routes())
        .merge(site_logo::routes())
        .merge(redirects::routes())
        .merge(themes::routes())
        .merge(trash::routes())
        .merge(translations::routes())
        .merge(system::routes()),
    )
    .split_for_parts()
}

/// OpenAPI specification of the API
pub fn openapi() -> utoipa::openapi::OpenApi {
  build().1
}

pub fn router(state: AppState) -> Router {
  let (api, spec) = build();
  let mut app = api
    .merge(media::routes())
    .merge(crate::admin::routes())
    .merge(crate::site::routes())
    .route("/api/openapi.json", get(move || async move { Json(spec) }))
    .fallback(public_fallback)
    // A bug that panics answers a JSON 500 (and is logged) instead of cutting the connection.
    .layer(CatchPanicLayer::custom(panic_response))
    .layer(TraceLayer::new_for_http())
    .layer(PropagateRequestIdLayer::x_request_id())
    .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid));

  // Deadline of a response (`REQUEST_TIMEOUT_SECS`); uploads and media have their own rules.
  app = app.layer(axum::middleware::from_fn_with_state(
    state.clone(),
    request_deadline,
  ));

  // Public page cache (and invalidation after every API write).
  app = app.layer(axum::middleware::from_fn_with_state(
    state.clone(),
    crate::site::cache::layer,
  ));

  // Compression (`crate::compression`): on the fly for what the page cache did not compress already, then weak ETags
  // on compressed responses.
  app = app
    .layer(crate::compression::layer())
    .layer(axum::middleware::from_fn(
      crate::compression::weak_etag_when_encoded,
    ));

  // Baseline headers of every response (pages, API, media, **including page cache hits**). A response that sets
  // its own (administration, canvas: stricter CSP and `DENY`) keeps them.
  for (name, value) in BASELINE_HEADERS {
    app = app.layer(SetResponseHeaderLayer::if_not_present(
      header::HeaderName::from_static(name),
      header::HeaderValue::from_static(value),
    ));
  }

  if state.config.hsts.is_some() {
    app = app.layer(axum::middleware::from_fn_with_state(state.clone(), hsts));
  }

  if let Some(origin) = state.config.cors_origin.as_deref()
    && let Ok(origin) = origin.parse::<axum::http::HeaderValue>()
  {
    app = app.layer(
      CorsLayer::new()
        .allow_origin(origin)
        .allow_methods(Any)
        .allow_headers(Any),
    );
  }

  // The language prefix of public URLs is removed **before routing** (`site::locale`): a layer added with
  // `Router::layer` would only run after it.
  let inner = app.with_state(state.clone());
  let localized = tower::Layer::layer(
    &axum::middleware::from_fn_with_state(state, crate::site::locale::layer),
    inner,
  );
  Router::new().fallback_service(localized)
}

/// Security headers added to every response that does not set them. The CSP only restricts what no theme
/// needs (framing by other sites, `<base>`, plugins): themes keep their scripts, styles and fonts.
const BASELINE_HEADERS: [(&str, &str); 4] = [
  ("x-content-type-options", "nosniff"),
  ("x-frame-options", "SAMEORIGIN"),
  ("referrer-policy", "strict-origin-when-cross-origin"),
  (
    "content-security-policy",
    "frame-ancestors 'self'; base-uri 'self'; object-src 'none'",
  ),
];

/// Whether a request reached the site over HTTPS: native HTTPS (`server::Https`), or a trusted proxy saying so.
fn came_over_https(state: &AppState, req: &axum::extract::Request) -> bool {
  req.extensions().get::<crate::server::Https>().is_some()
    || (state.config.trust_proxy
      && req
        .headers()
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| {
          v.split(',')
            .next()
            .unwrap_or("")
            .trim()
            .eq_ignore_ascii_case("https")
        }))
}

/// `Strict-Transport-Security` (`HSTS_MAX_AGE`) on HTTPS responses only: over plain HTTP, browsers ignore it, and it
/// would say nothing true.
async fn hsts(
  State(state): State<AppState>,
  req: axum::extract::Request,
  next: axum::middleware::Next,
) -> Response {
  let https = came_over_https(&state, &req);
  let mut res = next.run(req).await;
  if https
    && let Some(value) = state.config.hsts.as_deref()
    && let Ok(value) = header::HeaderValue::from_str(value)
  {
    res
      .headers_mut()
      .insert(header::STRICT_TRANSPORT_SECURITY, value);
  }
  res
}

/// Requests exempt from `REQUEST_TIMEOUT_SECS`: uploads (idle and total limits of their own, `routes/photos.rs`)
/// and `/media` (a large original or the first production of a derivative can legitimately take longer).
fn has_own_deadline(method: &axum::http::Method, path: &str) -> bool {
  path.starts_with("/media/") || (method == axum::http::Method::POST && path == "/api/photos")
}

/// Answers 408 when a request is not answered in time (slow client body, stuck query…). The handler future is
/// dropped: its database transaction rolls back.
async fn request_deadline(
  State(state): State<AppState>,
  req: axum::extract::Request,
  next: axum::middleware::Next,
) -> Response {
  let Some(limit) = state.config.request_timeout else {
    return next.run(req).await;
  };
  if has_own_deadline(req.method(), req.uri().path()) {
    return next.run(req).await;
  }
  let (method, path) = (req.method().clone(), req.uri().path().to_owned());
  match tokio::time::timeout(limit, next.run(req)).await {
    Ok(res) => res,
    Err(_) => {
      tracing::warn!(%method, path, "request not answered within {} s", limit.as_secs());
      crate::error::AppError::RequestTimeout(format!("not answered within {} s", limit.as_secs()))
        .into_response()
    }
  }
}

fn panic_response(_: Box<dyn std::any::Any + Send + 'static>) -> Response {
  // The panic message itself is already logged by the panic hook: never sent to the client.
  (
    StatusCode::INTERNAL_SERVER_ERROR,
    Json(json!({ "error": { "code": "internal", "message": "Internal error." } })),
  )
    .into_response()
}

/// 301 (or other) to `location`.
fn redirect_response(location: &str, status: StatusCode) -> Response {
  match axum::http::HeaderValue::from_str(location) {
    Ok(value) => Response::builder()
      .status(status)
      .header(header::LOCATION, value)
      .header(header::CACHE_CONTROL, "public, max-age=3600")
      .body(Body::empty())
      .unwrap_or_else(|_| not_found_json()),
    Err(_) => not_found_json(),
  }
}

fn not_found_json() -> Response {
  (
    StatusCode::NOT_FOUND,
    Json(json!({ "error": { "code": "not_found", "message": "Unknown route." } })),
  )
    .into_response()
}

/// Everything that matches no route: possible redirect (table),
/// otherwise trailing slash normalization, otherwise 404. A single redirect is always enough
/// (never a chain). The `/api` and `/media` paths are never redirected.
async fn public_fallback(
  State(state): State<AppState>,
  headers: axum::http::HeaderMap,
  uri: Uri,
) -> Response {
  let path = uri.path();
  if ["/api", "/media"]
    .iter()
    .any(|p| path == *p || path.starts_with(&format!("{p}/")))
  {
    return not_found_json();
  }
  let normalized = urls::normalize(path);
  match redirect_table::resolve(&state.db, &normalized, uri.query()).await {
    Ok(Some(target)) => redirect_response(&target.location, target.status),
    Ok(None) if normalized != path => redirect_response(
      // The routed path lost its language prefix (`site::locale`): put it back.
      &redirect_table::with_query(urls::localize(&normalized), uri.query()),
      StatusCode::MOVED_PERMANENTLY,
    ),
    Ok(None) => crate::site::render_not_found(&state, &headers).await,
    Err(e) => e.into_response(),
  }
}

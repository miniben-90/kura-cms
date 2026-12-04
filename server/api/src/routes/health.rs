use std::net::SocketAddr;

use axum::{
  Json,
  extract::{ConnectInfo, State},
  http::{HeaderMap, request::Parts},
};
use serde::Serialize;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{error::AppError, state::AppState};

#[derive(Serialize, ToSchema)]
pub struct Health {
  /// `ok` or `degraded` (database unreachable).
  status: &'static str,
  version: &'static str,
  database: bool,
}

pub fn routes() -> OpenApiRouter<AppState> {
  OpenApiRouter::new().routes(routes!(health))
}

/// Headers a reverse proxy adds: a request carrying one came through a proxy, so from outside, even when the proxy
/// itself connects over loopback (an installation without a container, the proxy on the same machine).
const PROXY_HEADERS: [&str; 3] = ["forwarded", "x-forwarded-for", "x-real-ip"];

/// Local caller: the connection comes from loopback and not through a reverse proxy. That is the container's own
/// health check (`curl http://127.0.0.1:8080/api/health` in the `Dockerfile`), or `curl` on the server itself.
/// No connection address (only in tests built without one): not local.
fn is_local(peer: Option<SocketAddr>, headers: &HeaderMap) -> bool {
  peer.is_some_and(|p| p.ip().to_canonical().is_loopback())
    && !PROXY_HEADERS.iter().any(|h| headers.contains_key(*h))
}

/// Status of the server and the database. Only for a local caller (the container's health check), unless
/// `HEALTH_PUBLIC=true`; otherwise 404, as if the route did not exist.
#[utoipa::path(get, path = "/health", tag = "system", responses(
  (status = 200, body = Health),
  (status = 404, description = "Not a local caller and `HEALTH_PUBLIC` is not set"),
))]
async fn health(State(state): State<AppState>, parts: Parts) -> Result<Json<Health>, AppError> {
  let peer = parts
    .extensions
    .get::<ConnectInfo<SocketAddr>>()
    .map(|c| c.0);
  if !state.config.health_public && !is_local(peer, &parts.headers) {
    return Err(AppError::NotFound);
  }
  let database = state.db.ping().await.is_ok();
  Ok(Json(Health {
    status: if database { "ok" } else { "degraded" },
    version: env!("CARGO_PKG_VERSION"),
    database,
  }))
}

#[cfg(test)]
mod tests {
  use axum::http::HeaderValue;

  use super::*;

  fn addr(s: &str) -> Option<SocketAddr> {
    Some(s.parse().unwrap())
  }

  #[test]
  fn only_loopback_without_proxy_headers_is_local() {
    let none = HeaderMap::new();
    assert!(is_local(addr("127.0.0.1:5000"), &none));
    assert!(is_local(addr("[::1]:5000"), &none));
    assert!(
      is_local(addr("[::ffff:127.0.0.1]:5000"), &none),
      "IPv4-mapped loopback"
    );
    // Another container (reverse proxy on the Docker network), Docker's published port, the Internet.
    assert!(!is_local(addr("172.18.0.3:5000"), &none));
    assert!(!is_local(addr("203.0.113.9:5000"), &none));
    assert!(!is_local(None, &none), "no connection address");
    // A proxy on the same machine: loopback, but the request comes from outside.
    for h in PROXY_HEADERS {
      let mut headers = HeaderMap::new();
      headers.insert(h, HeaderValue::from_static("203.0.113.9"));
      assert!(!is_local(addr("127.0.0.1:5000"), &headers), "{h}");
    }
  }
}

use std::net::SocketAddr;

use api::{config::Config, routes, state::AppState};
use axum::{
  body::Body,
  extract::ConnectInfo,
  http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use tower::ServiceExt;

async fn app() -> axum::Router {
  app_with(false).await
}

async fn app_with(health_public: bool) -> axum::Router {
  // The public fallback queries the redirects table: the schema must exist.
  let db = crate::db::migrated().await;
  let storage = tempfile::tempdir().unwrap();
  let mut config = Config::for_tests(storage.path().to_path_buf());
  config.health_public = health_public;
  routes::router(AppState::new(db, config))
}

/// `GET /api/health` from `peer` (the connection address the server sets), with optional extra headers.
fn health_from(peer: &str, headers: &[(&str, &str)]) -> Request<Body> {
  let mut req = Request::get("/api/health");
  for (k, v) in headers {
    req = req.header(*k, *v);
  }
  let mut req = req.body(Body::empty()).unwrap();
  req
    .extensions_mut()
    .insert(ConnectInfo(peer.parse::<SocketAddr>().unwrap()));
  req
}

#[tokio::test]
async fn health_reports_ok() {
  let res = app()
    .await
    .oneshot(health_from("127.0.0.1:40000", &[]))
    .await
    .unwrap();
  assert_eq!(res.status(), StatusCode::OK);
  let body = res.into_body().collect().await.unwrap().to_bytes();
  let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
  assert_eq!(json["status"], "ok");
  assert_eq!(json["database"], true);
}

/// By default only the container's own check (loopback, no proxy) gets the status: from elsewhere, or through a
/// reverse proxy on the same machine, the route answers 404 as if it did not exist. `HEALTH_PUBLIC=true` opens it.
#[tokio::test]
async fn health_is_local_only_unless_public() {
  let app = app().await;
  let remote = app
    .clone()
    .oneshot(health_from("203.0.113.9:40000", &[]))
    .await
    .unwrap();
  assert_eq!(remote.status(), StatusCode::NOT_FOUND, "remote caller");
  let docker_network = app
    .clone()
    .oneshot(health_from("172.18.0.3:40000", &[]))
    .await
    .unwrap();
  assert_eq!(
    docker_network.status(),
    StatusCode::NOT_FOUND,
    "another container"
  );
  let proxied = app
    .clone()
    .oneshot(health_from(
      "127.0.0.1:40000",
      &[("x-forwarded-for", "203.0.113.9")],
    ))
    .await
    .unwrap();
  assert_eq!(
    proxied.status(),
    StatusCode::NOT_FOUND,
    "through a local reverse proxy"
  );
  let no_address = app
    .clone()
    .oneshot(Request::get("/api/health").body(Body::empty()).unwrap())
    .await
    .unwrap();
  assert_eq!(
    no_address.status(),
    StatusCode::NOT_FOUND,
    "no connection address"
  );

  let public = app_with(true).await;
  for req in [
    health_from("203.0.113.9:40000", &[]),
    health_from("127.0.0.1:40000", &[("x-forwarded-for", "203.0.113.9")]),
  ] {
    assert_eq!(
      public.clone().oneshot(req).await.unwrap().status(),
      StatusCode::OK
    );
  }
}

#[tokio::test]
async fn unknown_route_returns_json_404() {
  let res = app()
    .await
    .oneshot(Request::get("/nope").body(Body::empty()).unwrap())
    .await
    .unwrap();
  assert_eq!(res.status(), StatusCode::NOT_FOUND);
}

//! Accept loop (`api::server`) on real TCP connections, and the response deadline (`REQUEST_TIMEOUT_SECS`).

use std::{net::SocketAddr, time::Duration};

use api::{config::Config, routes, seed, server, state::AppState};
use axum::{
  Router,
  body::Body,
  http::{Method, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use tokio::{
  io::{AsyncReadExt, AsyncWriteExt},
  net::{TcpListener, TcpStream},
  sync::oneshot,
  task::JoinHandle,
};
use tower::ServiceExt;

async fn app(tweak: impl FnOnce(&mut Config)) -> (Router, tempfile::TempDir) {
  let db = crate::db::migrated().await;
  assert!(seed::run(&db).await.unwrap());
  let storage = tempfile::tempdir().unwrap();
  let mut config = Config::for_tests(storage.path().to_path_buf());
  tweak(&mut config);
  (routes::router(AppState::new(db, config)), storage)
}

struct Running {
  addr: SocketAddr,
  stop: oneshot::Sender<()>,
  task: JoinHandle<()>,
  _storage: tempfile::TempDir,
}

async fn start(limits: server::Limits) -> Running {
  let (router, storage) = app(|_| {}).await;
  let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
  let addr = listener.local_addr().unwrap();
  let (stop, stopped) = oneshot::channel::<()>();
  let task = tokio::spawn(server::serve(listener, router, limits, None, async {
    let _ = stopped.await;
  }));
  Running {
    addr,
    stop,
    task,
    _storage: storage,
  }
}

fn limits(header_read_timeout: Duration, shutdown_grace: Duration) -> server::Limits {
  server::Limits {
    header_read_timeout,
    max_connections: 16,
    shutdown_grace,
  }
}

/// Reads until the server closes the connection (or `within` elapses: `None`).
async fn read_to_close(stream: &mut TcpStream, within: Duration) -> Option<String> {
  let mut buf = Vec::new();
  match tokio::time::timeout(within, stream.read_to_end(&mut buf)).await {
    Ok(_) => Some(String::from_utf8_lossy(&buf).into_owned()), // EOF or reset: closed
    Err(_) => None,
  }
}

#[tokio::test]
async fn a_complete_request_is_served() {
  let s = start(limits(Duration::from_secs(5), Duration::from_secs(1))).await;
  let mut c = TcpStream::connect(s.addr).await.unwrap();
  c.write_all(b"GET /api/health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
    .await
    .unwrap();
  let reply = read_to_close(&mut c, Duration::from_secs(5)).await.unwrap();
  assert!(reply.starts_with("HTTP/1.1 200"), "{reply}");
  assert!(
    reply
      .to_ascii_lowercase()
      .contains("x-content-type-options: nosniff")
  );
  let _ = s.stop.send(());
  s.task.await.unwrap();
}

#[tokio::test]
async fn slow_headers_are_cut_after_the_header_timeout() {
  // "Slowloris": the client starts its headers and never finishes them.
  let s = start(limits(Duration::from_millis(300), Duration::from_secs(1))).await;
  let mut c = TcpStream::connect(s.addr).await.unwrap();
  c.write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\nX-Slow: ")
    .await
    .unwrap();
  let start = std::time::Instant::now();
  let closed = read_to_close(&mut c, Duration::from_secs(5)).await;
  assert!(closed.is_some(), "the server closes the connection");
  assert!(
    start.elapsed() < Duration::from_secs(3),
    "{:?}",
    start.elapsed()
  );
  let _ = s.stop.send(());
  s.task.await.unwrap();
}

#[tokio::test]
async fn shutdown_does_not_wait_for_stuck_connections_beyond_the_grace_delay() {
  let s = start(limits(Duration::from_secs(60), Duration::from_millis(300))).await;
  let mut c = TcpStream::connect(s.addr).await.unwrap();
  c.write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\n")
    .await
    .unwrap();
  tokio::time::sleep(Duration::from_millis(100)).await;
  let _ = s.stop.send(());
  tokio::time::timeout(Duration::from_secs(3), s.task)
    .await
    .expect("the server stops within the grace delay")
    .unwrap();
}

#[tokio::test]
async fn a_request_not_answered_in_time_gets_408() {
  let (router, _storage) = app(|c| {
    c.request_timeout = Some(Duration::from_millis(300));
    c.upload_idle_timeout = Duration::from_millis(1500);
  })
  .await;
  // The JSON body never arrives: the login handler waits for it.
  let body = Body::from_stream(futures_util::stream::pending::<
    Result<Vec<u8>, std::io::Error>,
  >());
  let req = Request::builder()
    .method(Method::POST)
    .uri("/api/sessions")
    .header(header::CONTENT_TYPE, "application/json")
    .body(body)
    .unwrap();
  let start = std::time::Instant::now();
  let res = router.clone().oneshot(req).await.unwrap();
  assert_eq!(res.status(), StatusCode::REQUEST_TIMEOUT);
  assert!(start.elapsed() < Duration::from_secs(3));
  let bytes = res.into_body().collect().await.unwrap().to_bytes();
  assert!(String::from_utf8_lossy(&bytes).contains("\"request_timeout\""));

  // Uploads have their own rule: a stalled upload is cut by its idle limit (1.5 s), not by this deadline (300 ms).
  let login = router
    .clone()
    .oneshot(
      Request::post("/api/sessions")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
          serde_json::json!({"email": seed::ADMIN_EMAIL, "password": seed::ADMIN_PASSWORD})
            .to_string(),
        ))
        .unwrap(),
    )
    .await
    .unwrap();
  let cookie = login.headers()[header::SET_COOKIE]
    .to_str()
    .unwrap()
    .split(';')
    .next()
    .unwrap()
    .to_owned();
  let boundary = "b0undary";
  let mut head = format!(
    "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.jpg\"\r\n\r\n"
  )
  .into_bytes();
  head.push(0xFF);
  use futures_util::StreamExt;
  let body = Body::from_stream(
    futures_util::stream::iter([Ok::<_, std::io::Error>(head)])
      .chain(futures_util::stream::pending()),
  );
  let start = std::time::Instant::now();
  let res = router
    .oneshot(
      Request::post("/api/photos")
        .header(header::COOKIE, cookie)
        .header(
          header::CONTENT_TYPE,
          format!("multipart/form-data; boundary={boundary}"),
        )
        .body(body)
        .unwrap(),
    )
    .await
    .unwrap();
  assert_eq!(res.status(), StatusCode::REQUEST_TIMEOUT);
  assert!(
    start.elapsed() >= Duration::from_millis(1200),
    "cut by the upload idle limit, not by REQUEST_TIMEOUT_SECS: {:?}",
    start.elapsed()
  );
}

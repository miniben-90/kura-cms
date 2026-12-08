//! Native HTTPS (`api::tls`, docs/DEPLOY.md "HTTPS without a reverse proxy"): a real TLS connection with a
//! self-signed certificate, `Strict-Transport-Security` only over HTTPS, the handshake deadline, the redirect port.

use std::{sync::Arc, time::Duration};

use api::{config::Config, routes, seed, server, state::AppState, tls};
use axum::{
  Router,
  body::Body,
  http::{Request, StatusCode, header},
};
use rustls::pki_types::{CertificateDer, ServerName};
use tokio::{
  io::{AsyncReadExt, AsyncWriteExt},
  net::{TcpListener, TcpStream},
  sync::oneshot,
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

/// A self-signed certificate for `localhost`, written as PEM files; returns its DER for the client.
fn certificate(dir: &std::path::Path) -> (tls::TlsSource, CertificateDer<'static>) {
  let rcgen::CertifiedKey { cert, key_pair } =
    rcgen::generate_simple_self_signed(vec!["localhost".to_owned()]).unwrap();
  let (cert_path, key_path) = (dir.join("cert.pem"), dir.join("key.pem"));
  std::fs::write(&cert_path, cert.pem()).unwrap();
  std::fs::write(&key_path, key_pair.serialize_pem()).unwrap();
  (
    tls::TlsSource::Files {
      cert: cert_path,
      key: key_path,
    },
    cert.der().clone(),
  )
}

fn limits(header_read_timeout: Duration) -> server::Limits {
  server::Limits {
    header_read_timeout,
    max_connections: 16,
    shutdown_grace: Duration::from_secs(1),
  }
}

/// A TLS client trusting only `root`, offering HTTP/2 and HTTP/1.1 (as browsers do). On ring, like the server
/// (`api::tls::provider`: deprecated since rustls 0.23.48, see there).
#[allow(deprecated)]
fn client(root: CertificateDer<'static>) -> tokio_rustls::TlsConnector {
  let mut roots = rustls::RootCertStore::empty();
  roots.add(root).unwrap();
  let mut config =
    rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
      .with_safe_default_protocol_versions()
      .unwrap()
      .with_root_certificates(roots)
      .with_no_client_auth();
  config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
  tokio_rustls::TlsConnector::from(Arc::new(config))
}

#[tokio::test]
async fn https_serves_the_site_with_hsts() {
  let dir = tempfile::tempdir().unwrap();
  let (source, root) = certificate(dir.path());
  let (router, _storage) = app(|c| c.hsts = Some("max-age=31536000".into())).await;
  let acceptor = tls::start(&source).await.unwrap();
  let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
  let addr = listener.local_addr().unwrap();
  let (stop, stopped) = oneshot::channel::<()>();
  let task = tokio::spawn(server::serve(
    listener,
    router,
    limits(Duration::from_secs(5)),
    Some(acceptor),
    async {
      let _ = stopped.await;
    },
  ));

  let tcp = TcpStream::connect(addr).await.unwrap();
  let mut tls = client(root)
    .connect(ServerName::try_from("localhost").unwrap(), tcp)
    .await
    .expect("handshake with the self-signed certificate");
  assert_eq!(
    tls.get_ref().1.alpn_protocol(),
    Some(&b"http/1.1"[..]),
    "HTTP/1.1 only, never h2"
  );
  tls
    .write_all(b"GET /api/health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
    .await
    .unwrap();
  let mut buf = Vec::new();
  let _ = tls.read_to_end(&mut buf).await; // a close without close_notify is fine
  let text = String::from_utf8_lossy(&buf).to_lowercase();
  assert!(text.starts_with("http/1.1 200"), "{text}");
  assert!(
    text.contains("strict-transport-security: max-age=31536000"),
    "{text}"
  );

  // Plain HTTP on the HTTPS port: refused by the handshake, nothing served.
  let mut plain = TcpStream::connect(addr).await.unwrap();
  plain
    .write_all(b"GET /api/health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
    .await
    .unwrap();
  let mut buf = Vec::new();
  let _ = tokio::time::timeout(Duration::from_secs(5), plain.read_to_end(&mut buf)).await;
  assert!(!String::from_utf8_lossy(&buf).contains("200 OK"));

  let _ = stop.send(());
  task.await.unwrap();
}

#[tokio::test]
async fn a_stalled_tls_handshake_is_cut_after_the_header_timeout() {
  let dir = tempfile::tempdir().unwrap();
  let (source, _) = certificate(dir.path());
  let (router, _storage) = app(|_| {}).await;
  let acceptor = tls::start(&source).await.unwrap();
  let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
  let addr = listener.local_addr().unwrap();
  let (stop, stopped) = oneshot::channel::<()>();
  let task = tokio::spawn(server::serve(
    listener,
    router,
    limits(Duration::from_millis(500)),
    Some(acceptor),
    async {
      let _ = stopped.await;
    },
  ));
  // Connects and never says hello.
  let mut idle = TcpStream::connect(addr).await.unwrap();
  let mut buf = Vec::new();
  let closed = tokio::time::timeout(Duration::from_secs(5), idle.read_to_end(&mut buf)).await;
  assert!(
    closed.is_ok(),
    "the server must drop a connection that does not finish its handshake"
  );
  let _ = stop.send(());
  task.await.unwrap();
}

#[tokio::test]
async fn hsts_is_only_sent_over_https() {
  let get = |router: Router, proto: Option<&'static str>| async move {
    let mut req = Request::get("/robots.txt");
    if let Some(p) = proto {
      req = req.header("x-forwarded-proto", p);
    }
    let res = router
      .oneshot(req.body(Body::empty()).unwrap())
      .await
      .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    res
      .headers()
      .get(header::STRICT_TRANSPORT_SECURITY)
      .map(|v| v.to_str().unwrap().to_owned())
  };
  let hsts = |trust_proxy: bool| {
    move |c: &mut Config| {
      c.hsts = Some("max-age=600; includeSubDomains".into());
      c.trust_proxy = trust_proxy;
    }
  };
  // Plain HTTP, no proxy: never (browsers would ignore it, and it would not be true).
  let (router, _s1) = app(hsts(false)).await;
  assert_eq!(get(router.clone(), None).await, None);
  // A client claiming HTTPS is not trusted without TRUST_PROXY.
  assert_eq!(get(router, Some("https")).await, None);
  // Behind a trusted proxy that terminated HTTPS: sent.
  let (router, _s2) = app(hsts(true)).await;
  assert_eq!(
    get(router.clone(), Some("https")).await.as_deref(),
    Some("max-age=600; includeSubDomains")
  );
  assert_eq!(get(router, Some("http")).await, None);
  // Not configured: never.
  let (router, _s3) = app(|c| c.trust_proxy = true).await;
  assert_eq!(get(router, Some("https")).await, None);
}

#[tokio::test]
async fn the_redirect_port_sends_to_https() {
  let router = tls::redirect_router(tls::Redirect {
    public_url: None,
    https_port: 8443,
  });
  let res = router
    .oneshot(
      Request::post("/api/auth/login?x=1")
        .header(header::HOST, "photos.example.com:8080")
        .body(Body::empty())
        .unwrap(),
    )
    .await
    .unwrap();
  assert_eq!(
    res.status(),
    StatusCode::PERMANENT_REDIRECT,
    "308: the method and body are kept"
  );
  assert_eq!(
    res.headers()[header::LOCATION],
    "https://photos.example.com:8443/api/auth/login?x=1"
  );
}

#[tokio::test]
async fn broken_certificate_files_stop_the_startup() {
  let dir = tempfile::tempdir().unwrap();
  let (source, _) = certificate(dir.path());
  let tls::TlsSource::Files { cert, key } = source else {
    unreachable!()
  };
  // A key of another certificate.
  let other = rcgen::generate_simple_self_signed(vec!["localhost".to_owned()]).unwrap();
  std::fs::write(&key, other.key_pair.serialize_pem()).unwrap();
  let err = tls::start(&tls::TlsSource::Files {
    cert: cert.clone(),
    key: key.clone(),
  })
  .await
  .err()
  .unwrap();
  assert!(
    err.to_string().contains("do not form a usable pair"),
    "{err}"
  );
  let missing = tls::TlsSource::Files {
    cert: dir.path().join("nope.pem"),
    key,
  };
  let err = tls::start(&missing).await.err().unwrap();
  assert!(err.to_string().contains("TLS_CERT"), "{err}");
}

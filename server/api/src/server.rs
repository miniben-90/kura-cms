//! HTTP server: the accept loop (instead of `axum::serve`, which sets no timer on its connections, so hyper's
//! header timeout never applied and a client could keep connections open by sending its headers byte by byte).
//! HTTP/1.1 through hyper's own builder: `hyper_util`'s auto (HTTP/1 + HTTP/2) builder ignores `header_read_timeout`
//! (checked with hyper-util 0.1.21, see the `slow_headers_are_cut_after_the_header_timeout` test). Without TLS,
//! browsers only speak HTTP/1.1 anyway; a reverse proxy terminates HTTP/2. With native HTTPS (`tls.rs`), ALPN only
//! offers `http/1.1`, and the TLS handshake must also end within `header_read_timeout`.
//!
//! - `header_read_timeout` (`HEADER_READ_TIMEOUT_SECS`): the request headers must arrive in time;
//! - `max_connections` (`MAX_CONNECTIONS`): extra connections wait in the system backlog;
//! - shutdown: no new connection, open ones finish their request, at most `shutdown_grace` (`SHUTDOWN_GRACE_SECS`).
//!
//! Each request carries `ConnectInfo<SocketAddr>` (client address for login throttling, `auth::ClientIp`), and
//! [`Https`] when it came over native HTTPS.

use std::{future::Future, sync::Arc, time::Duration};

use axum::{Router, extract::ConnectInfo};
use hyper::server::conn::http1;
use hyper_util::{
  rt::{TokioIo, TokioTimer},
  server::graceful::GracefulShutdown,
  service::TowerToHyperService,
};
use tokio::{io::AsyncWriteExt, net::TcpListener, sync::Semaphore};
use tokio_rustls::LazyConfigAcceptor;
use tokio_util::either::Either;
use tower::ServiceExt;

use crate::config::Config;

/// Connection limits (from [`Config`]).
#[derive(Debug, Clone, Copy)]
pub struct Limits {
  pub header_read_timeout: Duration,
  pub max_connections: usize,
  pub shutdown_grace: Duration,
}

impl From<&Config> for Limits {
  fn from(c: &Config) -> Self {
    Self {
      header_read_timeout: c.header_read_timeout,
      max_connections: c.max_connections,
      shutdown_grace: c.shutdown_grace,
    }
  }
}

/// Request extension: the request came over native HTTPS (`Strict-Transport-Security`, `routes::hsts`).
#[derive(Debug, Clone, Copy)]
pub struct Https;

/// Serves `app` on `listener` until `shutdown` completes, over TLS if `tls` is given.
pub async fn serve(
  listener: TcpListener,
  app: Router,
  limits: Limits,
  tls: Option<crate::tls::Acceptor>,
  shutdown: impl Future<Output = ()>,
) {
  let permits = Arc::new(Semaphore::new(limits.max_connections.max(1)));
  let graceful = GracefulShutdown::new();
  let mut builder = http1::Builder::new();
  builder
    .timer(TokioTimer::new())
    .header_read_timeout(limits.header_read_timeout);
  tokio::pin!(shutdown);

  loop {
    let permit = tokio::select! {
      permit = permits.clone().acquire_owned() => match permit {
        Ok(p) => p,
        Err(_) => break, // never closed
      },
      () = &mut shutdown => break,
    };
    let (stream, peer) = tokio::select! {
      accepted = listener.accept() => match accepted {
        Ok(a) => a,
        Err(e) => {
          // Usually "too many open files": wait a little instead of spinning.
          tracing::warn!("accept failed: {e}");
          tokio::time::sleep(Duration::from_millis(100)).await;
          continue;
        }
      },
      () = &mut shutdown => break,
    };
    let _ = stream.set_nodelay(true);
    let https = tls.is_some();
    let service = app
      .clone()
      .map_request(move |mut req: axum::extract::Request<_>| {
        req.extensions_mut().insert(ConnectInfo(peer));
        if https {
          req.extensions_mut().insert(Https);
        }
        req
      });
    let service = TowerToHyperService::new(service);
    let watcher = graceful.watcher();
    let builder = builder.clone();
    let tls = tls.clone();
    let handshake_timeout = limits.header_read_timeout;
    tokio::spawn(async move {
      let io = match tls {
        None => Either::Left(stream),
        Some(tls) => match tokio::time::timeout(handshake_timeout, handshake(stream, &tls)).await {
          Ok(Ok(Some(stream))) => Either::Right(stream),
          Ok(Ok(None)) => return, // Let's Encrypt check answered
          Ok(Err(e)) => return tracing::debug!("TLS handshake with {peer}: {e}"),
          Err(_) => return tracing::debug!("TLS handshake with {peer}: not finished in time"),
        },
      };
      let conn = builder.serve_connection(TokioIo::new(io), service);
      if let Err(e) = watcher.watch(conn).await {
        tracing::debug!("connection {peer}: {e}");
      }
      drop(permit);
    });
  }

  drop(listener);
  drop(tls);
  tokio::select! {
    () = graceful.shutdown() => {}
    () = tokio::time::sleep(limits.shutdown_grace) => {
      tracing::warn!("shutdown: connections still open after {} s, closing them", limits.shutdown_grace.as_secs());
    }
  }
}

/// The TLS handshake; `None` when the connection was a Let's Encrypt TLS-ALPN-01 check (answered and closed).
async fn handshake(
  stream: tokio::net::TcpStream,
  tls: &crate::tls::Acceptor,
) -> std::io::Result<Option<tokio_rustls::server::TlsStream<tokio::net::TcpStream>>> {
  let start = LazyConfigAcceptor::new(rustls::server::Acceptor::default(), stream).await?;
  if let Some(challenge) = &tls.challenge
    && rustls_acme::is_tls_alpn_challenge(&start.client_hello())
  {
    let mut s = start.into_stream(challenge.clone()).await?;
    let _ = s.shutdown().await;
    return Ok(None);
  }
  Ok(Some(start.into_stream(tls.config.clone()).await?))
}

//! Native HTTPS, for a server exposed without a reverse proxy (docs/DEPLOY.md, "HTTPS without a reverse proxy").
//!
//! Two sources of certificates, chosen in [`crate::config::Config::tls`]:
//! - **files** (`TLS_CERT`, `TLS_KEY`, PEM): obtained elsewhere (certbot, a company CA…). Checked every
//!   [`RELOAD_EVERY`] and reloaded when they change, so a renewal needs no restart; a broken new pair is refused and the
//!   current one kept (logged).
//! - **Let's Encrypt** (`TLS_DOMAINS`): `rustls-acme` orders and renews the certificate itself through the TLS-ALPN-01
//!   challenge, answered on this same port, which must therefore be reachable as port 443 from the internet. The account
//!   and the certificates are cached in `TLS_ACME_CACHE` (default `<STORAGE_DIR>/tls`): a restart does not order again.
//!
//! The connections speak HTTP/1.1 only (ALPN `http/1.1`), like the plain listener (`server.rs`). The TLS handshake is
//! bounded by `HEADER_READ_TIMEOUT_SECS`. `HTTP_REDIRECT_PORT` adds a plain HTTP listener that only redirects to HTTPS
//! ([`redirect_router`]).

use std::{
  path::{Path, PathBuf},
  sync::{Arc, RwLock},
  time::{Duration, SystemTime},
};

use axum::{
  Router,
  extract::State,
  http::{HeaderMap, StatusCode, Uri, header},
  response::{IntoResponse, Response},
};
use rustls::{
  ServerConfig,
  crypto::CryptoProvider,
  pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject},
  server::{ClientHello, ResolvesServerCert},
  sign::CertifiedKey,
};

/// How often the certificate files are checked for a renewal.
pub const RELOAD_EVERY: Duration = Duration::from_secs(300);

/// Where the certificate comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TlsSource {
  /// `TLS_CERT` (the chain, leaf first) and `TLS_KEY` (PKCS#8, PKCS#1 or SEC1), PEM files.
  Files { cert: PathBuf, key: PathBuf },
  /// Let's Encrypt for `TLS_DOMAINS`.
  Acme {
    domains: Vec<String>,
    /// `TLS_ACME_EMAIL`: expiry warnings and account recovery (optional for Let's Encrypt).
    contact: Option<String>,
    /// `TLS_ACME_STAGING=true`: Let's Encrypt's test directory (untrusted certificates, generous rate limits).
    staging: bool,
    /// `TLS_ACME_CACHE`: account key and certificates.
    cache: PathBuf,
  },
}

/// What the accept loop needs: the configuration of normal connections, and that of the ACME challenge if any.
#[derive(Clone)]
pub struct Acceptor {
  pub config: Arc<ServerConfig>,
  pub challenge: Option<Arc<ServerConfig>>,
}

/// rustls on ring. Deprecated since rustls 0.23.48 because ring has no post-quantum key exchange (rustls' answer is
/// the aws-lc-rs provider: a C build and other licenses, not decided yet). Still supported and secure otherwise.
#[allow(deprecated)]
fn provider() -> Arc<CryptoProvider> {
  Arc::new(rustls::crypto::ring::default_provider())
}

fn server_config(resolver: Arc<dyn ResolvesServerCert>) -> anyhow::Result<Arc<ServerConfig>> {
  let mut config = ServerConfig::builder_with_provider(provider())
    .with_safe_default_protocol_versions()?
    .with_no_client_auth()
    .with_cert_resolver(resolver);
  // The connections are served by hyper's HTTP/1 builder (server.rs): never negotiate HTTP/2.
  config.alpn_protocols = vec![b"http/1.1".to_vec()];
  Ok(Arc::new(config))
}

/// Builds the acceptor and starts what keeps the certificate current (file watcher, ACME task). Fails at startup on a
/// missing or broken certificate file: better than a server nobody can reach.
pub async fn start(source: &TlsSource) -> anyhow::Result<Acceptor> {
  match source {
    TlsSource::Files { cert, key } => {
      let resolver = Arc::new(FileResolver::load(cert, key)?);
      let watched = resolver.clone();
      tokio::spawn(async move {
        loop {
          tokio::time::sleep(RELOAD_EVERY).await;
          watched.reload_if_changed();
        }
      });
      Ok(Acceptor {
        config: server_config(resolver)?,
        challenge: None,
      })
    }
    TlsSource::Acme {
      domains,
      contact,
      staging,
      cache,
    } => {
      use futures_util::StreamExt;
      std::fs::create_dir_all(cache).map_err(|e| {
        anyhow::anyhow!(
          "TLS_ACME_CACHE ({}) cannot be created: {e}",
          cache.display()
        )
      })?;
      let mut state = rustls_acme::AcmeConfig::new_with_provider(domains, provider())
        .contact(contact.iter().map(|c| format!("mailto:{c}")))
        .cache(rustls_acme::caches::DirCache::new(cache.clone()))
        .directory_lets_encrypt(!staging)
        .state();
      let challenge = state.challenge_rustls_config_with_provider(provider());
      let config = server_config(state.resolver())?;
      let names = domains.join(", ");
      tokio::spawn(async move {
        while let Some(event) = state.next().await {
          match event {
            Ok(ok) => tracing::info!(domains = %names, "Let's Encrypt: {ok:?}"),
            Err(err) => tracing::warn!(domains = %names, "Let's Encrypt: {err:?}"),
          }
        }
      });
      Ok(Acceptor {
        config,
        challenge: Some(challenge),
      })
    }
  }
}

/// The certificate of `TLS_CERT` / `TLS_KEY`, swapped when the files change.
#[derive(Debug)]
struct FileResolver {
  cert: PathBuf,
  key: PathBuf,
  current: RwLock<(Arc<CertifiedKey>, Option<SystemTime>)>,
}

fn modified(cert: &Path, key: &Path) -> Option<SystemTime> {
  let m = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
  m(cert).max(m(key))
}

/// Reads a certificate chain and its private key, and checks they belong together.
pub fn load_pair(cert: &Path, key: &Path) -> anyhow::Result<Arc<CertifiedKey>> {
  let chain = CertificateDer::pem_file_iter(cert)
    .and_then(|it| it.collect::<Result<Vec<_>, _>>())
    .map_err(|e| anyhow::anyhow!("TLS_CERT ({}): {e}", cert.display()))?;
  if chain.is_empty() {
    anyhow::bail!("TLS_CERT ({}) contains no certificate", cert.display());
  }
  let private = PrivateKeyDer::from_pem_file(key)
    .map_err(|e| anyhow::anyhow!("TLS_KEY ({}): {e}", key.display()))?;
  CertifiedKey::from_der(chain, private, &provider())
    .map(Arc::new)
    .map_err(|e| anyhow::anyhow!("TLS_CERT and TLS_KEY do not form a usable pair: {e}"))
}

impl FileResolver {
  fn load(cert: &Path, key: &Path) -> anyhow::Result<Self> {
    let pair = load_pair(cert, key)?;
    Ok(Self {
      cert: cert.to_owned(),
      key: key.to_owned(),
      current: RwLock::new((pair, modified(cert, key))),
    })
  }

  /// Reloads the pair if a file changed; a pair that does not load is ignored (the current one stays).
  fn reload_if_changed(&self) -> bool {
    let stamp = modified(&self.cert, &self.key);
    if stamp == self.current.read().map(|c| c.1).unwrap_or(None) {
      return false;
    }
    match load_pair(&self.cert, &self.key) {
      Ok(pair) => {
        if let Ok(mut current) = self.current.write() {
          *current = (pair, stamp);
        }
        tracing::info!(cert = %self.cert.display(), "TLS certificate reloaded");
        true
      }
      Err(e) => {
        // Usually caught between the writes of the certificate and of the key: retried at the next check.
        tracing::warn!(
          "TLS certificate files changed but not reloaded, the current certificate stays: {e}"
        );
        false
      }
    }
  }
}

impl ResolvesServerCert for FileResolver {
  fn resolve(&self, _: ClientHello<'_>) -> Option<Arc<CertifiedKey>> {
    self.current.read().ok().map(|c| c.0.clone())
  }
}

/// Where `HTTP_REDIRECT_PORT` sends a request: `PUBLIC_URL` if set (its origin), otherwise the requested host on the
/// HTTPS port (`https_port`, omitted when 443), with the same path and query.
#[derive(Debug, Clone)]
pub struct Redirect {
  pub public_url: Option<String>,
  pub https_port: u16,
}

impl Redirect {
  pub fn location(&self, headers: &HeaderMap, uri: &Uri) -> Option<String> {
    let path = uri.path_and_query().map_or("/", |p| p.as_str());
    if let Some(url) = &self.public_url {
      let origin = url.splitn(4, '/').take(3).collect::<Vec<_>>().join("/");
      return Some(format!("{origin}{path}"));
    }
    let host = headers.get(header::HOST)?.to_str().ok()?.trim();
    // The host without its port (an IPv6 literal keeps its brackets).
    let name = match host.rfind(':') {
      Some(i) if !host[i..].contains(']') => &host[..i],
      _ => host,
    };
    let valid = !name.is_empty()
      && name
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'[' | b']' | b':'));
    if !valid {
      return None;
    }
    Some(match self.https_port {
      443 => format!("https://{name}{path}"),
      port => format!("https://{name}:{port}{path}"),
    })
  }
}

/// The application of `HTTP_REDIRECT_PORT`: every request is redirected to HTTPS (308 keeps the method and body).
pub fn redirect_router(redirect: Redirect) -> Router {
  async fn to_https(State(r): State<Redirect>, headers: HeaderMap, uri: Uri) -> Response {
    match r.location(&headers, &uri) {
      Some(location) => (
        StatusCode::PERMANENT_REDIRECT,
        [(header::LOCATION, location)],
      )
        .into_response(),
      None => (StatusCode::BAD_REQUEST, "HTTPS only").into_response(),
    }
  }
  Router::new().fallback(to_https).with_state(redirect)
}

#[cfg(test)]
mod tests {
  use super::*;

  fn headers(host: &str) -> HeaderMap {
    let mut h = HeaderMap::new();
    h.insert(header::HOST, host.parse().unwrap());
    h
  }

  #[test]
  fn redirects_keep_the_path_and_change_the_port() {
    let r = Redirect {
      public_url: None,
      https_port: 443,
    };
    let uri: Uri = "/albums/x?page=2".parse().unwrap();
    assert_eq!(
      r.location(&headers("photos.example.com"), &uri).as_deref(),
      Some("https://photos.example.com/albums/x?page=2")
    );
    assert_eq!(
      r.location(&headers("photos.example.com:80"), &uri)
        .as_deref(),
      Some("https://photos.example.com/albums/x?page=2")
    );
    let r = Redirect {
      public_url: None,
      https_port: 8443,
    };
    assert_eq!(
      r.location(&headers("[::1]:8080"), &"/".parse().unwrap())
        .as_deref(),
      Some("https://[::1]:8443/")
    );
    assert_eq!(r.location(&headers("evil\"host"), &uri), None);
    assert_eq!(r.location(&HeaderMap::new(), &uri), None);
  }

  #[test]
  fn renewed_files_are_reloaded_and_broken_ones_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let (cert, key) = (dir.path().join("cert.pem"), dir.path().join("key.pem"));
    let write = |stamp: u64| {
      let pair = rcgen::generate_simple_self_signed(vec!["localhost".to_owned()]).unwrap();
      std::fs::write(&cert, pair.cert.pem()).unwrap();
      std::fs::write(&key, pair.key_pair.serialize_pem()).unwrap();
      touch(&cert, stamp);
      touch(&key, stamp);
      pair.cert.der().clone()
    };
    fn touch(path: &Path, stamp: u64) {
      let time = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000 + stamp);
      std::fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(time)
        .unwrap();
    }
    let served = |r: &FileResolver| r.current.read().unwrap().0.cert[0].clone();

    let first = write(0);
    let resolver = FileResolver::load(&cert, &key).unwrap();
    assert_eq!(served(&resolver), first);
    assert!(
      !resolver.reload_if_changed(),
      "unchanged files: nothing to do"
    );

    let renewed = write(10);
    assert!(resolver.reload_if_changed());
    assert_eq!(served(&resolver), renewed);

    // Caught half-written (the key of another certificate): the renewed pair stays.
    let other = rcgen::generate_simple_self_signed(vec!["localhost".to_owned()]).unwrap();
    std::fs::write(&key, other.key_pair.serialize_pem()).unwrap();
    touch(&key, 20);
    assert!(!resolver.reload_if_changed());
    assert_eq!(served(&resolver), renewed);
  }

  #[test]
  fn public_url_wins_over_the_host_header() {
    let r = Redirect {
      public_url: Some("https://photos.example.com/base".into()),
      https_port: 8443,
    };
    assert_eq!(
      r.location(&headers("other.example"), &"/a?b=1".parse().unwrap())
        .as_deref(),
      Some("https://photos.example.com/a?b=1")
    );
  }
}

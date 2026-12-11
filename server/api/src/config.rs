use std::{env, net::SocketAddr, path::PathBuf, time::Duration};

/// Configuration read from the environment (and from `.env` in development).
#[derive(Debug, Clone)]
pub struct Config {
  pub database_url: String,
  pub addr: SocketAddr,
  /// Storage root: originals, image caches, etc.
  pub storage_dir: PathBuf,
  /// Origin allowed for CORS (e.g. the Vite server in dev). `None` = no CORS.
  pub cors_origin: Option<String>,
  /// Session lifetime, in days.
  pub session_ttl_days: i64,
  /// Maximum size of an uploaded file, in bytes (`MAX_UPLOAD_MB`, default 256).
  pub max_upload_bytes: u64,
  /// Number of concurrent image jobs (`MEDIA_CONCURRENCY`, default: [`default_media_concurrency`], from the cores and
  /// the memory).
  pub media_concurrency: usize,
  /// Longest wait of a visitor's request for an image job before a 503 (`MEDIA_QUEUE_TIMEOUT_SECS`, default 30).
  pub media_queue_timeout: Duration,
  /// Visitor requests allowed to wait for an image job; more are answered 503 at once (`MEDIA_QUEUE_MAX`, default 64).
  pub media_queue_max: usize,
  /// Size of the database connection pool (`DB_MAX_CONNECTIONS`, default 10).
  pub db_max_connections: u32,
  /// Longest wait for a free database connection (`DB_ACQUIRE_TIMEOUT_SECS`, default 10).
  pub db_acquire_timeout: Duration,
  /// PostgreSQL `statement_timeout` of the server's connections (`DB_STATEMENT_TIMEOUT_SECS`, default 30; 0 = none).
  /// Migrations run without it.
  pub db_statement_timeout: Option<Duration>,
  /// Maximum size of a decoded image, in megapixels (`MAX_IMAGE_MEGAPIXELS`, default 200).
  pub max_megapixels: u32,
  /// Themes folder (`THEMES_DIR`, default `./themes`; `/themes` in the Docker image, a volume of its own, apart from
  /// `STORAGE_DIR`): `default`, the administration pages and the themes installed from the administration. The
  /// `default` theme must be there.
  pub themes_dir: PathBuf,
  /// Themes shipped with the server (`BUNDLED_THEMES_DIR`, set by the Docker image: `/app/themes`), copied into
  /// `themes_dir` at startup so that a new image updates them. Unset: `themes_dir` already holds them (from source).
  pub bundled_themes_dir: Option<PathBuf>,
  /// Themes can be installed from the administration (`THEME_INSTALL`, default true; docs/THEMES.md, "Installing a
  /// theme").
  pub theme_install: bool,
  /// Reloads templates on every request (`THEME_RELOAD=true`, to develop a theme).
  pub theme_reload: bool,
  /// Public URL of the site (`PUBLIC_URL`, e.g. `https://photos.example.com`): canonical links, sitemap, feed.
  /// Otherwise derived from the request headers.
  pub public_url: Option<String>,
  /// Lifetime of a cached page, in seconds (`PAGE_CACHE_TTL_SECS`, default 300; 0 = cache disabled).
  pub page_cache_ttl_secs: u64,
  /// Maximum memory of the page cache, in MB (`PAGE_CACHE_MAX_MB`, default 16: pages are kept compressed).
  pub page_cache_max_mb: u64,
  /// Trusts `X-Forwarded-For` for the client address (`TRUST_PROXY=true`, only behind a trusted reverse
  /// proxy: otherwise anyone could spoof their address and bypass login throttling).
  pub trust_proxy: bool,
  /// `/api/health` answers anyone (`HEALTH_PUBLIC=true`: an external monitor, an installation without a container). By
  /// default only a local caller (loopback, not through a reverse proxy: the container's own health check) gets it.
  pub health_public: bool,
  /// Folder of the built administration application (`ADMIN_DIR`, default `../backoffice/dist`). Missing: fallback console.
  pub admin_dir: PathBuf,
  /// Adds the `Secure` attribute to the session cookie (enable behind HTTPS; on by default with native HTTPS).
  pub cookie_secure: bool,
  /// Native HTTPS (`TLS_CERT` + `TLS_KEY`, or `TLS_DOMAINS` for Let's Encrypt): for a server exposed without a reverse
  /// proxy (`tls.rs`, docs/DEPLOY.md). `None`: plain HTTP, HTTPS is the reverse proxy's job.
  pub tls: Option<crate::tls::TlsSource>,
  /// Plain HTTP port that only redirects to HTTPS (`HTTP_REDIRECT_PORT`, e.g. 80; needs native HTTPS).
  pub http_redirect_port: Option<u16>,
  /// Value of the `Strict-Transport-Security` header (`HSTS_MAX_AGE` in seconds, 0 or unset = none;
  /// `HSTS_INCLUDE_SUBDOMAINS=true`). Only sent on HTTPS responses: native HTTPS, or `X-Forwarded-Proto: https` behind
  /// a trusted proxy (`TRUST_PROXY`); browsers ignore it over plain HTTP anyway.
  pub hsts: Option<String>,
  /// Where the source code of the running version can be obtained (`SOURCE_URL`, e.g. the Git repository): shown in the
  /// administration, as the AGPL (section 13) asks when the software is used over a network.
  pub source_url: Option<String>,
  /// Fuel of one theme page rendering (`THEME_FUEL`, default [`crate::theme::DEFAULT_FUEL`]).
  pub theme_fuel: u64,
  /// Time to produce a response (`REQUEST_TIMEOUT_SECS`, default 30; 0 = none). Uploads and `/media` are exempt.
  pub request_timeout: Option<Duration>,
  /// An upload that sends nothing for this long is aborted (`UPLOAD_IDLE_TIMEOUT_SECS`, default 60).
  pub upload_idle_timeout: Duration,
  /// Longest upload, however active (`UPLOAD_MAX_SECS`, default 1800).
  pub upload_max_duration: Duration,
  /// Time for a client to send its request headers (`HEADER_READ_TIMEOUT_SECS`, default 30): slow clients
  /// ("slowloris") are disconnected.
  pub header_read_timeout: Duration,
  /// Simultaneous connections (`MAX_CONNECTIONS`, default 1024); extra ones wait to be accepted.
  pub max_connections: usize,
  /// On shutdown, time left to open connections to finish (`SHUTDOWN_GRACE_SECS`, default 30).
  pub shutdown_grace: Duration,
}

impl Config {
  pub fn from_env() -> anyhow::Result<Self> {
    if dotenvy::dotenv().is_err() {
      tracing::warn!("no .env file found");
    }
    let database_url = env::var("DATABASE_URL")
      .map_err(|_| anyhow::anyhow!("DATABASE_URL is not set (see .env.example)"))?;
    let host = env::var("HOST").unwrap_or_else(|_| "127.0.0.1".into());
    let port = env::var("PORT").unwrap_or_else(|_| "8080".into());
    let addr = format!("{host}:{port}")
      .parse()
      .map_err(|e| anyhow::anyhow!("invalid HOST/PORT ({host}:{port}): {e}"))?;
    let storage_dir: PathBuf = env::var("STORAGE_DIR")
      .unwrap_or_else(|_| "./storage".into())
      .into();
    let cors_origin = env::var("CORS_ORIGIN").ok().filter(|v| !v.is_empty());

    let session_ttl_days = match env::var("SESSION_TTL_DAYS") {
      Ok(v) => v
        .parse::<i64>()
        .ok()
        .filter(|d| *d > 0)
        .ok_or_else(|| anyhow::anyhow!("SESSION_TTL_DAYS must be a positive integer"))?,
      Err(_) => 14,
    };
    let tls = tls_from_env(&storage_dir)?;
    // Unset: on with native HTTPS (the cookie then never travels in clear).
    let cookie_secure = match env::var("COOKIE_SECURE").ok().as_deref() {
      Some(v) => matches!(v, "1" | "true" | "TRUE" | "yes"),
      None => tls.is_some(),
    };
    let http_redirect_port = match env::var("HTTP_REDIRECT_PORT")
      .ok()
      .filter(|v| !v.trim().is_empty())
    {
      None => None,
      Some(v) => {
        let port = v
          .trim()
          .parse::<u16>()
          .ok()
          .filter(|p| *p > 0)
          .ok_or_else(|| anyhow::anyhow!("HTTP_REDIRECT_PORT must be a port number"))?;
        if tls.is_none() {
          anyhow::bail!(
            "HTTP_REDIRECT_PORT needs native HTTPS (TLS_CERT and TLS_KEY, or TLS_DOMAINS): it redirects to it"
          );
        }
        Some(port)
      }
    };
    let hsts = match env_secs("HSTS_MAX_AGE", 0)? {
      0 => None,
      age => Some(if env_flag("HSTS_INCLUDE_SUBDOMAINS") {
        format!("max-age={age}; includeSubDomains")
      } else {
        format!("max-age={age}")
      }),
    };

    let max_upload_bytes = env_positive::<u64>("MAX_UPLOAD_MB", 256)? * 1024 * 1024;
    let media_concurrency = env_positive::<usize>(
      "MEDIA_CONCURRENCY",
      default_media_concurrency(
        std::thread::available_parallelism().map_or(2, |n| n.get()),
        memory_limit(),
      ),
    )?;
    let media_queue_timeout = Duration::from_secs(env_positive("MEDIA_QUEUE_TIMEOUT_SECS", 30)?);
    let media_queue_max = env_positive::<usize>("MEDIA_QUEUE_MAX", 64)?;
    let db_max_connections = env_positive::<u32>("DB_MAX_CONNECTIONS", 10)?;
    let db_acquire_timeout = Duration::from_secs(env_positive("DB_ACQUIRE_TIMEOUT_SECS", 10)?);
    let db_statement_timeout = match env_secs("DB_STATEMENT_TIMEOUT_SECS", 30)? {
      0 => None,
      n => Some(Duration::from_secs(n)),
    };
    let max_megapixels = env_positive::<u32>("MAX_IMAGE_MEGAPIXELS", 200)?;

    let themes_dir = env::var("THEMES_DIR")
      .unwrap_or_else(|_| "./themes".into())
      .into();
    let bundled_themes_dir = env::var("BUNDLED_THEMES_DIR")
      .ok()
      .filter(|v| !v.trim().is_empty())
      .map(PathBuf::from);
    let theme_install = !matches!(
      env::var("THEME_INSTALL").ok().as_deref(),
      Some("0" | "false" | "FALSE" | "no")
    );
    let theme_reload = matches!(
      env::var("THEME_RELOAD").ok().as_deref(),
      Some("1" | "true" | "TRUE" | "yes")
    );
    let public_url = env::var("PUBLIC_URL")
      .ok()
      .map(|u| u.trim().trim_end_matches('/').to_owned())
      .filter(|u| !u.is_empty());

    let page_cache_ttl_secs = match env::var("PAGE_CACHE_TTL_SECS") {
      Ok(v) => v.parse::<u64>().map_err(|_| {
        anyhow::anyhow!("PAGE_CACHE_TTL_SECS must be an integer (0 disables the cache)")
      })?,
      Err(_) => 300,
    };
    let page_cache_max_mb = env_positive::<u64>("PAGE_CACHE_MAX_MB", 16)?;

    let source_url = env::var("SOURCE_URL")
      .ok()
      .map(|u| u.trim().to_owned())
      .filter(|u| !u.is_empty());
    if let Some(u) = &source_url
      && !(u.starts_with("https://") || u.starts_with("http://"))
    {
      anyhow::bail!("SOURCE_URL must be an http(s) URL");
    }

    let trust_proxy = matches!(
      env::var("TRUST_PROXY").ok().as_deref(),
      Some("1" | "true" | "TRUE" | "yes")
    );

    let health_public = matches!(
      env::var("HEALTH_PUBLIC").ok().as_deref(),
      Some("1" | "true" | "TRUE" | "yes")
    );

    let theme_fuel = env_positive::<u64>("THEME_FUEL", crate::theme::DEFAULT_FUEL)?;
    let request_timeout = match env_secs("REQUEST_TIMEOUT_SECS", 30)? {
      0 => None,
      n => Some(Duration::from_secs(n)),
    };
    let upload_idle_timeout = Duration::from_secs(env_positive("UPLOAD_IDLE_TIMEOUT_SECS", 60)?);
    let upload_max_duration = Duration::from_secs(env_positive("UPLOAD_MAX_SECS", 1800)?);
    let header_read_timeout = Duration::from_secs(env_positive("HEADER_READ_TIMEOUT_SECS", 30)?);
    let max_connections = env_positive::<usize>("MAX_CONNECTIONS", 1024)?;
    let shutdown_grace = Duration::from_secs(env_secs("SHUTDOWN_GRACE_SECS", 30)?);

    let admin_dir = env::var("ADMIN_DIR")
      .unwrap_or_else(|_| "../backoffice/dist".into())
      .into();

    Ok(Self {
      database_url,
      addr,
      storage_dir,
      cors_origin,
      session_ttl_days,
      cookie_secure,
      tls,
      http_redirect_port,
      hsts,
      source_url,
      max_upload_bytes,
      media_concurrency,
      media_queue_timeout,
      media_queue_max,
      db_max_connections,
      db_acquire_timeout,
      db_statement_timeout,
      max_megapixels,
      themes_dir,
      bundled_themes_dir,
      theme_install,
      theme_reload,
      public_url,
      page_cache_ttl_secs,
      page_cache_max_mb,
      trust_proxy,
      health_public,
      admin_dir,
      theme_fuel,
      request_timeout,
      upload_idle_timeout,
      upload_max_duration,
      header_read_timeout,
      max_connections,
      shutdown_grace,
    })
  }

  /// Minimal configuration for tests (in-memory database, storage in `storage_dir`).
  #[doc(hidden)]
  pub fn for_tests(storage_dir: PathBuf) -> Self {
    Self {
      database_url: "sqlite::memory:".into(),
      addr: SocketAddr::from(([127, 0, 0, 1], 0)),
      storage_dir,
      cors_origin: None,
      session_ttl_days: 14,
      cookie_secure: false,
      tls: None,
      http_redirect_port: None,
      hsts: None,
      source_url: None,
      max_upload_bytes: 16 * 1024 * 1024,
      media_concurrency: 2,
      media_queue_timeout: Duration::from_secs(30),
      media_queue_max: 64,
      db_max_connections: 4,
      db_acquire_timeout: Duration::from_secs(10),
      db_statement_timeout: Some(Duration::from_secs(30)),
      max_megapixels: 200,
      themes_dir: PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../themes")),
      bundled_themes_dir: None,
      // Disabled unless a test gives it a themes folder of its own (never write into the repository).
      theme_install: false,
      theme_reload: false,
      public_url: Some("https://photos.example.fr".into()),
      // Disabled by default in tests: many of them modify the database directly (without going through the API).
      page_cache_ttl_secs: 0,
      page_cache_max_mb: 8,
      trust_proxy: false,
      health_public: false,
      admin_dir: PathBuf::from("/nonexistent-admin-dir"),
      theme_fuel: crate::theme::DEFAULT_FUEL,
      request_timeout: Some(Duration::from_secs(30)),
      upload_idle_timeout: Duration::from_secs(60),
      upload_max_duration: Duration::from_secs(1800),
      header_read_timeout: Duration::from_secs(30),
      max_connections: 64,
      shutdown_grace: Duration::from_secs(5),
    }
  }
}

/// Number of seconds (0 allowed), with a default value.
/// `1`, `true`, `TRUE`, `yes`: on; anything else or unset: off.
fn env_flag(name: &str) -> bool {
  matches!(
    env::var(name).ok().as_deref(),
    Some("1" | "true" | "TRUE" | "yes")
  )
}

/// Native HTTPS from `TLS_CERT` + `TLS_KEY` or `TLS_DOMAINS` (+ `TLS_ACME_EMAIL`, `TLS_ACME_STAGING`, `TLS_ACME_CACHE`).
fn tls_from_env(storage_dir: &std::path::Path) -> anyhow::Result<Option<crate::tls::TlsSource>> {
  let var = |name: &str| {
    env::var(name)
      .ok()
      .map(|v| v.trim().to_owned())
      .filter(|v| !v.is_empty())
  };
  tls_source(
    var("TLS_CERT"),
    var("TLS_KEY"),
    var("TLS_DOMAINS"),
    var("TLS_ACME_EMAIL"),
    env_flag("TLS_ACME_STAGING"),
    var("TLS_ACME_CACHE").map_or_else(|| storage_dir.join("tls"), PathBuf::from),
  )
}

fn tls_source(
  cert: Option<String>,
  key: Option<String>,
  domains: Option<String>,
  contact: Option<String>,
  staging: bool,
  cache: PathBuf,
) -> anyhow::Result<Option<crate::tls::TlsSource>> {
  use crate::tls::TlsSource;
  match (cert, key, domains) {
    (None, None, None) => Ok(None),
    (Some(_), Some(_), Some(_)) => {
      anyhow::bail!(
        "set either TLS_CERT and TLS_KEY (certificate files) or TLS_DOMAINS (Let's Encrypt), not both"
      )
    }
    (Some(cert), Some(key), None) => Ok(Some(TlsSource::Files {
      cert: cert.into(),
      key: key.into(),
    })),
    (Some(_), None, _) | (None, Some(_), _) => anyhow::bail!("TLS_CERT and TLS_KEY go together"),
    (None, None, Some(list)) => {
      let domains: Vec<String> = list
        .split(',')
        .map(|d| d.trim().trim_end_matches('.').to_ascii_lowercase())
        .filter(|d| !d.is_empty())
        .collect();
      // Public DNS names only: Let's Encrypt issues no certificate for an IP address, `localhost` or a wildcard
      // (the latter needs a DNS challenge).
      let valid = |d: &str| {
        d.contains('.')
          && d.len() <= 253
          && d.split('.').all(|l| {
            !l.is_empty()
              && l.len() <= 63
              && !l.starts_with('-')
              && !l.ends_with('-')
              && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
          })
          && !d
            .rsplit('.')
            .next()
            .is_some_and(|tld| tld.bytes().all(|b| b.is_ascii_digit()))
      };
      if domains.is_empty() {
        anyhow::bail!("TLS_DOMAINS is empty");
      }
      if let Some(bad) = domains.iter().find(|d| !valid(d)) {
        anyhow::bail!(
          "TLS_DOMAINS: \"{bad}\" is not a public domain name (no IP address, wildcard nor localhost)"
        );
      }
      if let Some(c) = &contact
        && (!c.contains('@') || c.contains([' ', ',', '/']))
      {
        anyhow::bail!("TLS_ACME_EMAIL must be an email address");
      }
      Ok(Some(TlsSource::Acme {
        domains,
        contact,
        staging,
        cache,
      }))
    }
  }
}

fn env_secs(name: &str, default: u64) -> anyhow::Result<u64> {
  match env::var(name) {
    Ok(v) => v
      .trim()
      .parse::<u64>()
      .map_err(|_| anyhow::anyhow!("{name} must be a number of seconds (0 or more)")),
    Err(_) => Ok(default),
  }
}

/// Strictly positive numeric environment variable, with a default value.
fn env_positive<T>(name: &str, default: T) -> anyhow::Result<T>
where
  T: std::str::FromStr + PartialOrd + Default + Copy,
{
  match env::var(name) {
    Ok(v) => v
      .parse::<T>()
      .ok()
      .filter(|n| *n > T::default())
      .ok_or_else(|| anyhow::anyhow!("{name} must be a positive integer")),
    Err(_) => Ok(default),
  }
}

/// Memory an image job typically needs: a 24 to 45 MP photo decoded, plus the resizing buffers. Larger images
/// (up to `MAX_IMAGE_MEGAPIXELS`) take more; the default leaves room for that.
const MEDIA_JOB_BYTES: u64 = 512 * 1024 * 1024;

/// Default `MEDIA_CONCURRENCY`: one job per core, but no more jobs than half of the memory can hold
/// ([`MEDIA_JOB_BYTES`] each): 1 with 1 GB, 2 with 2 GB, 4 with 4 GB. A machine with many cores and little memory
/// (a small ARM board, a container with a memory limit) was otherwise killed for lack of memory. At least 1.
pub fn default_media_concurrency(cores: usize, memory_bytes: Option<u64>) -> usize {
  let by_memory = memory_bytes.map_or(usize::MAX, |m| {
    usize::try_from(m / 2 / MEDIA_JOB_BYTES).unwrap_or(usize::MAX)
  });
  cores.min(by_memory).max(1)
}

/// Memory available to this process: the container limit (cgroup v2, then v1) if there is one, otherwise the
/// machine's memory (`/proc/meminfo`). `None` elsewhere than on Linux (Windows, macOS development).
pub fn memory_limit() -> Option<u64> {
  let read = |path: &str| std::fs::read_to_string(path).ok();
  // "max" (v2) or a huge number (v1) when the container has no limit.
  let cgroup = read("/sys/fs/cgroup/memory.max")
    .or_else(|| read("/sys/fs/cgroup/memory/memory.limit_in_bytes"))
    .and_then(|v| v.trim().parse::<u64>().ok())
    .filter(|&b| b < 1 << 60);
  let total = read("/proc/meminfo").and_then(|info| parse_mem_total(&info));
  match (cgroup, total) {
    (Some(c), Some(t)) => Some(c.min(t)),
    (c, t) => c.or(t),
  }
}

/// `MemTotal` of `/proc/meminfo`, in bytes.
fn parse_mem_total(meminfo: &str) -> Option<u64> {
  let line = meminfo.lines().find(|l| l.starts_with("MemTotal:"))?;
  let kib: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
  kib.checked_mul(1024)
}

#[cfg(test)]
mod tests {
  use super::*;

  const GIB: u64 = 1024 * 1024 * 1024;

  #[test]
  fn tls_sources_are_exclusive_and_checked() {
    use crate::tls::TlsSource;
    let s = |c: Option<&str>, k: Option<&str>, d: Option<&str>, e: Option<&str>| {
      tls_source(
        c.map(Into::into),
        k.map(Into::into),
        d.map(Into::into),
        e.map(Into::into),
        false,
        "/c".into(),
      )
    };
    assert_eq!(s(None, None, None, None).unwrap(), None);
    assert_eq!(
      s(Some("a.pem"), Some("k.pem"), None, None).unwrap(),
      Some(TlsSource::Files {
        cert: "a.pem".into(),
        key: "k.pem".into()
      })
    );
    assert!(s(Some("a.pem"), None, None, None).is_err());
    assert!(s(None, Some("k.pem"), None, None).is_err());
    assert!(s(Some("a.pem"), Some("k.pem"), Some("x.example"), None).is_err());
    assert_eq!(
      s(
        None,
        None,
        Some(" Photos.Example.com., www.photos.example.com "),
        Some("me@example.com")
      )
      .unwrap(),
      Some(TlsSource::Acme {
        domains: vec!["photos.example.com".into(), "www.photos.example.com".into()],
        contact: Some("me@example.com".into()),
        staging: false,
        cache: "/c".into(),
      })
    );
    for bad in [
      "localhost",
      "192.168.1.10",
      "*.example.com",
      "-a.example.com",
      ",",
    ] {
      assert!(s(None, None, Some(bad), None).is_err(), "{bad}");
    }
    assert!(s(None, None, Some("x.example.com"), Some("not an email")).is_err());
  }

  #[test]
  fn media_concurrency_follows_cores_and_memory() {
    // Unknown memory (Windows, macOS): the cores.
    assert_eq!(default_media_concurrency(8, None), 8);
    // Small boards: the memory decides.
    assert_eq!(default_media_concurrency(4, Some(GIB)), 1);
    assert_eq!(default_media_concurrency(4, Some(2 * GIB)), 2);
    assert_eq!(default_media_concurrency(4, Some(8 * GIB)), 4);
    // Never 0, even with very little memory.
    assert_eq!(default_media_concurrency(4, Some(256 * 1024 * 1024)), 1);
    assert_eq!(default_media_concurrency(0, Some(64 * GIB)), 1);
  }

  #[test]
  fn reads_mem_total() {
    let info = "MemTotal:        3884024 kB
MemFree:          123456 kB
";
    assert_eq!(parse_mem_total(info), Some(3_884_024 * 1024));
    assert_eq!(
      parse_mem_total(
        "MemFree: 1 kB
"
      ),
      None
    );
    assert_eq!(
      parse_mem_total(
        "MemTotal: garbage kB
"
      ),
      None
    );
  }
}

//! Public page cache.
//!
//! Site pages are **the same for every visitor** (never non-public content, cookies ignored):
//! the complete response (HTML, sitemap, feed…) is therefore kept in memory and replayed without touching the database.
//!
//! - **Invalidation**: every successful API write (`POST/PUT/PATCH/DELETE` under `/api`, except login and
//!   tokens) empties the whole cache. Simple and safe; a photographer's site is read far more than it is modified.
//! - **Generation**: a page whose rendering overlapped an invalidation is not kept. Otherwise a page read from
//!   the database *before* a write (e.g. a photo made private) but finished *after* the cache was emptied would
//!   be stored again, and would show the old content until the TTL ends.
//! - **Lifetime**: `PAGE_CACHE_TTL_SECS` (300 s by default). It bounds the delay of a **scheduled**
//!   publication (`published_at` in the future), whose visibility changes without any write.
//! - **Size**: `PAGE_CACHE_MAX_MB`. Keys ignore every parameter other than `page` and `album`, so that
//!   memory cannot be filled with `?x=1`, `?x=2`… Each entry also counts [`ENTRY_OVERHEAD`] for what is not its body.
//! - **Idle**: expired entries are only dropped when the cache is used, and the freed memory stayed with the allocator:
//!   a server crawled by bots (every `?page=N`, random paths), then left alone, kept that memory for days. Every minute
//!   (`api::start`), [`PageCache::sweep`] drops the expired entries and the freed memory is returned to the system.
//! - **404 pages** are kept in a separate, smaller cache (1/8 of the size): any visitor can ask for endless random paths,
//!   and in a shared cache those 404 entries evicted the real pages (the home page, after one flood). Now they only evict
//!   each other, and a path probed again and again (`/wp-login.php`) is still answered from memory.
//! - Never cached: `/api`, `/media`, `/themes`, `/admin`, redirects, responses with a cookie.
//! - **Theme preview** (`site/preview.rs`): a request with the preview cookie neither reads nor fills the cache, and its
//!   response is `private, no-store`, whether or not the preview applies (that needs a session: not checked here).
//! - Disabled in `THEME_RELOAD` mode (theme development).
//! - **Compression** (`crate::compression`): a page of [`compression::MIN_BYTES`] or more is kept **compressed only**
//!   (brotli and gzip, made once when stored, on a blocking thread) and served in the encoding the client prefers, with
//!   `Vary: Accept-Encoding` and a weak ETag; a client that accepts neither gets the gzip copy decompressed. The size
//!   limit counts the compressed bytes (5 to 10 times fewer than the HTML).
//! - Diagnostic header `X-Cache: HIT | MISS`.

use std::{
  sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
  },
  time::Duration,
};

use axum::{
  body::{Body, Bytes},
  extract::{Request, State},
  http::{HeaderValue, Method, StatusCode, header},
  middleware::Next,
  response::Response,
};
use moka::sync::Cache;

use super::base_url;
use crate::{
  compression::{self, Encoding, Precompressed},
  state::AppState,
};

/// Beyond this, a response is not kept (it is simply served).
const MAX_ENTRY_BYTES: usize = 8 * 1024 * 1024;

/// Part of `PAGE_CACHE_MAX_MB` given to 404 responses, on top of it (1/8: 2 MB with the default 16 MB).
const MISSING_SHARE: u64 = 8;

/// Memory of an entry besides its body: the key, the headers, the cache's own bookkeeping, the allocations' headers.
/// Measured: 26,000 bot requests filled the server with about twice the weight counted with 256 bytes per entry.
const ENTRY_OVERHEAD: usize = 1024;

struct Cached {
  status: StatusCode,
  content_type: HeaderValue,
  etag: Option<HeaderValue>,
  cache_control: Option<HeaderValue>,
  body: Stored,
}

/// Body of a cached page: compressed in both encodings, or as is when small (or when compression failed).
enum Stored {
  Plain(Bytes),
  Compressed(Precompressed),
}

impl Stored {
  /// CPU-bound for a large body: call it from `spawn_blocking`.
  fn new(body: Bytes) -> Self {
    if body.len() < compression::MIN_BYTES {
      return Self::Plain(body);
    }
    Precompressed::new(&body).map_or(Self::Plain(body), Self::Compressed)
  }

  fn len(&self) -> usize {
    match self {
      Self::Plain(b) => b.len(),
      Self::Compressed(c) => c.weight(),
    }
  }
}

pub struct PageCache {
  cache: Option<Cache<String, Arc<Cached>>>,
  /// 404 responses (see the module documentation).
  missing: Option<Cache<String, Arc<Cached>>>,
  /// Incremented by every invalidation (see the module documentation).
  generation: AtomicU64,
}

impl PageCache {
  /// `ttl_secs == 0` disables the cache.
  pub fn new(ttl_secs: u64, max_mb: u64) -> Self {
    let bytes = max_mb.max(1) * 1024 * 1024;
    let build = |capacity: u64| {
      (ttl_secs > 0).then(|| {
        Cache::builder()
          .max_capacity(capacity)
          .weigher(|key: &String, v: &Arc<Cached>| {
            u32::try_from(key.len() + v.body.len() + ENTRY_OVERHEAD).unwrap_or(u32::MAX)
          })
          .time_to_live(Duration::from_secs(ttl_secs))
          .build()
      })
    };
    Self {
      cache: build(bytes),
      missing: build(bytes / MISSING_SHARE),
      generation: AtomicU64::new(0),
    }
  }

  /// Drops the expired (and invalidated) entries now, instead of at the cache's next use. Returns whether entries
  /// were dropped, i.e. memory freed (to return to the system: `media::memory::release_free_memory`).
  pub fn sweep(&self) -> bool {
    let mut dropped = false;
    for c in [&self.cache, &self.missing].into_iter().flatten() {
      // The count lags behind recent insertions (applied by the maintenance): they can only hide a drop, which the
      // next sweep then reports.
      let before = c.entry_count();
      c.run_pending_tasks();
      dropped |= c.entry_count() < before;
    }
    dropped
  }

  /// The cache an entry of this status goes to.
  fn store_for(&self, status: StatusCode) -> Option<&Cache<String, Arc<Cached>>> {
    if status == StatusCode::NOT_FOUND {
      self.missing.as_ref()
    } else {
      self.cache.as_ref()
    }
  }

  pub fn enabled(&self) -> bool {
    self.cache.is_some()
  }

  /// Empties the whole cache (called after every successful write).
  pub fn invalidate_all(&self) {
    // The generation changes **before** the entries are dropped: see `insert_if_current`.
    self.generation.fetch_add(1, Ordering::SeqCst);
    for c in [&self.cache, &self.missing].into_iter().flatten() {
      c.invalidate_all();
    }
  }

  /// To read before rendering a page, then give to [`Self::insert_if_current`].
  fn generation(&self) -> u64 {
    self.generation.load(Ordering::SeqCst)
  }

  fn get(&self, key: &str) -> Option<Arc<Cached>> {
    let found = self.cache.as_ref()?.get(key);
    found.or_else(|| self.missing.as_ref()?.get(key))
  }

  /// Keeps a page rendered since `generation` unless an invalidation happened meanwhile. An invalidation that
  /// lands between the first check and the insertion is caught by the second check (its counter was already
  /// incremented), or empties the cache after the insertion: either way, the stale page does not stay.
  fn insert_if_current(&self, key: String, value: Arc<Cached>, generation: u64) {
    let Some(c) = self.store_for(value.status) else {
      return;
    };
    if self.generation() != generation {
      return;
    }
    c.insert(key.clone(), value);
    if self.generation() != generation {
      c.invalidate(&key);
    }
  }
}

/// API write that may change what the public sees. Login, tokens and the password do not.
fn changes_content(method: &Method, path: &str) -> bool {
  matches!(
    *method,
    Method::POST | Method::PUT | Method::PATCH | Method::DELETE
  ) && path.starts_with("/api/")
    // `PATCH /api/me` does change pages: the public name of the owner is the photo credit (`site.author`).
    && !["/api/sessions", "/api/tokens", "/api/me/password"]
      .iter()
      .any(|p| path.starts_with(p))
}

fn cacheable_path(path: &str) -> bool {
  !["/api", "/media", "/themes", "/admin"]
    .iter()
    .any(|p| path == *p || path.starts_with(&format!("{p}/")))
}

/// Only `page` and `album` affect the rendering; the rest is ignored, and order does not matter.
fn normalized_query(query: Option<&str>) -> String {
  let mut pairs: Vec<&str> = query
    .unwrap_or("")
    .split('&')
    .filter(|p| p.starts_with("page=") || p.starts_with("album="))
    .collect();
  pairs.sort_unstable();
  pairs.dedup();
  if pairs.is_empty() {
    String::new()
  } else {
    format!("?{}", pairs.join("&"))
  }
}

fn cacheable_response(res: &Response) -> bool {
  let h = res.headers();
  matches!(res.status(), StatusCode::OK | StatusCode::NOT_FOUND)
    && !h.contains_key(header::SET_COOKIE)
    && h
      .get(header::CONTENT_TYPE)
      .and_then(|v| v.to_str().ok())
      .is_some_and(|t| {
        [
          "text/html",
          "application/xml",
          "application/atom+xml",
          "text/plain",
        ]
        .iter()
        .any(|p| t.starts_with(p))
      })
}

/// Headers of the request that choose the answer to a cached page.
struct Conditions {
  if_none_match: Option<String>,
  accept_encoding: Option<String>,
}

impl Conditions {
  fn of(req: &Request) -> Self {
    let get = |name| {
      req
        .headers()
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned)
    };
    Self {
      if_none_match: get(header::IF_NONE_MATCH),
      accept_encoding: get(header::ACCEPT_ENCODING),
    }
  }
}

/// Answer from a cached page (`x_cache`: `HIT`, or `MISS` for the request that stored it).
fn replay(c: &Cached, conditions: &Conditions, x_cache: &'static str) -> Response {
  let encoding = match &c.body {
    Stored::Plain(_) => Encoding::Identity,
    Stored::Compressed(_) => compression::negotiate(conditions.accept_encoding.as_deref()),
  };
  // The compressed bytes differ from the uncompressed ones: weak ETag (comparisons ignore `W/`).
  let etag = c.etag.as_ref().map(|e| match encoding {
    Encoding::Identity => e.clone(),
    _ => compression::weak(e),
  });
  let bare = |e: &str| e.trim().trim_start_matches("W/").to_owned();
  let not_modified = c.status == StatusCode::OK
    && match (&etag, &conditions.if_none_match) {
      (Some(etag), Some(given)) => {
        let etag = bare(etag.to_str().unwrap_or(""));
        given.split(',').any(|t| bare(t) == etag)
      }
      _ => false,
    };
  let mut res = Response::builder().header("x-cache", x_cache);
  if let Some(e) = &etag {
    res = res.header(header::ETAG, e);
  }
  if let Some(cc) = &c.cache_control {
    res = res.header(header::CACHE_CONTROL, cc);
  }
  if matches!(c.body, Stored::Compressed(_)) {
    res = res.header(header::VARY, "accept-encoding");
  }
  if not_modified {
    return res
      .status(StatusCode::NOT_MODIFIED)
      .body(Body::empty())
      .unwrap_or_default();
  }
  let body = match &c.body {
    Stored::Plain(b) => Some(b.clone()),
    Stored::Compressed(z) => z.get(encoding),
  };
  let Some(body) = body else {
    return Response::builder()
      .status(StatusCode::INTERNAL_SERVER_ERROR)
      .body(Body::empty())
      .unwrap_or_default();
  };
  if let Some(value) = encoding
    .header()
    .filter(|_| matches!(c.body, Stored::Compressed(_)))
  {
    res = res.header(header::CONTENT_ENCODING, value);
  }
  res
    .status(c.status)
    .header(header::CONTENT_TYPE, &c.content_type)
    .body(Body::from(body))
    .unwrap_or_default()
}

/// Intercepts every request: replays the cache for public pages, and invalidates it after a write.
pub async fn layer(State(state): State<AppState>, req: Request, next: Next) -> Response {
  let path = req.uri().path().to_owned();

  if changes_content(req.method(), &path) {
    let res = next.run(req).await;
    if res.status().is_success() {
      state.page_cache.invalidate_all();
    }
    return res;
  }
  if super::preview::requested(req.headers()).is_some() {
    let mut res = next.run(req).await;
    res.headers_mut().insert(
      header::CACHE_CONTROL,
      HeaderValue::from_static("private, no-store"),
    );
    return res;
  }
  if req.method() != Method::GET
    || !state.page_cache.enabled()
    || state.config.theme_reload
    || !cacheable_path(&path)
  {
    return next.run(req).await;
  }

  // The language prefix was removed before routing (`site::locale`): it is part of the key.
  let lang = super::locale::of(&req).map_or("", |l| l.segment.as_str());
  let key = format!(
    "{}|{lang}|{path}{}",
    base_url(&state, req.headers()),
    normalized_query(req.uri().query())
  );
  let conditions = Conditions::of(&req);
  if let Some(hit) = state.page_cache.get(&key) {
    return replay(&hit, &conditions, "HIT");
  }
  // Read before rendering: a write that lands during the rendering makes this page stale.
  let generation = state.page_cache.generation();
  let res = next.run(req).await;
  if !cacheable_response(&res) {
    return res;
  }
  let (mut parts, body) = res.into_parts();
  let Ok(bytes) = axum::body::to_bytes(body, usize::MAX).await else {
    return Response::builder()
      .status(StatusCode::INTERNAL_SERVER_ERROR)
      .body(Body::empty())
      .unwrap_or_default();
  };
  if bytes.len() <= MAX_ENTRY_BYTES
    && let Some(content_type) = parts.headers.get(header::CONTENT_TYPE).cloned()
    // Compressed before answering, so that the next request is a hit (and this one is not compressed twice).
    && let Ok(body) = tokio::task::spawn_blocking({
      let bytes = bytes.clone();
      move || Stored::new(bytes)
    })
    .await
  {
    let cached = Arc::new(Cached {
      status: parts.status,
      content_type,
      etag: parts.headers.get(header::ETAG).cloned(),
      cache_control: parts.headers.get(header::CACHE_CONTROL).cloned(),
      body,
    });
    state
      .page_cache
      .insert_if_current(key, Arc::clone(&cached), generation);
    return replay(&cached, &conditions, "MISS");
  }
  parts
    .headers
    .insert("x-cache", HeaderValue::from_static("MISS"));
  Response::from_parts(parts, Body::from(bytes))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn query_normalization_ignores_noise_and_order() {
    assert_eq!(normalized_query(None), "");
    assert_eq!(normalized_query(Some("utm_source=x&fbclid=y")), "");
    assert_eq!(normalized_query(Some("page=2&utm=1")), "?page=2");
    assert_eq!(
      normalized_query(Some("album=a&page=2")),
      normalized_query(Some("page=2&album=a"))
    );
    assert_eq!(normalized_query(Some("page=2&page=2")), "?page=2");
    assert_ne!(
      normalized_query(Some("page=2")),
      normalized_query(Some("page=3"))
    );
  }

  #[test]
  fn which_requests_invalidate_or_cache() {
    for (m, p) in [
      (Method::POST, "/api/photos"),
      (Method::PATCH, "/api/albums/3"),
      (Method::PUT, "/api/themes/default/settings"),
      (Method::DELETE, "/api/texts/1"),
      (Method::PATCH, "/api/me"),
    ] {
      assert!(changes_content(&m, p), "{m} {p}");
    }
    for (m, p) in [
      (Method::GET, "/api/photos"),
      (Method::POST, "/api/sessions"),
      (Method::DELETE, "/api/sessions"),
      (Method::POST, "/api/tokens"),
      (Method::PUT, "/api/me/password"),
      (Method::POST, "/admin/login"),
    ] {
      assert!(!changes_content(&m, p), "{m} {p}");
    }
    for p in [
      "/",
      "/photos",
      "/photos/x",
      "/a-propos",
      "/feed.xml",
      "/sitemap.xml",
      "/inexistant",
    ] {
      assert!(cacheable_path(p), "{p}");
    }
    for p in [
      "/api/photos",
      "/api",
      "/media/x/y.jpg",
      "/themes/default/assets/style.css",
      "/admin",
      "/admin/login",
    ] {
      assert!(!cacheable_path(p), "{p}");
    }
  }

  fn page(body: &'static [u8]) -> Arc<Cached> {
    Arc::new(Cached {
      status: StatusCode::OK,
      content_type: HeaderValue::from_static("text/html"),
      etag: None,
      cache_control: None,
      body: Stored::Plain(Bytes::from_static(body)),
    })
  }

  #[test]
  fn disabled_cache_stores_nothing() {
    let c = PageCache::new(0, 8);
    assert!(!c.enabled());
    c.insert_if_current("k".into(), page(b"x"), c.generation());
    assert!(c.get("k").is_none());
    c.invalidate_all();
  }

  /// A flood of random missing paths (each asked twice, to look "frequent") must not evict the real pages: before the
  /// separate 404 cache, the home page was gone after the first round.
  #[test]
  fn a_flood_of_404_pages_does_not_evict_real_pages() {
    let c = PageCache::new(60, 1);
    // Plain bodies: the weight is the byte count (`Stored::new` would compress these runs to almost nothing).
    let entry = |size: usize, status| {
      Arc::new(Cached {
        status,
        content_type: HeaderValue::from_static("text/html"),
        etag: None,
        cache_control: None,
        body: Stored::Plain(Bytes::from(vec![b'x'; size])),
      })
    };
    c.insert_if_current(
      "home".into(),
      entry(100 * 1024, StatusCode::OK),
      c.generation(),
    );
    for round in 0..3 {
      for i in 0..400 {
        let key = format!("/random-{round}-{i}");
        c.insert_if_current(
          key.clone(),
          entry(10 * 1024, StatusCode::NOT_FOUND),
          c.generation(),
        );
        let _ = c.get(&key);
      }
      for cache in [&c.cache, &c.missing].into_iter().flatten() {
        cache.run_pending_tasks();
      }
      assert!(
        c.get("home").is_some(),
        "round {round}: the home page was evicted"
      );
    }
    let missing = c.missing.as_ref().unwrap();
    assert!(missing.weighted_size() <= 1024 * 1024 / MISSING_SHARE);
    // 404 pages are still cached (a probed path answered from memory), and invalidated like the others.
    c.insert_if_current(
      "/wp-login.php".into(),
      entry(1024, StatusCode::NOT_FOUND),
      c.generation(),
    );
    assert!(c.get("/wp-login.php").is_some());
    c.invalidate_all();
    assert!(c.get("/wp-login.php").is_none() && c.get("home").is_none());
  }

  /// Expired entries go at the sweep, without any request; a sweep with nothing to drop says so.
  #[test]
  fn the_sweep_drops_expired_entries_while_idle() {
    let c = PageCache::new(1, 8);
    for i in 0..50 {
      c.insert_if_current(format!("/p{i}"), page(b"x"), c.generation());
    }
    assert!(!c.sweep(), "nothing expired yet");
    assert_eq!(c.cache.as_ref().unwrap().entry_count(), 50);
    std::thread::sleep(Duration::from_millis(1100));
    assert!(c.sweep(), "expired entries dropped");
    assert_eq!(c.cache.as_ref().unwrap().entry_count(), 0);
    assert!(!c.sweep());
    // An invalidation (admin change) is also completed by the sweep.
    c.insert_if_current("/p".into(), page(b"x"), c.generation());
    c.sweep();
    c.invalidate_all();
    assert!(c.sweep());
    assert!(!PageCache::new(0, 8).sweep(), "disabled cache");
  }

  #[test]
  fn a_page_rendered_across_an_invalidation_is_not_kept() {
    // Rendering starts, reads the database (photo still public)…
    let c = PageCache::new(60, 8);
    let before = c.generation();
    // …a write makes the photo private and empties the cache…
    c.invalidate_all();
    // …then the rendering finishes: its page is stale and must not be served for the TTL.
    c.insert_if_current("k".into(), page(b"stale"), before);
    assert!(c.get("k").is_none(), "stale page kept after invalidation");

    // A rendering that started after the write is kept.
    c.insert_if_current("k".into(), page(b"fresh"), c.generation());
    assert!(
      matches!(&c.get("k").unwrap().body, Stored::Plain(b) if b == &Bytes::from_static(b"fresh"))
    );
  }
}

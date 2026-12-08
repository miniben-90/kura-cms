//! Public page cache: hits, invalidation, lifetime, scope.

use api::{config::Config, routes, seed, state::AppState};
use axum::{
  Router,
  body::Body,
  http::{HeaderMap, Method, Request, StatusCode, header},
};
use entity::{enums::Visibility, photos};
use http_body_util::BodyExt;
use sea_orm::{ActiveModelTrait, DatabaseConnection, Set};
use serde_json::{Value, json};
use tower::ServiceExt;

struct Resp {
  status: StatusCode,
  headers: HeaderMap,
  body: String,
  /// The body as received (compressed when `Content-Encoding` is set).
  bytes: axum::body::Bytes,
}

impl Resp {
  fn cache(&self) -> &str {
    self
      .headers
      .get("x-cache")
      .map_or("", |v| v.to_str().unwrap())
  }
  fn has(&self, s: &str) -> bool {
    self.body.contains(s)
  }
  fn header(&self, name: &str) -> &str {
    self.headers.get(name).map_or("", |v| v.to_str().unwrap())
  }
  /// The body decoded according to its `Content-Encoding`.
  fn decoded(&self) -> Vec<u8> {
    use std::io::Read;
    let mut out = Vec::new();
    match self.header("content-encoding") {
      "br" => {
        brotli::BrotliDecompress(&mut &self.bytes[..], &mut out).unwrap();
      }
      "gzip" => {
        flate2::read::GzDecoder::new(&self.bytes[..])
          .read_to_end(&mut out)
          .unwrap();
      }
      "" => out.extend_from_slice(&self.bytes),
      other => panic!("unexpected encoding {other}"),
    }
    out
  }
}

struct Site {
  app: Router,
  db: DatabaseConnection,
  cookie: String,
  _storage: tempfile::TempDir,
}

async fn site() -> Site {
  site_with(|_| {}).await
}

async fn site_with(tweak: impl FnOnce(&mut Config)) -> Site {
  let db = crate::db::migrated().await;
  assert!(seed::run(&db).await.unwrap());
  let storage = tempfile::tempdir().unwrap();
  let mut config = Config::for_tests(storage.path().to_path_buf());
  config.page_cache_ttl_secs = 300;
  tweak(&mut config);
  let app = routes::router(AppState::new(db.clone(), config));
  let mut s = Site {
    app,
    db,
    cookie: String::new(),
    _storage: storage,
  };
  let login = s
    .send(
      Method::POST,
      "/api/sessions",
      &[],
      Some(json!({"email": seed::ADMIN_EMAIL, "password": seed::ADMIN_PASSWORD})),
    )
    .await;
  s.cookie = login
    .headers
    .get(header::SET_COOKIE)
    .unwrap()
    .to_str()
    .unwrap()
    .split(';')
    .next()
    .unwrap()
    .to_owned();
  s
}

impl Site {
  async fn send(
    &self,
    method: Method,
    uri: &str,
    headers: &[(&str, &str)],
    body: Option<Value>,
  ) -> Resp {
    let mut req = Request::builder().method(method).uri(uri);
    for (k, v) in headers {
      req = req.header(*k, *v);
    }
    let req = match body {
      Some(b) => req
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(b.to_string())),
      None => req.body(Body::empty()),
    }
    .unwrap();
    let res = self.app.clone().oneshot(req).await.unwrap();
    let (status, headers) = (res.status(), res.headers().clone());
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    Resp {
      status,
      headers,
      body: String::from_utf8_lossy(&bytes).into_owned(),
      bytes,
    }
  }

  async fn get(&self, uri: &str) -> Resp {
    self.send(Method::GET, uri, &[], None).await
  }

  async fn api(&self, method: Method, uri: &str, body: Value) -> Resp {
    self
      .send(method, uri, &[("cookie", &self.cookie)], Some(body))
      .await
  }

  async fn id_of(&self, resource: &str, slug: &str) -> i64 {
    let r = self
      .send(
        Method::GET,
        &format!("/api/{resource}?slug={slug}"),
        &[("cookie", &self.cookie)],
        None,
      )
      .await;
    serde_json::from_str::<Value>(&r.body).unwrap()["data"][0]["id"]
      .as_i64()
      .unwrap()
  }
}

/// Cached pages are kept compressed and served in the encoding the client prefers, the same page whatever the encoding.
#[tokio::test]
async fn cached_pages_are_served_compressed() {
  let s = site().await;
  let br = s
    .send(
      Method::GET,
      "/photos",
      &[("accept-encoding", "gzip, deflate, br, zstd")],
      None,
    )
    .await;
  assert_eq!((br.status, br.cache()), (StatusCode::OK, "MISS"));
  assert_eq!(
    br.header("content-encoding"),
    "br",
    "the request that stores the page too"
  );
  assert_eq!(br.header("vary"), "accept-encoding");
  assert!(
    br.header("etag").starts_with("W/\""),
    "{}",
    br.header("etag")
  );
  let plain = s.get("/photos").await;
  assert_eq!(
    (plain.cache(), plain.header("content-encoding")),
    ("HIT", "")
  );
  assert_eq!(plain.header("vary"), "accept-encoding");
  assert!(
    plain.header("etag").starts_with('"'),
    "strong when not compressed"
  );
  assert!(plain.has("<html"), "readable as is");
  let gzip = s
    .send(Method::GET, "/photos", &[("accept-encoding", "gzip")], None)
    .await;
  assert_eq!(
    (gzip.cache(), gzip.header("content-encoding")),
    ("HIT", "gzip")
  );
  let hit_br = s
    .send(Method::GET, "/photos", &[("accept-encoding", "br")], None)
    .await;
  assert_eq!(
    (hit_br.cache(), hit_br.header("content-encoding")),
    ("HIT", "br")
  );
  for r in [&br, &gzip, &hit_br] {
    assert_eq!(r.decoded(), plain.bytes, "same page once decoded");
    assert!(
      r.bytes.len() * 3 < plain.bytes.len(),
      "compressed: {} of {}",
      r.bytes.len(),
      plain.bytes.len()
    );
  }
  // Revalidation works across encodings (the weak and the strong ETag name the same page).
  for (accept, etag) in [("br", plain.header("etag")), ("", br.header("etag"))] {
    let again = s
      .send(
        Method::GET,
        "/photos",
        &[("accept-encoding", accept), ("if-none-match", etag)],
        None,
      )
      .await;
    assert_eq!(again.status, StatusCode::NOT_MODIFIED, "{accept:?} {etag}");
    assert!(again.bytes.is_empty());
  }
}

/// What the page cache does not hold is compressed on the fly: API answers, theme files (also revalidated with their
/// ETag now); fonts are not (compressed already).
#[tokio::test]
async fn other_responses_are_compressed_on_the_fly() {
  let s = site().await;
  let cookie = s.cookie.clone();
  let api = s
    .send(
      Method::GET,
      "/api/photos",
      &[("cookie", &cookie), ("accept-encoding", "gzip")],
      None,
    )
    .await;
  assert_eq!(
    (api.status, api.header("content-encoding")),
    (StatusCode::OK, "gzip")
  );
  assert!(serde_json::from_slice::<Value>(&api.decoded()).is_ok());

  let css = "/themes/default/assets/style.css";
  let plain = s.get(css).await;
  assert_eq!(
    (plain.status, plain.header("content-encoding")),
    (StatusCode::OK, "")
  );
  assert_eq!(plain.header("accept-ranges"), "bytes");
  let etag = plain.header("etag").to_owned();
  assert!(etag.starts_with('"'), "{etag}");
  let br = s
    .send(Method::GET, css, &[("accept-encoding", "br")], None)
    .await;
  assert_eq!(br.header("content-encoding"), "br");
  assert_eq!(
    br.header("etag"),
    format!("W/{etag}"),
    "weak once compressed"
  );
  assert!(
    br.header("accept-ranges").is_empty(),
    "no ranges on a compressed body"
  );
  assert_eq!(br.decoded(), plain.bytes);
  for given in [etag.clone(), format!("W/{etag}")] {
    let again = s
      .send(
        Method::GET,
        css,
        &[("accept-encoding", "br"), ("if-none-match", &given)],
        None,
      )
      .await;
    assert_eq!(again.status, StatusCode::NOT_MODIFIED, "{given}");
  }

  let fonts = std::fs::read_dir(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../themes/default/assets/fonts"
  ))
  .unwrap();
  let font = fonts
    .flatten()
    .map(|e| e.file_name().into_string().unwrap())
    .find(|n| n.ends_with(".woff2"))
    .expect("a WOFF2 font in the default theme");
  let font = s
    .send(
      Method::GET,
      &format!("/themes/default/assets/fonts/{font}"),
      &[("accept-encoding", "br, gzip")],
      None,
    )
    .await;
  assert_eq!(
    (font.status, font.header("content-encoding")),
    (StatusCode::OK, "")
  );
  assert_eq!(font.header("content-type"), "font/woff2");
}

#[tokio::test]
async fn pages_are_cached_and_replayed_identically() {
  let s = site().await;
  let first = s.get("/photos").await;
  assert_eq!((first.status, first.cache()), (StatusCode::OK, "MISS"));
  let second = s.get("/photos").await;
  assert_eq!((second.status, second.cache()), (StatusCode::OK, "HIT"));
  assert_eq!(first.body, second.body);
  assert_eq!(first.headers[header::ETAG], second.headers[header::ETAG]);
  assert_eq!(
    second.headers[header::CONTENT_TYPE],
    "text/html; charset=utf-8"
  );
  assert_eq!(
    second.headers[header::CACHE_CONTROL],
    "public, max-age=0, must-revalidate"
  );

  // Conditional validation served from the cache.
  let etag = first.headers[header::ETAG].to_str().unwrap().to_owned();
  let revalidated = s
    .send(Method::GET, "/photos", &[("if-none-match", &etag)], None)
    .await;
  assert_eq!(
    (
      revalidated.status,
      revalidated.body.len(),
      revalidated.cache()
    ),
    (StatusCode::NOT_MODIFIED, 0, "HIT")
  );

  // Each page has its entry; sitemap, feed and robots too.
  for uri in [
    "/",
    "/albums",
    "/photos/andromede",
    "/sitemap.xml",
    "/feed.xml",
    "/robots.txt",
  ] {
    assert_eq!(s.get(uri).await.cache(), "MISS", "{uri}");
    let again = s.get(uri).await;
    assert_eq!(
      (again.status, again.cache()),
      (StatusCode::OK, "HIT"),
      "{uri}"
    );
  }
  // HEAD is not cached.
  assert_eq!(s.send(Method::HEAD, "/photos", &[], None).await.cache(), "");
}

#[tokio::test]
async fn cache_key_ignores_tracking_parameters_but_not_page_or_album() {
  let s = site().await;
  assert_eq!(s.get("/albums/nebuleuses").await.cache(), "MISS");
  for noisy in [
    "/albums/nebuleuses?utm_source=x",
    "/albums/nebuleuses?fbclid=abc&utm=1",
    "/albums/nebuleuses?zzz=1",
  ] {
    assert_eq!(s.get(noisy).await.cache(), "HIT", "{noisy}");
  }
  // A flood of random parameters does not multiply entries.
  for i in 0..50 {
    assert_eq!(
      s.get(&format!("/albums/nebuleuses?x={i}")).await.cache(),
      "HIT"
    );
  }
  // `page` changes the rendering: distinct entries.
  assert_eq!(s.get("/albums/nebuleuses?page=1").await.cache(), "MISS");
  // A photo in an album is another page than the photo alone (the album is in the path); noise is ignored.
  assert_eq!(
    s.get("/albums/nebuleuses/photos/nebuleuse-orion?utm=1")
      .await
      .cache(),
    "MISS"
  );
  assert_eq!(
    s.get("/albums/nebuleuses/photos/nebuleuse-orion?utm=2")
      .await
      .cache(),
    "HIT"
  );
  assert_eq!(
    s.get("/photos/nebuleuse-orion").await.cache(),
    "MISS",
    "without an album context: another page"
  );
  // The old form only redirects to the path form: never served from the cache as the photo alone.
  let old = s.get("/photos/nebuleuse-orion?album=nebuleuses").await;
  assert_eq!(old.status, StatusCode::MOVED_PERMANENTLY);
}

#[tokio::test]
async fn api_writes_invalidate_the_whole_cache() {
  let s = site().await;
  s.get("/").await;
  assert_eq!(s.get("/").await.cache(), "HIT");
  s.get("/photos/andromede").await;

  // Modifying a photo: the title changes immediately, everywhere.
  let id = s.id_of("photos", "andromede").await;
  let r = s
    .api(
      Method::PATCH,
      &format!("/api/photos/{id}"),
      json!({"title": "Andromeda, final version"}),
    )
    .await;
  assert_eq!(r.status, StatusCode::OK);
  let page = s.get("/photos/andromede").await;
  assert_eq!(page.cache(), "MISS");
  assert!(page.has("Andromeda, final version"));
  let home = s.get("/").await;
  assert_eq!(home.cache(), "MISS", "the whole cache is emptied");
  assert!(home.has("Andromeda, final version"));

  // Site settings, theme settings, activation, text, album, redirect: all invalidate.
  let writes: Vec<(Method, String, Value)> = vec![
    (
      Method::PUT,
      "/api/settings/site.title".into(),
      json!({"value": "Nouveau titre"}),
    ),
    (
      Method::PUT,
      "/api/themes/default/settings".into(),
      json!({"values": {"layout": "grid", "tagline": "Ciel et chats"}}),
    ),
    (
      Method::POST,
      "/api/themes/default/activate".into(),
      json!({}),
    ),
    (
      Method::POST,
      "/api/albums".into(),
      json!({"title": "Nouvel album"}),
    ),
    (
      Method::POST,
      "/api/redirects".into(),
      json!({"from_path": "/vieux", "to_path": "/photos"}),
    ),
    (Method::DELETE, format!("/api/photos/{id}"), json!(null)),
  ];
  for (method, uri, body) in writes {
    s.get("/").await;
    assert_eq!(s.get("/").await.cache(), "HIT", "before {method} {uri}");
    let res = s
      .send(
        method.clone(),
        &uri,
        &[("cookie", &s.cookie)],
        (!body.is_null()).then_some(body),
      )
      .await;
    assert!(res.status.is_success(), "{method} {uri} : {}", res.status);
    assert_eq!(s.get("/").await.cache(), "MISS", "after {method} {uri}");
  }
  let page = s.get("/").await;
  assert!(
    page.has("Nouveau titre") && page.has("Ciel et chats") && !page.has("Andromeda, final version"),
    "{}",
    &page.body[..300]
  );
}

#[tokio::test]
async fn unsuccessful_requests_and_logins_do_not_flush_the_cache() {
  let s = site().await;
  s.get("/").await;
  assert_eq!(s.get("/").await.cache(), "HIT");

  // Rejected write (unauthenticated), invalid, or missing: nothing changed, the cache stays.
  let denied = s
    .send(
      Method::POST,
      "/api/albums",
      &[],
      Some(json!({"title": "x"})),
    )
    .await;
  assert_eq!(denied.status, StatusCode::UNAUTHORIZED);
  let invalid = s
    .api(
      Method::PATCH,
      &format!("/api/photos/{}", s.id_of("photos", "andromede").await),
      json!({"license": "oups"}),
    )
    .await;
  assert_eq!(invalid.status, StatusCode::BAD_REQUEST);
  assert_eq!(
    s.api(Method::DELETE, "/api/photos/999999", json!(null))
      .await
      .status,
    StatusCode::NOT_FOUND
  );
  assert_eq!(s.get("/").await.cache(), "HIT");

  // Logins, tokens and password changes do not touch public content.
  let login = s
    .send(
      Method::POST,
      "/api/sessions",
      &[],
      Some(json!({"email": seed::ADMIN_EMAIL, "password": seed::ADMIN_PASSWORD})),
    )
    .await;
  assert_eq!(login.status, StatusCode::OK);
  let token = s
    .api(Method::POST, "/api/tokens", json!({"name": "t"}))
    .await;
  assert_eq!(token.status, StatusCode::CREATED);
  assert_eq!(
    s.get("/").await.cache(),
    "HIT",
    "login and tokens do not invalidate"
  );
}

#[tokio::test]
async fn only_public_pages_are_cached() {
  let s = site().await;
  for uri in [
    "/api/health",
    "/api/photos",
    "/themes/default/assets/style.css",
    "/admin/login",
    "/media/seed0000000000000000000000000100/medium.jpg",
  ] {
    s.get(uri).await;
    let again = s.get(uri).await;
    assert_eq!(again.cache(), "", "{uri} must never be cached");
  }
  // Redirects: never cached (each hit is counted in the administration).
  let id = s.id_of("photos", "pleiades").await;
  s.api(
    Method::PATCH,
    &format!("/api/photos/{id}"),
    json!({"slug": "les-pleiades"}),
  )
  .await;
  for _ in 0..3 {
    let r = s.get("/photos/pleiades").await;
    assert_eq!((r.status, r.cache()), (StatusCode::MOVED_PERMANENTLY, ""));
  }
  let list = s
    .send(
      Method::GET,
      "/api/redirects?q=pleiades",
      &[("cookie", &s.cookie)],
      None,
    )
    .await;
  assert_eq!(
    serde_json::from_str::<Value>(&list.body).unwrap()["data"][0]["hits"],
    3
  );
  // 404s are (protects the database from robot scans).
  assert_eq!(s.get("/n-existe-pas").await.cache(), "MISS");
  let again = s.get("/n-existe-pas").await;
  assert_eq!(
    (again.status, again.cache()),
    (StatusCode::NOT_FOUND, "HIT")
  );
  assert!(again.has("<title>Page introuvable — "));
}

#[tokio::test]
async fn an_admin_cookie_does_not_change_the_cached_page() {
  let s = site().await;
  let anonymous = s.get("/photos").await;
  let admin = s
    .send(Method::GET, "/photos", &[("cookie", &s.cookie)], None)
    .await;
  assert_eq!(admin.cache(), "HIT", "same page for everyone");
  assert_eq!(admin.body, anonymous.body);
  assert!(!admin.has("rosette"), "non-public content never appears");
}

#[tokio::test]
async fn cache_entries_expire_so_scheduled_publications_appear() {
  let s = site_with(|c| c.page_cache_ttl_secs = 1).await;
  assert_eq!(s.get("/photos").await.cache(), "MISS");
  assert_eq!(s.get("/photos").await.cache(), "HIT");

  // Photo scheduled in 2 s, inserted without going through the API (no invalidation).
  let at = chrono::Utc::now().fixed_offset() + chrono::Duration::seconds(2);
  photos::ActiveModel {
    internal_id: Set(format!("t{:031}", 7)),
    title: Set(Some("Scheduled".into())),
    slug: Set(Some("programmee".into())),
    filename: Set("p.jpg".into()),
    visibility: Set(Visibility::Public),
    published_at: Set(Some(at)),
    ..Default::default()
  }
  .insert(&s.db)
  .await
  .unwrap();
  assert!(
    !s.get("/photos").await.has("programmee"),
    "not published yet"
  );

  tokio::time::sleep(std::time::Duration::from_millis(3200)).await;
  let later = s.get("/photos").await;
  assert_eq!(later.cache(), "MISS", "the entry expired");
  assert!(
    later.has("/photos/programmee"),
    "the lifetime bounds the delay of a scheduled publication"
  );
}

#[tokio::test]
async fn cache_can_be_disabled_and_is_off_while_developing_a_theme() {
  let off = site_with(|c| c.page_cache_ttl_secs = 0).await;
  off.get("/photos").await;
  assert_eq!(off.get("/photos").await.cache(), "");
  let dev = site_with(|c| c.theme_reload = true).await;
  dev.get("/photos").await;
  assert_eq!(
    dev.get("/photos").await.cache(),
    "",
    "THEME_RELOAD disables the cache"
  );
}

#[tokio::test]
async fn host_header_separates_entries_when_the_public_url_is_not_set() {
  let s = site_with(|c| c.public_url = None).await;
  let a = s
    .send(
      Method::GET,
      "/photos/andromede",
      &[("host", "a.example.org")],
      None,
    )
    .await;
  let b = s
    .send(
      Method::GET,
      "/photos/andromede",
      &[("host", "b.example.org")],
      None,
    )
    .await;
  assert_eq!((a.cache(), b.cache()), ("MISS", "MISS"));
  assert!(
    a.has("http://a.example.org/photos/andromede")
      && b.has("http://b.example.org/photos/andromede")
  );
  let a2 = s
    .send(
      Method::GET,
      "/photos/andromede",
      &[("host", "a.example.org")],
      None,
    )
    .await;
  assert_eq!(a2.cache(), "HIT");
  assert!(!a2.has("b.example.org"), "never another host's page");
}

/// `/en/photos` is routed as `/photos` (prefix removed before routing): the language must be part of the cache key.
#[tokio::test]
async fn language_versions_are_cached_separately() {
  let s = site().await;
  let fr = s.get("/photos").await;
  assert_eq!(fr.status, StatusCode::OK);
  assert!(fr.has("lang=\"fr\""));
  let en = s.get("/en/photos").await;
  assert_eq!(en.status, StatusCode::OK);
  assert_eq!(en.cache(), "MISS", "not served from the French entry");
  assert!(en.has("lang=\"en\""));
  assert_eq!(s.get("/en/photos").await.cache(), "HIT");
  assert!(s.get("/photos").await.has("lang=\"fr\""));
}

#[tokio::test]
async fn security_headers_survive_a_cache_hit() {
  let s = site().await;
  let expected = [
    ("x-content-type-options", "nosniff"),
    ("x-frame-options", "SAMEORIGIN"),
    ("referrer-policy", "strict-origin-when-cross-origin"),
    (
      "content-security-policy",
      "frame-ancestors 'self'; base-uri 'self'; object-src 'none'",
    ),
  ];
  for (round, cache) in [(1, "MISS"), (2, "HIT")] {
    let r = s.get("/photos").await;
    assert_eq!(
      (r.status, r.cache()),
      (StatusCode::OK, cache),
      "round {round}"
    );
    for (name, value) in expected {
      assert_eq!(
        r.headers.get(name).and_then(|v| v.to_str().ok()),
        Some(value),
        "{name} ({cache})"
      );
    }
  }
  // API and 404 responses get them too; the administration pages keep their stricter policy.
  let api = s.get("/api/health").await;
  assert_eq!(
    api.headers.get("x-content-type-options").unwrap(),
    "nosniff"
  );
  let login = s.get("/admin/login").await;
  assert_eq!(login.headers.get("x-frame-options").unwrap(), "DENY");
  assert!(
    login
      .headers
      .get("content-security-policy")
      .unwrap()
      .to_str()
      .unwrap()
      .starts_with("default-src 'none'")
  );
}

/// A page whose rendering overlaps a write (photo made private while the page was being built from the old data)
/// must not be stored: otherwise it would be replayed, private photo included, until the TTL ends.
#[tokio::test]
async fn a_page_rendered_during_a_write_is_not_cached() {
  use axum::{extract::State, middleware, response::Html, routing::get};

  let db = crate::db::migrated().await;
  let storage = tempfile::tempdir().unwrap();
  let mut config = Config::for_tests(storage.path().to_path_buf());
  config.page_cache_ttl_secs = 300;
  let state = AppState::new(db, config);

  // The "rendering" reads the old data, then a write lands (and empties the cache) before it finishes.
  async fn slow_page(State(state): State<AppState>) -> Html<&'static str> {
    state.page_cache.invalidate_all();
    Html("<p>photo still public</p>")
  }
  let app = Router::new()
    .route("/racy", get(slow_page))
    .layer(middleware::from_fn_with_state(
      state.clone(),
      api::site::cache::layer,
    ))
    .with_state(state);

  for round in 1..=2 {
    let res = app
      .clone()
      .oneshot(Request::get("/racy").body(Body::empty()).unwrap())
      .await
      .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(
      res.headers().get("x-cache").unwrap(),
      "MISS",
      "round {round}: the stale page was stored"
    );
  }
}

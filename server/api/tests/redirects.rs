//! Tests of URLs and 301 redirects (SEO).

use api::{config::Config, routes, seed, state::AppState};
use axum::{
  Router,
  body::Body,
  http::{HeaderMap, Method, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

struct Site {
  app: Router,
  cookie: String,
  _storage: tempfile::TempDir,
}

async fn site() -> Site {
  let db = crate::db::migrated().await;
  assert!(seed::run(&db).await.unwrap());
  let storage = tempfile::tempdir().unwrap();
  let app = routes::router(AppState::new(
    db,
    Config::for_tests(storage.path().to_path_buf()),
  ));
  let mut s = Site {
    app,
    cookie: String::new(),
    _storage: storage,
  };
  let res = s
    .raw(
      Method::POST,
      "/api/sessions",
      Some(json!({"email": seed::ADMIN_EMAIL, "password": seed::ADMIN_PASSWORD})),
      false,
    )
    .await;
  let set = res.0.get(header::SET_COOKIE).unwrap().to_str().unwrap();
  s.cookie = set.split(';').next().unwrap().to_owned();
  s
}

impl Site {
  async fn raw(
    &self,
    method: Method,
    uri: &str,
    body: Option<Value>,
    auth: bool,
  ) -> (HeaderMap, StatusCode, Value) {
    let mut req = Request::builder().method(method).uri(uri);
    if auth {
      req = req.header(header::COOKIE, &self.cookie);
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
    (
      headers,
      status,
      serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
  }

  /// Public (anonymous) request: status and `Location` header.
  async fn visit(&self, uri: &str) -> (StatusCode, Option<String>) {
    let (h, st, _) = self.raw(Method::GET, uri, None, false).await;
    (
      st,
      h.get(header::LOCATION)
        .map(|v| v.to_str().unwrap().to_owned()),
    )
  }

  async fn admin(&self, method: Method, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let (_, st, v) = self.raw(method, uri, body, true).await;
    (st, v)
  }

  async fn patch_photo_slug(&self, id: i64, slug: &str) -> (StatusCode, Value) {
    self
      .admin(
        Method::PATCH,
        &format!("/api/photos/{id}"),
        Some(json!({ "slug": slug })),
      )
      .await
  }

  async fn id_of(&self, resource: &str, slug: &str) -> i64 {
    let (_, v) = self
      .admin(Method::GET, &format!("/api/{resource}?slug={slug}"), None)
      .await;
    v["data"][0]["id"]
      .as_i64()
      .unwrap_or_else(|| panic!("{resource}/{slug} : {v}"))
  }
}

fn moved(to: &str) -> (StatusCode, Option<String>) {
  (StatusCode::MOVED_PERMANENTLY, Some(to.to_owned()))
}

// ---------------------------------------------------------------------------
// Normalization
// ---------------------------------------------------------------------------

#[tokio::test]
async fn trailing_slash_redirects_in_one_hop_and_keeps_the_query() {
  let s = site().await;
  assert_eq!(
    s.visit("/albums/nebuleuses/").await,
    moved("/albums/nebuleuses")
  );
  assert_eq!(
    s.visit("/albums/nebuleuses/?page=2&x=y").await,
    moved("/albums/nebuleuses?page=2&x=y")
  );
  assert_eq!(s.visit("/essays//x///").await, moved("/essays/x"));
  // No redirect for the root (home), nor for /api and /media (JSON 404).
  assert_eq!(s.visit("/").await, (StatusCode::OK, None));
  for path in ["/api/health/", "/api/inconnu", "/media/x/", "/media"] {
    let (st, loc) = s.visit(path).await;
    assert_eq!((st, loc), (StatusCode::NOT_FOUND, None), "{path}");
  }
}

#[tokio::test]
async fn koken_addresses_are_not_redirected() {
  // A clean installation: Koken's default addresses are ordinary unknown pages, even for existing content.
  let s = site().await;
  let id = s.id_of("photos", "andromede").await;
  for old in [
    "/content/andromede",
    "/content/andromede/lightbox",
    &format!("/content/{id}"),
    "/albums/nebuleuses/content/nebuleuse-orion",
    "/albums/nebuleuses/lightbox",
    "/home",
    "/feed/content/recent.rss",
    "/features",
  ] {
    assert_eq!(s.visit(old).await, (StatusCode::NOT_FOUND, None), "{old}");
  }
}

// ---------------------------------------------------------------------------
// Slug change: automatic redirect
// ---------------------------------------------------------------------------

#[tokio::test]
async fn changing_a_slug_leaves_a_301_without_chains_or_loops() {
  let s = site().await;
  let id = s.id_of("photos", "pleiades").await;

  assert_eq!(
    s.patch_photo_slug(id, "les-pleiades").await.0,
    StatusCode::OK
  );
  assert_eq!(
    s.visit("/photos/pleiades").await,
    moved("/photos/les-pleiades")
  );

  // Second rename: the old redirect points directly to the final destination.
  assert_eq!(s.patch_photo_slug(id, "m45").await.0, StatusCode::OK);
  assert_eq!(s.visit("/photos/pleiades").await, moved("/photos/m45"));
  assert_eq!(s.visit("/photos/les-pleiades").await, moved("/photos/m45"));

  // Back to an old slug: no more redirect from this path (no loop).
  assert_eq!(s.patch_photo_slug(id, "pleiades").await.0, StatusCode::OK);
  assert_eq!(s.visit("/photos/pleiades").await.1, None);
  assert_eq!(s.visit("/photos/m45").await, moved("/photos/pleiades"));
  assert_eq!(
    s.visit("/photos/les-pleiades").await,
    moved("/photos/pleiades")
  );

  // Redirects are visible in the administration, with their origin and their counter.
  let (_, list) = s
    .admin(
      Method::GET,
      "/api/redirects?source=slug_change&sort=from_path",
      None,
    )
    .await;
  let froms: Vec<&str> = list["data"]
    .as_array()
    .unwrap()
    .iter()
    .map(|r| r["from_path"].as_str().unwrap())
    .collect();
  assert_eq!(froms, ["/photos/les-pleiades", "/photos/m45"]);
  assert!(list["data"][0]["hits"].as_i64().unwrap() >= 2);

  // An unchanged slug creates nothing.
  let before = s.admin(Method::GET, "/api/redirects", None).await.1["meta"]["total"].clone();
  s.admin(
    Method::PATCH,
    &format!("/api/photos/{id}"),
    Some(json!({"slug": "pleiades", "caption": "x"})),
  )
  .await;
  assert_eq!(
    s.admin(Method::GET, "/api/redirects", None).await.1["meta"]["total"],
    before
  );
}

#[tokio::test]
async fn albums_essays_and_pages_also_redirect_when_renamed() {
  let s = site().await;
  let album = s.id_of("albums", "galaxies").await;
  s.admin(
    Method::PATCH,
    &format!("/api/albums/{album}"),
    Some(json!({"slug": "galaxies-proches"})),
  )
  .await;
  assert_eq!(
    s.visit("/albums/galaxies").await,
    moved("/albums/galaxies-proches")
  );

  let essay = s.id_of("texts", "photographier-orion").await;
  s.admin(
    Method::PATCH,
    &format!("/api/texts/{essay}"),
    Some(json!({"slug": "orion-en-hiver"})),
  )
  .await;
  assert_eq!(
    s.visit("/essays/photographier-orion").await,
    moved("/essays/orion-en-hiver")
  );

  let page = s.id_of("texts", "a-propos").await;
  s.admin(
    Method::PATCH,
    &format!("/api/texts/{page}"),
    Some(json!({"slug": "qui-suis-je"})),
  )
  .await;
  assert_eq!(s.visit("/a-propos").await, moved("/qui-suis-je"));

  // An essay turned into a page changes URL: old and new are linked.
  s.admin(
    Method::PATCH,
    &format!("/api/texts/{essay}"),
    Some(json!({"kind": "page"})),
  )
  .await;
  assert_eq!(
    s.visit("/essays/orion-en-hiver").await,
    moved("/orion-en-hiver")
  );
  assert_eq!(
    s.visit("/essays/photographier-orion").await,
    moved("/orion-en-hiver")
  );
}

// ---------------------------------------------------------------------------
// Manual redirects
// ---------------------------------------------------------------------------

#[tokio::test]
async fn manual_redirects_are_validated_and_counted() {
  let s = site().await;
  let (st, r) = s
    .admin(
      Method::POST,
      "/api/redirects",
      Some(json!({"from_path": "/ancienne-page/", "to_path": "/a-propos/"})),
    )
    .await;
  assert_eq!(st, StatusCode::CREATED);
  assert_eq!(
    (
      r["from_path"].as_str(),
      r["to_path"].as_str(),
      r["status"].as_i64(),
      r["source"].as_str()
    ),
    (
      Some("/ancienne-page"),
      Some("/a-propos"),
      Some(301),
      Some("manual")
    )
  );

  assert_eq!(s.visit("/ancienne-page").await, moved("/a-propos"));
  assert_eq!(s.visit("/ancienne-page/").await, moved("/a-propos"));
  assert_eq!(
    s.visit("/ancienne-page?utm=1").await,
    moved("/a-propos?utm=1")
  );
  let (_, list) = s
    .admin(Method::GET, "/api/redirects?q=ancienne", None)
    .await;
  assert_eq!(
    (
      list["data"][0]["hits"].as_i64(),
      list["data"][0]["last_hit_at"].is_string()
    ),
    (Some(3), true)
  );

  // Duplicate, invalid status, invalid paths.
  assert_eq!(
    s.admin(
      Method::POST,
      "/api/redirects",
      Some(json!({"from_path": "/ancienne-page", "to_path": "/x"}))
    )
    .await
    .0,
    StatusCode::CONFLICT
  );
  for body in [
    json!({"from_path": "/a", "to_path": "/b", "status": 200}),
    json!({"from_path": "a", "to_path": "/b"}),
    json!({"from_path": "/a?x=1", "to_path": "/b"}),
    json!({"from_path": "/api/health", "to_path": "/b"}),
    json!({"from_path": "/a", "to_path": "/a"}),
    json!({"from_path": "/a", "to_path": "//evil.example"}),
    json!({"from_path": "/é", "to_path": "/b"}),
  ] {
    assert_eq!(
      s.admin(Method::POST, "/api/redirects", Some(body.clone()))
        .await
        .0,
      StatusCode::BAD_REQUEST,
      "{body}"
    );
  }
  // External destination and 302 status allowed.
  let (st, r) = s
    .admin(
      Method::POST,
      "/api/redirects",
      Some(json!({"from_path": "/blog", "to_path": "https://blog.exemple.fr/", "status": 302})),
    )
    .await;
  assert_eq!((st, r["status"].as_i64()), (StatusCode::CREATED, Some(302)));
  assert_eq!(
    s.visit("/blog").await,
    (StatusCode::FOUND, Some("https://blog.exemple.fr/".into()))
  );

  // Deletion.
  let id = list["data"][0]["id"].as_i64().unwrap();
  assert_eq!(
    s.admin(Method::DELETE, &format!("/api/redirects/{id}"), None)
      .await
      .0,
    StatusCode::NO_CONTENT
  );
  assert_eq!(
    s.admin(Method::DELETE, &format!("/api/redirects/{id}"), None)
      .await
      .0,
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    s.visit("/ancienne-page").await,
    (StatusCode::NOT_FOUND, None)
  );
}

#[tokio::test]
async fn redirect_administration_requires_authentication() {
  let s = site().await;
  assert_eq!(
    s.raw(Method::GET, "/api/redirects", None, false).await.1,
    StatusCode::UNAUTHORIZED
  );
  assert_eq!(
    s.raw(
      Method::POST,
      "/api/redirects",
      Some(json!({"from_path": "/a", "to_path": "/b"})),
      false
    )
    .await
    .1,
    StatusCode::UNAUTHORIZED
  );
  // A read token sees the list but cannot write.
  let (_, t) = s
    .admin(
      Method::POST,
      "/api/tokens",
      Some(json!({"name": "l", "scope": "read"})),
    )
    .await;
  let bearer = format!("Bearer {}", t["token"].as_str().unwrap());
  let call = |method: Method, body: Option<Value>| {
    let req = Request::builder()
      .method(method)
      .uri("/api/redirects")
      .header(header::AUTHORIZATION, &bearer);
    let req = match body {
      Some(b) => req
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(b.to_string())),
      None => req.body(Body::empty()),
    };
    self::oneshot(&s.app, req.unwrap())
  };
  assert_eq!(call(Method::GET, None).await, StatusCode::OK);
  assert_eq!(
    call(
      Method::POST,
      Some(json!({"from_path": "/a", "to_path": "/b"}))
    )
    .await,
    StatusCode::FORBIDDEN
  );
}

async fn oneshot(app: &Router, req: Request<Body>) -> StatusCode {
  app.clone().oneshot(req).await.unwrap().status()
}

// ---------------------------------------------------------------------------
// Reserved page slugs
// ---------------------------------------------------------------------------

#[tokio::test]
async fn page_slugs_cannot_shadow_site_sections() {
  let s = site().await;
  // Derived from the title: "Albums" would become /albums → the slug is extended.
  let (st, page) = s
    .admin(
      Method::POST,
      "/api/texts",
      Some(json!({"kind": "page", "title": "Albums", "published": true})),
    )
    .await;
  assert_eq!(
    (st, page["slug"].as_str()),
    (StatusCode::CREATED, Some("albums-page"))
  );
  // Provided and reserved slug: rejected.
  for slug in ["albums", "api", "feed", "media"] {
    let (st, _) = s
      .admin(
        Method::POST,
        "/api/texts",
        Some(json!({"kind": "page", "title": "x", "slug": slug})),
      )
      .await;
    assert_eq!(st, StatusCode::CONFLICT, "{slug}");
  }
  // "sitemap.xml" is not a valid slug anyway (the dot is forbidden).
  let (st, _) = s
    .admin(
      Method::POST,
      "/api/texts",
      Some(json!({"kind": "page", "title": "x", "slug": "sitemap.xml"})),
    )
    .await;
  assert_eq!(st, StatusCode::BAD_REQUEST);
  // An essay lives under /essays: "albums" is allowed there.
  let (st, essay) = s
    .admin(
      Method::POST,
      "/api/texts",
      Some(json!({"kind": "essay", "title": "Albums", "published": true})),
    )
    .await;
  assert_eq!(
    (st, essay["slug"].as_str()),
    (StatusCode::CREATED, Some("albums"))
  );
  // But it cannot become a page with this slug.
  let id = essay["id"].as_i64().unwrap();
  assert_eq!(
    s.admin(
      Method::PATCH,
      &format!("/api/texts/{id}"),
      Some(json!({"kind": "page"}))
    )
    .await
    .0,
    StatusCode::CONFLICT
  );
  let (st, ok) = s
    .admin(
      Method::PATCH,
      &format!("/api/texts/{id}"),
      Some(json!({"kind": "page", "slug": "nos-albums"})),
    )
    .await;
  assert_eq!(
    (st, ok["slug"].as_str()),
    (StatusCode::OK, Some("nos-albums"))
  );
}

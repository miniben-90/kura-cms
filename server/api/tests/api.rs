//! Phase 4 tests: API resources, visibility, write permissions, OpenAPI.

use api::{config::Config, routes, seed, state::AppState};
use axum::{
  Router,
  body::Body,
  http::{Method, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

#[derive(Clone)]
enum Who {
  Anon,
  Cookie(String),
  Bearer(String),
}

struct Api {
  app: Router,
  admin: Who,
}

async fn api() -> Api {
  let db = crate::db::migrated().await;
  assert!(seed::run(&db).await.unwrap());
  let storage = tempfile::tempdir().unwrap();
  let config = Config::for_tests(storage.path().to_path_buf());
  let app = routes::router(AppState::new(db, config));
  let mut api = Api {
    app,
    admin: Who::Anon,
  };
  let res = api
    .raw(
      Method::POST,
      "/api/sessions",
      Some(json!({"email": seed::ADMIN_EMAIL, "password": seed::ADMIN_PASSWORD})),
      Who::Anon,
    )
    .await;
  let set = res
    .headers()
    .get(header::SET_COOKIE)
    .unwrap()
    .to_str()
    .unwrap()
    .to_owned();
  api.admin = Who::Cookie(set.split(';').next().unwrap().to_owned());
  api
}

impl Api {
  async fn raw(
    &self,
    method: Method,
    uri: &str,
    body: Option<Value>,
    who: Who,
  ) -> axum::http::Response<Body> {
    let mut req = Request::builder().method(method).uri(uri);
    match who {
      Who::Anon => {}
      Who::Cookie(c) => req = req.header(header::COOKIE, c),
      Who::Bearer(t) => req = req.header(header::AUTHORIZATION, format!("Bearer {t}")),
    }
    let req = match body {
      Some(b) => req
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(b.to_string())),
      None => req.body(Body::empty()),
    }
    .unwrap();
    self.app.clone().oneshot(req).await.unwrap()
  }

  async fn call(
    &self,
    method: Method,
    uri: &str,
    body: Option<Value>,
    who: &Who,
  ) -> (StatusCode, Value) {
    let res = self.raw(method, uri, body, who.clone()).await;
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (
      status,
      serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
  }

  async fn get(&self, uri: &str, who: &Who) -> (StatusCode, Value) {
    self.call(Method::GET, uri, None, who).await
  }
  async fn anon(&self, uri: &str) -> (StatusCode, Value) {
    self.get(uri, &Who::Anon).await
  }
  async fn admin_get(&self, uri: &str) -> (StatusCode, Value) {
    self.get(uri, &self.admin.clone()).await
  }
  async fn send(&self, method: Method, uri: &str, body: Value) -> (StatusCode, Value) {
    self
      .call(method, uri, Some(body), &self.admin.clone())
      .await
  }

  /// Creates an API token (as admin) and returns the matching identity.
  async fn token(&self, scope: &str) -> Who {
    let (st, v) = self
      .send(
        Method::POST,
        "/api/tokens",
        json!({"name": "t", "scope": scope}),
      )
      .await;
    assert_eq!(st, StatusCode::CREATED);
    Who::Bearer(v["token"].as_str().unwrap().to_owned())
  }

  /// Id of a resource found by slug (as admin: everything is visible).
  async fn id_of(&self, resource: &str, slug: &str) -> i64 {
    let (_, v) = self
      .admin_get(&format!("/api/{resource}?slug={slug}"))
      .await;
    v["data"][0]["id"]
      .as_i64()
      .unwrap_or_else(|| panic!("{resource} {slug} not found: {v}"))
  }
}

fn slugs(list: &Value) -> Vec<String> {
  list["data"]
    .as_array()
    .unwrap()
    .iter()
    .filter_map(|x| x["slug"].as_str().map(str::to_owned))
    .collect()
}

// ---------------------------------------------------------------------------
// Visibility
// ---------------------------------------------------------------------------

#[tokio::test]
async fn anonymous_sees_only_public_published_content() {
  let a = api().await;
  let (st, list) = a.anon("/api/photos?sort=title").await;
  assert_eq!(st, StatusCode::OK);
  // Seed: 3 public, 1 unlisted, 1 private, 1 deleted.
  assert_eq!(slugs(&list), ["andromede", "nebuleuse-orion", "pleiades"]);
  assert_eq!(list["meta"]["total"], 3);
  // Internal fields hidden from the anonymous visitor.
  let first = &list["data"][0];
  assert!(
    first.get("internal_id").is_none()
      && first.get("filename").is_none()
      && first.get("original_url").is_none()
      && first.get("deleted_at").is_none()
  );
}

#[tokio::test]
async fn authenticated_sees_unlisted_and_private_but_never_deleted() {
  let a = api().await;
  let (_, list) = a.admin_get("/api/photos?sort=title").await;
  let s = slugs(&list);
  assert_eq!(list["meta"]["total"], 5);
  assert!(s.contains(&"rosette".into()) && s.contains(&"essai-flou".into()));
  assert!(!s.contains(&"corbeille".into()));
  assert!(list["data"][0].get("filename").is_some());
  assert!(
    list["data"][0]["original_url"]
      .as_str()
      .is_some_and(|u| u.starts_with("/media/") && u.contains("/original?v="))
  );
}

#[tokio::test]
async fn unlisted_and_private_are_404_for_anonymous_even_by_id() {
  let a = api().await;
  for slug in ["rosette", "essai-flou"] {
    let id = a.id_of("photos", slug).await;
    assert_eq!(
      a.anon(&format!("/api/photos/{id}")).await.0,
      StatusCode::NOT_FOUND,
      "{slug}"
    );
    assert_eq!(
      a.admin_get(&format!("/api/photos/{id}")).await.0,
      StatusCode::OK,
      "{slug}"
    );
  }
}

#[tokio::test]
async fn invalid_credentials_are_401_not_anonymous() {
  let a = api().await;
  let (st, _) = a
    .get("/api/photos", &Who::Cookie("kura_cms_session=bidon".into()))
    .await;
  assert_eq!(st, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn album_with_hidden_ancestor_is_hidden_from_anonymous() {
  let a = api().await;
  let root = a.id_of("albums", "astrophotographie").await;
  let child = a.id_of("albums", "nebuleuses").await;

  let (_, tree) = a.anon("/api/albums/tree").await;
  assert_eq!(tree[0]["slug"], "astrophotographie");
  assert_eq!(tree[0]["children"].as_array().unwrap().len(), 2);

  let (st, _) = a
    .send(
      Method::PATCH,
      &format!("/api/albums/{root}"),
      json!({"visibility": "private"}),
    )
    .await;
  assert_eq!(st, StatusCode::OK);

  // The children stay "public" but become inaccessible to the anonymous visitor.
  assert_eq!(a.anon("/api/albums/tree").await.1, json!([]));
  assert_eq!(
    a.anon(&format!("/api/albums/{child}")).await.0,
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    a.anon(&format!("/api/albums/{child}/photos")).await.0,
    StatusCode::NOT_FOUND
  );
  assert_eq!(a.anon("/api/albums").await.1["meta"]["total"], 0);
  // The admin still sees everything.
  assert_eq!(
    a.admin_get(&format!("/api/albums/{child}")).await.0,
    StatusCode::OK
  );
  assert_eq!(
    a.admin_get("/api/albums/tree").await.1[0]["children"]
      .as_array()
      .unwrap()
      .len(),
    2
  );
}

#[tokio::test]
async fn album_photos_follow_manual_order_and_visibility() {
  let a = api().await;
  let album = a.id_of("albums", "nebuleuses").await;

  // Admin: Rosette (unlisted) then Orion, in manual order.
  let (_, admin) = a.admin_get(&format!("/api/albums/{album}/photos")).await;
  assert_eq!(slugs(&admin), ["rosette", "nebuleuse-orion"]);
  // Anonymous: the unlisted photo disappears.
  let (_, anon) = a.anon(&format!("/api/albums/{album}/photos")).await;
  assert_eq!(slugs(&anon), ["nebuleuse-orion"]);

  // Reorder.
  let rosette = a.id_of("photos", "rosette").await;
  let orion = a.id_of("photos", "nebuleuse-orion").await;
  let (st, _) = a
    .send(
      Method::PUT,
      &format!("/api/albums/{album}/photos"),
      json!({"photo_ids": [orion, rosette]}),
    )
    .await;
  assert_eq!(st, StatusCode::NO_CONTENT);
  let (_, admin) = a.admin_get(&format!("/api/albums/{album}/photos")).await;
  assert_eq!(slugs(&admin), ["nebuleuse-orion", "rosette"]);

  // Detail: counters filtered by visibility.
  assert_eq!(
    a.admin_get(&format!("/api/albums/{album}")).await.1["photo_count"],
    2
  );
  assert_eq!(
    a.anon(&format!("/api/albums/{album}")).await.1["photo_count"],
    1
  );

  // Missing photo: 400, nothing is modified.
  let (st, _) = a
    .send(
      Method::PUT,
      &format!("/api/albums/{album}/photos"),
      json!({"photo_ids": [orion, 99999]}),
    )
    .await;
  assert_eq!(st, StatusCode::BAD_REQUEST);
  assert_eq!(
    slugs(&a.admin_get(&format!("/api/albums/{album}/photos")).await.1),
    ["nebuleuse-orion", "rosette"]
  );
}

#[tokio::test]
async fn scheduled_publication_hides_content_until_its_date() {
  let a = api().await;
  let id = a.id_of("photos", "pleiades").await;
  let (st, _) = a
    .send(
      Method::PATCH,
      &format!("/api/photos/{id}"),
      json!({"published_at": "2999-01-01T00:00:00Z"}),
    )
    .await;
  assert_eq!(st, StatusCode::OK);
  assert_eq!(
    a.anon(&format!("/api/photos/{id}")).await.0,
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    a.admin_get(&format!("/api/photos/{id}")).await.0,
    StatusCode::OK
  );
  // `null` clears the date: visible again.
  a.send(
    Method::PATCH,
    &format!("/api/photos/{id}"),
    json!({"published_at": null}),
  )
  .await;
  assert_eq!(a.anon(&format!("/api/photos/{id}")).await.0, StatusCode::OK);
}

// ---------------------------------------------------------------------------
// Conventions: pagination, sorting, filters
// ---------------------------------------------------------------------------

#[tokio::test]
async fn pagination_sort_and_filters() {
  let a = api().await;
  let (_, p1) = a.anon("/api/photos?per_page=2&page=1&sort=title").await;
  let (_, p2) = a.anon("/api/photos?per_page=2&page=2&sort=title").await;
  assert_eq!(
    p1["meta"],
    json!({"page": 1, "per_page": 2, "total": 3, "total_pages": 2})
  );
  assert_eq!(slugs(&p1), ["andromede", "nebuleuse-orion"]);
  assert_eq!(slugs(&p2), ["pleiades"]);

  let (_, desc) = a.anon("/api/photos?sort=-title").await;
  assert_eq!(slugs(&desc), ["pleiades", "nebuleuse-orion", "andromede"]);

  let (st, err) = a.anon("/api/photos?sort=password").await;
  assert_eq!(st, StatusCode::BAD_REQUEST);
  assert_eq!(err["error"]["code"], "bad_request");

  // Tag (case ignored) and search.
  assert_eq!(
    slugs(&a.anon("/api/photos?tag=HIVER").await.1),
    ["nebuleuse-orion"]
  );
  assert_eq!(slugs(&a.anon("/api/photos?q=andr").await.1), ["andromede"]);
  assert_eq!(
    a.anon("/api/photos?q=%25").await.1["meta"]["total"],
    0,
    "% is literal, not a wildcard"
  );
  // per_page bounded.
  assert_eq!(
    a.anon("/api/photos?per_page=9999").await.1["meta"]["per_page"],
    200
  );
  // page bounded: u64::MAX must not overflow the offset (panic in debug, wrapped offset in release).
  let (st, huge) = a
    .anon("/api/photos?per_page=200&page=18446744073709551615")
    .await;
  assert_eq!(st, StatusCode::OK);
  assert_eq!(
    (
      huge["meta"]["page"].as_u64(),
      huge["data"].as_array().map(Vec::len)
    ),
    (Some(1_000_000), Some(0))
  );
}

// ---------------------------------------------------------------------------
// Write permissions
// ---------------------------------------------------------------------------

#[tokio::test]
async fn writes_require_authentication_and_write_scope() {
  let a = api().await;
  let body = json!({"title": "Nouveau"});
  assert_eq!(
    a.call(Method::POST, "/api/albums", Some(body.clone()), &Who::Anon)
      .await
      .0,
    StatusCode::UNAUTHORIZED
  );

  let read = a.token("read").await;
  let write = a.token("write").await;
  assert_eq!(
    a.call(Method::POST, "/api/albums", Some(body.clone()), &read)
      .await
      .0,
    StatusCode::FORBIDDEN
  );
  assert_eq!(
    a.call(Method::POST, "/api/albums", Some(body), &write)
      .await
      .0,
    StatusCode::CREATED
  );
  // A read token sees non-public content.
  assert_eq!(a.get("/api/photos", &read).await.1["meta"]["total"], 5);
}

// ---------------------------------------------------------------------------
// Albums
// ---------------------------------------------------------------------------

#[tokio::test]
async fn album_crud_slugs_and_tree_rules() {
  let a = api().await;
  let root = a.id_of("albums", "astrophotographie").await;

  let (st, first) = a
    .send(
      Method::POST,
      "/api/albums",
      json!({"title": "Lune & planètes", "parent_id": root}),
    )
    .await;
  assert_eq!(
    (st, first["slug"].as_str()),
    (StatusCode::CREATED, Some("lune-planetes"))
  );
  assert_eq!(
    first["position"], 2,
    "placed at the end of the albums with the same parent"
  );
  let (_, second) = a
    .send(
      Method::POST,
      "/api/albums",
      json!({"title": "Lune & planètes"}),
    )
    .await;
  assert_eq!(second["slug"], "lune-planetes-2");

  // Explicit slug already taken: 409. Malformed slug: 400.
  assert_eq!(
    a.send(
      Method::POST,
      "/api/albums",
      json!({"title": "x", "slug": "galaxies"})
    )
    .await
    .0,
    StatusCode::CONFLICT
  );
  assert_eq!(
    a.send(
      Method::POST,
      "/api/albums",
      json!({"title": "x", "slug": "Not Good"})
    )
    .await
    .0,
    StatusCode::BAD_REQUEST
  );
  // Parent inexistant.
  assert_eq!(
    a.send(
      Method::POST,
      "/api/albums",
      json!({"title": "x", "parent_id": 9999})
    )
    .await
    .0,
    StatusCode::BAD_REQUEST
  );

  // An album cannot become its own descendant.
  let child = first["id"].as_i64().unwrap();
  let (st, _) = a
    .send(
      Method::PATCH,
      &format!("/api/albums/{root}"),
      json!({"parent_id": child}),
    )
    .await;
  assert_eq!(st, StatusCode::BAD_REQUEST);

  // `null` clears a field, its absence keeps it.
  a.send(
    Method::PATCH,
    &format!("/api/albums/{child}"),
    json!({"summary": "court"}),
  )
  .await;
  let (_, v) = a
    .send(
      Method::PATCH,
      &format!("/api/albums/{child}"),
      json!({"title": "Lune"}),
    )
    .await;
  assert_eq!(
    (v["title"].as_str(), v["summary"].as_str()),
    (Some("Lune"), Some("court"))
  );
  let (_, v) = a
    .send(
      Method::PATCH,
      &format!("/api/albums/{child}"),
      json!({"summary": null}),
    )
    .await;
  assert!(v["summary"].is_null());

  // Deletion: rejected while sub-albums remain, then soft delete.
  assert_eq!(
    a.call(
      Method::DELETE,
      &format!("/api/albums/{root}"),
      None,
      &a.admin.clone()
    )
    .await
    .0,
    StatusCode::CONFLICT
  );
  assert_eq!(
    a.call(
      Method::DELETE,
      &format!("/api/albums/{child}"),
      None,
      &a.admin.clone()
    )
    .await
    .0,
    StatusCode::NO_CONTENT
  );
  assert_eq!(
    a.admin_get(&format!("/api/albums/{child}")).await.0,
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    a.call(
      Method::DELETE,
      &format!("/api/albums/{child}"),
      None,
      &a.admin.clone()
    )
    .await
    .0,
    StatusCode::NOT_FOUND
  );
}

// ---------------------------------------------------------------------------
// Photos, tags, categories
// ---------------------------------------------------------------------------

#[tokio::test]
async fn photo_patch_validation_and_soft_delete() {
  let a = api().await;
  let id = a.id_of("photos", "pleiades").await;
  let uri = format!("/api/photos/{id}");

  let (st, v) = a.send(Method::PATCH, &uri, json!({"title": "Les Pléiades", "license": "y,s", "max_download": "original", "featured": true})).await;
  assert_eq!(st, StatusCode::OK);
  assert_eq!(
    (
      v["title"].as_str(),
      v["license"].as_str(),
      v["max_download"].as_str()
    ),
    (Some("Les Pléiades"), Some("y,s"), Some("original"))
  );

  assert_eq!(
    a.send(Method::PATCH, &uri, json!({"license": "oups"}))
      .await
      .0,
    StatusCode::BAD_REQUEST
  );
  assert_eq!(
    a.send(Method::PATCH, &uri, json!({"visibility": "secret"}))
      .await
      .0,
    StatusCode::BAD_REQUEST
  );
  assert_eq!(
    a.send(Method::PATCH, &uri, json!({"slug": "andromede"}))
      .await
      .0,
    StatusCode::CONFLICT
  );
  assert_eq!(
    a.send(Method::PATCH, &uri, json!({"slug": "pleiades"}))
      .await
      .0,
    StatusCode::OK,
    "its own slug stays valid"
  );

  assert_eq!(
    a.call(Method::DELETE, &uri, None, &a.admin.clone()).await.0,
    StatusCode::NO_CONTENT
  );
  assert_eq!(a.anon(&uri).await.0, StatusCode::NOT_FOUND);
  assert_eq!(a.admin_get(&uri).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn tags_are_case_insensitive_and_private_tags_do_not_leak() {
  let a = api().await;
  let orion = a.id_of("photos", "nebuleuse-orion").await;
  let secret = a.id_of("photos", "essai-flou").await;

  // "Ciel Profond" reuses the existing tag "ciel profond".
  let (st, _) = a
    .send(
      Method::PUT,
      &format!("/api/photos/{orion}/tags"),
      json!({"tags": ["Ciel Profond", "  nébuleuse  ", "ciel profond"]}),
    )
    .await;
  assert_eq!(st, StatusCode::NO_CONTENT);
  let (_, detail) = a.anon(&format!("/api/photos/{orion}")).await;
  assert_eq!(detail["tags"], json!(["ciel profond", "nébuleuse"]));

  // Tag only attached to a private photo: invisible to the anonymous visitor.
  a.send(
    Method::PUT,
    &format!("/api/photos/{secret}/tags"),
    json!({"tags": ["confidentiel"]}),
  )
  .await;
  let names = |v: &Value| {
    v["data"]
      .as_array()
      .unwrap()
      .iter()
      .map(|t| t["name"].as_str().unwrap().to_owned())
      .collect::<Vec<_>>()
  };
  assert!(!names(&a.anon("/api/tags").await.1).contains(&"confidentiel".to_owned()));
  assert!(names(&a.admin_get("/api/tags").await.1).contains(&"confidentiel".to_owned()));

  assert_eq!(
    a.send(
      Method::PUT,
      &format!("/api/photos/{orion}/tags"),
      json!({"tags": ["   "]})
    )
    .await
    .0,
    StatusCode::BAD_REQUEST
  );
}

#[tokio::test]
async fn tag_usage_and_merge() {
  let a = api().await;
  let orion = a.id_of("photos", "nebuleuse-orion").await;
  let andromede = a.id_of("photos", "andromede").await;
  let private = a.id_of("photos", "essai-flou").await;
  let album = a.id_of("albums", "galaxies").await;
  for (uri, tags) in [
    (
      format!("/api/photos/{orion}/tags"),
      json!(["amas", "amas ouvert"]),
    ),
    (
      format!("/api/photos/{andromede}/tags"),
      json!(["amas ouvert"]),
    ),
    (format!("/api/photos/{private}/tags"), json!(["amas"])),
    (format!("/api/albums/{album}/tags"), json!(["amas"])),
  ] {
    let st = a.send(Method::PUT, &uri, json!({ "tags": tags })).await.0;
    assert_eq!(st, StatusCode::NO_CONTENT, "{uri}");
  }
  let find = |list: &Value, name: &str| {
    list["data"]
      .as_array()
      .unwrap()
      .iter()
      .find(|t| t["name"] == name)
      .cloned()
  };
  let tags = a.admin_get("/api/tags?q=amas").await.1;
  let amas = find(&tags, "amas").unwrap();
  let ouvert = find(&tags, "amas ouvert").unwrap();
  assert_eq!(amas["usage"], json!({"photos": 2, "albums": 1, "texts": 0}));
  assert_eq!(
    ouvert["usage"],
    json!({"photos": 2, "albums": 0, "texts": 0})
  );
  assert!(
    find(&a.anon("/api/tags?q=amas").await.1, "amas").unwrap()["usage"].is_null(),
    "no usage for a visitor (it would count private content)"
  );

  let (amas_id, ouvert_id) = (amas["id"].as_i64().unwrap(), ouvert["id"].as_i64().unwrap());
  let merge = |id: i64| format!("/api/tags/{id}/merge");
  assert_eq!(
    a.call(
      Method::POST,
      &merge(amas_id),
      Some(json!({"into": ouvert_id})),
      &Who::Anon
    )
    .await
    .0,
    StatusCode::UNAUTHORIZED
  );
  assert_eq!(
    a.send(Method::POST, &merge(amas_id), json!({"into": amas_id}))
      .await
      .0,
    StatusCode::BAD_REQUEST,
    "not into itself"
  );
  assert_eq!(
    a.send(Method::POST, &merge(amas_id), json!({"into": 99_999}))
      .await
      .0,
    StatusCode::BAD_REQUEST,
    "unknown target"
  );

  // "amas" into "amas ouvert": Orion carried both and keeps one; the private photo and the album move over.
  let (st, merged) = a
    .send(Method::POST, &merge(amas_id), json!({"into": ouvert_id}))
    .await;
  assert_eq!(st, StatusCode::OK);
  assert_eq!(merged["name"], "amas ouvert");
  assert_eq!(
    merged["usage"],
    json!({"photos": 3, "albums": 1, "texts": 0})
  );
  assert_eq!(
    a.admin_get(&format!("/api/photos/{orion}")).await.1["tags"],
    json!(["amas ouvert"])
  );
  assert_eq!(
    a.admin_get(&format!("/api/albums/{album}")).await.1["tags"],
    json!(["amas ouvert"])
  );
  assert!(find(&a.admin_get("/api/tags?q=amas").await.1, "amas").is_none());
  assert_eq!(
    a.send(Method::POST, &merge(amas_id), json!({"into": ouvert_id}))
      .await
      .0,
    StatusCode::NOT_FOUND,
    "the merged tag is gone"
  );

  // A photo in the trash is not counted.
  assert_eq!(
    a.call(
      Method::DELETE,
      &format!("/api/photos/{private}"),
      None,
      &a.admin.clone()
    )
    .await
    .0,
    StatusCode::NO_CONTENT
  );
  let tags = a.admin_get("/api/tags?q=amas").await.1;
  assert_eq!(
    find(&tags, "amas ouvert").unwrap()["usage"],
    json!({"photos": 2, "albums": 1, "texts": 0})
  );
}

#[tokio::test]
async fn categories_crud_and_assignment() {
  let a = api().await;
  let (st, cat) = a
    .send(
      Method::POST,
      "/api/categories",
      json!({"title": "Système solaire"}),
    )
    .await;
  assert_eq!(
    (st, cat["slug"].as_str()),
    (StatusCode::CREATED, Some("systeme-solaire"))
  );
  let cat_id = cat["id"].as_i64().unwrap();

  let photo = a.id_of("photos", "andromede").await;
  assert_eq!(
    a.send(
      Method::PUT,
      &format!("/api/photos/{photo}/categories"),
      json!({"category_ids": [cat_id]})
    )
    .await
    .0,
    StatusCode::NO_CONTENT
  );
  assert_eq!(
    a.send(
      Method::PUT,
      &format!("/api/photos/{photo}/categories"),
      json!({"category_ids": [9999]})
    )
    .await
    .0,
    StatusCode::BAD_REQUEST
  );
  assert_eq!(
    slugs(&a.anon("/api/photos?category=systeme-solaire").await.1),
    ["andromede"]
  );
  // Category used by public content: visible to the anonymous visitor.
  assert!(slugs(&a.anon("/api/categories").await.1).contains(&"systeme-solaire".to_owned()));

  // What is filed under it: for the administration only, photos and albums in the trash not counted.
  let private = a.id_of("photos", "essai-flou").await;
  let album = a.id_of("albums", "galaxies").await;
  for (uri, ids) in [
    (format!("/api/photos/{private}/categories"), json!([cat_id])),
    (format!("/api/albums/{album}/categories"), json!([cat_id])),
  ] {
    let st = a
      .send(Method::PUT, &uri, json!({"category_ids": ids}))
      .await
      .0;
    assert_eq!(st, StatusCode::NO_CONTENT, "{uri}");
  }
  let usage = |list: &Value| {
    list["data"]
      .as_array()
      .unwrap()
      .iter()
      .find(|c| c["id"].as_i64() == Some(cat_id))
      .map(|c| c["usage"].clone())
      .unwrap()
  };
  assert_eq!(
    usage(&a.admin_get("/api/categories").await.1),
    json!({"photos": 2, "albums": 1, "texts": 0})
  );
  assert_eq!(
    a.call(
      Method::DELETE,
      &format!("/api/photos/{private}"),
      None,
      &a.admin.clone()
    )
    .await
    .0,
    StatusCode::NO_CONTENT
  );
  assert_eq!(
    usage(&a.admin_get("/api/categories").await.1),
    json!({"photos": 1, "albums": 1, "texts": 0}),
    "a photo in the trash is not counted"
  );
  assert!(
    usage(&a.anon("/api/categories").await.1).is_null(),
    "no usage for a visitor (it would count private content)"
  );

  assert_eq!(
    a.call(
      Method::DELETE,
      &format!("/api/categories/{cat_id}"),
      None,
      &a.admin.clone()
    )
    .await
    .0,
    StatusCode::NO_CONTENT
  );
  assert_eq!(
    slugs(&a.anon("/api/photos?category=systeme-solaire").await.1),
    Vec::<String>::new()
  );
}

// ---------------------------------------------------------------------------
// Texts and settings
// ---------------------------------------------------------------------------

#[tokio::test]
async fn drafts_are_private_until_published() {
  let a = api().await;
  let (st, draft) = a
    .send(
      Method::POST,
      "/api/texts",
      json!({"title": "Secret draft", "draft": "unfinished", "published": false}),
    )
    .await;
  assert_eq!(st, StatusCode::CREATED);
  let id = draft["id"].as_i64().unwrap();
  assert!(draft["published_at"].is_null());

  assert!(!slugs(&a.anon("/api/texts").await.1).contains(&"brouillon-secret".to_owned()));
  assert_eq!(
    a.anon(&format!("/api/texts/{id}")).await.0,
    StatusCode::NOT_FOUND
  );
  let (_, admin_view) = a.admin_get(&format!("/api/texts/{id}")).await;
  assert_eq!(admin_view["draft"], "unfinished");

  // First publication: the date is set automatically; the draft stays hidden from the anonymous visitor.
  let (_, published) = a
    .send(
      Method::PATCH,
      &format!("/api/texts/{id}"),
      json!({"published": true, "content": "Version finale"}),
    )
    .await;
  assert!(!published["published_at"].is_null());
  let (st, anon_view) = a.anon(&format!("/api/texts/{id}")).await;
  assert_eq!(st, StatusCode::OK);
  assert_eq!(anon_view["content"], "Version finale");
  assert!(anon_view.get("draft").is_none(), "the draft must not leak");

  // Filter by kind.
  assert_eq!(slugs(&a.anon("/api/texts?kind=page").await.1), ["a-propos"]);
  // Missing featured image.
  assert_eq!(
    a.send(
      Method::PATCH,
      &format!("/api/texts/{id}"),
      json!({"featured_image_id": 9999})
    )
    .await
    .0,
    StatusCode::BAD_REQUEST
  );
  // Permanent deletion.
  assert_eq!(
    a.call(
      Method::DELETE,
      &format!("/api/texts/{id}"),
      None,
      &a.admin.clone()
    )
    .await
    .0,
    StatusCode::NO_CONTENT
  );
  assert_eq!(
    a.admin_get(&format!("/api/texts/{id}")).await.0,
    StatusCode::NOT_FOUND
  );
}

#[tokio::test]
async fn settings_public_prefix_and_validation() {
  let a = api().await;
  // Seed: site.title, site.theme, site.language and site.languages (public).
  let keys = |v: &Value| {
    v.as_array()
      .unwrap()
      .iter()
      .map(|s| s["key"].as_str().unwrap().to_owned())
      .collect::<Vec<_>>()
  };
  assert_eq!(
    keys(&a.anon("/api/settings").await.1),
    [
      "site.language",
      "site.languages",
      "site.theme",
      "site.title"
    ]
  );

  let (st, v) = a
    .send(
      Method::PUT,
      "/api/settings/smtp.password",
      json!({"value": "s3cret"}),
    )
    .await;
  assert_eq!((st, v["value"].as_str()), (StatusCode::OK, Some("s3cret")));
  assert!(!keys(&a.anon("/api/settings").await.1).contains(&"smtp.password".to_owned()));
  assert_eq!(
    a.anon("/api/settings/smtp.password").await.0,
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    a.admin_get("/api/settings/smtp.password").await.0,
    StatusCode::OK
  );

  // Replacement, structured JSON value, invalid key, anonymous rejected.
  let (_, v) = a
    .send(
      Method::PUT,
      "/api/settings/site.labels",
      json!({"value": {"fr": "Ciel profond"}}),
    )
    .await;
  assert_eq!(v["value"]["fr"], "Ciel profond");
  assert_eq!(
    a.send(
      Method::PUT,
      "/api/settings/Mauvaise%20Cl%C3%A9",
      json!({"value": 1})
    )
    .await
    .0,
    StatusCode::BAD_REQUEST
  );
  assert_eq!(
    a.call(
      Method::PUT,
      "/api/settings/site.x",
      Some(json!({"value": 1})),
      &Who::Anon
    )
    .await
    .0,
    StatusCode::UNAUTHORIZED
  );
  assert_eq!(
    a.call(
      Method::DELETE,
      "/api/settings/smtp.password",
      None,
      &a.admin.clone()
    )
    .await
    .0,
    StatusCode::NO_CONTENT
  );
}

// ---------------------------------------------------------------------------
// OpenAPI
// ---------------------------------------------------------------------------

#[tokio::test]
async fn openapi_documents_every_resource() {
  let a = api().await;
  let (st, spec) = a.anon("/api/openapi.json").await;
  assert_eq!(st, StatusCode::OK);
  let paths = spec["paths"].as_object().unwrap();
  for p in [
    "/api/health",
    "/api/sessions",
    "/api/me",
    "/api/tokens",
    "/api/albums",
    "/api/albums/tree",
    "/api/albums/{id}",
    "/api/albums/{id}/photos",
    "/api/photos",
    "/api/photos/{id}",
    "/api/texts",
    "/api/texts/{id}",
    "/api/tags",
    "/api/categories",
    "/api/settings",
    "/api/settings/{key}",
  ] {
    assert!(paths.contains_key(p), "undocumented route: {p}");
  }
  assert!(spec["components"]["securitySchemes"]["session"].is_object());
  assert!(spec["components"]["securitySchemes"]["bearer"].is_object());
  // No route without a tag (the docs must stay readable).
  for (path, item) in paths {
    for (method, op) in item.as_object().unwrap() {
      assert!(
        op["tags"].as_array().is_some_and(|t| !t.is_empty()),
        "{method} {path} without a tag"
      );
    }
  }
}

/// The contract versioned in `docs/openapi.json` and `docs/openapi.yaml` (read by `yarn gen:api`) must reflect the code.
/// To regenerate both: `UPDATE_OPENAPI=1 cargo test -p api --test integration committed_openapi`.
#[test]
fn committed_openapi_file_is_up_to_date() {
  let docs = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs");
  let spec = routes::openapi();
  let json = spec.to_pretty_json().unwrap();
  let yaml = spec.to_yaml().unwrap();
  if std::env::var_os("UPDATE_OPENAPI").is_some() {
    // Written as bytes: UTF-8 with LF line endings whatever the platform.
    std::fs::write(format!("{docs}/openapi.json"), json.as_bytes()).unwrap();
    std::fs::write(format!("{docs}/openapi.yaml"), yaml.as_bytes()).unwrap();
    return;
  }
  let stale = "UPDATE_OPENAPI=1 cargo test -p api --test integration committed_openapi";
  let committed = std::fs::read_to_string(format!("{docs}/openapi.json"))
    .unwrap_or_else(|_| panic!("docs/openapi.json missing: {stale}"));
  let committed: Value = serde_json::from_str(&committed).unwrap();
  let current: Value = serde_json::from_str(&json).unwrap();
  assert_eq!(committed, current, "docs/openapi.json is stale: {stale}");
  // The YAML is compared as text (a Windows checkout may have turned LF into CRLF).
  let committed = std::fs::read_to_string(format!("{docs}/openapi.yaml"))
    .unwrap_or_else(|_| panic!("docs/openapi.yaml missing: {stale}"));
  assert!(
    committed.replace("\r\n", "\n") == yaml,
    "docs/openapi.yaml is stale: {stale}"
  );
}

// ---------------------------------------------------------------------------
// Additions for the administration interface: archive, date filters, featured albums, albums ↔ photos
// ---------------------------------------------------------------------------

#[tokio::test]
async fn archive_counts_photos_per_year_and_month() {
  let a = api().await;
  // Seed: captures in 2024 (Jan ×1, Feb ×2) and 2023 (Oct ×1, Nov ×1); a deleted photo is not counted.
  let (st, v) = a.admin_get("/api/photos/archive?by=captured").await;
  assert_eq!(st, StatusCode::OK);
  assert_eq!(
    v,
    json!([
        {"year": 2024, "count": 3, "months": [{"month": 2, "count": 2}, {"month": 1, "count": 1}]},
        {"year": 2023, "count": 2, "months": [{"month": 11, "count": 1}, {"month": 10, "count": 1}]},
    ])
  );
  // Default publication: everything in March 2024 (5 photos not deleted).
  let (_, v) = a.admin_get("/api/photos/archive").await;
  assert_eq!(
    v,
    json!([{"year": 2024, "count": 5, "months": [{"month": 3, "count": 5}]}])
  );
  let (_, v) = a.admin_get("/api/photos/archive?by=uploaded").await;
  assert_eq!(v.as_array().unwrap().len(), 1, "all uploaded the same year");
  assert_eq!(
    a.admin_get("/api/photos/archive?by=nimporte").await.0,
    StatusCode::BAD_REQUEST
  );
  // Reserved to logged-in users; the route is not mistaken for /photos/{id}.
  assert_eq!(
    a.anon("/api/photos/archive").await.0,
    StatusCode::UNAUTHORIZED
  );

  // A deleted photo disappears from the archive.
  let id = a.id_of("photos", "andromede").await;
  a.send(Method::DELETE, &format!("/api/photos/{id}"), json!(null))
    .await;
  let (_, v) = a.admin_get("/api/photos/archive?by=captured").await;
  assert_eq!(v[1]["count"], 1);
}

/// The capture date keeps the camera's time zone. PostgreSQL's `timestamptz` only keeps the instant: without
/// `captured_offset`, a photo taken on 1 March at 00:30 (+02:00) came back as 29 February 22:30 UTC
/// (wrong day on the site, wrong month in the archive).
#[tokio::test]
async fn capture_date_keeps_the_camera_time_zone() {
  let a = api().await;
  let id = a.id_of("photos", "andromede").await;
  let (st, _) = a
    .send(
      Method::PATCH,
      &format!("/api/photos/{id}"),
      json!({"captured_at": "2024-03-01T00:30:00+02:00"}),
    )
    .await;
  assert_eq!(st, StatusCode::OK);
  let (_, photo) = a.admin_get(&format!("/api/photos/{id}")).await;
  assert_eq!(photo["captured_at"], "2024-03-01T00:30:00+02:00");

  let (_, v) = a.admin_get("/api/photos/archive?by=captured").await;
  let march = v[0]["months"]
    .as_array()
    .unwrap()
    .iter()
    .find(|m| m["month"] == 3);
  assert_eq!(
    (v[0]["year"].clone(), march.map(|m| m["count"].clone())),
    (json!(2024), Some(json!(1))),
    "counted in March (camera time), not February (UTC): {v}"
  );

  // Cleared: no date, no offset left behind.
  a.send(
    Method::PATCH,
    &format!("/api/photos/{id}"),
    json!({"captured_at": null}),
  )
  .await;
  let (_, photo) = a.admin_get(&format!("/api/photos/{id}")).await;
  assert!(photo["captured_at"].is_null());
}

#[tokio::test]
async fn photos_can_be_filtered_by_publication_and_upload_dates() {
  let a = api().await;
  let slugs_of = |v: &Value| {
    let mut s = slugs(v);
    s.sort();
    s
  };
  let (_, all) = a.admin_get("/api/photos?published_after=2024-03-01T00:00:00Z&published_before=2024-04-01T00:00:00Z&per_page=100").await;
  assert_eq!(all["meta"]["total"], 5);
  let (_, none) = a
    .admin_get("/api/photos?published_after=2024-04-01T00:00:00Z")
    .await;
  assert_eq!(none["meta"]["total"], 0);
  let (_, before) = a
    .admin_get("/api/photos?published_before=2024-03-01T00:00:00Z")
    .await;
  assert_eq!(before["meta"]["total"], 0);
  // "Latest import": photos uploaded since a date.
  let (_, recent) = a
    .admin_get("/api/photos?uploaded_after=2000-01-01T00:00:00Z&per_page=100")
    .await;
  assert_eq!(slugs_of(&recent).len(), 5);
  let (_, future) = a
    .admin_get("/api/photos?uploaded_after=2999-01-01T00:00:00Z")
    .await;
  assert_eq!(future["meta"]["total"], 0);
  assert_eq!(
    a.admin_get("/api/photos?published_after=not-a-date")
      .await
      .0,
    StatusCode::BAD_REQUEST
  );
}

#[tokio::test]
async fn albums_can_be_filtered_by_featured() {
  let a = api().await;
  let id = a.id_of("albums", "galaxies").await;
  a.send(
    Method::PATCH,
    &format!("/api/albums/{id}"),
    json!({"featured": true}),
  )
  .await;
  let (_, featured) = a.admin_get("/api/albums?featured=true").await;
  assert_eq!(slugs(&featured), ["galaxies"]);
  let (_, rest) = a.admin_get("/api/albums?featured=false&sort=title").await;
  assert!(!slugs(&rest).contains(&"galaxies".to_owned()));
}

/// `featured_at` is written by the server: set when an item becomes featured, kept while it stays featured, cleared
/// when it is not featured any more (photos and albums, creation included).
#[tokio::test]
async fn featured_at_follows_the_featured_flag() {
  let a = api().await;
  for (resource, slug) in [("photos", "andromede"), ("albums", "galaxies")] {
    let uri = format!("/api/{resource}/{}", a.id_of(resource, slug).await);
    let (_, v) = a.admin_get(&uri).await;
    assert_eq!(v["featured_at"], Value::Null, "{resource}: not featured");

    let (st, v) = a.send(Method::PATCH, &uri, json!({"featured": true})).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let since = v["featured_at"].clone();
    assert!(since.is_string(), "{resource}: dated when featured");

    let (_, v) = a
      .send(
        Method::PATCH,
        &uri,
        json!({"featured": true, "title": "Autre titre"}),
      )
      .await;
    assert_eq!(
      v["featured_at"], since,
      "{resource}: saving again keeps the date"
    );

    let (_, v) = a
      .send(Method::PATCH, &uri, json!({"featured": false}))
      .await;
    assert_eq!(v["featured_at"], Value::Null, "{resource}: cleared");
  }
  let (st, v) = a
    .send(
      Method::POST,
      "/api/albums",
      json!({"title": "Sélection", "featured": true}),
    )
    .await;
  assert_eq!(st, StatusCode::CREATED, "{v}");
  assert!(v["featured_at"].is_string(), "created featured: dated");
}

/// Manual order of featured photos and albums: `POST …/featured/move` renumbers the whole list, `?sort=featured`
/// gives the order of the site, a newly featured item comes first until moved, and only featured items can be moved.
#[tokio::test]
async fn featured_items_can_be_ordered_by_hand() {
  let a = api().await;
  let feature = |resource: &'static str, id: i64, on: bool| {
    let a = &a;
    async move {
      let (st, v) = a
        .send(
          Method::PATCH,
          &format!("/api/{resource}/{id}"),
          json!({"featured": on}),
        )
        .await;
      assert_eq!(st, StatusCode::OK, "{v}");
    }
  };
  let order = || async {
    slugs(
      &a.admin_get("/api/photos?featured=true&sort=featured")
        .await
        .1,
    )
  };
  let (orion, andromede, pleiades) = (
    a.id_of("photos", "nebuleuse-orion").await,
    a.id_of("photos", "andromede").await,
    a.id_of("photos", "pleiades").await,
  );
  for id in [orion, andromede, pleiades] {
    feature("photos", id, true).await;
  }
  // Not placed by hand yet: most recently featured first.
  assert_eq!(order().await, ["pleiades", "andromede", "nebuleuse-orion"]);

  let (st, _) = a
    .send(
      Method::POST,
      "/api/photos/featured/move",
      json!({"ids": [orion], "before_id": pleiades}),
    )
    .await;
  assert_eq!(st, StatusCode::NO_CONTENT);
  assert_eq!(order().await, ["nebuleuse-orion", "pleiades", "andromede"]);
  let (st, _) = a
    .send(
      Method::POST,
      "/api/photos/featured/move",
      json!({"ids": [orion]}),
    )
    .await;
  assert_eq!(st, StatusCode::NO_CONTENT, "no before_id: at the end");
  assert_eq!(order().await, ["pleiades", "andromede", "nebuleuse-orion"]);

  // Unfeatured then featured again: no manual place any more, so first.
  feature("photos", orion, false).await;
  feature("photos", orion, true).await;
  assert_eq!(order().await, ["nebuleuse-orion", "pleiades", "andromede"]);

  // Only featured photos can be moved (or used as the destination).
  feature("photos", andromede, false).await;
  for body in [
    json!({"ids": [andromede]}),
    json!({"ids": [orion], "before_id": andromede}),
    json!({"ids": []}),
  ] {
    let (st, v) = a
      .send(Method::POST, "/api/photos/featured/move", body)
      .await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{v}");
  }
  let (st, _) = a
    .call(
      Method::POST,
      "/api/photos/featured/move",
      Some(json!({"ids": [orion]})),
      &Who::Anon,
    )
    .await;
  assert_eq!(st, StatusCode::UNAUTHORIZED, "write: authenticated only");

  // Albums: same rule.
  let (nebulae, galaxies) = (
    a.id_of("albums", "nebuleuses").await,
    a.id_of("albums", "galaxies").await,
  );
  feature("albums", nebulae, true).await;
  feature("albums", galaxies, true).await;
  let albums = || async {
    slugs(
      &a.admin_get("/api/albums?featured=true&sort=featured")
        .await
        .1,
    )
  };
  assert_eq!(albums().await, ["galaxies", "nebuleuses"]);
  let (st, _) = a
    .send(
      Method::POST,
      "/api/albums/featured/move",
      json!({"ids": [nebulae], "before_id": galaxies}),
    )
    .await;
  assert_eq!(st, StatusCode::NO_CONTENT);
  assert_eq!(albums().await, ["nebuleuses", "galaxies"]);
}

#[tokio::test]
async fn photos_can_be_added_to_and_removed_from_an_album() {
  let a = api().await;
  let album = a.id_of("albums", "galaxies").await; // already contains "andromede"
  let (orion, pleiades, rosette) = (
    a.id_of("photos", "nebuleuse-orion").await,
    a.id_of("photos", "pleiades").await,
    a.id_of("photos", "rosette").await,
  );
  let uri = format!("/api/albums/{album}/photos");

  // Append to the end of the album; duplicates and photos already there ignored; existing order kept.
  let (st, _) = a
    .send(
      Method::POST,
      &uri,
      json!({"photo_ids": [orion, pleiades, orion, rosette]}),
    )
    .await;
  assert_eq!(st, StatusCode::NO_CONTENT);
  let (_, list) = a.admin_get(&format!("{uri}?per_page=100")).await;
  assert_eq!(
    slugs(&list),
    ["andromede", "nebuleuse-orion", "pleiades", "rosette"]
  );
  let again = a
    .send(
      Method::POST,
      &uri,
      json!({"photo_ids": [andromede_id(&a).await, pleiades]}),
    )
    .await;
  assert_eq!(again.0, StatusCode::NO_CONTENT);
  assert_eq!(
    slugs(&a.admin_get(&format!("{uri}?per_page=100")).await.1).len(),
    4,
    "nothing duplicated"
  );

  // Removing a photo (idempotent): the photo itself is not deleted.
  assert_eq!(
    a.call_delete(&format!("{uri}/{pleiades}")).await,
    StatusCode::NO_CONTENT
  );
  assert_eq!(
    a.call_delete(&format!("{uri}/{pleiades}")).await,
    StatusCode::NO_CONTENT
  );
  assert_eq!(
    slugs(&a.admin_get(&format!("{uri}?per_page=100")).await.1),
    ["andromede", "nebuleuse-orion", "rosette"]
  );
  assert_eq!(
    a.admin_get(&format!("/api/photos/{pleiades}")).await.0,
    StatusCode::OK
  );

  // Erreurs : photo inexistante, album inexistant, droits.
  assert_eq!(
    a.send(Method::POST, &uri, json!({"photo_ids": [99999]}))
      .await
      .0,
    StatusCode::BAD_REQUEST
  );
  assert_eq!(
    a.send(
      Method::POST,
      "/api/albums/99999/photos",
      json!({"photo_ids": [orion]})
    )
    .await
    .0,
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    a.call_delete("/api/albums/99999/photos/1").await,
    StatusCode::NOT_FOUND
  );
  let anon = a
    .call(
      Method::POST,
      &uri,
      Some(json!({"photo_ids": [orion]})),
      &Who::Anon,
    )
    .await;
  assert_eq!(anon.0, StatusCode::UNAUTHORIZED);
}

async fn andromede_id(a: &Api) -> i64 {
  a.id_of("photos", "andromede").await
}

impl Api {
  async fn call_delete(&self, uri: &str) -> StatusCode {
    self
      .call(Method::DELETE, uri, None, &self.admin.clone())
      .await
      .0
  }
}

/// Every `$ref` of the contract must point to a declared schema (otherwise type generators fail).
#[tokio::test]
async fn openapi_has_no_dangling_references() {
  fn collect(v: &Value, refs: &mut Vec<String>) {
    match v {
      Value::Object(m) => {
        if let Some(Value::String(r)) = m.get("$ref") {
          refs.push(r.clone());
        }
        m.values().for_each(|x| collect(x, refs));
      }
      Value::Array(a) => a.iter().for_each(|x| collect(x, refs)),
      _ => {}
    }
  }
  let a = api().await;
  let (_, spec) = a.anon("/api/openapi.json").await;
  let mut refs = Vec::new();
  collect(&spec, &mut refs);
  assert!(
    refs.len() > 50,
    "the contract does contain references ({})",
    refs.len()
  );
  let schemas = spec["components"]["schemas"].as_object().unwrap();
  let missing: Vec<_> = refs
    .iter()
    .filter_map(|r| r.strip_prefix("#/components/schemas/"))
    .filter(|name| !schemas.contains_key(*name))
    .collect();
  assert!(
    missing.is_empty(),
    "schemas referenced but not declared: {missing:?}"
  );
}

#[tokio::test]
async fn a_photo_without_capture_date_sorts_by_its_upload_date() {
  let a = api().await;
  // Photo without a capture date (no EXIF): uploaded "now", hence more recent than all the others.
  let id = a.id_of("photos", "pleiades").await;
  let (st, _) = a
    .send(
      Method::PATCH,
      &format!("/api/photos/{id}"),
      json!({"captured_at": null}),
    )
    .await;
  assert_eq!(st, StatusCode::OK);
  let (_, desc) = a
    .admin_get("/api/photos?sort=-captured_at&per_page=100")
    .await;
  assert_eq!(
    slugs(&desc).first().map(String::as_str),
    Some("pleiades"),
    "recent first, neither pushed back nor placed anywhere"
  );
  let (_, asc) = a
    .admin_get("/api/photos?sort=captured_at&per_page=100")
    .await;
  assert_eq!(slugs(&asc).last().map(String::as_str), Some("pleiades"));
  // Same rule in an album's order.
  let album = a.id_of("albums", "galaxies").await;
  a.send(
    Method::POST,
    &format!("/api/albums/{album}/photos"),
    json!({"photo_ids": [id]}),
  )
  .await;
  a.send(
    Method::PATCH,
    &format!("/api/albums/{album}"),
    json!({"sort": "captured_at DESC"}),
  )
  .await;
  let (_, in_album) = a
    .admin_get(&format!("/api/albums/{album}/photos?per_page=100"))
    .await;
  assert_eq!(
    slugs(&in_album).first().map(String::as_str),
    Some("pleiades")
  );
}

// ---------------------------------------------------------------------------
// Moves: photos within an album, albums within the tree
// ---------------------------------------------------------------------------

async fn album_order(a: &Api, uri: &str) -> Vec<String> {
  slugs(&a.admin_get(&format!("{uri}?per_page=100")).await.1)
}

async fn tree_of(a: &Api) -> Vec<(i64, Vec<i64>)> {
  tree_ids(&a.admin_get("/api/albums/tree").await.1)
}

fn tree_ids(nodes: &Value) -> Vec<(i64, Vec<i64>)> {
  nodes
    .as_array()
    .unwrap()
    .iter()
    .map(|n| {
      (
        n["id"].as_i64().unwrap(),
        n["children"]
          .as_array()
          .unwrap()
          .iter()
          .map(|c| c["id"].as_i64().unwrap())
          .collect(),
      )
    })
    .collect()
}

#[tokio::test]
async fn photos_move_within_an_album_by_position() {
  let a = api().await;
  let album = a.id_of("albums", "galaxies").await;
  let (orion, pleiades, rosette, andromede) = (
    a.id_of("photos", "nebuleuse-orion").await,
    a.id_of("photos", "pleiades").await,
    a.id_of("photos", "rosette").await,
    a.id_of("photos", "andromede").await,
  );
  let uri = format!("/api/albums/{album}/photos");
  a.send(
    Method::POST,
    &uri,
    json!({"photo_ids": [orion, pleiades, rosette]}),
  )
  .await;
  assert_eq!(
    album_order(&a, &uri).await,
    ["andromede", "nebuleuse-orion", "pleiades", "rosette"]
  );

  let move_uri = format!("{uri}/move");
  // Before a photo.
  let (st, _) = a
    .send(
      Method::POST,
      &move_uri,
      json!({"photo_ids": [rosette], "before_photo_id": andromede}),
    )
    .await;
  assert_eq!(st, StatusCode::NO_CONTENT);
  assert_eq!(
    album_order(&a, &uri).await,
    ["rosette", "andromede", "nebuleuse-orion", "pleiades"]
  );
  // Several photos, at the end (`before_photo_id` missing): the given order is kept.
  a.send(
    Method::POST,
    &move_uri,
    json!({"photo_ids": [andromede, pleiades]}),
  )
  .await;
  assert_eq!(
    album_order(&a, &uri).await,
    ["rosette", "nebuleuse-orion", "andromede", "pleiades"]
  );
  // In the middle, with an explicit `null` for the end.
  a.send(
    Method::POST,
    &move_uri,
    json!({"photo_ids": [rosette], "before_photo_id": null}),
  )
  .await;
  assert_eq!(
    album_order(&a, &uri).await,
    ["nebuleuse-orion", "andromede", "pleiades", "rosette"]
  );

  // Positions stay contiguous (0..n), without gaps or duplicates.
  let (_, detail) = a.admin_get(&format!("/api/albums/{album}")).await;
  assert_eq!(detail["photo_count"], 4);

  // Inconsistent requests.
  for (body, why) in [
    (json!({"photo_ids": []}), "empty list"),
    (json!({"photo_ids": [99999]}), "photo outside the album"),
    (
      json!({"photo_ids": [orion], "before_photo_id": 99999}),
      "destination outside the album",
    ),
    (
      json!({"photo_ids": [orion], "before_photo_id": orion}),
      "moved destination",
    ),
    (json!({"photo_ids": [orion, orion]}), "duplicates"),
  ] {
    assert_eq!(
      a.send(Method::POST, &move_uri, body).await.0,
      StatusCode::BAD_REQUEST,
      "{why}"
    );
  }
  assert_eq!(
    album_order(&a, &uri).await,
    ["nebuleuse-orion", "andromede", "pleiades", "rosette"],
    "nothing moved"
  );
  assert_eq!(
    a.send(
      Method::POST,
      "/api/albums/99999/photos/move",
      json!({"photo_ids": [orion]})
    )
    .await
    .0,
    StatusCode::NOT_FOUND
  );
  let anon = a
    .call(
      Method::POST,
      &move_uri,
      Some(json!({"photo_ids": [orion]})),
      &Who::Anon,
    )
    .await;
  assert_eq!(anon.0, StatusCode::UNAUTHORIZED);

  // Album sorted by a field: a move made on the screen order turns that order into the manual order first.
  a.send(
    Method::PATCH,
    &format!("/api/albums/{album}"),
    json!({"sort": "title ASC"}),
  )
  .await;
  let shown = album_order(&a, &uri).await;
  assert_ne!(
    shown,
    ["nebuleuse-orion", "andromede", "pleiades", "rosette"],
    "the title sort differs from the manual order"
  );
  // A photo in the trash keeps its place in the album (restored later, it comes back there).
  let (st, _) = a
    .send(
      Method::DELETE,
      &format!("/api/photos/{pleiades}"),
      json!({}),
    )
    .await;
  assert!(st.is_success(), "{st}");
  let shown = album_order(&a, &uri).await;
  let last = shown.last().unwrap().clone();
  let first_id = a.id_of("photos", &shown[0]).await;
  let last_id = a.id_of("photos", &last).await;
  let (st, _) = a
    .send(
      Method::POST,
      &move_uri,
      json!({"photo_ids": [last_id], "before_photo_id": first_id, "from_current_sort": true}),
    )
    .await;
  assert_eq!(st, StatusCode::NO_CONTENT);
  let (_, detail) = a.admin_get(&format!("/api/albums/{album}")).await;
  assert_eq!(detail["sort"], "manual", "switched to the manual order");
  let mut expected = vec![last.clone()];
  expected.extend(shown.iter().filter(|s| **s != last).cloned());
  assert_eq!(
    album_order(&a, &uri).await,
    expected,
    "the screen order, with the move applied"
  );
  a.send(
    Method::POST,
    "/api/trash/restore",
    json!({"photo_ids": [pleiades]}),
  )
  .await;
  assert!(
    album_order(&a, &uri).await.iter().any(|s| s == "pleiades"),
    "the trashed photo is still in the album"
  );
}

#[tokio::test]
async fn albums_move_between_parents_and_among_siblings() {
  let a = api().await;
  let (set, neb, gal) = (
    a.id_of("albums", "astrophotographie").await,
    a.id_of("albums", "nebuleuses").await,
    a.id_of("albums", "galaxies").await,
  );
  let before = tree_of(&a).await;
  let root_of_set = before.iter().find(|(id, _)| *id == set).unwrap();
  assert_eq!(
    root_of_set.1,
    vec![neb, gal],
    "start: nebuleuses then galaxies"
  );

  // Reorder among siblings.
  let uri = |id: i64| format!("/api/albums/{id}/move");
  assert_eq!(
    a.send(
      Method::POST,
      &uri(gal),
      json!({"parent_id": set, "before_id": neb})
    )
    .await
    .0,
    StatusCode::NO_CONTENT
  );
  assert_eq!(
    tree_of(&a)
      .await
      .iter()
      .find(|(id, _)| *id == set)
      .unwrap()
      .1,
    vec![gal, neb]
  );
  // At the end.
  a.send(Method::POST, &uri(gal), json!({"parent_id": set}))
    .await;
  assert_eq!(
    tree_of(&a)
      .await
      .iter()
      .find(|(id, _)| *id == set)
      .unwrap()
      .1,
    vec![neb, gal]
  );

  // Leave its set, to the root, before the set.
  assert_eq!(
    a.send(
      Method::POST,
      &uri(neb),
      json!({"parent_id": null, "before_id": set})
    )
    .await
    .0,
    StatusCode::NO_CONTENT
  );
  let t = tree_of(&a).await;
  let roots: Vec<i64> = t.iter().map(|(id, _)| *id).collect();
  assert!(
    roots.iter().position(|r| *r == neb) < roots.iter().position(|r| *r == set),
    "at the root, before the set: {roots:?}"
  );
  assert_eq!(t.iter().find(|(id, _)| *id == set).unwrap().1, vec![gal]);
  // Put it back in the set, before galaxies.
  a.send(
    Method::POST,
    &uri(neb),
    json!({"parent_id": set, "before_id": gal}),
  )
  .await;
  assert_eq!(
    tree_of(&a)
      .await
      .iter()
      .find(|(id, _)| *id == set)
      .unwrap()
      .1,
    vec![neb, gal]
  );

  // Rejections: cycle, itself, parent that is not a set, missing sibling, unknown album.
  assert_eq!(
    a.send(Method::POST, &uri(set), json!({"parent_id": neb}))
      .await
      .0,
    StatusCode::BAD_REQUEST,
    "a set in its own child"
  );
  assert_eq!(
    a.send(Method::POST, &uri(set), json!({"parent_id": set}))
      .await
      .0,
    StatusCode::BAD_REQUEST,
    "inside itself"
  );
  assert_eq!(
    a.send(Method::POST, &uri(gal), json!({"parent_id": neb}))
      .await
      .0,
    StatusCode::BAD_REQUEST,
    "parent that is not a set"
  );
  assert_eq!(
    a.send(
      Method::POST,
      &uri(gal),
      json!({"parent_id": set, "before_id": 99999})
    )
    .await
    .0,
    StatusCode::BAD_REQUEST,
    "missing sibling"
  );
  assert_eq!(
    a.send(
      Method::POST,
      &uri(gal),
      json!({"parent_id": null, "before_id": neb})
    )
    .await
    .0,
    StatusCode::BAD_REQUEST,
    "sibling of another parent"
  );
  assert_eq!(
    a.send(Method::POST, &uri(gal), json!({"parent_id": 99999}))
      .await
      .0,
    StatusCode::BAD_REQUEST,
    "unknown parent"
  );
  assert_eq!(
    a.send(Method::POST, &uri(99999), json!({})).await.0,
    StatusCode::NOT_FOUND
  );
  let anon = a
    .call(Method::POST, &uri(gal), Some(json!({})), &Who::Anon)
    .await;
  assert_eq!(anon.0, StatusCode::UNAUTHORIZED);
  assert_eq!(
    tree_of(&a)
      .await
      .iter()
      .find(|(id, _)| *id == set)
      .unwrap()
      .1,
    vec![neb, gal],
    "nothing moved"
  );

  // Positions are rewritten from 0 to n-1 among siblings.
  let (_, kids) = a
    .admin_get(&format!("/api/albums?parent_id={set}&sort=position"))
    .await;
  let positions: Vec<i64> = kids["data"]
    .as_array()
    .unwrap()
    .iter()
    .map(|k| k["position"].as_i64().unwrap())
    .collect();
  assert_eq!(positions, vec![0, 1]);
}

// ---------------------------------------------------------------------------
// Collection cards, profile, validated settings
// ---------------------------------------------------------------------------

#[tokio::test]
async fn collection_cards_carry_covers_and_counts() {
  let a = api().await;
  let (set, neb, gal) = (
    a.id_of("albums", "astrophotographie").await,
    a.id_of("albums", "nebuleuses").await,
    a.id_of("albums", "galaxies").await,
  );
  // At the root: the set, with its two sub-collections; its cover comes from its first child that has one.
  let (st, roots) = a.admin_get("/api/albums/cards").await;
  assert_eq!(st, StatusCode::OK);
  let card = roots
    .as_array()
    .unwrap()
    .iter()
    .find(|c| c["id"] == set)
    .expect("the set is at the root");
  assert_eq!(
    (
      card["album_type"].as_str(),
      card["child_count"].as_i64(),
      card["photo_count"].as_i64()
    ),
    (Some("set"), Some(2), Some(0))
  );
  assert!(
    card["cover"]["urls"]["small"].is_string(),
    "cover inherited from a child: {card}"
  );

  // Inside the set: each album with its number of photos (the administrator also sees non-public ones) and its cover.
  let (_, kids) = a
    .admin_get(&format!("/api/albums/cards?parent_id={set}"))
    .await;
  let by = |id: i64| {
    kids
      .as_array()
      .unwrap()
      .iter()
      .find(|c| c["id"] == id)
      .unwrap()
      .clone()
  };
  assert_eq!(
    (
      by(neb)["photo_count"].as_i64(),
      by(gal)["photo_count"].as_i64()
    ),
    (Some(2), Some(1))
  );
  assert!(by(neb)["cover"]["id"].is_i64() && by(gal)["cover"]["id"].is_i64());
  assert_eq!(
    kids
      .as_array()
      .unwrap()
      .iter()
      .map(|c| c["id"].as_i64().unwrap())
      .collect::<Vec<_>>(),
    vec![neb, gal],
    "sibling order"
  );

  // A chosen cover wins over the first photo.
  let pleiades = a.id_of("photos", "pleiades").await;
  a.send(
    Method::POST,
    &format!("/api/albums/{gal}/photos"),
    json!({"photo_ids": [pleiades]}),
  )
  .await;
  a.send(
    Method::PUT,
    &format!("/api/albums/{gal}/covers"),
    json!({"photo_ids": [pleiades]}),
  )
  .await;
  let (_, kids) = a
    .admin_get(&format!("/api/albums/cards?parent_id={set}"))
    .await;
  assert_eq!(
    kids
      .as_array()
      .unwrap()
      .iter()
      .find(|c| c["id"] == gal)
      .unwrap()["cover"]["id"],
    pleiades
  );

  // Empty album: no cover, 0 photos; visibility filter; restricted access.
  let (_, created) = a
    .send(
      Method::POST,
      "/api/albums",
      json!({"title": "Vide", "visibility": "unlisted"}),
    )
    .await;
  let (_, unlisted) = a.admin_get("/api/albums/cards?visibility=unlisted").await;
  let empty = unlisted
    .as_array()
    .unwrap()
    .iter()
    .find(|c| c["id"] == created["id"])
    .unwrap();
  assert_eq!(
    (empty["photo_count"].as_i64(), empty["cover"].is_null()),
    (Some(0), true)
  );
  assert!(
    unlisted
      .as_array()
      .unwrap()
      .iter()
      .all(|c| c["visibility"] == "unlisted")
  );
  assert_eq!(
    a.anon("/api/albums/cards").await.0,
    StatusCode::UNAUTHORIZED
  );
}

#[tokio::test]
async fn the_profile_can_be_edited() {
  let a = api().await;
  let (st, me) = a.send(Method::PATCH, "/api/me", json!({"first_name": "  Hocine ", "last_name": "Benkhadra", "public_display": "first", "public_email": "contact@exemple.fr"})).await;
  assert_eq!(st, StatusCode::OK, "{me}");
  assert_eq!(
    (
      me["first_name"].as_str(),
      me["last_name"].as_str(),
      me["public_display"].as_str(),
      me["public_email"].as_str()
    ),
    (
      Some("Hocine"),
      Some("Benkhadra"),
      Some("first"),
      Some("contact@exemple.fr")
    )
  );
  assert_eq!(a.admin_get("/api/me").await.1["first_name"], "Hocine");

  // Clear a field; change the login address (normalized).
  let (_, me) = a
    .send(
      Method::PATCH,
      "/api/me",
      json!({"last_name": null, "email": "  Nouveau@Exemple.FR "}),
    )
    .await;
  assert_eq!(
    (me["last_name"].is_null(), me["email"].as_str()),
    (true, Some("nouveau@exemple.fr"))
  );
  assert_eq!(
    a.admin_get("/api/me").await.1["email"],
    "nouveau@exemple.fr"
  );

  for (body, why) in [
    (json!({"email": "not-an-address"}), "invalid address"),
    (json!({"email": "a@b"}), "domain without a dot"),
    (json!({"public_display": "x"}), "unknown display"),
    (json!({"first_name": "x".repeat(101)}), "name too long"),
    (json!({"public_email": "nope"}), "invalid public address"),
  ] {
    assert_eq!(
      a.send(Method::PATCH, "/api/me", body).await.0,
      StatusCode::BAD_REQUEST,
      "{why}"
    );
  }
  // A read token does not modify the profile.
  let read = a.token("read").await;
  assert_eq!(
    a.call(
      Method::PATCH,
      "/api/me",
      Some(json!({"first_name": "X"})),
      &read
    )
    .await
    .0,
    StatusCode::FORBIDDEN
  );
  // Nor can a write token add code to every public page (`site.code`): a session is required.
  let code_token = a.token("write").await;
  for method in [Method::PUT, Method::DELETE] {
    let body =
      (method == Method::PUT).then(|| json!({ "value": { "head": "<script>steal()</script>" } }));
    assert_eq!(
      a.call(method, "/api/settings/site.code", body, &code_token)
        .await
        .0,
      StatusCode::FORBIDDEN
    );
  }
  // A write token edits the profile but never the login address (account takeover through a reset).
  let write = a.token("write").await;
  assert_eq!(
    a.call(
      Method::PATCH,
      "/api/me",
      Some(json!({"first_name": "Y"})),
      &write
    )
    .await
    .0,
    StatusCode::OK
  );
  assert_eq!(
    a.call(
      Method::PATCH,
      "/api/me",
      Some(json!({"email": "pirate@exemple.fr"})),
      &write
    )
    .await
    .0,
    StatusCode::FORBIDDEN
  );
  assert_eq!(
    a.admin_get("/api/me").await.1["email"],
    "nouveau@exemple.fr"
  );
  assert_eq!(
    a.call(
      Method::PATCH,
      "/api/me",
      Some(json!({"first_name": "X"})),
      &Who::Anon
    )
    .await
    .0,
    StatusCode::UNAUTHORIZED
  );
}

#[tokio::test]
async fn known_settings_are_validated_and_unknown_ones_stay_free() {
  let a = api().await;
  let put = |key: &'static str, value: Value| {
    let a = &a;
    async move {
      a.send(
        Method::PUT,
        &format!("/api/settings/{key}"),
        json!({"value": value}),
      )
      .await
      .0
    }
  };
  for (key, bad) in [
    ("site.title", json!("x".repeat(121))),
    ("site.title", json!(12)),
    ("site.language", json!("francais")),
    ("site.language", json!("f1")),
    ("site.language", json!("EN")),
    ("site.languages", json!([])),
    ("site.languages", json!("fr")),
    ("site.languages", json!(["fr", "fr"])),
    ("site.languages", json!(["fr", "en_GB"])),
    ("image.jpeg_quality", json!(5)),
    ("image.jpeg_quality", json!(101)),
    ("image.webp_quality", json!("haute")),
    ("import.visibility", json!("secret")),
    ("import.collection_visibility", json!(null)),
    ("import.max_download", json!("gigantesque")),
    ("import.license", json!("cc-by")),
    ("import.published_from_capture", json!("yes")),
  ] {
    assert_eq!(
      put(key, bad.clone()).await,
      StatusCode::BAD_REQUEST,
      "{key} = {bad}"
    );
  }
  for (key, good) in [
    ("site.title", json!("Astrophotographie")),
    ("site.language", json!("pt-BR")),
    ("site.languages", json!(["pt-BR", "en-GB", "zh-Hant"])),
    ("site.copyright", json!("© Moi 2026")),
    ("image.jpeg_quality", json!(85)),
    ("image.webp_quality", json!(10)),
    ("import.visibility", json!("unlisted")),
    ("import.collection_visibility", json!("public")),
    ("import.max_download", json!("huge")),
    ("import.license", json!("n,y")),
    ("import.published_from_capture", json!(true)),
    ("extension.libre", json!({"a": [1, 2]})),
  ] {
    assert_eq!(
      put(key, good.clone()).await,
      StatusCode::OK,
      "{key} = {good}"
    );
  }
  assert_eq!(
    a.admin_get("/api/settings/image.jpeg_quality").await.1["value"],
    85,
    "a rejected value overwrote nothing"
  );
}

// ---------------------------------------------------------------------------
// Cover of a set: effective, public, chosen among its collections
// ---------------------------------------------------------------------------

#[tokio::test]
async fn album_detail_exposes_the_effective_and_public_cover() {
  let a = api().await;
  let (set, neb, orion) = (
    a.id_of("albums", "astrophotographie").await,
    a.id_of("albums", "nebuleuses").await,
    a.id_of("photos", "nebuleuse-orion").await,
  );
  // The set has no photos: its cover comes from its first collection ("Nébuleuses", chosen cover: Orion).
  let (st, detail) = a.admin_get(&format!("/api/albums/{set}")).await;
  assert_eq!(st, StatusCode::OK);
  assert_eq!(
    (
      detail["cover"]["source"].as_str(),
      detail["cover"]["album_id"].as_i64(),
      detail["cover"]["photo"]["id"].as_i64(),
      detail["public_cover_photo_id"].as_i64(),
    ),
    (Some("child"), Some(neb), Some(orion), Some(orion))
  );
  let (_, neb_detail) = a.admin_get(&format!("/api/albums/{neb}")).await;
  assert_eq!(neb_detail["cover"]["source"], "chosen");

  // A private photo is used as a cover in the administration, never on the site (nor in the anonymous API).
  let flou = a.id_of("photos", "essai-flou").await;
  let (_, s2) = a
    .send(
      Method::POST,
      "/api/albums",
      json!({"title": "Private set inside", "album_type": "set", "visibility": "public"}),
    )
    .await;
  let s2 = s2["id"].as_i64().unwrap();
  let (_, g2) = a
    .send(
      Method::POST,
      "/api/albums",
      json!({"title": "Galerie", "visibility": "public", "parent_id": s2}),
    )
    .await;
  let g2 = g2["id"].as_i64().unwrap();
  a.send(
    Method::POST,
    &format!("/api/albums/{g2}/photos"),
    json!({"photo_ids": [flou]}),
  )
  .await;
  let (_, admin_view) = a.admin_get(&format!("/api/albums/{s2}")).await;
  assert_eq!(
    (
      admin_view["cover"]["photo"]["id"].as_i64(),
      admin_view["cover"]["album_id"].as_i64(),
      admin_view["public_cover_photo_id"].is_null(),
    ),
    (Some(flou), Some(g2), true)
  );
  let (st, public_view) = a.anon(&format!("/api/albums/{s2}")).await;
  assert_eq!(st, StatusCode::OK);
  assert!(
    public_view["cover"].is_null() && public_view["public_cover_photo_id"].is_null(),
    "a private photo does not leak: {public_view}"
  );
}

#[tokio::test]
async fn sets_hold_collections_and_their_cover_comes_from_them() {
  let a = api().await;
  let (set, neb, gal) = (
    a.id_of("albums", "astrophotographie").await,
    a.id_of("albums", "nebuleuses").await,
    a.id_of("albums", "galaxies").await,
  );
  let (andromede, pleiades) = (
    a.id_of("photos", "andromede").await,
    a.id_of("photos", "pleiades").await,
  );

  // No photos in a set, through any path.
  for method in [Method::POST, Method::PUT] {
    let (st, body) = a
      .send(
        method.clone(),
        &format!("/api/albums/{set}/photos"),
        json!({"photo_ids": [pleiades]}),
      )
      .await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{method} : {body}");
  }
  let (_, cards) = a.admin_get("/api/albums/cards").await;
  let set_card = cards
    .as_array()
    .unwrap()
    .iter()
    .find(|c| c["id"] == set)
    .unwrap()
    .clone();
  assert_eq!(set_card["photo_count"], 0);

  // Changing the type leaves nothing behind.
  let (st, _) = a
    .send(
      Method::PATCH,
      &format!("/api/albums/{neb}"),
      json!({"album_type": "set"}),
    )
    .await;
  assert_eq!(
    st,
    StatusCode::BAD_REQUEST,
    "an album with photos does not become a set"
  );
  let (st, _) = a
    .send(
      Method::PATCH,
      &format!("/api/albums/{set}"),
      json!({"album_type": "standard"}),
    )
    .await;
  assert_eq!(
    st,
    StatusCode::BAD_REQUEST,
    "a set with collections does not become an album"
  );
  let (_, empty) = a
    .send(Method::POST, "/api/albums", json!({"title": "Vide"}))
    .await;
  let (st, _) = a
    .send(
      Method::PATCH,
      &format!("/api/albums/{}", empty["id"]),
      json!({"album_type": "set"}),
    )
    .await;
  assert_eq!(st, StatusCode::OK, "an empty album can become a set");

  // Cover of a set: a photo from one of its collections, not just any photo.
  let (st, body) = a
    .send(
      Method::PUT,
      &format!("/api/albums/{set}/covers"),
      json!({"photo_ids": [pleiades]}),
    )
    .await;
  assert_eq!(st, StatusCode::BAD_REQUEST, "{body}");
  let (st, _) = a
    .send(
      Method::PUT,
      &format!("/api/albums/{set}/covers"),
      json!({"photo_ids": [andromede]}),
    )
    .await;
  assert_eq!(st, StatusCode::NO_CONTENT);
  let (_, detail) = a.admin_get(&format!("/api/albums/{set}")).await;
  assert_eq!(
    (
      detail["cover_photo_ids"].clone(),
      detail["cover"]["source"].as_str(),
      detail["cover"]["photo"]["id"].as_i64(),
    ),
    (json!([andromede]), Some("chosen"), Some(andromede))
  );
  let (_, cards) = a.admin_get("/api/albums/cards").await;
  assert_eq!(
    cards
      .as_array()
      .unwrap()
      .iter()
      .find(|c| c["id"] == set)
      .unwrap()["cover"]["id"],
    andromede
  );
  // Removing the choice: back to the inherited cover ("Nébuleuses", the first collection).
  let (st, _) = a
    .send(
      Method::PUT,
      &format!("/api/albums/{set}/covers"),
      json!({"photo_ids": []}),
    )
    .await;
  assert_eq!(st, StatusCode::NO_CONTENT);
  let (_, detail) = a.admin_get(&format!("/api/albums/{set}")).await;
  assert_eq!(
    (
      detail["cover"]["source"].as_str(),
      detail["cover"]["album_id"].as_i64()
    ),
    (Some("child"), Some(neb))
  );
  let _ = gal;
}

// ---------------------------------------------------------------------------
// Internationalisation (docs/I18N.md). Seed: default language `fr`, enabled `fr`, `en`.
// ---------------------------------------------------------------------------

async fn body_text(res: axum::http::Response<Body>) -> String {
  String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap()
}

#[tokio::test]
async fn text_translation_groups() {
  let api = api().await;
  let essay = api.id_of("texts", "photographier-orion").await;

  let (st, _) = api
    .send(
      Method::POST,
      "/api/texts",
      json!({"title": "Orion", "locale": "de"}),
    )
    .await;
  assert_eq!(st, StatusCode::BAD_REQUEST, "language not enabled");
  let (st, v) = api
    .send(Method::POST, "/api/texts", json!({"title": "Sans langue"}))
    .await;
  assert_eq!(st, StatusCode::CREATED);
  assert_eq!(v["locale"], "fr", "default language of the site");

  // Same slug allowed in another language; the kind comes from the original.
  let (st, en) = api
    .send(
      Method::POST,
      "/api/texts",
      json!({"kind": "page", "title": "Photographing Orion", "slug": "photographier-orion",
             "locale": "en", "source_id": essay, "published": true, "content": "Gear and settings."}),
    )
    .await;
  assert_eq!(st, StatusCode::CREATED, "{en}");
  assert_eq!(en["kind"], "essay");
  assert_eq!(en["source_id"], essay);
  let en_id = en["id"].as_i64().unwrap();

  for (body, why) in [
    (
      json!({"title": "Again", "locale": "en", "source_id": essay}),
      "en already exists",
    ),
    (
      json!({"title": "Encore", "locale": "fr", "source_id": en_id}),
      "fr is the original",
    ),
  ] {
    let (st, _) = api.send(Method::POST, "/api/texts", body).await;
    assert_eq!(st, StatusCode::CONFLICT, "{why}");
  }
  let (st, _) = api
    .send(
      Method::POST,
      "/api/texts",
      json!({"title": "Doublon", "slug": "photographier-orion", "locale": "fr"}),
    )
    .await;
  assert_eq!(st, StatusCode::CONFLICT, "slug unique within a language");

  let (_, detail) = api.admin_get(&format!("/api/texts/{essay}")).await;
  assert_eq!(detail["locale"], "fr");
  assert_eq!(detail["translations"][0]["id"], en_id);
  assert_eq!(detail["translations"][0]["locale"], "en");
  let (_, list) = api.admin_get("/api/texts?locale=en").await;
  assert_eq!(slugs(&list), ["photographier-orion"]);
  assert_eq!(list["data"][0]["id"], en_id);

  let (st, _) = api
    .send(
      Method::PATCH,
      &format!("/api/texts/{en_id}"),
      json!({"kind": "page"}),
    )
    .await;
  assert_eq!(st, StatusCode::CONFLICT, "kind of a group member");
  let (st, _) = api
    .send(
      Method::PATCH,
      &format!("/api/texts/{en_id}"),
      json!({"locale": "fr"}),
    )
    .await;
  assert_eq!(st, StatusCode::CONFLICT, "fr already in the group");
  let (st, _) = api
    .send(
      Method::PATCH,
      &format!("/api/texts/{en_id}"),
      json!({"locale": "it"}),
    )
    .await;
  assert_eq!(st, StatusCode::BAD_REQUEST, "language not enabled");

  // The public site only serves the default language for now.
  let res = api
    .raw(Method::GET, "/essays/photographier-orion", None, Who::Anon)
    .await;
  assert_eq!(res.status(), StatusCode::OK);
  let html = body_text(res).await;
  assert!(html.contains("Photographier Orion"), "French essay");
  assert!(
    !html.contains("Photographing Orion"),
    "English translation not served"
  );
  let res = api.raw(Method::GET, "/essays", None, Who::Anon).await;
  assert!(!body_text(res).await.contains("Photographing Orion"));

  // Deleting the original: the translation becomes the original of the group.
  let (st, _) = api
    .call(
      Method::DELETE,
      &format!("/api/texts/{essay}"),
      None,
      &api.admin.clone(),
    )
    .await;
  assert_eq!(st, StatusCode::NO_CONTENT);
  let (_, v) = api.admin_get(&format!("/api/texts/{en_id}")).await;
  assert_eq!(v["source_id"], Value::Null);
  assert_eq!(v["translations"], json!([]));
}

#[tokio::test]
async fn photo_and_album_translations() {
  let api = api().await;
  let photo = api.id_of("photos", "nebuleuse-orion").await;
  let private = api.id_of("photos", "essai-flou").await;
  let album = api.id_of("albums", "nebuleuses").await;
  let url = |kind: &str, id: i64, locale: &str| format!("/api/{kind}/{id}/translations/{locale}");

  let (st, v) = api
    .send(
      Method::PUT,
      &url("photos", photo, "en"),
      json!({"title": "Orion Nebula", "caption": "M42"}),
    )
    .await;
  assert_eq!(st, StatusCode::OK, "{v}");
  assert_eq!(v["locale"], "en");
  let (st, v) = api
    .send(
      Method::PUT,
      &url("photos", photo, "en"),
      json!({"title": "Orion"}),
    )
    .await;
  assert_eq!(st, StatusCode::OK);
  assert_eq!(
    v["caption"],
    Value::Null,
    "PUT replaces the whole translation"
  );
  for (locale, why) in [
    ("fr", "default language"),
    ("de", "not enabled"),
    ("EN", "invalid code"),
  ] {
    let (st, _) = api
      .send(
        Method::PUT,
        &url("photos", photo, locale),
        json!({"title": "x"}),
      )
      .await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{why}");
  }
  let (st, _) = api
    .send(
      Method::PUT,
      &url("photos", 99_999, "en"),
      json!({"title": "x"}),
    )
    .await;
  assert_eq!(st, StatusCode::NOT_FOUND);
  let res = api
    .raw(
      Method::PUT,
      &url("photos", photo, "en"),
      Some(json!({"title": "x"})),
      Who::Anon,
    )
    .await;
  assert_eq!(res.status(), StatusCode::UNAUTHORIZED);

  // Reading follows the visibility of the photo.
  let (st, v) = api.anon(&format!("/api/photos/{photo}/translations")).await;
  assert_eq!(st, StatusCode::OK);
  assert_eq!(v[0]["title"], "Orion");
  api
    .send(
      Method::PUT,
      &url("photos", private, "en"),
      json!({"title": "Blur"}),
    )
    .await;
  let (st, _) = api
    .anon(&format!("/api/photos/{private}/translations"))
    .await;
  assert_eq!(st, StatusCode::NOT_FOUND, "private photo");

  let (st, _) = api
    .call(
      Method::DELETE,
      &url("photos", photo, "en"),
      None,
      &api.admin.clone(),
    )
    .await;
  assert_eq!(st, StatusCode::NO_CONTENT);
  let (st, _) = api
    .call(
      Method::DELETE,
      &url("photos", photo, "en"),
      None,
      &api.admin.clone(),
    )
    .await;
  assert_eq!(st, StatusCode::NOT_FOUND);

  let (st, v) = api
    .send(
      Method::PUT,
      &url("albums", album, "en"),
      json!({"title": "Nebulae", "summary": "Clouds of gas", "description": "Long text"}),
    )
    .await;
  assert_eq!(st, StatusCode::OK, "{v}");
  let (_, v) = api
    .admin_get(&format!("/api/albums/{album}/translations"))
    .await;
  assert_eq!(v[0]["summary"], "Clouds of gas");
}

/// `seed --photos N`: N more public photos, in their own album, enough to page the Library and that album (E2E smoke).
#[tokio::test]
async fn seed_can_add_photos_for_paging() {
  let db = crate::db::migrated().await;
  assert!(seed::run_with(&db, 130).await.unwrap());
  let config = Config::for_tests(tempfile::tempdir().unwrap().path().to_path_buf());
  let app = routes::router(AppState::new(db, config));
  let get = |uri: &str| {
    let app = app.clone();
    let uri = uri.to_owned();
    async move {
      let res = app
        .oneshot(Request::get(&uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
      assert_eq!(res.status(), StatusCode::OK, "{uri}");
      let body = res.into_body().collect().await.unwrap().to_bytes();
      serde_json::from_slice::<Value>(&body).unwrap()
    }
  };
  // Public: 3 photos of the base seed + 130.
  let page = get("/api/photos?per_page=100").await;
  assert_eq!(page["meta"]["total"], 133);
  assert_eq!(page["meta"]["total_pages"], 2);
  let albums = get("/api/albums?per_page=100").await;
  let lot = albums["data"]
    .as_array()
    .unwrap()
    .iter()
    .find(|a| a["slug"] == "lot-de-test")
    .expect("album of the extra photos")
    .clone();
  let photos = get(&format!(
    "/api/albums/{}/photos?per_page=100&page=2",
    lot["id"]
  ))
  .await;
  assert_eq!(photos["meta"]["total"], 130);
  assert_eq!(
    photos["data"][0]["title"], "Photo de test 101",
    "manual order of their numbers"
  );
}

/// Titles of a category per language (`docs/I18N.md`): same rules as photos and albums; the list is for the
/// administration; deleting the category deletes its translations.
#[tokio::test]
async fn category_translations() {
  let api = api().await;
  let cat = api.id_of("categories", "ciel-profond").await;
  let url = |locale: &str| format!("/api/categories/{cat}/translations/{locale}");
  let (st, v) = api
    .send(
      Method::PUT,
      &url("en"),
      json!({"title": "Deep-sky objects"}),
    )
    .await;
  assert_eq!(
    (st, v["locale"].as_str()),
    (StatusCode::OK, Some("en")),
    "{v}"
  );
  for (locale, why) in [
    ("fr", "default language"),
    ("de", "not enabled"),
    ("EN", "invalid code"),
  ] {
    let st = api
      .send(Method::PUT, &url(locale), json!({"title": "x"}))
      .await
      .0;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{why}");
  }
  let st = api
    .send(
      Method::PUT,
      "/api/categories/99999/translations/en",
      json!({"title": "x"}),
    )
    .await
    .0;
  assert_eq!(st, StatusCode::NOT_FOUND);
  let (st, v) = api
    .admin_get(&format!("/api/categories/{cat}/translations"))
    .await;
  assert_eq!(
    (st, v[0]["title"].as_str()),
    (StatusCode::OK, Some("Deep-sky objects"))
  );
  assert_eq!(
    api
      .anon(&format!("/api/categories/{cat}/translations"))
      .await
      .0,
    StatusCode::UNAUTHORIZED,
    "administration only"
  );
  assert_eq!(
    api
      .call(Method::DELETE, &url("en"), None, &api.admin.clone())
      .await
      .0,
    StatusCode::NO_CONTENT
  );
  assert_eq!(
    api
      .admin_get(&format!("/api/categories/{cat}/translations"))
      .await
      .1,
    json!([])
  );

  // Deleting the category deletes its translations (cascade).
  api
    .send(Method::PUT, &url("en"), json!({"title": "Deep sky"}))
    .await;
  assert_eq!(
    api
      .call(
        Method::DELETE,
        &format!("/api/categories/{cat}"),
        None,
        &api.admin.clone()
      )
      .await
      .0,
    StatusCode::NO_CONTENT
  );
  assert_eq!(
    api
      .admin_get(&format!("/api/categories/{cat}/translations"))
      .await
      .0,
    StatusCode::NOT_FOUND
  );
}

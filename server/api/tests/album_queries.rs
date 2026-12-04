//! Album lists (backoffice cards, public site): covers and counts read with a fixed number of queries, whatever the
//! number of albums (`queries::album_covers`, `queries::photo_counts`), and the same cover rule everywhere.

use std::sync::{
  Arc,
  atomic::{AtomicUsize, Ordering},
};

use api::{auth::service, config::Config, routes, state::AppState};
use axum::{
  Router,
  body::Body,
  http::{Method, Request, StatusCode, header},
};
use chrono::{DateTime, FixedOffset};
use entity::{
  album_covers, album_photos, albums,
  enums::{AlbumType, Visibility},
  photos,
};
use http_body_util::BodyExt;
use sea_orm::{ActiveModelTrait, DatabaseConnection, Set};
use serde_json::{Value, json};
use tower::ServiceExt;

const EMAIL: &str = "admin@example.com";
const PASSWORD: &str = "a-strong-password";

struct Fx {
  app: Router,
  db: DatabaseConnection,
  queries: Arc<AtomicUsize>,
  cookie: String,
  next: u32,
  _storage: tempfile::TempDir,
}

async fn fixture() -> Fx {
  let mut db = crate::db::migrated().await;
  service::create_user(&db, EMAIL, PASSWORD).await.unwrap();
  // Set before the connection is cloned into the state: the clones share the callback.
  let queries = Arc::new(AtomicUsize::new(0));
  let counter = queries.clone();
  db.set_metric_callback(move |_| {
    counter.fetch_add(1, Ordering::Relaxed);
  });
  let storage = tempfile::tempdir().unwrap();
  let app = routes::router(AppState::new(
    db.clone(),
    Config::for_tests(storage.path().to_path_buf()),
  ));
  let mut fx = Fx {
    app,
    db,
    queries,
    cookie: String::new(),
    next: 0,
    _storage: storage,
  };
  let req = Request::post("/api/sessions")
    .header(header::CONTENT_TYPE, "application/json")
    .body(Body::from(
      json!({"email": EMAIL, "password": PASSWORD}).to_string(),
    ))
    .unwrap();
  let res = fx.app.clone().oneshot(req).await.unwrap();
  assert_eq!(res.status(), StatusCode::OK);
  fx.cookie = res.headers()[header::SET_COOKIE]
    .to_str()
    .unwrap()
    .split(';')
    .next()
    .unwrap()
    .to_owned();
  fx
}

fn at(s: &str) -> DateTime<FixedOffset> {
  DateTime::parse_from_rfc3339(s).unwrap()
}

impl Fx {
  fn id(&mut self) -> u32 {
    self.next += 1;
    self.next
  }

  async fn photo(&mut self, visibility: Visibility, slug: bool, captured: &str) -> photos::Model {
    let n = self.id();
    photos::ActiveModel {
      internal_id: Set(format!("{n:032x}")),
      title: Set(Some(format!("Photo {n}"))),
      slug: Set(slug.then(|| format!("photo-{n}"))),
      filename: Set(format!("photo-{n}.jpg")),
      visibility: Set(visibility),
      captured_at: Set(Some(at(captured))),
      ..Default::default()
    }
    .insert(&self.db)
    .await
    .unwrap()
  }

  async fn album(
    &mut self,
    parent: Option<i32>,
    position: i32,
    kind: AlbumType,
    sort: &str,
  ) -> albums::Model {
    let n = self.id();
    albums::ActiveModel {
      internal_id: Set(format!("{:032x}", 1_000_000 + n)),
      parent_id: Set(parent),
      position: Set(position),
      title: Set(Some(format!("Album {n}"))),
      slug: Set(Some(format!("album-{n}"))),
      album_type: Set(kind),
      sort: Set(sort.into()),
      ..Default::default()
    }
    .insert(&self.db)
    .await
    .unwrap()
  }

  async fn link(&self, album: &albums::Model, photo: &photos::Model, position: i32) {
    album_photos::ActiveModel {
      album_id: Set(album.id),
      photo_id: Set(photo.id),
      position: Set(position),
    }
    .insert(&self.db)
    .await
    .unwrap();
  }

  async fn choose(&self, album: &albums::Model, photo: &photos::Model) {
    album_covers::ActiveModel {
      album_id: Set(album.id),
      photo_id: Set(photo.id),
    }
    .insert(&self.db)
    .await
    .unwrap();
  }

  /// A public album with two photos, as many times as asked (the shape of every album is the same).
  async fn plain_albums(&mut self, count: usize) -> Vec<albums::Model> {
    let mut out = Vec::new();
    for i in 0..count {
      let a = self
        .album(None, 100 + i as i32, AlbumType::Standard, "manual")
        .await;
      for pos in 0..2 {
        let p = self
          .photo(Visibility::Public, true, "2024-01-01T10:00:00Z")
          .await;
        self.link(&a, &p, pos).await;
      }
      out.push(a);
    }
    out
  }

  async fn get(&self, uri: &str, admin: bool) -> (StatusCode, String) {
    let mut req = Request::builder().method(Method::GET).uri(uri);
    if admin {
      req = req.header(header::COOKIE, &self.cookie);
    }
    let res = self
      .app
      .clone()
      .oneshot(req.body(Body::empty()).unwrap())
      .await
      .unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8_lossy(&bytes).into_owned())
  }

  /// Number of database queries made by a request.
  async fn queries_of(&self, uri: &str, admin: bool) -> usize {
    let before = self.queries.load(Ordering::Relaxed);
    let (status, body) = self.get(uri, admin).await;
    assert_eq!(status, StatusCode::OK, "{uri}: {body}");
    self.queries.load(Ordering::Relaxed) - before
  }

  /// Cards of one level: the roots, or the children of `parent`.
  async fn cards(&self, parent: Option<i32>) -> Vec<Value> {
    let uri = parent.map_or_else(
      || "/api/albums/cards".to_owned(),
      |p| format!("/api/albums/cards?parent_id={p}"),
    );
    let (status, body) = self.get(&uri, true).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    serde_json::from_str::<Value>(&body)
      .unwrap()
      .as_array()
      .unwrap()
      .clone()
  }
}

fn card<'a>(cards: &'a [Value], album: &albums::Model) -> &'a Value {
  cards
    .iter()
    .find(|c| c["id"] == album.id)
    .unwrap_or_else(|| panic!("no card for album {}", album.id))
}

/// HTML of an album card on a public page.
fn public_card<'a>(html: &'a str, album: &albums::Model) -> &'a str {
  let href = format!("href=\"/albums/{}\"", album.slug.as_deref().unwrap());
  let start = html
    .find(&href)
    .unwrap_or_else(|| panic!("no card for {href}"));
  let end = html[start..]
    .find("</li>")
    .map_or(html.len(), |e| start + e);
  &html[start..end]
}

#[tokio::test]
async fn one_batch_follows_the_cover_rule_of_each_album() {
  let mut fx = fixture().await;
  // Manual order: the photo at position 0 is the cover, whatever its id.
  let manual = fx.album(None, 0, AlbumType::Standard, "manual").await;
  let second = fx
    .photo(Visibility::Public, true, "2024-01-01T10:00:00Z")
    .await;
  let first = fx
    .photo(Visibility::Public, true, "2024-01-01T10:00:00Z")
    .await;
  fx.link(&manual, &second, 1).await;
  fx.link(&manual, &first, 0).await;
  // By capture date, newest first.
  let by_date = fx
    .album(None, 1, AlbumType::Standard, "captured_on desc")
    .await;
  let old = fx
    .photo(Visibility::Public, true, "2020-05-01T10:00:00Z")
    .await;
  let recent = fx
    .photo(Visibility::Public, true, "2023-05-01T10:00:00Z")
    .await;
  fx.link(&by_date, &old, 0).await;
  fx.link(&by_date, &recent, 1).await;
  // A private chosen cover: the administration shows it, the public gets the album's first public photo.
  let chosen = fx.album(None, 2, AlbumType::Standard, "manual").await;
  let private = fx
    .photo(Visibility::Private, true, "2024-01-01T10:00:00Z")
    .await;
  let public = fx
    .photo(Visibility::Public, true, "2024-01-01T10:00:00Z")
    .await;
  fx.link(&chosen, &public, 0).await;
  fx.link(&chosen, &private, 1).await;
  fx.choose(&chosen, &private).await;
  // A set: its first child (position 0) is empty but holds an album; the second child has a photo.
  let set = fx.album(None, 3, AlbumType::Set, "manual").await;
  let empty = fx
    .album(Some(set.id), 0, AlbumType::Standard, "manual")
    .await;
  let nested = fx
    .album(Some(empty.id), 0, AlbumType::Standard, "manual")
    .await;
  let deep = fx
    .photo(Visibility::Public, true, "2024-01-01T10:00:00Z")
    .await;
  fx.link(&nested, &deep, 0).await;
  let later = fx
    .album(Some(set.id), 1, AlbumType::Standard, "manual")
    .await;
  let other = fx
    .photo(Visibility::Public, true, "2024-01-01T10:00:00Z")
    .await;
  // A photo without a page: counted in the administration, not on the site (its album page does not list it).
  let pageless = fx
    .photo(Visibility::Public, false, "2024-01-01T10:00:00Z")
    .await;
  fx.link(&later, &other, 0).await;
  fx.link(&later, &pageless, 1).await;

  let cards = fx.cards(None).await;
  let cover = |a: &albums::Model| card(&cards, a)["cover"]["id"].clone();
  assert_eq!(cover(&manual), first.id);
  assert_eq!(cover(&by_date), recent.id);
  assert_eq!(cover(&chosen), private.id);
  assert_eq!(cover(&set), deep.id, "first child with a cover, at depth 2");
  assert_eq!(card(&cards, &set)["child_count"], 2);
  let children = fx.cards(Some(set.id)).await;
  assert_eq!(card(&children, &later)["photo_count"], 2);
  assert_eq!(card(&children, &empty)["cover"]["id"], deep.id);

  // The detail gives the same cover and says where it comes from.
  let (_, body) = fx.get(&format!("/api/albums/{}", set.id), true).await;
  let detail: Value = serde_json::from_str(&body).unwrap();
  assert_eq!(detail["cover"]["photo"]["id"], deep.id);
  assert_eq!(detail["cover"]["source"], "child");
  assert_eq!(detail["cover"]["album_id"], nested.id);
  assert_eq!(detail["public_cover_photo_id"], deep.id);
  let (_, body) = fx.get(&format!("/api/albums/{}", chosen.id), true).await;
  let detail: Value = serde_json::from_str(&body).unwrap();
  assert_eq!(detail["cover"]["source"], "chosen");
  assert_eq!(detail["public_cover_photo_id"], public.id);

  // Public site: same rule seen by an anonymous visitor.
  let (_, home) = fx.get("/albums", false).await;
  assert!(public_card(&home, &chosen).contains(&public.internal_id));
  assert!(!public_card(&home, &chosen).contains(&private.internal_id));
  assert!(public_card(&home, &by_date).contains(&recent.internal_id));
  assert!(public_card(&home, &set).contains(&deep.internal_id));
  let (_, page) = fx
    .get(&format!("/albums/{}", set.slug.as_deref().unwrap()), false)
    .await;
  assert!(
    public_card(&page, &later).contains(">1 photo<"),
    "only the photos with a page are counted: {}",
    public_card(&page, &later)
  );
}

#[tokio::test]
async fn backoffice_cards_take_a_fixed_number_of_queries() {
  let mut fx = fixture().await;
  // A set whose cover comes from a child: the child level is part of both measures.
  let set = fx.album(None, 0, AlbumType::Set, "manual").await;
  let child = fx
    .album(Some(set.id), 0, AlbumType::Standard, "manual")
    .await;
  let p = fx
    .photo(Visibility::Public, true, "2024-01-01T10:00:00Z")
    .await;
  fx.link(&child, &p, 0).await;
  fx.plain_albums(2).await;
  // The first authenticated request also refreshes the session's `last_used_at`: not part of the measure.
  fx.queries_of("/api/albums/cards", true).await;
  let few = fx.queries_of("/api/albums/cards", true).await;
  fx.plain_albums(20).await;
  let many = fx.queries_of("/api/albums/cards", true).await;
  assert_eq!(few, many, "queries must not grow with the number of albums");
}

#[tokio::test]
async fn public_album_lists_take_a_fixed_number_of_queries() {
  let mut fx = fixture().await;
  let albums = fx.plain_albums(2).await;
  // A photo in every album: its page lists them.
  let shared = fx
    .photo(Visibility::Public, true, "2024-01-01T10:00:00Z")
    .await;
  for a in &albums {
    fx.link(a, &shared, 9).await;
  }
  let photo_page = format!("/photos/{}", shared.slug.as_deref().unwrap());
  // Every album featured, so that `/featured` lists them all.
  let feature_all = |db: DatabaseConnection| async move {
    use sea_orm::{EntityTrait, sea_query::Expr};
    albums::Entity::update_many()
      .col_expr(albums::Column::Featured, Expr::value(true))
      .exec(&db)
      .await
      .unwrap();
  };
  feature_all(fx.db.clone()).await;
  let few = (
    fx.queries_of("/albums", false).await,
    fx.queries_of("/", false).await,
    fx.queries_of(&photo_page, false).await,
    fx.queries_of("/sitemap.xml", false).await,
    fx.queries_of("/featured", false).await,
  );
  for a in fx.plain_albums(10).await {
    fx.link(&a, &shared, 9).await;
  }
  feature_all(fx.db.clone()).await;
  let many = (
    fx.queries_of("/albums", false).await,
    fx.queries_of("/", false).await,
    fx.queries_of(&photo_page, false).await,
    fx.queries_of("/sitemap.xml", false).await,
    fx.queries_of("/featured", false).await,
  );
  assert_eq!(
    few, many,
    "(albums, home, photo page, sitemap, featured): queries must not grow with the number of albums"
  );
}

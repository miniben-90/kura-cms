//! Public page tests: real default theme, sample data, SEO, visibility, theme inheritance.

use std::path::Path;

use api::{config::Config, routes, seed, state::AppState};
use axum::{
  Router,
  body::Body,
  http::{HeaderMap, Method, Request, StatusCode, header},
};
use entity::{enums::Visibility, photos, theme_settings};
use http_body_util::BodyExt;
use sea_orm::{ActiveModelTrait, DatabaseConnection, Set};
use serde_json::{Value, json};
use tower::ServiceExt;

const BASE: &str = "https://photos.example.fr";

struct Resp {
  status: StatusCode,
  headers: HeaderMap,
  body: String,
}

impl Resp {
  fn has(&self, needle: &str) -> bool {
    self.body.contains(needle)
  }
  fn header(&self, name: header::HeaderName) -> &str {
    self.headers.get(name).map_or("", |v| v.to_str().unwrap())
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
  tweak(&mut config);
  let app = routes::router(AppState::new(db.clone(), config));
  let mut s = Site {
    app,
    db,
    cookie: String::new(),
    _storage: storage,
  };
  let login = s
    .raw(
      Method::POST,
      "/api/sessions",
      &[],
      Some(json!({"email": seed::ADMIN_EMAIL, "password": seed::ADMIN_PASSWORD})),
    )
    .await;
  s.cookie = login
    .header(header::SET_COOKIE)
    .split(';')
    .next()
    .unwrap()
    .to_owned();
  s
}

impl Site {
  async fn raw(
    &self,
    method: Method,
    uri: &str,
    headers: &[(header::HeaderName, &str)],
    body: Option<Value>,
  ) -> Resp {
    let mut req = Request::builder().method(method).uri(uri);
    for (k, v) in headers {
      req = req.header(k, *v);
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
    }
  }

  async fn get(&self, uri: &str) -> Resp {
    self.raw(Method::GET, uri, &[], None).await
  }

  /// Request from a logged-in administrator (cookie) on a public page.
  async fn get_as_admin(&self, uri: &str) -> Resp {
    self
      .raw(Method::GET, uri, &[(header::COOKIE, &self.cookie)], None)
      .await
  }

  async fn api(&self, method: Method, uri: &str, body: Value) -> Resp {
    self
      .raw(method, uri, &[(header::COOKIE, &self.cookie)], Some(body))
      .await
  }

  async fn api_id(&self, resource: &str, slug: &str) -> i64 {
    let r = self
      .raw(
        Method::GET,
        &format!("/api/{resource}?slug={slug}"),
        &[(header::COOKIE, &self.cookie)],
        None,
      )
      .await;
    serde_json::from_str::<Value>(&r.body).unwrap()["data"][0]["id"]
      .as_i64()
      .unwrap()
  }

  async fn photo(&self, slug: &str, title: &str, visibility: Visibility) -> photos::Model {
    let n = photos::Entity::find_count(&self.db).await;
    photos::ActiveModel {
      internal_id: Set(format!("t{n:031}")),
      title: Set(Some(title.into())),
      slug: Set(Some(slug.into())),
      filename: Set(format!("{slug}.jpg")),
      visibility: Set(visibility),
      published_at: Set(Some(chrono::Utc::now().fixed_offset())),
      width: Set(Some(3000)),
      height: Set(Some(2000)),
      ..Default::default()
    }
    .insert(&self.db)
    .await
    .unwrap()
  }
}

/// Small helper to number the internal ids of test photos.
trait FindCount {
  async fn find_count(db: &DatabaseConnection) -> u64;
}
impl FindCount for photos::Entity {
  async fn find_count(db: &DatabaseConnection) -> u64 {
    use sea_orm::{EntityTrait, PaginatorTrait};
    photos::Entity::find().count(db).await.unwrap() + 100
  }
}

fn json_ld(html: &str) -> Value {
  let start = html
    .find("<script type=\"application/ld+json\">")
    .expect("JSON-LD present")
    + 35;
  let end = html[start..].find("</script>").unwrap() + start;
  serde_json::from_str(&html[start..end]).expect("valid JSON-LD")
}

fn copy_dir(from: &Path, to: &Path) {
  std::fs::create_dir_all(to).unwrap();
  for entry in std::fs::read_dir(from).unwrap() {
    let entry = entry.unwrap();
    let target = to.join(entry.file_name());
    if entry.path().is_dir() {
      copy_dir(&entry.path(), &target);
    } else {
      std::fs::copy(entry.path(), target).unwrap();
    }
  }
}

// ---------------------------------------------------------------------------
// Home and visibility
// ---------------------------------------------------------------------------

#[tokio::test]
async fn home_shows_only_public_content_with_seo_basics() {
  let s = site().await;
  let r = s.get("/").await;
  assert_eq!(r.status, StatusCode::OK);
  assert!(r.header(header::CONTENT_TYPE).starts_with("text/html"));
  assert!(
    r.has("<title>Ciel profond</title>"),
    "{}",
    &r.body[..400.min(r.body.len())]
  );
  assert!(r.has(&format!("<link rel=\"canonical\" href=\"{BASE}/\">")));
  assert!(r.has("<html lang=\"fr\" dir=\"ltr\">"));

  // Public content present, non-public content absent.
  for present in [
    "/photos/andromede",
    "/photos/nebuleuse-orion",
    "/photos/pleiades",
    "/albums/astrophotographie",
    "/essays/photographier-orion",
    "href=\"/a-propos\"",
  ] {
    assert!(r.has(present), "missing {present}");
  }
  for absent in ["rosette", "essai-flou", "corbeille", "Photo à la corbeille"] {
    assert!(!r.has(absent), "must not appear: {absent}");
  }
  // URLs are not escaped ("/" readable) and images are responsive.
  assert!(r.has("href=\"/photos/andromede\"") && !r.has("&#x2f;"));
  assert!(r.has("<picture>") && r.has("type=\"image/webp\"") && r.has("loading=\"lazy\""));
  assert!(r.has("width=\"6000\" height=\"4000\""));
  assert!(r.has("/media/seed") && r.has("/medium_large.jpg?v="));
}

#[tokio::test]
async fn html_is_cacheable_with_etag_and_304() {
  let s = site().await;
  let r = s.get("/photos").await;
  assert_eq!(
    r.header(header::CACHE_CONTROL),
    "public, max-age=0, must-revalidate"
  );
  let etag = r.header(header::ETAG).to_owned();
  assert!(!etag.is_empty());
  let again = s
    .raw(
      Method::GET,
      "/photos",
      &[(header::IF_NONE_MATCH, &etag)],
      None,
    )
    .await;
  assert_eq!(
    (again.status, again.body.len()),
    (StatusCode::NOT_MODIFIED, 0)
  );
  let other = s
    .raw(
      Method::GET,
      "/photos",
      &[(header::IF_NONE_MATCH, "\"autre\"")],
      None,
    )
    .await;
  assert_eq!(other.status, StatusCode::OK);
}

#[tokio::test]
async fn public_pages_ignore_the_admin_cookie() {
  let s = site().await;
  // Even when logged in, the administrator sees on the public site what a visitor sees.
  for uri in ["/photos/rosette", "/photos/essai-flou"] {
    assert_eq!(
      s.get_as_admin(uri).await.status,
      StatusCode::NOT_FOUND,
      "{uri}"
    );
  }
  let home = s.get_as_admin("/").await;
  assert!(!home.has("rosette") && !home.has("essai-flou"));
  assert_eq!(
    home.body,
    s.get("/").await.body,
    "same page for everyone (hence cacheable)"
  );
}

#[tokio::test]
async fn pagination_is_seo_friendly() {
  let s = site().await;
  for i in 1..=14 {
    s.photo(
      &format!("p{i:02}"),
      &format!("Photo {i}"),
      Visibility::Public,
    )
    .await;
  }
  theme_settings::ActiveModel {
    theme: Set("default".into()),
    values: Set(json!({"photos_per_page": 6})),
    ..Default::default()
  }
  .insert(&s.db)
  .await
  .unwrap();

  let p1 = s.get("/photos").await;
  assert!(p1.has(&format!("<link rel=\"canonical\" href=\"{BASE}/photos\">")));
  assert!(
    p1.has(&format!(
      "<link rel=\"next\" href=\"{BASE}/photos?page=2\">"
    )) && !p1.has("<link rel=\"prev\"")
  );
  assert!(p1.has("<title>Photos — Ciel profond</title>"));

  let p2 = s.get("/photos?page=2").await;
  assert!(p2.has(&format!(
    "<link rel=\"canonical\" href=\"{BASE}/photos?page=2\">"
  )));
  assert!(
    p2.has(&format!("<link rel=\"prev\" href=\"{BASE}/photos\">"))
      && p2.has(&format!(
        "<link rel=\"next\" href=\"{BASE}/photos?page=3\">"
      ))
  );
  assert!(p2.has("<title>Photos — page 2 — Ciel profond</title>"));
  assert!(p2.has("aria-current=\"page\""));

  let p3 = s.get("/photos?page=3").await;
  assert_eq!(p3.status, StatusCode::OK);
  assert!(!p3.has("rel=\"next\""));
  // No indexable empty page; absurd values fall back to page 1.
  assert_eq!(s.get("/photos?page=4").await.status, StatusCode::NOT_FOUND);
  assert_eq!(
    s.get("/photos?page=999999").await.status,
    StatusCode::NOT_FOUND
  );
  // u64::MAX: no overflow of the offset (panic in debug), just an empty page.
  assert_eq!(
    s.get("/photos?page=18446744073709551615").await.status,
    StatusCode::NOT_FOUND
  );
  for odd in ["/photos?page=abc", "/photos?page=0", "/photos?page=-3"] {
    let r = s.get(odd).await;
    assert_eq!(r.status, StatusCode::OK, "{odd}");
    assert!(
      r.has(&format!("<link rel=\"canonical\" href=\"{BASE}/photos\">")),
      "{odd}"
    );
  }
}

// ---------------------------------------------------------------------------
// Photo
// ---------------------------------------------------------------------------

#[tokio::test]
async fn photo_page_has_canonical_open_graph_and_structured_data() {
  let s = site().await;
  let r = s.get("/photos/nebuleuse-orion").await;
  assert_eq!(r.status, StatusCode::OK);
  let canonical = format!("{BASE}/photos/nebuleuse-orion");
  assert!(r.has(&format!("<link rel=\"canonical\" href=\"{canonical}\">")));
  assert!(r.has("<title>Nébuleuse d&#x27;Orion — Ciel profond</title>"));
  assert!(r.has("<h1>Nébuleuse d&#x27;Orion</h1>"));
  assert!(
    r.has("<time datetime=\"2024-01-14T21:30:00") && r.has(">14 janvier 2024</time>"),
    "date in French (seed: site.language = fr)"
  );
  assert!(
    r.has("property=\"og:type\" content=\"article\"")
      && r.has("name=\"twitter:card\" content=\"summary_large_image\"")
  );
  assert!(
    r.has(&format!(
      "property=\"og:image\" content=\"{BASE}/media/seed"
    )) && r.has("/large.jpg?v=")
  );
  assert!(r.has("property=\"og:image:width\" content=\"6000\""));
  // Download button (seed: `max_download` = large), in the page language.
  assert!(
    r.has("/large.jpg?v=")
      && r.has("&amp;download=true\" download rel=\"nofollow\"><svg")
      && r.has("</svg>Télécharger <")
      && r.has("(1024 × 683 px)"),
    "download button"
  );

  let ld = json_ld(&r.body);
  assert_eq!(
    (ld["@type"].as_str(), ld["url"].as_str()),
    (Some("ImageObject"), Some(canonical.as_str()))
  );
  assert_eq!(ld["name"], "Nébuleuse d'Orion");
  assert!(ld["contentUrl"].as_str().unwrap().starts_with(BASE));

  // Categories, tags (encoded), albums.
  assert!(r.has("href=\"/tags/ciel%20profond\"") && r.has("href=\"/tags/hiver\""));
  assert!(r.has("href=\"/categories/ciel-profond\""));
  assert!(r.has("Dans les albums") && r.has("/albums/nebuleuses"));
  assert!(!r.has("noindex"));
}

#[tokio::test]
async fn a_photo_in_an_album_has_its_own_path_and_keeps_the_canonical_url() {
  let s = site().await;
  let rosette = s.api_id("photos", "rosette").await;
  s.api(
    Method::PATCH,
    &format!("/api/photos/{rosette}"),
    json!({"visibility": "public"}),
  )
  .await;

  // Manual order of the "nebuleuses" album: rosette, then orion.
  let first = s.get("/albums/nebuleuses/photos/rosette").await;
  assert_eq!(first.status, StatusCode::OK);
  assert!(
    first.has("<b>01</b> / 02")
      && first.has("rel=\"next\" href=\"/albums/nebuleuses/photos/nebuleuse-orion\"")
  );
  assert!(!first.has("rel=\"prev\" href="), "no previous photo");
  // The canonical never contains the album: a single URL to index per photo.
  assert!(first.has(&format!(
    "<link rel=\"canonical\" href=\"{BASE}/photos/rosette\">"
  )));
  let second = s.get("/albums/nebuleuses/photos/nebuleuse-orion").await;
  assert!(
    second.has("<b>02</b> / 02")
      && second.has("rel=\"prev\" href=\"/albums/nebuleuses/photos/rosette\"")
  );
  // Full view (lightbox) and swipe: an external script (CSP, no inline script), a plain link to the largest size without
  // JavaScript, and in the dialog the album neighbours opening in full view (`#full`).
  assert!(first.has("<script src=\"/themes/default/assets/photo.js?v="));
  assert!(first.has("<a class=\"photo__zoom\" href=\"/media/") && first.has("/huge.jpg?v="));
  assert!(
    first.has("<dialog class=\"lightbox\"")
      && first.has("href=\"/albums/nebuleuses/photos/nebuleuse-orion#full\"")
  );
  // The album page links to its photos in that form.
  assert!(
    s.get("/albums/nebuleuses")
      .await
      .has("href=\"/albums/nebuleuses/photos/rosette\"")
  );

  // The old form moves to the path form, in one hop, other parameters kept.
  let old = s.get("/photos/rosette?album=nebuleuses&utm=x").await;
  assert_eq!(
    (old.status, old.header(header::LOCATION)),
    (
      StatusCode::MOVED_PERMANENTLY,
      "/albums/nebuleuses/photos/rosette?utm=x"
    )
  );
  // Old form with an album that does not hold the photo: ignored, as before.
  let r = s.get("/photos/nebuleuse-orion?album=galaxies").await;
  assert_eq!(r.status, StatusCode::OK);
  assert!(!r.has("photo__context"));

  // An album that does not hold the photo, or does not exist: the photo alone (302, it may be added back).
  for album in ["galaxies", "inexistant"] {
    let r = s
      .get(&format!("/albums/{album}/photos/nebuleuse-orion"))
      .await;
    assert_eq!(
      (r.status, r.header(header::LOCATION)),
      (StatusCode::FOUND, "/photos/nebuleuse-orion"),
      "{album}"
    );
  }
  // A photo that is not public: a real 404, whatever the album.
  let missing = s.get("/albums/nebuleuses/photos/inexistante").await;
  assert_eq!(missing.status, StatusCode::NOT_FOUND);
  // Trailing slash: the canonical form of the path.
  let slash = s.get("/albums/nebuleuses/photos/rosette/").await;
  assert_eq!(
    (slash.status, slash.header(header::LOCATION)),
    (
      StatusCode::MOVED_PERMANENTLY,
      "/albums/nebuleuses/photos/rosette"
    )
  );
}

/// A private album answers exactly like an album that does not exist: its slug must not reveal it holds the photo.
#[tokio::test]
async fn a_private_album_reveals_nothing_through_the_photo_path() {
  let s = site().await;
  let album = s.api_id("albums", "nebuleuses").await;
  s.api(
    Method::PATCH,
    &format!("/api/albums/{album}"),
    json!({"visibility": "private"}),
  )
  .await;
  let private = s.get("/albums/nebuleuses/photos/nebuleuse-orion").await;
  let unknown = s.get("/albums/inexistant/photos/nebuleuse-orion").await;
  assert_eq!(
    (private.status, private.header(header::LOCATION)),
    (unknown.status, unknown.header(header::LOCATION))
  );
  assert_eq!(private.status, StatusCode::FOUND);
  assert!(!private.has("photo__context") && private.body.is_empty());
}

/// Renaming the album or the photo keeps shared links working, in a single hop to the final address.
#[tokio::test]
async fn renamed_albums_and_photos_keep_their_album_links() {
  let s = site().await;
  let album = s.api_id("albums", "nebuleuses").await;
  let photo = s.api_id("photos", "nebuleuse-orion").await;
  s.api(
    Method::PATCH,
    &format!("/api/albums/{album}"),
    json!({"slug": "nebuleuses-diffuses"}),
  )
  .await;
  let r = s.get("/albums/nebuleuses/photos/nebuleuse-orion").await;
  assert_eq!(
    (r.status, r.header(header::LOCATION)),
    (
      StatusCode::MOVED_PERMANENTLY,
      "/albums/nebuleuses-diffuses/photos/nebuleuse-orion"
    )
  );

  s.api(
    Method::PATCH,
    &format!("/api/photos/{photo}"),
    json!({"slug": "m42"}),
  )
  .await;
  // Both renamed: still one hop, from the old path form and from the old query form.
  for old in [
    "/albums/nebuleuses/photos/nebuleuse-orion",
    "/photos/nebuleuse-orion?album=nebuleuses",
  ] {
    let r = s.get(old).await;
    assert_eq!(
      (r.status, r.header(header::LOCATION)),
      (
        StatusCode::MOVED_PERMANENTLY,
        "/albums/nebuleuses-diffuses/photos/m42"
      ),
      "{old}"
    );
  }
  assert_eq!(
    s.get("/albums/nebuleuses-diffuses/photos/m42").await.status,
    StatusCode::OK
  );
}

#[tokio::test]
async fn non_public_or_missing_photos_give_a_real_404_page() {
  let s = site().await;
  for uri in [
    "/photos/rosette",
    "/photos/essai-flou",
    "/photos/corbeille",
    "/photos/inexistante",
  ] {
    let r = s.get(uri).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{uri}");
    assert!(
      r.header(header::CONTENT_TYPE).starts_with("text/html"),
      "{uri}"
    );
    assert!(
      r.has("<title>Page introuvable — ") && r.has("<meta name=\"robots\" content=\"noindex\">"),
      "{uri}"
    );
    assert!(!r.has("rel=\"canonical\""), "no canonical on a 404");
  }
}

#[tokio::test]
async fn renamed_slug_redirects_from_the_public_route() {
  let s = site().await;
  let id = s.api_id("photos", "pleiades").await;
  s.api(
    Method::PATCH,
    &format!("/api/photos/{id}"),
    json!({"slug": "les-pleiades"}),
  )
  .await;
  let old = s.get("/photos/pleiades").await;
  assert_eq!(
    (old.status, old.header(header::LOCATION)),
    (StatusCode::MOVED_PERMANENTLY, "/photos/les-pleiades")
  );
  assert_eq!(s.get("/photos/les-pleiades").await.status, StatusCode::OK);
}

// ---------------------------------------------------------------------------
// Albums, essays, pages, tags, categories
// ---------------------------------------------------------------------------

#[tokio::test]
async fn albums_tree_breadcrumbs_and_hidden_ancestors() {
  let s = site().await;
  let set = s.get("/albums/astrophotographie").await;
  assert_eq!(set.status, StatusCode::OK);
  assert!(
    set.has("Albums")
      && set.has("href=\"/albums/nebuleuses\"")
      && set.has("href=\"/albums/galaxies\"")
  );

  let child = s.get("/albums/nebuleuses").await;
  assert!(child.has("class=\"breadcrumbs\"") && child.has("href=\"/albums/astrophotographie\""));
  // Markdown applies typography: curly apostrophe.
  assert!(
    child.has("<p>Régions de formation d’étoiles.</p>"),
    "description rendered as Markdown"
  );
  assert!(child.has(&format!(
    "<link rel=\"canonical\" href=\"{BASE}/albums/nebuleuses\">"
  )));

  // An album whose ancestor is private no longer exists for the public.
  let root = s.api_id("albums", "astrophotographie").await;
  s.api(
    Method::PATCH,
    &format!("/api/albums/{root}"),
    json!({"visibility": "private"}),
  )
  .await;
  for uri in [
    "/albums/astrophotographie",
    "/albums/nebuleuses",
    "/albums/galaxies",
  ] {
    assert_eq!(s.get(uri).await.status, StatusCode::NOT_FOUND, "{uri}");
  }
  assert!(!s.get("/albums").await.has("nebuleuses"));
  assert!(!s.get("/").await.has("astrophotographie"));
}

#[tokio::test]
async fn essays_pages_and_markdown_are_safe() {
  let s = site().await;
  let essay = s.get("/essays/photographier-orion").await;
  assert_eq!(essay.status, StatusCode::OK);
  assert!(essay.has("Matériel, réglages et traitement."));
  assert!(essay.has("property=\"og:type\" content=\"article\""));
  let ld = json_ld(&essay.body);
  assert_eq!(ld["@type"], "Article");
  assert!(essay.has("rel=\"tag\""));
  let page = s.get("/a-propos").await;
  assert_eq!(page.status, StatusCode::OK);
  assert!(page.has("<p>Photographe amateur d’astronomie.</p>"));
  assert!(page.has(&format!(
    "<link rel=\"canonical\" href=\"{BASE}/a-propos\">"
  )));

  // Hostile content: title, raw HTML and `javascript:` links produce no active script.
  let created = s
        .api(Method::POST, "/api/texts", json!({
            "kind": "essay", "title": "<script>alert('t')</script>", "published": true,
            "content": "Bonjour <script>alert(1)</script> <img src=x onerror=alert(2)>\n\n[clic](javascript:alert(3)) [ok](https://exemple.fr)\n\n</script><b>x</b>",
        }))
        .await;
  assert_eq!(created.status, StatusCode::CREATED);
  let slug = serde_json::from_str::<Value>(&created.body).unwrap()["slug"]
    .as_str()
    .unwrap()
    .to_owned();
  let r = s.get(&format!("/essays/{slug}")).await;
  assert_eq!(r.status, StatusCode::OK);
  for bad in [
    "<script>alert",
    "onerror=",
    "javascript:",
    "<img src=x",
    "<b>x</b>",
  ] {
    assert!(!r.has(bad), "must not appear: {bad}");
  }
  assert!(r.has("&lt;script&gt;alert") && r.has("href=\"https://exemple.fr\""));
  // The JSON-LD cannot close its tag: as many closing tags as scripts (the JSON-LD and the theme's `protect.js`).
  assert_eq!(r.body.matches("<script").count(), 2);
  assert_eq!(
    r.body.matches("</script>").count(),
    2,
    "no extra closing tag"
  );

  // Draft: not found; unknown page or slug: 404 without a needless query.
  let draft = s
    .api(
      Method::POST,
      "/api/texts",
      json!({"kind": "essay", "title": "Brouillon", "slug": "brouillon", "published": false}),
    )
    .await;
  assert_eq!(draft.status, StatusCode::CREATED);
  for uri in [
    "/essays/brouillon",
    "/essays/inexistant",
    "/inexistant",
    "/apple-touch-icon-precomposed.png", // /favicon.ico exists now (site_icon.rs)
    "/wp-login.php",
    "/photographier-orion",
  ] {
    assert_eq!(s.get(uri).await.status, StatusCode::NOT_FOUND, "{uri}");
  }
}

#[tokio::test]
async fn tags_are_noindex_and_categories_are_indexable() {
  let s = site().await;
  let tag = s.get("/tags/ciel%20profond").await;
  assert_eq!(tag.status, StatusCode::OK);
  assert!(tag.has("<meta name=\"robots\" content=\"noindex,follow\">"));
  assert!(tag.has("/photos/nebuleuse-orion") && tag.has("/photos/andromede"));
  assert!(
    s.get("/tags/CIEL%20PROFOND").await.status == StatusCode::OK,
    "case ignored"
  );
  assert!(
    s.get("/tags/hiver")
      .await
      .has("/essays/photographier-orion"),
    "tagged essays"
  );

  // A tag that leads to nothing public does not exist.
  let secret = s.api_id("photos", "essai-flou").await;
  s.api(
    Method::PUT,
    &format!("/api/photos/{secret}/tags"),
    json!({"tags": ["confidentiel"]}),
  )
  .await;
  assert_eq!(
    s.get("/tags/confidentiel").await.status,
    StatusCode::NOT_FOUND
  );
  assert_eq!(s.get("/tags/inconnu").await.status, StatusCode::NOT_FOUND);

  let cat = s.get("/categories/ciel-profond").await;
  assert_eq!(cat.status, StatusCode::OK);
  assert!(!cat.has("noindex") && cat.has("/photos/nebuleuse-orion"));
  assert_eq!(
    s.get("/categories/inconnue").await.status,
    StatusCode::NOT_FOUND
  );
}

// ---------------------------------------------------------------------------
// Sitemap, robots, feeds
// ---------------------------------------------------------------------------

#[tokio::test]
async fn sitemap_lists_public_urls_with_images_and_escapes_xml() {
  let s = site().await;
  s.photo("tom-jerry", "Tom & Jerry <3 \"quotes\"", Visibility::Public)
    .await;
  let r = s.get("/sitemap.xml").await;
  assert_eq!(r.status, StatusCode::OK);
  assert!(
    r.header(header::CONTENT_TYPE)
      .starts_with("application/xml")
  );
  assert!(r.body.starts_with("<?xml") && r.body.trim_end().ends_with("</urlset>"));
  assert_eq!(
    r.body.matches("<url>").count(),
    r.body.matches("</url>").count()
  );

  for loc in [
    "/",
    "/photos",
    "/albums",
    "/essays",
    "/photos/andromede",
    "/photos/nebuleuse-orion",
    "/photos/pleiades",
    "/albums/astrophotographie",
    "/albums/nebuleuses",
    "/essays/photographier-orion",
    "/a-propos",
  ] {
    let expected = if loc == "/" {
      format!("<loc>{BASE}/</loc>")
    } else {
      format!("<loc>{BASE}{loc}</loc>")
    };
    assert!(r.has(&expected), "missing {loc}");
  }
  for absent in ["rosette", "essai-flou", "corbeille", "/tags/"] {
    assert!(!r.has(absent), "must not be listed: {absent}");
  }
  assert!(
    r.has("<image:image><image:loc>https://photos.example.fr/media/") && r.has("/large.jpg?v=")
  );
  assert!(
    r.has("Tom &amp; Jerry &lt;3 &quot;quotes&quot;") && !r.has("Tom & Jerry"),
    "escaped XML"
  );
  assert!(r.has("<lastmod>20"));
  assert_eq!(
    s.raw(
      Method::GET,
      "/sitemap.xml",
      &[(header::IF_NONE_MATCH, r.header(header::ETAG))],
      None
    )
    .await
    .status,
    StatusCode::NOT_MODIFIED
  );
}

#[tokio::test]
async fn robots_and_feeds() {
  let s = site().await;
  let robots = s.get("/robots.txt").await;
  assert!(
    robots
      .header(header::CONTENT_TYPE)
      .starts_with("text/plain")
  );
  assert!(
    robots.has(&format!("Sitemap: {BASE}/sitemap.xml"))
      && robots.has("Disallow: /api/")
      && robots.has("Allow: /")
  );

  s.photo("tom-jerry", "Tom & Jerry", Visibility::Public)
    .await;
  let feed = s.get("/feed.xml").await;
  assert_eq!(feed.status, StatusCode::OK);
  assert!(
    feed
      .header(header::CONTENT_TYPE)
      .starts_with("application/atom+xml")
  );
  assert!(
    feed.has("xmlns=\"http://www.w3.org/2005/Atom\"") && feed.has("<title>Ciel profond</title>")
  );
  assert!(
    feed.has(&format!("<link href=\"{BASE}/photos/andromede\"/>")) && feed.has("Tom &amp; Jerry")
  );
  assert!(!feed.has("rosette") && !feed.has("corbeille"));
  assert_eq!(feed.body.matches("<entry>").count(), 4);
  // The HTML content of entries is escaped (no tags in the XML).
  assert!(feed.has("&lt;img src=&quot;https://photos.example.fr/media/"));

  let essays = s.get("/feed/essays.xml").await;
  assert!(essays.has("photographier-orion") && essays.has("<title>Ciel profond — essais</title>"));
  assert_eq!(essays.body.matches("<entry>").count(), 1);
}

// ---------------------------------------------------------------------------
// Themes: settings, fallback, inheritance, files
// ---------------------------------------------------------------------------

#[tokio::test]
async fn theme_settings_apply_and_cannot_inject_css() {
  let s = site().await;
  let default = s.get("/").await;
  // The default theme has no accent setting: its CSS sets `--accent`, no inline `<style>`.
  assert!(default.has("grid--masonry") && !default.has("--accent:"));

  theme_settings::ActiveModel {
    theme: Set("default".into()),
    // `accent_color` stored by an older version: not in the schema any more, ignored.
    values: Set(json!({"accent_color": "#ff0000", "layout": "grid"})),
    ..Default::default()
  }
  .insert(&s.db)
  .await
  .unwrap();
  let custom = s.get("/").await;
  assert!(custom.has("grid--grid") && !custom.has("grid--masonry") && !custom.has("--accent:"));

  // Hostile value stored in the database: ignored, the default value applies.
  use sea_orm::{EntityTrait, IntoActiveModel};
  let row = theme_settings::Entity::find_by_id("default")
    .one(&s.db)
    .await
    .unwrap()
    .unwrap();
  let mut am = row.into_active_model();
  am.values = Set(json!({"layout": "<script>"}));
  am.update(&s.db).await.unwrap();
  let safe = s.get("/").await;
  assert!(safe.has("grid--masonry") && !safe.has("<script>"));
}

/// A theme that declares an `accent_color` setting gets it in `<head>` (hook of the default `base.html`), validated
/// (no CSS injection), and allowed in the canvas CSP by its hash.
#[tokio::test]
async fn theme_accent_setting_is_opt_in_and_cannot_inject_css() {
  use base64::{Engine, engine::general_purpose::STANDARD};
  use sha2::{Digest, Sha256};
  let dir = tempfile::tempdir().unwrap();
  let themes = dir.path().join("themes");
  copy_dir(
    &Path::new(env!("CARGO_MANIFEST_DIR")).join("../themes/default"),
    &themes.join("default"),
  );
  std::fs::create_dir_all(themes.join("couleur")).unwrap();
  std::fs::write(
    themes.join("couleur/theme.toml"),
    "name = \"couleur\"
version = \"0.1.0\"
api_version = 1
parent = \"default\"
",
  )
  .unwrap();
  std::fs::write(
    themes.join("couleur/settings.schema.json"),
    r##"{ "fields": [ { "key": "accent_color", "type": "color", "label": "Accent color", "default": "#2f4fd8" } ] }"##,
  )
  .unwrap();
  let t = themes.clone();
  let s = site_with(move |c| c.themes_dir = t).await;
  s.api(
    Method::PUT,
    "/api/settings/site.theme",
    json!({"value": "couleur"}),
  )
  .await;
  assert!(
    s.get("/")
      .await
      .has("<style>:root { --accent: #2f4fd8; }</style>")
  );

  let set = s
    .api(
      Method::PUT,
      "/api/themes/couleur/settings",
      json!({"values": {"accent_color": "#ff8800"}}),
    )
    .await;
  assert_eq!(set.status, StatusCode::OK, "{}", set.body);
  assert!(s.get("/").await.has("--accent: #ff8800;"));
  let bad = s
    .api(
      Method::PUT,
      "/api/themes/couleur/settings",
      json!({"values": {"accent_color": "red;} body{display:none}"}}),
    )
    .await;
  assert!(
    bad.status == StatusCode::BAD_REQUEST && bad.has("#rrggbb"),
    "{}",
    bad.body
  );

  // Hostile value stored in the database: ignored, the default value applies.
  use sea_orm::{EntityTrait, IntoActiveModel};
  let row = theme_settings::Entity::find_by_id("couleur")
    .one(&s.db)
    .await
    .unwrap()
    .unwrap();
  let mut am = row.into_active_model();
  am.values = Set(json!({"accent_color": "red;} body{display:none} /*"}));
  am.update(&s.db).await.unwrap();
  let safe = s.get("/").await;
  assert!(safe.has("--accent: #2f4fd8;") && !safe.has("display:none"));

  // Text canvas: the inline `<style>` is allowed by its exact hash, never by `unsafe-inline`.
  let created = s
    .api(
      Method::POST,
      "/api/texts",
      json!({"kind": "essay", "title": "Couleur"}),
    )
    .await;
  let id = serde_json::from_str::<Value>(&created.body).unwrap()["id"]
    .as_i64()
    .unwrap();
  let canvas = s.get_as_admin(&format!("/api/texts/{id}/canvas")).await;
  assert_eq!(canvas.status, StatusCode::OK);
  let hash = STANDARD.encode(Sha256::digest(":root { --accent: #2f4fd8; }"));
  let csp = canvas.header(header::HeaderName::from_static("content-security-policy"));
  assert!(
    csp.contains(&format!("'sha256-{hash}'")) && !csp.contains("unsafe-inline"),
    "{csp}"
  );
}

#[tokio::test]
async fn unknown_active_theme_falls_back_to_default() {
  let s = site().await;
  let set = s
    .api(
      Method::PUT,
      "/api/settings/site.theme",
      json!({"value": "inexistant"}),
    )
    .await;
  assert_eq!(set.status, StatusCode::OK);
  let home = s.get("/").await;
  assert_eq!(home.status, StatusCode::OK);
  assert!(home.has("Ciel profond") && home.has("/themes/default/assets/style.css?v="));
}

#[tokio::test]
async fn child_theme_inherits_and_overrides() {
  let dir = tempfile::tempdir().unwrap();
  let themes = dir.path().join("themes");
  copy_dir(
    &Path::new(env!("CARGO_MANIFEST_DIR")).join("../themes/default"),
    &themes.join("default"),
  );
  std::fs::create_dir_all(themes.join("sombre/templates")).unwrap();
  std::fs::create_dir_all(themes.join("sombre/assets")).unwrap();
  std::fs::write(
    themes.join("sombre/theme.toml"),
    "name = \"sombre\"\nversion = \"0.1.0\"\napi_version = 1\nparent = \"default\"\n",
  )
  .unwrap();
  std::fs::write(
    themes.join("sombre/templates/404.html"),
    "{% extends 'base.html' %}{% block content %}<p>Perdu dans la nuit</p>{% endblock %}",
  )
  .unwrap();
  std::fs::write(
    themes.join("sombre/assets/sombre.css"),
    "body{background:#000}",
  )
  .unwrap();
  let t = themes.clone();
  let s = site_with(move |c| c.themes_dir = t).await;
  s.api(
    Method::PUT,
    "/api/settings/site.theme",
    json!({"value": "sombre"}),
  )
  .await;

  // Template overridden by the child; the rest (base, home…) comes from the parent.
  let nf = s.get("/inexistant").await;
  assert_eq!(nf.status, StatusCode::NOT_FOUND);
  assert!(nf.has("Perdu dans la nuit") && nf.has("class=\"site-header "));
  let home = s.get("/").await;
  assert!(home.has("/photos/andromede") && !home.has("Perdu dans la nuit"));
  // Assets point to the theme that actually contains the file.
  assert!(home.has("/themes/default/assets/style.css?v="));
  let css = s.get("/themes/sombre/assets/sombre.css").await;
  assert_eq!(
    (css.status, css.has("background:#000")),
    (StatusCode::OK, true)
  );
  assert_eq!(
    s.get("/themes/sombre/assets/style.css").await.status,
    StatusCode::NOT_FOUND,
    "each URL designates a precise theme"
  );
}

#[tokio::test]
async fn theme_assets_are_served_safely() {
  let s = site().await;
  let css = s.get("/themes/default/assets/style.css").await;
  assert_eq!(css.status, StatusCode::OK);
  assert_eq!(css.header(header::CONTENT_TYPE), "text/css; charset=utf-8");
  assert_eq!(css.header(header::CACHE_CONTROL), "public, max-age=3600");
  assert_eq!(
    css.header(header::HeaderName::from_static("x-content-type-options")),
    "nosniff"
  );
  let versioned = s.get("/themes/default/assets/style.css?v=123").await;
  assert_eq!(
    versioned.header(header::CACHE_CONTROL),
    "public, max-age=31536000, immutable"
  );

  for bad in [
    "/themes/default/assets/..%2Ftheme.toml",
    "/themes/default/assets/..%2F..%2Fdefault%2Ftheme.toml",
    "/themes/default/assets/%2e%2e/theme.toml",
    "/themes/..%2Fdefault/assets/style.css",
    "/themes/default/assets/templates/base.html",
    "/themes/default/assets/absent.css",
    "/themes/inexistant/assets/style.css",
  ] {
    let r = s.get(bad).await;
    assert_ne!(r.status, StatusCode::OK, "{bad}");
    assert!(!r.has("api_version"), "{bad}: the manifest must never leak");
  }
}

#[tokio::test]
async fn host_headers_drive_urls_only_when_public_url_is_not_set() {
  let s = site_with(|c| {
    c.public_url = None;
    c.trust_proxy = true;
  })
  .await;
  let r = s
    .raw(
      Method::GET,
      "/photos/andromede",
      &[
        (header::HOST, "photos.exemple.org"),
        (
          header::HeaderName::from_static("x-forwarded-proto"),
          "https",
        ),
      ],
      None,
    )
    .await;
  assert!(r.has("<link rel=\"canonical\" href=\"https://photos.exemple.org/photos/andromede\">"));
  // Hostile Host header: never injected as is into the page.
  let evil = s
    .raw(
      Method::GET,
      "/photos/andromede",
      &[(header::HOST, "evil.example\"><script>x</script>")],
      None,
    )
    .await;
  assert!(!evil.has("<script>x</script>") && evil.has("http://localhost/photos/andromede"));
}

/// `X-Forwarded-*` only count behind a trusted proxy: otherwise any client could pick the host of the canonical
/// links (and poison a cache in front of the server).
#[tokio::test]
async fn forwarded_headers_are_ignored_without_a_trusted_proxy() {
  let forwarded = [
    (header::HOST, "photos.exemple.org"),
    (
      header::HeaderName::from_static("x-forwarded-proto"),
      "https",
    ),
    (
      header::HeaderName::from_static("x-forwarded-host"),
      "evil.example",
    ),
  ];
  let direct = site_with(|c| c.public_url = None).await;
  let r = direct
    .raw(Method::GET, "/photos/andromede", &forwarded, None)
    .await;
  assert!(r.has("<link rel=\"canonical\" href=\"http://photos.exemple.org/photos/andromede\">"));
  assert!(!r.has("evil.example"));

  let proxied = site_with(|c| {
    c.public_url = None;
    c.trust_proxy = true;
  })
  .await;
  let r = proxied
    .raw(Method::GET, "/photos/andromede", &forwarded, None)
    .await;
  assert!(r.has("<link rel=\"canonical\" href=\"https://evil.example/photos/andromede\">"));
}

/// Development tool: `DUMP_DIR=/tmp/pages cargo test -p api --test integration dump_pages` writes the rendered
/// pages to disk to inspect them (or open them in a browser). Without the variable, does nothing.
#[tokio::test]
async fn dump_pages() {
  let Some(dir) = std::env::var_os("DUMP_DIR") else {
    return;
  };
  let dir = std::path::PathBuf::from(dir);
  std::fs::create_dir_all(&dir).unwrap();
  let s = site().await;
  for (name, uri) in [
    ("home.html", "/"),
    ("photos.html", "/photos"),
    ("photo.html", "/albums/nebuleuses/photos/nebuleuse-orion"),
    ("albums.html", "/albums"),
    ("album.html", "/albums/nebuleuses"),
    ("essays.html", "/essays"),
    ("essay.html", "/essays/photographier-orion"),
    ("page.html", "/a-propos"),
    ("tag.html", "/tags/hiver"),
    ("category.html", "/categories/ciel-profond"),
    ("404.html", "/inexistant"),
    ("sitemap.xml", "/sitemap.xml"),
    ("feed.xml", "/feed.xml"),
  ] {
    std::fs::write(dir.join(name), s.get(uri).await.body).unwrap();
  }
  std::fs::copy(
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../themes/default/assets/style.css"),
    dir.join("style.css"),
  )
  .unwrap();
}

/// Extracts the card (`<li class="card">…</li>`) of an album from a list page.
fn card(html: &str, slug: &str) -> String {
  html
    .split("<li class=\"card\">")
    .find(|c| c.contains(&format!("href=\"/albums/{slug}\"")))
    .unwrap_or_else(|| panic!("card \"{slug}\" not found"))
    .split("</li>")
    .next()
    .unwrap()
    .to_owned()
}

#[tokio::test]
async fn album_and_set_cards_show_a_cover_on_the_public_site() {
  let s = site().await;

  // A set only contains albums: its card uses the cover of a child album (instead of an empty card).
  let root = s.get("/albums").await;
  let set_card = card(&root.body, "astrophotographie");
  assert!(
    set_card.contains("<picture>") && !set_card.contains("card__empty"),
    "the set card must have an image: {set_card}"
  );
  assert!(!s.get("/").await.has("card__empty"));

  // A chosen cover wins over the first photo.
  let galaxies = s.api_id("albums", "galaxies").await;
  let pleiades = s.api_id("photos", "pleiades").await;
  let put = s
    .api(
      Method::PUT,
      &format!("/api/albums/{galaxies}/covers"),
      json!({"photo_ids": [pleiades]}),
    )
    .await;
  assert!(put.status.is_success(), "{}", put.body);
  let list = s.get("/albums/astrophotographie").await;
  assert!(
    card(&list.body, "galaxies").contains("alt=\"Pléiades\""),
    "chosen cover: {}",
    card(&list.body, "galaxies")
  );

  // A chosen but private cover is never shown: back to the first public photo.
  let secret = s.api_id("photos", "essai-flou").await;
  let put = s
    .api(
      Method::PUT,
      &format!("/api/albums/{galaxies}/covers"),
      json!({"photo_ids": [secret]}),
    )
    .await;
  assert!(put.status.is_success(), "{}", put.body);
  let list = s.get("/albums/astrophotographie").await;
  let galaxies_card = card(&list.body, "galaxies");
  assert!(
    galaxies_card.contains("<picture>") && !galaxies_card.contains("Essai flou"),
    "{galaxies_card}"
  );

  // The sharing image of an album page is its cover.
  let page = s.get("/albums/nebuleuses").await;
  assert!(page.has("property=\"og:image\""), "og:image expected");
}

// ---------------------------------------------------------------------------
// Languages (docs/I18N.md, lot 2). Seed: default `fr`, enabled `fr` and `en`.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn multilingual_urls_and_content() {
  let s = site().await;
  let ok = |r: &Resp| assert!(r.status.is_success(), "{} {}", r.status, r.body);
  let orion = s.api_id("photos", "nebuleuse-orion").await;
  let nebulae = s.api_id("albums", "nebuleuses").await;
  let essay = s.api_id("texts", "photographier-orion").await;
  let about = s.api_id("texts", "a-propos").await;
  ok(
    &s.api(
      Method::PUT,
      &format!("/api/photos/{orion}/translations/en"),
      json!({"title": "Orion Nebula"}),
    )
    .await,
  );
  ok(
    &s.api(
      Method::PUT,
      &format!("/api/albums/{nebulae}/translations/en"),
      json!({"title": "Nebulae"}),
    )
    .await,
  );
  ok(
    &s.api(
      Method::POST,
      "/api/texts",
      json!({"title": "Photographing Orion", "locale": "en",
    "source_id": essay, "published": true, "content": "Gear and settings.",
    "published_at": "2024-03-05T09:00:00Z"}),
    )
    .await,
  );
  ok(
    &s.api(
      Method::POST,
      "/api/texts",
      json!({"title": "About", "locale": "en",
    "source_id": about, "published": true, "content": "Amateur."}),
    )
    .await,
  );

  // Home and lists in English: prefixed links, English navigation.
  let home = s.get("/en").await;
  assert_eq!(home.status, StatusCode::OK);
  assert!(home.has("<html lang=\"en\" dir=\"ltr\">"));
  assert!(home.has("href=\"/en/photos\"") && home.has("href=\"/en/about\""));
  assert!(
    !home.has("href=\"/a-propos\""),
    "French page not in the English menu"
  );
  let fr_home = s.get("/").await;
  assert!(fr_home.has("<html lang=\"fr\" dir=\"ltr\">") && fr_home.has("href=\"/a-propos\""));
  assert!(
    fr_home.has(&format!(
      "<a href=\"{BASE}/en\" hreflang=\"en\" lang=\"en\">"
    )),
    "language switcher: other language"
  );
  assert!(
    fr_home.has(&format!(
      "<a href=\"{BASE}/\" hreflang=\"fr\" lang=\"fr\" aria-current=\"true\">"
    )),
    "language switcher: current language"
  );
  // The mobile menu repeats the switcher (and the feed link) below the menu links.
  assert!(
    fr_home.has("<div class=\"mobile-menu__foot\">")
      && fr_home.body.matches("hreflang=\"en\" lang=\"en\"").count() == 2,
    "language switcher in the mobile menu"
  );
  // A photo seen in an album: the switcher keeps the album (both ways); `hreflang` keeps the canonical photo URL.
  let in_album = s.get("/albums/nebuleuses/photos/nebuleuse-orion").await;
  assert!(
    in_album.has(&format!(
      "href=\"{BASE}/en/albums/nebuleuses/photos/nebuleuse-orion\" hreflang=\"en\""
    )),
    "language switcher stays in the album"
  );
  assert!(
    in_album.has(&format!(
      "<link rel=\"alternate\" hreflang=\"en\" href=\"{BASE}/en/photos/nebuleuse-orion\">"
    )),
    "hreflang alternates stay on the canonical URL"
  );
  assert!(
    s.get("/en/albums/nebuleuses/photos/nebuleuse-orion")
      .await
      .has(&format!(
        "href=\"{BASE}/albums/nebuleuses/photos/nebuleuse-orion\" hreflang=\"fr\""
      )),
    "and back to the default language"
  );
  assert!(s.get("/en/albums/nebuleuses").await.has("Nebulae"));
  assert!(
    s.get("/en/albums/astrophotographie").await.has("Nebulae"),
    "child card of the set"
  );

  // Photo: translated fields, canonical and alternates.
  let p = s.get("/en/photos/nebuleuse-orion").await;
  assert_eq!(p.status, StatusCode::OK);
  assert!(p.has("Orion Nebula"));
  assert!(p.has(&format!(
    "<link rel=\"canonical\" href=\"{BASE}/en/photos/nebuleuse-orion\">"
  )));
  assert!(p.has(&format!(
    "hreflang=\"fr\" href=\"{BASE}/photos/nebuleuse-orion\""
  )));
  assert!(p.has(&format!(
    "hreflang=\"x-default\" href=\"{BASE}/photos/nebuleuse-orion\""
  )));
  assert!(
    !s.get("/photos/nebuleuse-orion").await.has("Orion Nebula"),
    "French page untouched"
  );

  // Texts exist only in their own language.
  let e = s.get("/en/essays/photographing-orion").await;
  assert_eq!(e.status, StatusCode::OK);
  assert!(e.has("Gear and settings."));
  assert!(e.has(&format!(
    "hreflang=\"fr\" href=\"{BASE}/essays/photographier-orion\""
  )));
  assert_eq!(
    s.get("/en/essays/photographier-orion").await.status,
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    s.get("/essays/photographing-orion").await.status,
    StatusCode::NOT_FOUND
  );
  assert!(!s.get("/essays").await.has("Photographing Orion"));
  let essays = s.get("/en/essays").await;
  assert!(essays.has("Photographing Orion"));
  // The essay list is a macro of partials/ui.html: its dates follow the page language too.
  assert!(
    essays.has(">March 5, 2024</time>") && !essays.has("mars"),
    "{}",
    essays.body
  );

  // A single URL per language.
  let r = s.get("/fr/photos?page=2").await;
  assert_eq!(
    r.status,
    StatusCode::MOVED_PERMANENTLY,
    "default language: no prefix"
  );
  assert_eq!(r.header(header::LOCATION), "/photos?page=2");
  let r = s.get("/en/").await;
  assert_eq!(r.status, StatusCode::MOVED_PERMANENTLY);
  assert_eq!(r.header(header::LOCATION), "/en");
  let r = s.get("/en/photos/").await;
  assert_eq!(r.status, StatusCode::MOVED_PERMANENTLY);
  assert_eq!(r.header(header::LOCATION), "/en/photos");
  assert_eq!(
    s.get("/de/photos").await.status,
    StatusCode::NOT_FOUND,
    "language not enabled"
  );

  // Renamed slug in English: 301 within the English site.
  let en_essay = s.api_id("texts", "photographing-orion").await;
  ok(
    &s.api(
      Method::PATCH,
      &format!("/api/texts/{en_essay}"),
      json!({"slug": "orion-in-winter"}),
    )
    .await,
  );
  let r = s.get("/en/essays/photographing-orion").await;
  assert_eq!(r.status, StatusCode::MOVED_PERMANENTLY);
  assert_eq!(r.header(header::LOCATION), "/en/essays/orion-in-winter");

  // Sitemap and feeds.
  let map = s.get("/sitemap.xml").await;
  assert!(map.has(&format!("<loc>{BASE}/en/photos/nebuleuse-orion</loc>")));
  assert!(map.has(&format!("<loc>{BASE}/photos/nebuleuse-orion</loc>")));
  assert!(map.has(&format!(
    "hreflang=\"en\" href=\"{BASE}/en/essays/orion-in-winter\""
  )));
  assert!(map.has("xmlns:xhtml="));
  let feed = s.get("/en/feed.xml").await;
  assert!(feed.has(&format!("{BASE}/en/photos/nebuleuse-orion")) && feed.has("Orion Nebula"));
}

/// The bundled catalogs translate the default theme (`docs/GLOSSARY.md`); Arabic and Hebrew pages are right to left, and a
/// regional variant without its own text (`pt-PT`) takes the base language (`pt`).
#[tokio::test]
async fn bundled_languages_and_text_direction() {
  let s = site().await;
  let r = s
    .api(
      Method::PUT,
      "/api/settings/site.languages",
      json!({"value": ["fr", "ar", "he", "ja", "pt-PT"]}),
    )
    .await;
  assert!(r.status.is_success(), "{} {}", r.status, r.body);

  let fr = s.get("/photos").await;
  assert!(fr.has("<html lang=\"fr\" dir=\"ltr\">"), "{}", fr.body);
  let ar = s.get("/ar/photos").await;
  assert_eq!(ar.status, StatusCode::OK);
  assert!(ar.has("<html lang=\"ar\" dir=\"rtl\">") && ar.has("الصور"));
  assert!(
    s.get("/he/photos")
      .await
      .has("<html lang=\"he\" dir=\"rtl\">")
  );
  let ja = s.get("/ja/photos").await;
  assert!(ja.has("<html lang=\"ja\" dir=\"ltr\">") && ja.has("写真"));
  let pt = s.get("/pt-pt/photos").await;
  assert!(pt.has("<html lang=\"pt-PT\" dir=\"ltr\">") && pt.has("Fotos</h1>"));

  // Previous / next photo has its own words (`photo-previous`, `photo-next`), distinct from the pages of a list: in Hebrew
  // "photo" is feminine, "page" masculine.
  let album = s.api_id("albums", "nebuleuses").await;
  let mut ids = vec![];
  for slug in ["andromede", "nebuleuse-orion", "pleiades"] {
    ids.push(s.api_id("photos", slug).await);
  }
  let r = s
    .api(
      Method::PUT,
      &format!("/api/albums/{album}/photos"),
      json!({"photo_ids": ids}),
    )
    .await;
  assert!(r.status.is_success(), "{} {}", r.status, r.body);
  let he = s.get("/he/albums/nebuleuses/photos/nebuleuse-orion").await;
  assert_eq!(he.status, StatusCode::OK);
  assert!(he.has("הקודמת") && he.has("הבאה"), "{}", he.body);
  assert!(!he.has(">הקודם<") && !he.has(">הבא<"));
}

#[tokio::test]
async fn language_segments_never_hide_pages() {
  let s = site().await;
  // A language code that is a section of the site.
  let r = s
    .api(
      Method::PUT,
      "/api/settings/site.languages",
      json!({"value": ["fr", "api"]}),
    )
    .await;
  assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.body);
  // An existing page of the default language.
  let r = s
    .api(
      Method::POST,
      "/api/texts",
      json!({"kind": "page", "title": "Italie", "slug": "it", "published": true}),
    )
    .await;
  assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
  let r = s
    .api(
      Method::PUT,
      "/api/settings/site.languages",
      json!({"value": ["fr", "en", "it"]}),
    )
    .await;
  assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
  // A page cannot take the segment of an enabled language.
  let r = s
    .api(
      Method::POST,
      "/api/texts",
      json!({"kind": "page", "title": "English", "slug": "en"}),
    )
    .await;
  assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
  let r = s
    .api(
      Method::POST,
      "/api/texts",
      json!({"kind": "page", "title": "En"}),
    )
    .await;
  assert_eq!(r.status, StatusCode::CREATED);
  assert_ne!(
    serde_json::from_str::<Value>(&r.body).unwrap()["slug"],
    "en",
    "derived slug avoids it"
  );
}

#[tokio::test]
async fn seo_settings_per_language() {
  let s = site().await;
  let r = s
    .api(Method::PUT, "/api/settings/site.seo", json!({"value": {
      "fr": {"title": "Ciel profond FR", "description": "Astrophotographie", "keywords": "astro, ciel"},
      "en": {"title": "Deep sky", "description": ""}
    }}))
    .await;
  assert_eq!(r.status, StatusCode::OK, "{}", r.body);
  let bad = s
    .api(
      Method::PUT,
      "/api/settings/site.seo",
      json!({"value": {"fr": {"slogan": "x"}}}),
    )
    .await;
  assert_eq!(bad.status, StatusCode::BAD_REQUEST);

  let fr = s.get("/").await;
  assert!(fr.has("<title>Ciel profond FR</title>"), "{}", fr.body);
  assert!(fr.has("<meta name=\"keywords\" content=\"astro, ciel\">"));
  assert!(fr.has("<meta property=\"og:locale\" content=\"fr_FR\">"));
  assert!(fr.has("<meta property=\"og:locale:alternate\" content=\"en_US\">"));

  let en = s.get("/en").await;
  assert!(en.has("<title>Deep sky</title>"));
  assert!(
    en.has("<meta name=\"keywords\" content=\"astro, ciel\">"),
    "falls back to the default language"
  );
  assert!(en.has("<meta property=\"og:locale\" content=\"en_US\">"));
  assert!(s.get("/en/feed.xml").await.has("<title>Deep sky</title>"));
  assert!(
    s.get("/feed.xml")
      .await
      .has("<title>Ciel profond FR</title>")
  );
}

/// Theme catalogs (Fluent) and dates (ICU) follow the page language.
#[tokio::test]
async fn interface_texts_and_dates_follow_the_page_language() {
  let s = site().await;
  let fr = s.get("/photos/nebuleuse-orion").await;
  assert!(
    fr.has(">Aller au contenu<") && fr.has(">Essais</a>"),
    "French catalog"
  );
  assert!(fr.has("14 janvier 2024"), "ICU date in French");
  assert!(
    fr.has(">Français</a>") && fr.has(">English</a>"),
    "switcher with native names"
  );
  let en = s.get("/en/photos/nebuleuse-orion").await;
  assert!(
    en.has(">Skip to content<") && en.has(">Essays</a>") && en.has("In albums"),
    "English catalog"
  );
  assert!(en.has("January 14, 2024"), "ICU date in English");
  // Macros of partials/ui.html (no page context) translate too.
  let paged = s.get("/en/photos?page=1").await;
  assert_eq!(paged.status, StatusCode::OK);
  let r = s
    .api(
      Method::PUT,
      "/api/settings/site.languages",
      json!({"value": ["fr", "en", "de", "hu"]}),
    )
    .await;
  assert_eq!(r.status, StatusCode::OK);
  let de = s.get("/de/photos/nebuleuse-orion").await;
  assert!(de.has(">Zum Inhalt springen<"), "German catalog");
  assert!(de.has("14. Januar 2024") && de.has(">Deutsch</a>"));
  let hu = s.get("/hu/photos/nebuleuse-orion").await;
  assert!(
    hu.has(">Aller au contenu<"),
    "no Hungarian catalog: default language of the site"
  );
  assert!(hu.has("2024. január 14."), "ICU knows Hungarian anyway");
}

/// Titles written by the server itself (lists, 404, feeds, site without a title) come from the theme catalogs, in
/// the page language: never a fixed language.
#[tokio::test]
async fn titles_written_by_the_server_follow_the_page_language() {
  let s = site().await;
  assert!(s.get("/essays").await.has("<title>Essais — "));
  assert!(s.get("/en/essays").await.has("<title>Essays — "));
  assert!(s.get("/albums").await.has("<title>Albums — "));
  assert!(
    s.get("/nothing-here")
      .await
      .has("<title>Page introuvable — ")
  );
  assert!(
    s.get("/en/nothing-here")
      .await
      .has("<title>Page not found — ")
  );
  let feed = s.get("/en/feed/essays.xml").await;
  assert_eq!(feed.status, StatusCode::OK);
  assert!(feed.has(" — essays</title>"), "{}", feed.body);

  // Without any site title: the theme's default one, per language.
  for key in ["site.title", "site.seo"] {
    let r = s
      .raw(
        Method::DELETE,
        &format!("/api/settings/{key}"),
        &[(header::COOKIE, &s.cookie)],
        None,
      )
      .await;
    assert!(
      r.status.is_success() || r.status == StatusCode::NOT_FOUND,
      "{key}: {}",
      r.body
    );
  }
  assert!(s.get("/").await.has("<title>Photographies</title>"));
  assert!(s.get("/en").await.has("<title>Photographs</title>"));
}

/// Photo page: credit (public name of the owner, otherwise the site title), copyright year, license, and the
/// "Protect images" option of the default theme (script asset of the theme).
#[tokio::test]
async fn photo_credit_license_and_image_protection() {
  let s = site().await;
  let orion = s.api_id("photos", "nebuleuse-orion").await;
  let ld = |html: &str| json_ld(html);

  // No public name (seed): the site title; seed license = all rights reserved; capture year 2024.
  let r = s.get("/photos/nebuleuse-orion").await;
  assert!(r.has("© 2024 Ciel profond</span>") && r.has("Tous droits réservés"));
  assert!(!r.has("rel=\"license\""));
  let data = ld(&r.body);
  assert_eq!(data["creator"]["name"], "Ciel profond");
  assert_eq!(data["copyrightNotice"], "© 2024 Ciel profond");
  assert_eq!(data["copyrightYear"], 2024);
  assert!(data["license"].is_null());

  // Public name and e-mail of the owner, Creative Commons license.
  let me = s
    .api(
      Method::PATCH,
      "/api/me",
      json!({"public_first_name": "Ada", "public_last_name": "Lovelace", "public_display": "both",
             "public_email": "ada@example.org"}),
    )
    .await;
  assert_eq!(me.status, StatusCode::OK, "{}", me.body);
  s.api(
    Method::PATCH,
    &format!("/api/photos/{orion}"),
    json!({"license": "n,s"}),
  )
  .await;
  let r = s.get("/photos/nebuleuse-orion").await;
  assert!(r.has("© 2024 <a href=\"mailto:ada@example.org\">Ada Lovelace</a>"));
  assert!(r.has(
    "<a rel=\"license\" href=\"https://creativecommons.org/licenses/by-nc-sa/4.0/\">CC BY-NC-SA 4.0</a>"
  ));
  let data = ld(&r.body);
  assert_eq!(data["creditText"], "Ada Lovelace");
  assert_eq!(
    data["license"],
    "https://creativecommons.org/licenses/by-nc-sa/4.0/"
  );

  // `public_display` = last name only.
  s.api(Method::PATCH, "/api/me", json!({"public_display": "last"}))
    .await;
  assert!(s.get("/photos/nebuleuse-orion").await.has(">Lovelace</a>"));

  // "Protect images": on by default (script of the theme, class on <body>), off through the theme settings.
  let script = "<script src=\"/themes/default/assets/protect.js?v=";
  assert!(r.has(script) && r.has(" protect-images "));
  let js = s.get("/themes/default/assets/protect.js").await;
  assert_eq!(js.status, StatusCode::OK);
  assert!(
    js.header(header::CONTENT_TYPE)
      .starts_with("text/javascript")
  );
  theme_settings::ActiveModel {
    theme: Set("default".into()),
    values: Set(json!({"protect_images": false})),
    ..Default::default()
  }
  .insert(&s.db)
  .await
  .unwrap();
  let off = s.get("/photos/nebuleuse-orion").await;
  assert!(!off.has(script) && !off.has("protect-images"));
}

/// Marks a photo or an album as featured through the API.
async fn feature(s: &Site, resource: &str, slug: &str) {
  let id = s.api_id(resource, slug).await;
  let r = s
    .api(
      Method::PATCH,
      &format!("/api/{resource}/{id}"),
      json!({"featured": true}),
    )
    .await;
  assert_eq!(r.status, StatusCode::OK, "{}", r.body);
}

/// `/featured`: featured albums at any depth and featured photos, never non-public content
/// (private, in the trash, inside a private album), a real 404 when nothing is featured.
#[tokio::test]
async fn featured_page_lists_only_public_featured_content() {
  use sea_orm::{ColumnTrait, EntityTrait, IntoActiveModel, QueryFilter};
  let s = site().await;
  assert_eq!(
    s.get("/featured").await.status,
    StatusCode::NOT_FOUND,
    "nothing featured"
  );
  assert!(!s.get("/sitemap.xml").await.has("/featured</loc>"));

  feature(&s, "albums", "nebuleuses").await; // sub-album of the "astrophotographie" set
  feature(&s, "photos", "andromede").await;
  // Featured last but oldest id: most recently featured comes first (not the newest upload).
  feature(&s, "photos", "nebuleuse-orion").await;
  // Featured but never public: a private photo, a photo in the trash.
  let private = s.photo("secrete", "Secrète", Visibility::Private).await;
  let mut am = private.into_active_model();
  am.featured = Set(true);
  am.update(&s.db).await.unwrap();
  let trashed = photos::Entity::find()
    .filter(photos::Column::Slug.eq("corbeille"))
    .one(&s.db)
    .await
    .unwrap()
    .unwrap();
  let mut am = trashed.into_active_model();
  am.featured = Set(true);
  am.update(&s.db).await.unwrap();
  // A private featured album.
  let galaxies = s.api_id("albums", "galaxies").await;
  s.api(
    Method::PATCH,
    &format!("/api/albums/{galaxies}"),
    json!({"featured": true, "visibility": "private"}),
  )
  .await;

  let page = s.get("/featured").await;
  assert_eq!(page.status, StatusCode::OK);
  assert!(page.has("<h1>À la une</h1>") && page.has("<title>À la une — "));
  assert!(page.has(&format!(
    "<link rel=\"canonical\" href=\"{BASE}/featured\">"
  )));
  assert!(page.has("href=\"/albums/nebuleuses\"") && page.has("href=\"/photos/andromede\""));
  let at = |slug: &str| page.body.find(&format!("href=\"/photos/{slug}\"")).unwrap();
  assert!(
    at("nebuleuse-orion") < at("andromede"),
    "most recently featured first"
  );
  // The manual order (administration) applies on the site.
  let andromede = s.api_id("photos", "andromede").await;
  let orion = s.api_id("photos", "nebuleuse-orion").await;
  let r = s
    .api(
      Method::POST,
      "/api/photos/featured/move",
      json!({"ids": [andromede], "before_id": orion}),
    )
    .await;
  assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.body);
  let moved = s.get("/featured").await;
  let at = |slug: &str| {
    moved
      .body
      .find(&format!("href=\"/photos/{slug}\""))
      .unwrap()
  };
  assert!(at("andromede") < at("nebuleuse-orion"), "manual order");
  for hidden in ["galaxies", "secrete", "corbeille"] {
    assert!(!page.has(hidden), "{hidden} must not be shown");
  }
  assert_eq!(
    s.get("/featured?page=2").await.status,
    StatusCode::NOT_FOUND
  );
  let home = s.get("/").await;
  assert!(
    home.has("À la une</p>") && home.has("<a class=\"arrow-link\" href=\"/featured\">"),
    "home links to the page"
  );
  assert!(
    s.get("/sitemap.xml")
      .await
      .has(&format!("<loc>{BASE}/featured</loc>"))
  );

  // Other languages: prefixed URL and canonical.
  s.api(
    Method::PUT,
    "/api/settings/site.languages",
    json!({"value": ["fr", "en"]}),
  )
  .await;
  let en = s.get("/en/featured").await;
  assert_eq!(en.status, StatusCode::OK);
  assert!(en.has("<h1>Featured</h1>") && en.has(&format!("href=\"{BASE}/en/featured\"")));

  // An album inside a private album disappears with it; the page only keeps the photo.
  let root = s.api_id("albums", "astrophotographie").await;
  s.api(
    Method::PATCH,
    &format!("/api/albums/{root}"),
    json!({"visibility": "private"}),
  )
  .await;
  let page = s.get("/featured").await;
  assert_eq!(page.status, StatusCode::OK);
  assert!(!page.has("nebuleuses") && page.has("href=\"/photos/andromede\""));
}

/// A category's title follows the page language: its page (heading and `<title>`) and the chips of a photo page; without
/// a translation, the default language's title.
#[tokio::test]
async fn category_titles_follow_the_page_language() {
  let s = site().await;
  let cat = s.api_id("categories", "ciel-profond").await;
  let r = s
    .api(
      Method::PUT,
      &format!("/api/categories/{cat}/translations/en"),
      json!({"title": "Deep-sky objects"}),
    )
    .await;
  assert!(r.status.is_success(), "{} {}", r.status, r.body);

  let fr = s.get("/categories/ciel-profond").await;
  assert!(
    fr.has("Objets du ciel profond") && !fr.has("Deep-sky objects"),
    "{}",
    fr.body
  );
  let en = s.get("/en/categories/ciel-profond").await;
  assert!(
    en.has("Deep-sky objects") && !en.has("Objets du ciel profond"),
    "{}",
    en.body
  );
  assert!(en.has("<title>Deep-sky objects"), "the page title too");
  // The photo filed under it (Orion): its chip in each language, same address.
  let en_photo = s.get("/en/photos/nebuleuse-orion").await;
  assert!(en_photo.has("Deep-sky objects"), "chip in English");
  assert!(
    en_photo.has("/en/categories/ciel-profond"),
    "same slug, English prefix"
  );
  assert!(
    s.get("/photos/nebuleuse-orion")
      .await
      .has("Objets du ciel profond")
  );

  // No translation: the default language's title.
  s.api(
    Method::DELETE,
    &format!("/api/categories/{cat}/translations/en"),
    json!(null),
  )
  .await;
  assert!(
    s.get("/en/categories/ciel-profond")
      .await
      .has("Objets du ciel profond")
  );
}

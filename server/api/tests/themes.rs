//! Theme administration API (6d): list, settings, activation.

use std::path::Path;

use api::{config::Config, routes, seed, state::AppState};
use axum::{
  Router,
  body::Body,
  http::{HeaderMap, Method, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use sea_orm::{ActiveModelTrait, EntityTrait};
use serde_json::{Value, json};
use tower::ServiceExt;

struct Resp {
  status: StatusCode,
  #[allow(dead_code)]
  headers: HeaderMap,
  body: String,
}

impl Resp {
  fn json(&self) -> Value {
    serde_json::from_str(&self.body).unwrap_or(Value::Null)
  }
  fn has(&self, s: &str) -> bool {
    self.body.contains(s)
  }
}

struct Site {
  app: Router,
  cookie: String,
  _dir: tempfile::TempDir,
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

fn write(root: &Path, rel: &str, body: &str) {
  let path = root.join(rel);
  std::fs::create_dir_all(path.parent().unwrap()).unwrap();
  std::fs::write(path, body).unwrap();
}

/// Themes folder: `default`, `sombre` (child), `futur` (incompatible contract), `syntaxe` (broken template), and
/// `admin` (administration pages, reserved name) disguised as a theme by a `theme.toml`.
async fn site() -> Site {
  let dir = tempfile::tempdir().unwrap();
  let themes = dir.path().join("themes");
  copy_dir(
    &Path::new(env!("CARGO_MANIFEST_DIR")).join("../themes/default"),
    &themes.join("default"),
  );
  write(
    &themes,
    "sombre/theme.toml",
    "name = \"sombre\"\nversion = \"0.2.0\"\nauthor = \"Moi\"\ndescription = \"Variante sombre\"\napi_version = 1\nparent = \"default\"\n",
  );
  write(
    &themes,
    "sombre/templates/404.html",
    "{% extends 'base.html' %}{% block content %}<p>Perdu dans la nuit</p>{% endblock %}",
  );
  // A child theme can rename a setting of its parent in a language (labels of the administration).
  write(
    &themes,
    "sombre/locales/fr.ftl",
    "setting-layout = Agencement
    .grid = Quadrillage
",
  );
  write(
    &themes,
    "futur/theme.toml",
    "name = \"futur\"\nversion = \"9.0.0\"\napi_version = 2\n",
  );
  write(
    &themes,
    "syntaxe/theme.toml",
    "name = \"syntaxe\"\nversion = \"1.0.0\"\napi_version = 1\nparent = \"default\"\n",
  );
  write(&themes, "syntaxe/templates/casse.html", "{% if %}not jinja");
  write(&themes, "pas-un-theme/readme.txt", "no manifest here");
  copy_dir(
    &Path::new(env!("CARGO_MANIFEST_DIR")).join("../themes/admin"),
    &themes.join("admin"),
  );
  write(
    &themes,
    "admin/theme.toml",
    "name = \"admin\"
version = \"1.0.0\"
api_version = 1
",
  );

  let db = crate::db::migrated().await;
  assert!(seed::run(&db).await.unwrap());
  let mut config = Config::for_tests(dir.path().join("storage"));
  config.themes_dir = themes;
  let mut s = Site {
    app: routes::router(AppState::new(db, config)),
    cookie: String::new(),
    _dir: dir,
  };
  let login = s
    .send(
      Method::POST,
      "/api/sessions",
      None,
      Some(json!({"email": seed::ADMIN_EMAIL, "password": seed::ADMIN_PASSWORD})),
    )
    .await;
  s.cookie = login.headers[header::SET_COOKIE]
    .to_str()
    .unwrap()
    .split(';')
    .next()
    .unwrap()
    .to_owned();
  s
}

impl Site {
  async fn send(&self, method: Method, uri: &str, auth: Option<&str>, body: Option<Value>) -> Resp {
    let mut req = Request::builder().method(method).uri(uri);
    if let Some(a) = auth {
      req = if a.starts_with("Bearer ") {
        req.header(header::AUTHORIZATION, a)
      } else {
        req.header(header::COOKIE, a)
      };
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

  async fn admin(&self, method: Method, uri: &str, body: Option<Value>) -> Resp {
    self
      .send(method, uri, Some(&self.cookie.clone()), body)
      .await
  }

  async fn page(&self, uri: &str) -> Resp {
    self.send(Method::GET, uri, None, None).await
  }
}

#[tokio::test]
async fn list_shows_every_theme_with_its_state() {
  let s = site().await;
  let r = s.admin(Method::GET, "/api/themes", None).await;
  assert_eq!(r.status, StatusCode::OK);
  let list = r.json();
  let names: Vec<&str> = list
    .as_array()
    .unwrap()
    .iter()
    .map(|t| t["name"].as_str().unwrap())
    .collect();
  assert_eq!(
    names,
    ["default", "futur", "sombre", "syntaxe"],
    "a folder without a manifest is not a theme; `admin` is reserved"
  );
  let by = |n: &str| {
    list
      .as_array()
      .unwrap()
      .iter()
      .find(|t| t["name"] == n)
      .unwrap()
      .clone()
  };

  let default = by("default");
  assert_eq!(
    (
      default["active"].clone(),
      default["valid"].clone(),
      default["version"].clone()
    ),
    (json!(true), json!(true), json!("1.1.0"))
  );
  let sombre = by("sombre");
  assert_eq!(
    (
      sombre["parent"].as_str(),
      sombre["author"].as_str(),
      sombre["active"].clone()
    ),
    (Some("default"), Some("Moi"), json!(false))
  );
  // An unusable theme is listed with the reason, never silently ignored.
  let futur = by("futur");
  assert_eq!(futur["valid"], false);
  assert!(
    futur["error"].as_str().unwrap().contains("api_version 2"),
    "{futur}"
  );
  assert!(futur["version"].is_null());
  // The list only reads manifests: the template error only shows up at activation.
  assert_eq!(by("syntaxe")["valid"], true);
}

#[tokio::test]
async fn detail_exposes_schema_and_effective_values() {
  let s = site().await;
  let d = s
    .admin(Method::GET, "/api/themes/default", None)
    .await
    .json();
  assert_eq!(d["name"], "default");
  let fields = d["schema"]["fields"].as_array().unwrap();
  assert_eq!(fields.len(), 10);
  // Title, logo or both in the header (`site/logo.rs`): the logo as soon as one is uploaded (the title until then).
  let brand = fields.iter().find(|f| f["key"] == "header_brand").unwrap();
  assert_eq!(brand["options"], json!(["title", "logo", "logo_title"]));
  assert_eq!(d["values"]["header_brand"], "logo");
  let layout = fields.iter().find(|f| f["key"] == "layout").unwrap();
  assert_eq!(
    (layout["type"].as_str(), layout["default"].as_str()),
    (Some("select"), Some("masonry"))
  );
  // The accent color of the default theme lives in its CSS, not in its settings.
  assert!(fields.iter().all(|f| f["key"] != "accent_color"));
  assert_eq!(d["values"]["layout"], "masonry");
  assert_eq!(d["values"]["photos_per_page"], 24);
  assert!(d["stored"].is_null(), "settings never changed");
  // A child theme without its own schema inherits its parent's.
  assert_eq!(
    s.admin(Method::GET, "/api/themes/sombre", None)
      .await
      .json()["schema"]["fields"]
      .as_array()
      .unwrap()
      .len(),
    10
  );
  // Missing: 404. Unusable: 422 with the reason.
  assert_eq!(
    s.admin(Method::GET, "/api/themes/inexistant", None)
      .await
      .status,
    StatusCode::NOT_FOUND
  );
  let bad = s.admin(Method::GET, "/api/themes/futur", None).await;
  assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);
  assert!(bad.has("api_version"));
}

#[tokio::test]
async fn settings_are_validated_stored_and_applied_to_the_site() {
  let s = site().await;
  let home = s.page("/").await;
  // No accent setting in the default theme: no inline `<style>` (the CSS sets `--accent`).
  assert!(home.has("grid--masonry") && !home.has("--accent:"));

  let ok = s
    .admin(
      Method::PUT,
      "/api/themes/default/settings",
      Some(json!({"values": {"show_exif": false, "layout": "grid", "photos_per_page": 12}})),
    )
    .await;
  assert_eq!(ok.status, StatusCode::OK, "{}", ok.body);
  let d = ok.json();
  assert_eq!(
    (
      d["values"]["show_exif"].as_bool(),
      d["values"]["layout"].as_str(),
      d["values"]["photos_per_page"].as_i64()
    ),
    (Some(false), Some("grid"), Some(12))
  );
  assert_eq!(
    d["stored"],
    json!({"show_exif": false, "layout": "grid", "photos_per_page": 12})
  );
  let home = s.page("/").await;
  assert!(home.has("grid--grid") && !home.has("grid--masonry"));

  // Full replacement: a missing key gets its default value back.
  let replaced = s
    .admin(
      Method::PUT,
      "/api/themes/default/settings",
      Some(json!({"values": {"photos_per_page": 30}})),
    )
    .await
    .json();
  assert_eq!(
    (
      replaced["values"]["photos_per_page"].as_i64(),
      replaced["values"]["layout"].as_str()
    ),
    (Some(30), Some("masonry"))
  );

  // Rejected values: all errors at once, and nothing is saved.
  let bad = s
        .admin(Method::PUT, "/api/themes/default/settings", Some(json!({"values": {"show_exif": "yes;} body{display:none}", "photos_per_page": 5000, "layout": "mosaic", "inconnu": true}})))
        .await;
  assert_eq!(bad.status, StatusCode::BAD_REQUEST);
  for expected in [
    "show_exif",
    "true or false",
    "photos_per_page",
    "between 6 and 100",
    "layout",
    "masonry, grid",
    "inconnu",
    "unknown setting",
  ] {
    assert!(
      bad.has(expected),
      "message without \"{expected}\": {}",
      bad.body
    );
  }
  assert_eq!(
    s.admin(Method::GET, "/api/themes/default", None)
      .await
      .json()["stored"],
    json!({"photos_per_page": 30}),
    "unchanged"
  );
  assert!(!s.page("/").await.has("display:none"));
  // Invalid bodies.
  for body in [json!({"values": [1, 2]}), json!({"values": "x"}), json!({})] {
    assert_eq!(
      s.admin(
        Method::PUT,
        "/api/themes/default/settings",
        Some(body.clone())
      )
      .await
      .status,
      StatusCode::BAD_REQUEST,
      "{body}"
    );
  }
  // An empty set is valid: back to the default values.
  let empty = s
    .admin(
      Method::PUT,
      "/api/themes/default/settings",
      Some(json!({"values": {}})),
    )
    .await
    .json();
  assert_eq!(empty["values"]["photos_per_page"], 24);

  // Reset (idempotent); missing theme: 404.
  s.admin(
    Method::PUT,
    "/api/themes/default/settings",
    Some(json!({"values": {"layout": "grid"}})),
  )
  .await;
  assert_eq!(
    s.admin(Method::DELETE, "/api/themes/default/settings", None)
      .await
      .status,
    StatusCode::NO_CONTENT
  );
  assert_eq!(
    s.admin(Method::DELETE, "/api/themes/default/settings", None)
      .await
      .status,
    StatusCode::NO_CONTENT
  );
  assert!(
    s.admin(Method::GET, "/api/themes/default", None)
      .await
      .json()["stored"]
      .is_null()
  );
  assert_eq!(
    s.admin(Method::DELETE, "/api/themes/inexistant/settings", None)
      .await
      .status,
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    s.admin(
      Method::PUT,
      "/api/themes/inexistant/settings",
      Some(json!({"values": {}}))
    )
    .await
    .status,
    StatusCode::NOT_FOUND
  );
}

#[tokio::test]
async fn settings_belong_to_their_own_theme() {
  let s = site().await;
  s.admin(
    Method::PUT,
    "/api/themes/sombre/settings",
    Some(json!({"values": {"photos_per_page": 48}})),
  )
  .await;
  assert_eq!(
    s.admin(Method::GET, "/api/themes/sombre", None)
      .await
      .json()["values"]["photos_per_page"],
    48
  );
  assert_eq!(
    s.admin(Method::GET, "/api/themes/default", None)
      .await
      .json()["values"]["photos_per_page"],
    24,
    "the parent is not touched"
  );
}

/// The labels of the settings follow the administration's language (`?lang=`), from the theme catalogs (the child
/// first, then its parents), with English as the fallback; the PUT and the activation answer in the same language.
#[tokio::test]
async fn setting_labels_follow_the_requested_language() {
  let s = site().await;
  let field = |body: &Value, key: &str| -> Value {
    body["schema"]["fields"]
      .as_array()
      .unwrap()
      .iter()
      .find(|f| f["key"] == key)
      .unwrap()
      .clone()
  };

  let fr = s
    .admin(Method::GET, "/api/themes/default?lang=fr", None)
    .await
    .json();
  assert_eq!(field(&fr, "layout")["label"], "Disposition de la grille");
  assert_eq!(
    field(&fr, "layout")["option_labels"],
    json!({"masonry": "Mosaïque", "grid": "Grille"})
  );
  assert_eq!(
    field(&fr, "show_exif")["label"],
    "Afficher les données EXIF"
  );
  assert!(field(&fr, "show_exif").get("option_labels").is_none());

  for url in [
    "/api/themes/default",
    "/api/themes/default?lang=",
    "/api/themes/default?lang=not%20a%20code",
    "/api/themes/default?lang=xx",
  ] {
    let en = s.admin(Method::GET, url, None).await.json();
    assert_eq!(field(&en, "layout")["label"], "Grid layout", "{url}");
    assert_eq!(
      field(&en, "layout")["option_labels"]["masonry"],
      "Masonry",
      "{url}"
    );
  }
  let pt_pt = s
    .admin(Method::GET, "/api/themes/default?lang=pt-PT", None)
    .await
    .json();
  assert_eq!(field(&pt_pt, "layout")["option_labels"]["grid"], "Grelha");
  assert_eq!(
    field(&pt_pt, "photos_per_page")["label"],
    "Fotos por página",
    "base language"
  );

  let child = s
    .admin(Method::GET, "/api/themes/sombre?lang=fr-CA", None)
    .await
    .json();
  assert_eq!(field(&child, "layout")["label"], "Agencement");
  assert_eq!(
    field(&child, "layout")["option_labels"],
    json!({"masonry": "Mosaïque", "grid": "Quadrillage"})
  );
  assert_eq!(
    field(&child, "photos_per_page")["label"],
    "Photos par page",
    "from the parent"
  );

  let put = s
    .admin(
      Method::PUT,
      "/api/themes/sombre/settings?lang=de",
      Some(json!({"values": {"layout": "grid"}})),
    )
    .await
    .json();
  assert_eq!(field(&put, "layout")["option_labels"]["grid"], "Raster");
  let activated = s
    .admin(Method::POST, "/api/themes/sombre/activate?lang=fr", None)
    .await
    .json();
  assert_eq!(field(&activated, "layout")["label"], "Agencement");
}

#[tokio::test]
async fn activation_checks_the_theme_completely_first() {
  let s = site().await;
  assert!(!s.page("/inexistant").await.has("Perdu dans la nuit"));

  let ok = s
    .admin(Method::POST, "/api/themes/sombre/activate", None)
    .await;
  assert_eq!(ok.status, StatusCode::OK, "{}", ok.body);
  assert_eq!(ok.json()["active"], true);
  let nf = s.page("/inexistant").await;
  assert_eq!(nf.status, StatusCode::NOT_FOUND);
  assert!(
    nf.has("Perdu dans la nuit"),
    "the site now uses the child theme"
  );
  let list = s.admin(Method::GET, "/api/themes", None).await.json();
  let active: Vec<&str> = list
    .as_array()
    .unwrap()
    .iter()
    .filter(|t| t["active"] == true)
    .map(|t| t["name"].as_str().unwrap())
    .collect();
  assert_eq!(active, ["sombre"]);
  let setting = s
    .admin(Method::GET, "/api/settings/site.theme", None)
    .await
    .json();
  assert_eq!(setting["value"], "sombre");

  // Unusable themes: rejected with the reason, and the active theme does not change.
  let futur = s
    .admin(Method::POST, "/api/themes/futur/activate", None)
    .await;
  assert_eq!(futur.status, StatusCode::UNPROCESSABLE_ENTITY);
  assert!(futur.has("api_version"));
  let broken = s
    .admin(Method::POST, "/api/themes/syntaxe/activate", None)
    .await;
  assert_eq!(broken.status, StatusCode::UNPROCESSABLE_ENTITY);
  assert!(
    broken.has("casse.html"),
    "the message designates the faulty file: {}",
    broken.body
  );
  assert_eq!(
    s.admin(Method::POST, "/api/themes/inexistant/activate", None)
      .await
      .status,
    StatusCode::NOT_FOUND
  );
  for odd in ["..%2Fdefault", "%2e%2e", "defa%00ult"] {
    assert!(
      !s.admin(Method::POST, &format!("/api/themes/{odd}/activate"), None)
        .await
        .status
        .is_success(),
      "{odd}"
    );
  }
  assert_eq!(
    s.admin(Method::GET, "/api/settings/site.theme", None)
      .await
      .json()["value"],
    "sombre"
  );
  assert!(s.page("/inexistant").await.has("Perdu dans la nuit"));

  // Back to the default theme.
  assert_eq!(
    s.admin(Method::POST, "/api/themes/default/activate", None)
      .await
      .status,
    StatusCode::OK
  );
  assert!(!s.page("/inexistant").await.has("Perdu dans la nuit"));
}

#[tokio::test]
async fn theme_administration_requires_authentication_and_write_scope() {
  let s = site().await;
  for (method, uri) in [
    (Method::GET, "/api/themes"),
    (Method::GET, "/api/themes/default"),
  ] {
    assert_eq!(
      s.send(method, uri, None, None).await.status,
      StatusCode::UNAUTHORIZED
    );
  }
  for (method, uri, body) in [
    (
      Method::PUT,
      "/api/themes/default/settings",
      Some(json!({"values": {}})),
    ),
    (Method::DELETE, "/api/themes/default/settings", None),
    (Method::POST, "/api/themes/default/activate", None),
  ] {
    assert_eq!(
      s.send(method, uri, None, body).await.status,
      StatusCode::UNAUTHORIZED
    );
  }
  // A read token sees the themes but cannot change anything.
  let token = s
    .admin(
      Method::POST,
      "/api/tokens",
      Some(json!({"name": "lecture", "scope": "read"})),
    )
    .await
    .json()["token"]
    .as_str()
    .unwrap()
    .to_owned();
  let bearer = format!("Bearer {token}");
  assert_eq!(
    s.send(Method::GET, "/api/themes", Some(&bearer), None)
      .await
      .status,
    StatusCode::OK
  );
  assert_eq!(
    s.send(
      Method::PUT,
      "/api/themes/default/settings",
      Some(&bearer),
      Some(json!({"values": {}}))
    )
    .await
    .status,
    StatusCode::FORBIDDEN
  );
  assert_eq!(
    s.send(
      Method::POST,
      "/api/themes/sombre/activate",
      Some(&bearer),
      None
    )
    .await
    .status,
    StatusCode::FORBIDDEN
  );
  assert_eq!(
    s.send(
      Method::DELETE,
      "/api/themes/default/settings",
      Some(&bearer),
      None
    )
    .await
    .status,
    StatusCode::FORBIDDEN
  );
}

#[tokio::test]
async fn the_admin_pages_folder_is_never_a_site_theme() {
  let s = site().await;
  // Even with a manifest, `admin` cannot be activated, neither through the API nor through the setting, and its files are not
  // served like a theme's: only under /admin/assets.
  assert!(
    !s.admin(Method::POST, "/api/themes/admin/activate", None)
      .await
      .status
      .is_success()
  );
  s.admin(
    Method::PUT,
    "/api/settings/site.theme",
    Some(json!({"value": "admin"})),
  )
  .await;
  let home = s.page("/").await;
  assert_eq!(home.status, StatusCode::OK);
  assert!(
    home.has("/themes/default/assets/style.css?v="),
    "fallback to default"
  );
  assert_eq!(
    s.page("/themes/admin/assets/style.css").await.status,
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    s.page("/admin/assets/style.css").await.status,
    StatusCode::OK
  );
  assert_eq!(
    s.page("/admin/assets/../templates/login.html").await.status,
    StatusCode::NOT_FOUND
  );
}

// ---------------------------------------------------------------------------
// Rendering budget (THEME_FUEL, MAX_PAGE_BYTES): a theme cannot hang the server nor fill its memory
// ---------------------------------------------------------------------------

/// Site whose active theme is `active` (written with `files`, child of `default`), with a rendering budget of `fuel`.
async fn budget_site(
  active: &str,
  files: &[(&str, &str)],
  fuel: u64,
) -> (Router, tempfile::TempDir) {
  let dir = tempfile::tempdir().unwrap();
  let themes = dir.path().join("themes");
  copy_dir(
    &Path::new(env!("CARGO_MANIFEST_DIR")).join("../themes/default"),
    &themes.join("default"),
  );
  copy_dir(
    &Path::new(env!("CARGO_MANIFEST_DIR")).join("../themes/admin"),
    &themes.join("admin"),
  );
  if active != "default" {
    write(
      &themes,
      &format!("{active}/theme.toml"),
      &format!("name = \"{active}\"\nversion = \"1.0.0\"\napi_version = 1\nparent = \"default\"\n"),
    );
  }
  for (rel, body) in files {
    write(&themes, &format!("{active}/{rel}"), body);
  }
  let db = crate::db::migrated().await;
  assert!(seed::run(&db).await.unwrap());
  // The seed already chooses a theme: replace it.
  entity::settings::Entity::delete_by_id("site.theme")
    .exec(&db)
    .await
    .unwrap();
  entity::settings::ActiveModel {
    key: sea_orm::Set("site.theme".into()),
    value: sea_orm::Set(json!(active)),
    ..Default::default()
  }
  .insert(&db)
  .await
  .unwrap();
  let mut config = Config::for_tests(dir.path().join("storage"));
  config.themes_dir = themes;
  config.theme_fuel = fuel;
  (routes::router(AppState::new(db, config)), dir)
}

async fn status_of(app: &Router, uri: &str) -> StatusCode {
  app
    .clone()
    .oneshot(Request::get(uri).body(Body::empty()).unwrap())
    .await
    .unwrap()
    .status()
}

#[tokio::test]
async fn a_runaway_template_is_stopped_by_the_fuel_budget() {
  // 10^8 iterations without a budget: minutes of CPU on the request thread.
  let (app, _dir) = budget_site(
    "boucle",
    &[(
      "templates/home.html",
      "{% for i in range(10000) %}{% for j in range(10000) %}x{% endfor %}{% endfor %}",
    )],
    api::theme::DEFAULT_FUEL,
  )
  .await;
  let start = std::time::Instant::now();
  assert_eq!(
    status_of(&app, "/").await,
    StatusCode::INTERNAL_SERVER_ERROR
  );
  assert!(
    start.elapsed() < std::time::Duration::from_secs(10),
    "stopped quickly: {:?}",
    start.elapsed()
  );
  // The other pages of the theme still work.
  assert_eq!(status_of(&app, "/photos").await, StatusCode::OK);
}

#[tokio::test]
async fn a_template_cannot_produce_a_giant_page() {
  // 9 MB in a single expression: cheap in fuel, stopped by the output cap (8 MB).
  let (app, _dir) = budget_site(
    "geant",
    &[("templates/home.html", "{{ 'x' * 9000000 }}")],
    api::theme::DEFAULT_FUEL,
  )
  .await;
  assert_eq!(
    status_of(&app, "/").await,
    StatusCode::INTERNAL_SERVER_ERROR
  );
  assert_eq!(status_of(&app, "/photos").await, StatusCode::OK);
}

#[tokio::test]
async fn the_default_theme_renders_within_a_tenth_of_the_budget() {
  // Headroom: every public page of the default theme renders with 10 times less fuel than the default budget.
  let (app, _dir) = budget_site("default", &[], api::theme::DEFAULT_FUEL / 10).await;
  for uri in [
    "/",
    "/en",
    "/photos",
    "/photos/nebuleuse-orion",
    "/albums",
    "/albums/astrophotographie",
    "/albums/nebuleuses",
    "/essays",
    "/essays/photographier-orion",
    "/a-propos",
    "/sitemap.xml",
    "/feed.xml",
  ] {
    let status = status_of(&app, uri).await;
    assert!(
      status == StatusCode::OK || status == StatusCode::MOVED_PERMANENTLY,
      "{uri}: {status}"
    );
  }
  assert_eq!(status_of(&app, "/inexistant").await, StatusCode::NOT_FOUND);
}

/// Translatable text settings (`docs/I18N.md`, "Theme settings"): the value is the default language's text, the
/// translations override it in the other languages, a language without its own text shows the default one.
#[tokio::test]
async fn translatable_text_settings_follow_the_page_language() {
  let s = site().await;
  for (key, value) in [
    ("site.language", json!("fr")),
    ("site.languages", json!(["fr", "en", "de"])),
  ] {
    let r = s
      .admin(
        Method::PUT,
        &format!("/api/settings/{key}"),
        Some(json!({ "value": value })),
      )
      .await;
    assert!(r.status.is_success(), "{key}: {}", r.body);
  }
  let schema = s
    .admin(Method::GET, "/api/themes/default", None)
    .await
    .json();
  let tagline = schema["schema"]["fields"]
    .as_array()
    .unwrap()
    .iter()
    .find(|f| f["key"] == "tagline")
    .unwrap()
    .clone();
  assert_eq!(tagline["translatable"], true);

  let ok = s
    .admin(
      Method::PUT,
      "/api/themes/default/settings",
      Some(json!({
        "values": {"tagline": "Photographies du ciel profond", "layout": "grid"},
        "translations": {"en": {"tagline": "Deep sky photographs"}, "de": {"tagline": " "}}
      })),
    )
    .await;
  assert_eq!(ok.status, StatusCode::OK, "{}", ok.body);
  assert_eq!(
    ok.json()["translations"],
    json!({"en": {"tagline": "Deep sky photographs"}}),
    "an empty text is dropped"
  );
  assert_eq!(
    ok.json()["values"]["tagline"],
    "Photographies du ciel profond"
  );

  let fr = s.page("/").await;
  assert!(fr.has("Photographies du ciel profond") && !fr.has("Deep sky photographs"));
  let en = s.page("/en").await;
  assert!(
    en.has("Deep sky photographs") && !en.has("Photographies du ciel profond"),
    "{}",
    en.body
  );
  assert!(
    s.page("/de").await.has("Photographies du ciel profond"),
    "no German text: the default language's"
  );

  // Without `translations`, the stored ones are kept.
  let kept = s
    .admin(
      Method::PUT,
      "/api/themes/default/settings",
      Some(json!({"values": {"tagline": "Ciel profond"}})),
    )
    .await
    .json();
  assert_eq!(
    kept["translations"],
    json!({"en": {"tagline": "Deep sky photographs"}})
  );

  // Rejected: all errors at once, nothing saved (values included).
  let bad = s
    .admin(
      Method::PUT,
      "/api/themes/default/settings",
      Some(json!({
        "values": {"tagline": "Changé"},
        "translations": {"it": {"tagline": "Cielo"}, "fr": {"tagline": "Ciel"}, "en": {"layout": "grid"}}
      })),
    )
    .await;
  assert_eq!(bad.status, StatusCode::BAD_REQUEST);
  for expected in [
    "\"it\": not an enabled language",
    "\"fr\": the default language",
    "\"en.layout\": this setting is not translatable",
  ] {
    let message = bad.json()["error"]["message"]
      .as_str()
      .unwrap_or_default()
      .to_owned();
    assert!(
      message.contains(expected),
      "message without {expected}: {message}"
    );
  }
  let after = s
    .admin(Method::GET, "/api/themes/default", None)
    .await
    .json();
  assert_eq!(after["stored"]["tagline"], "Ciel profond", "unchanged");

  // A language no longer enabled keeps its texts across saves (not shown, back when it is enabled again).
  s.admin(
    Method::PUT,
    "/api/settings/site.languages",
    Some(json!({"value": ["fr", "de"]})),
  )
  .await;
  let saved = s
    .admin(
      Method::PUT,
      "/api/themes/default/settings",
      Some(json!({"values": {"tagline": "Ciel profond"}, "translations": {"de": {"tagline": "Tiefer Himmel"}}})),
    )
    .await;
  assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);
  assert_eq!(
    saved.json()["translations"],
    json!({"en": {"tagline": "Deep sky photographs"}, "de": {"tagline": "Tiefer Himmel"}})
  );
  s.admin(
    Method::PUT,
    "/api/settings/site.languages",
    Some(json!({"value": ["fr", "en", "de"]})),
  )
  .await;
  assert!(s.page("/en").await.has("Deep sky photographs"));

  // An empty object removes every translation of the enabled languages; a reset removes them all.
  let cleared = s
    .admin(
      Method::PUT,
      "/api/themes/default/settings",
      Some(json!({"values": {"tagline": "Ciel profond"}, "translations": {}})),
    )
    .await
    .json();
  assert!(cleared["translations"].is_null());
  assert!(s.page("/en").await.has("Ciel profond"));
  s.admin(
    Method::PUT,
    "/api/themes/default/settings",
    Some(json!({"values": {}, "translations": {"en": {"tagline": "Sky"}}})),
  )
  .await;
  s.admin(Method::DELETE, "/api/themes/default/settings", None)
    .await;
  assert!(
    s.admin(Method::GET, "/api/themes/default", None)
      .await
      .json()["translations"]
      .is_null()
  );
}

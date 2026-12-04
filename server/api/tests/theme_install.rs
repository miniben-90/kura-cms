//! Installing a theme from a zip (`theme/install.rs`, docs/THEMES.md "Installing a theme"): upload and report, install,
//! activation, update, assets (SVG sandboxed), removal; refusals and permissions.

use std::io::{Cursor, Write};

use api::{auth::service, config::Config, routes, state::AppState};
use axum::{
  Router,
  body::Body,
  http::{HeaderMap, Method, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;
use zip::{ZipWriter, write::SimpleFileOptions};

const EMAIL: &str = "admin@example.com";
const PASSWORD: &str = "a-strong-password";
const BOUNDARY: &str = "----kuraCmsThemeBoundary";

struct App {
  app: Router,
  installed: Option<tempfile::TempDir>,
  _storage: tempfile::TempDir,
  cookie: String,
}

impl App {
  /// `installable`: with a themes folder of its own (the bundled themes copied into it, as in the Docker image).
  async fn new(installable: bool) -> Self {
    Self::with(installable, |_| {}).await
  }

  async fn with(installable: bool, tweak: impl FnOnce(&mut Config)) -> Self {
    let db = crate::db::migrated().await;
    service::create_user(&db, EMAIL, PASSWORD).await.unwrap();
    let storage = tempfile::tempdir().unwrap();
    let installed = installable.then(|| tempfile::tempdir().unwrap());
    let mut config = Config::for_tests(storage.path().to_path_buf());
    if let Some(dir) = &installed {
      let bundled = config.themes_dir.clone();
      api::theme::install::sync_bundled(&bundled, dir.path()).unwrap();
      config.themes_dir = dir.path().to_path_buf();
      config.bundled_themes_dir = Some(bundled);
      config.theme_install = true;
    }
    tweak(&mut config);
    let mut a = Self {
      app: routes::router(AppState::new(db, config)),
      installed,
      _storage: storage,
      cookie: String::new(),
    };
    let (st, headers, _) = a
      .send(
        Method::POST,
        "/api/sessions",
        Some(""),
        Some("application/json"),
        json!({"email": EMAIL, "password": PASSWORD})
          .to_string()
          .into_bytes(),
      )
      .await;
    assert_eq!(st, StatusCode::OK);
    let set = headers.get(header::SET_COOKIE).unwrap().to_str().unwrap();
    a.cookie = set.split(';').next().unwrap().to_owned();
    a
  }

  /// `who`: `None` the session, `Some("")` anonymous, otherwise a bearer token.
  async fn send(
    &self,
    method: Method,
    uri: &str,
    who: Option<&str>,
    content_type: Option<&str>,
    body: Vec<u8>,
  ) -> (StatusCode, HeaderMap, Vec<u8>) {
    let mut req = Request::builder().method(method).uri(uri);
    match who {
      None => req = req.header(header::COOKIE, &self.cookie),
      Some("") => {}
      Some(token) => req = req.header(header::AUTHORIZATION, format!("Bearer {token}")),
    }
    if let Some(ct) = content_type {
      req = req.header(header::CONTENT_TYPE, ct);
    }
    let res = self
      .app
      .clone()
      .oneshot(req.body(Body::from(body)).unwrap())
      .await
      .unwrap();
    let (status, headers) = (res.status(), res.headers().clone());
    let bytes = res.into_body().collect().await.unwrap().to_bytes().to_vec();
    (status, headers, bytes)
  }

  async fn json(&self, method: Method, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    self.json_as(None, method, uri, body).await
  }

  async fn json_as(
    &self,
    who: Option<&str>,
    method: Method,
    uri: &str,
    body: Option<Value>,
  ) -> (StatusCode, Value) {
    let ct = body.as_ref().map(|_| "application/json");
    let (st, _, bytes) = self
      .send(
        method,
        uri,
        who,
        ct,
        body.map(|b| b.to_string().into_bytes()).unwrap_or_default(),
      )
      .await;
    (st, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
  }

  async fn upload_as(&self, who: Option<&str>, zip: &[u8]) -> (StatusCode, Value) {
    let mut body = format!(
      "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"theme.zip\"\r\nContent-Type: application/zip\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(zip);
    body.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());
    let ct = format!("multipart/form-data; boundary={BOUNDARY}");
    let (st, _, bytes) = self
      .send(Method::POST, "/api/themes/uploads", who, Some(&ct), body)
      .await;
    (st, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
  }

  async fn upload(&self, zip: &[u8]) -> (StatusCode, Value) {
    self.upload_as(None, zip).await
  }

  /// Uploads then installs; returns the report.
  async fn install(&self, zip: &[u8]) -> Value {
    let (st, report) = self.upload(zip).await;
    assert_eq!(st, StatusCode::OK, "{report}");
    let token = report["token"].as_str().unwrap();
    let (st, body) = self
      .json(
        Method::POST,
        &format!("/api/themes/uploads/{token}/install"),
        None,
      )
      .await;
    assert_eq!(st, StatusCode::OK, "{body}");
    report
  }

  async fn page(&self, uri: &str) -> (StatusCode, HeaderMap, String) {
    let (st, headers, body) = self.send(Method::GET, uri, Some(""), None, vec![]).await;
    (st, headers, String::from_utf8_lossy(&body).into_owned())
  }

  async fn theme_names(&self) -> Vec<(String, String)> {
    let (_, list) = self.json(Method::GET, "/api/themes", None).await;
    list
      .as_array()
      .unwrap()
      .iter()
      .map(|t| {
        (
          t["name"].as_str().unwrap().to_owned(),
          t["origin"].as_str().unwrap().to_owned(),
        )
      })
      .collect()
  }
}

fn zip(entries: &[(&str, &str)]) -> Vec<u8> {
  let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
  for (name, body) in entries {
    zip.start_file(*name, SimpleFileOptions::default()).unwrap();
    zip.write_all(body.as_bytes()).unwrap();
  }
  zip.finish().unwrap().into_inner()
}

/// A child theme of `default` overriding the 404 page with `marker`.
fn sepia(version: &str, marker: &str) -> Vec<u8> {
  let manifest = format!(
    "name = \"sepia\"\nversion = \"{version}\"\nauthor = \"Moi\"\ndescription = \"Tons chauds\"\napi_version = 1\nparent = \"default\"\n"
  );
  let page =
    format!("{{% extends 'base.html' %}}{{% block content %}}<p>{marker}</p>{{% endblock %}}");
  zip(&[
    ("sepia-main/theme.toml", &manifest),
    ("sepia-main/templates/404.html", &page),
    (
      "sepia-main/assets/app.js",
      "document.documentElement.dataset.sepia = '1';",
    ),
    (
      "sepia-main/assets/mark.svg",
      "<svg xmlns='http://www.w3.org/2000/svg'><script>alert(1)</script></svg>",
    ),
    ("sepia-main/locales/fr.ftl", "photos = Clichés\n"),
    ("sepia-main/README.md", "# Sepia"),
  ])
}

#[tokio::test]
async fn upload_report_install_activate_update_and_remove() {
  let a = App::new(true).await;
  let (_, info) = a.json(Method::GET, "/api/themes/installation", None).await;
  assert_eq!(info["enabled"], true);
  assert_eq!(info["max_archive_bytes"], 20 * 1024 * 1024);

  // 1. The report, before anything is installed.
  let (st, report) = a.upload(&sepia("1.0.0", "Perdu dans le sépia")).await;
  assert_eq!(st, StatusCode::OK, "{report}");
  assert_eq!(report["manifest"]["name"], "sepia");
  assert_eq!(report["manifest"]["parent"], "default");
  assert_eq!(report["files"], 6);
  assert_eq!(report["scripts"], json!(["app.js"]));
  assert_eq!(report["templates"], json!(["404.html"]));
  assert_eq!(report["languages"], json!(["fr"]));
  assert!(report["replaces"].is_null());
  assert!(
    !a.theme_names().await.iter().any(|(n, _)| n == "sepia"),
    "not installed yet"
  );

  // 2. Installed, listed as installed (default stays a system theme), not active.
  let token = report["token"].as_str().unwrap();
  let (st, installed) = a
    .json(
      Method::POST,
      &format!("/api/themes/uploads/{token}/install"),
      None,
    )
    .await;
  assert_eq!(st, StatusCode::OK, "{installed}");
  assert_eq!(
    (
      installed["name"].clone(),
      installed["origin"].clone(),
      installed["active"].clone()
    ),
    (json!("sepia"), json!("installed"), json!(false))
  );
  let names = a.theme_names().await;
  assert!(
    names.contains(&("sepia".into(), "installed".into())),
    "{names:?}"
  );
  assert!(
    names.contains(&("default".into(), "system".into())),
    "{names:?}"
  );
  assert!(
    a.installed
      .as_ref()
      .unwrap()
      .path()
      .join("sepia/templates/404.html")
      .is_file()
  );

  // 3. Activated: the site uses it, its assets are served (an SVG sandboxed).
  let (st, _) = a
    .json(Method::POST, "/api/themes/sepia/activate", None)
    .await;
  assert_eq!(st, StatusCode::OK);
  let (st, _, page) = a.page("/nowhere").await;
  assert_eq!(st, StatusCode::NOT_FOUND);
  assert!(page.contains("Perdu dans le sépia"), "{page}");
  let (st, headers, _) = a.page("/themes/sepia/assets/mark.svg").await;
  assert_eq!(st, StatusCode::OK);
  assert_eq!(headers[header::CONTENT_TYPE], "image/svg+xml");
  assert_eq!(headers[header::CONTENT_SECURITY_POLICY], "sandbox");
  let (st, headers, _) = a.page("/themes/sepia/assets/app.js").await;
  assert_eq!(st, StatusCode::OK);
  assert_ne!(
    headers
      .get(header::CONTENT_SECURITY_POLICY)
      .map(|v| v.to_str().unwrap()),
    Some("sandbox"),
    "only SVG is sandboxed"
  );
  let (st, _) = a
    .json(
      Method::PUT,
      "/api/themes/sepia/settings",
      Some(json!({"values": {"photos_per_page": 48}})),
    )
    .await;
  assert_eq!(st, StatusCode::OK);

  // 4. Update: the report says what it replaces; the site switches at once; the settings are kept.
  let (_, report) = a.upload(&sepia("1.1.0", "Toujours perdu")).await;
  assert_eq!(report["replaces"], "1.0.0");
  let token = report["token"].as_str().unwrap();
  let (st, _) = a
    .json(
      Method::POST,
      &format!("/api/themes/uploads/{token}/install"),
      None,
    )
    .await;
  assert_eq!(st, StatusCode::OK);
  assert!(a.page("/nowhere").await.2.contains("Toujours perdu"));
  let (_, detail) = a.json(Method::GET, "/api/themes/sepia", None).await;
  assert_eq!(
    (
      detail["version"].clone(),
      detail["values"]["photos_per_page"].clone()
    ),
    (json!("1.1.0"), json!(48))
  );
  let (st, _) = a
    .json(
      Method::POST,
      &format!("/api/themes/uploads/{token}/install"),
      None,
    )
    .await;
  assert_eq!(st, StatusCode::NOT_FOUND, "a token is used once");

  // 5. Removal: not while active; then the theme and its settings are gone.
  let (st, body) = a.json(Method::DELETE, "/api/themes/sepia", None).await;
  assert_eq!(st, StatusCode::CONFLICT);
  assert!(body.to_string().contains("active theme"), "{body}");
  a.json(Method::POST, "/api/themes/default/activate", None)
    .await;
  let (st, _) = a.json(Method::DELETE, "/api/themes/sepia", None).await;
  assert_eq!(st, StatusCode::NO_CONTENT);
  let (st, _) = a.json(Method::GET, "/api/themes/sepia", None).await;
  assert_eq!(st, StatusCode::NOT_FOUND);
  assert!(!a.installed.as_ref().unwrap().path().join("sepia").exists());
  let (st, _, _) = a.page("/themes/sepia/assets/app.js").await;
  assert_eq!(st, StatusCode::NOT_FOUND);
  // Installed again: its old settings did not come back.
  a.install(&sepia("1.1.0", "x")).await;
  let (_, detail) = a.json(Method::GET, "/api/themes/sepia", None).await;
  assert!(detail["stored"].is_null(), "{detail}");
}

#[tokio::test]
async fn rollback_restores_the_replaced_version_and_can_be_undone() {
  let a = App::new(true).await;
  let kept = a
    .installed
    .as_ref()
    .unwrap()
    .path()
    .join(".previous")
    .join("sepia");
  a.install(&sepia("1.0.0", "Première version")).await;
  let (_, list) = a.json(Method::GET, "/api/themes", None).await;
  let sepia_info = |list: &Value| {
    list
      .as_array()
      .unwrap()
      .iter()
      .find(|t| t["name"] == "sepia")
      .cloned()
      .unwrap()
  };
  assert!(
    sepia_info(&list)["previous_version"].is_null(),
    "nothing kept before an update"
  );
  let (st, body) = a
    .json(Method::POST, "/api/themes/sepia/rollback", None)
    .await;
  assert_eq!(st, StatusCode::CONFLICT, "{body}");
  assert!(body.to_string().contains("no previous version"), "{body}");

  a.install(&sepia("1.1.0", "Deuxième version")).await;
  a.json(Method::POST, "/api/themes/sepia/activate", None)
    .await;
  let (_, list) = a.json(Method::GET, "/api/themes", None).await;
  assert_eq!(sepia_info(&list)["previous_version"], "1.0.0");
  assert!(a.page("/nowhere").await.2.contains("Deuxième version"));

  // Restored: the site shows it at once, and the replaced version is kept in turn.
  let (st, restored) = a
    .json(Method::POST, "/api/themes/sepia/rollback", None)
    .await;
  assert_eq!(st, StatusCode::OK, "{restored}");
  assert_eq!(
    (
      restored["version"].clone(),
      restored["previous_version"].clone()
    ),
    (json!("1.0.0"), json!("1.1.0"))
  );
  assert!(a.page("/nowhere").await.2.contains("Première version"));
  // Undone.
  let (st, again) = a
    .json(Method::POST, "/api/themes/sepia/rollback", None)
    .await;
  assert_eq!(st, StatusCode::OK, "{again}");
  assert_eq!(
    (again["version"].clone(), again["previous_version"].clone()),
    (json!("1.1.0"), json!("1.0.0"))
  );
  assert!(a.page("/nowhere").await.2.contains("Deuxième version"));

  // The kept version inherits from a theme removed since: restoring it is refused, nothing moves.
  let child_of = |name: &str, version: &str, parent: &str| {
    let manifest = format!(
      "name = \"{name}\"\nversion = \"{version}\"\napi_version = 1\nparent = \"{parent}\"\n"
    );
    zip(&[("theme.toml", manifest.as_str())])
  };
  a.install(&child_of("warm", "1.0.0", "default")).await;
  a.install(&child_of("sepia", "3.0.0", "warm")).await;
  a.install(&child_of("sepia", "4.0.0", "default")).await;
  a.json(Method::POST, "/api/themes/default/activate", None)
    .await;
  assert_eq!(
    a.json(Method::DELETE, "/api/themes/warm", None).await.0,
    StatusCode::NO_CONTENT
  );
  let (st, body) = a
    .json(Method::POST, "/api/themes/sepia/rollback", None)
    .await;
  assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
  assert!(
    body
      .to_string()
      .contains("previous version no longer works"),
    "{body}"
  );
  let (_, list) = a.json(Method::GET, "/api/themes", None).await;
  assert_eq!(
    (
      sepia_info(&list)["version"].clone(),
      sepia_info(&list)["previous_version"].clone()
    ),
    (json!("4.0.0"), json!("3.0.0")),
    "a refused rollback leaves both versions where they were"
  );

  // Not for a theme of the server's folder; removal takes the kept version too.
  let (st, _) = a
    .json(Method::POST, "/api/themes/default/rollback", None)
    .await;
  assert_eq!(st, StatusCode::CONFLICT);
  assert!(kept.exists());
  assert_eq!(
    a.json(Method::DELETE, "/api/themes/sepia", None).await.0,
    StatusCode::NO_CONTENT
  );
  assert!(
    !kept.exists(),
    "the kept version of a removed theme is deleted"
  );
  // Installed again from scratch: nothing to restore.
  a.install(&sepia("1.0.0", "x")).await;
  let (_, list) = a.json(Method::GET, "/api/themes", None).await;
  assert!(sepia_info(&list)["previous_version"].is_null());
}

/// A GET of a public page with the given cookies (`""`: none).
async fn page_with(a: &App, uri: &str, cookies: &str) -> (StatusCode, HeaderMap, String) {
  let mut req = Request::get(uri);
  if !cookies.is_empty() {
    req = req.header(header::COOKIE, cookies);
  }
  let res = a
    .app
    .clone()
    .oneshot(req.body(Body::empty()).unwrap())
    .await
    .unwrap();
  let (status, headers) = (res.status(), res.headers().clone());
  let body = res.into_body().collect().await.unwrap().to_bytes();
  (status, headers, String::from_utf8_lossy(&body).into_owned())
}

#[tokio::test]
async fn a_theme_preview_is_shown_to_its_owner_only_and_never_cached() {
  // With the page cache on: a previewed page must never be stored nor replayed for a visitor.
  let a = App::with(true, |c| c.page_cache_ttl_secs = 300).await;
  a.install(&sepia("1.0.0", "Aperçu sépia")).await;

  let (st, headers, _) = a
    .send(
      Method::POST,
      "/api/themes/sepia/preview",
      None,
      None,
      vec![],
    )
    .await;
  assert_eq!(st, StatusCode::NO_CONTENT);
  let set = headers[header::SET_COOKIE].to_str().unwrap().to_owned();
  assert!(
    set.starts_with("kura_cms_theme_preview=sepia;")
      && set.contains("HttpOnly")
      && set.contains("Max-Age=3600"),
    "{set}"
  );
  let preview = set.split(';').next().unwrap().to_owned();
  let owner = format!("{}; {preview}", a.cookie);

  // A visitor first: fills the cache with the active theme.
  let (_, h, visitor) = page_with(&a, "/nowhere", "").await;
  assert!(!visitor.contains("Aperçu sépia") && !visitor.contains("kura-theme-preview"));
  assert_eq!(h["x-cache"], "MISS");
  // The owner: the previewed theme and its banner, not from the cache, not storable.
  for _ in 0..2 {
    let (st, h, page) = page_with(&a, "/nowhere", &owner).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    assert!(page.contains("Aperçu sépia"), "{page}");
    assert!(page.contains("Preview of the theme “sepia”"), "the banner");
    assert_eq!(h[header::CACHE_CONTROL], "private, no-store");
    assert!(h.get("x-cache").is_none(), "the cache is not involved");
  }
  let (_, h, home) = page_with(&a, "/", &owner).await;
  assert!(home.contains("kura-theme-preview"), "every public page");
  assert_eq!(h[header::CACHE_CONTROL], "private, no-store");
  // Visitors afterwards: still the active theme, from the cache, never the preview.
  let (_, h, visitor) = page_with(&a, "/nowhere", "").await;
  assert_eq!(h["x-cache"], "HIT");
  assert!(!visitor.contains("Aperçu sépia") && !visitor.contains("kura-theme-preview"));
  let (_, _, home) = page_with(&a, "/", "").await;
  assert!(!home.contains("kura-theme-preview"));
  // The preview cookie alone (no session, or an expired one): the normal site, and nothing cached from it.
  for cookies in [
    preview.clone(),
    format!("kura_cms_session=pcs_nope; {preview}"),
  ] {
    let (_, h, page) = page_with(&a, "/nowhere", &cookies).await;
    assert!(
      !page.contains("Aperçu sépia") && !page.contains("kura-theme-preview"),
      "{cookies}"
    );
    assert_eq!(h[header::CACHE_CONTROL], "private, no-store");
  }

  // Ended: the owner sees the active theme again.
  let (st, headers, _) = a
    .send(
      Method::DELETE,
      "/api/themes/sepia/preview",
      None,
      None,
      vec![],
    )
    .await;
  assert_eq!(st, StatusCode::NO_CONTENT);
  assert!(
    headers[header::SET_COOKIE]
      .to_str()
      .unwrap()
      .contains("Max-Age=0")
  );
  let (_, _, page) = page_with(&a, "/nowhere", &a.cookie).await;
  assert!(!page.contains("Aperçu sépia"));

  // Checks: unknown theme, anonymous caller.
  let (st, _, _) = a
    .send(
      Method::POST,
      "/api/themes/absent/preview",
      None,
      None,
      vec![],
    )
    .await;
  assert_eq!(st, StatusCode::NOT_FOUND);
  let (st, _, _) = a
    .send(
      Method::POST,
      "/api/themes/sepia/preview",
      Some(""),
      None,
      vec![],
    )
    .await;
  assert_eq!(st, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_theme_downloads_as_a_zip_that_installs_again() {
  let a = App::new(true).await;
  a.install(&sepia("1.2.0", "Téléchargé")).await;

  let (st, headers, body) = a
    .send(Method::GET, "/api/themes/sepia/archive", None, None, vec![])
    .await;
  assert_eq!(st, StatusCode::OK);
  assert_eq!(headers[header::CONTENT_TYPE], "application/zip");
  assert_eq!(
    headers[header::CONTENT_DISPOSITION],
    "attachment; filename=\"sepia-1.2.0.zip\""
  );
  assert_eq!(headers[header::CACHE_CONTROL], "private, no-store");
  // The downloaded zip is accepted as an update of the same version.
  let (st, report) = a.upload(&body).await;
  assert_eq!(st, StatusCode::OK, "{report}");
  assert_eq!(report["replaces"], "1.2.0");
  assert_eq!(report["manifest"]["version"], "1.2.0");

  // `default` too (a starting point); unknown theme, anonymous caller.
  let (st, headers, _) = a
    .send(
      Method::GET,
      "/api/themes/default/archive",
      None,
      None,
      vec![],
    )
    .await;
  assert_eq!(st, StatusCode::OK);
  assert!(
    headers[header::CONTENT_DISPOSITION]
      .to_str()
      .unwrap()
      .contains("default-")
  );
  let (st, _, _) = a
    .send(
      Method::GET,
      "/api/themes/absent/archive",
      None,
      None,
      vec![],
    )
    .await;
  assert_eq!(st, StatusCode::NOT_FOUND);
  let (st, _, _) = a
    .send(
      Method::GET,
      "/api/themes/sepia/archive",
      Some(""),
      None,
      vec![],
    )
    .await;
  assert_eq!(st, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn refused_archives_say_why_and_leave_nothing() {
  let a = App::new(true).await;
  let toml = "name = \"sepia\"\nversion = \"1\"\napi_version = 1\nparent = \"default\"\n";
  for (archive, expected) in [
    (
      zip(&[("theme.toml", toml), ("index.php", "<?php")]),
      "index.php",
    ),
    (
      zip(&[("theme.toml", toml), ("../evil.html", "x")]),
      "unsafe path",
    ),
    (
      zip(&[("theme.toml", toml), ("templates/base.html", "{% if %}")]),
      "base.html",
    ),
    (
      zip(&[(
        "theme.toml",
        "name = \"default\"\nversion = \"9\"\napi_version = 1\n",
      )]),
      "bundled theme",
    ),
    (
      zip(&[(
        "theme.toml",
        "name = \"uploads\"\nversion = \"9\"\napi_version = 1\n",
      )]),
      "invalid theme name",
    ),
    (
      zip(&[(
        "theme.toml",
        "name = \"admin\"\nversion = \"9\"\napi_version = 1\n",
      )]),
      "invalid theme name",
    ),
    (b"not a zip".to_vec(), "not a zip"),
  ] {
    let (st, body) = a.upload(&archive).await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body.to_string().contains(expected), "{expected}: {body}");
  }
  let staging = a.installed.as_ref().unwrap().path().join(".staging");
  assert_eq!(
    std::fs::read_dir(&staging).unwrap().count(),
    0,
    "nothing left behind"
  );

  // Discarded: gone; unknown tokens.
  let (_, report) = a.upload(&sepia("1.0.0", "x")).await;
  let token = report["token"].as_str().unwrap();
  let (st, _) = a
    .json(
      Method::DELETE,
      &format!("/api/themes/uploads/{token}"),
      None,
    )
    .await;
  assert_eq!(st, StatusCode::NO_CONTENT);
  for uri in [
    format!("/api/themes/uploads/{token}/install"),
    "/api/themes/uploads/..%2F..%2Fetc/install".into(),
    "/api/themes/uploads/ZZ/install".into(),
  ] {
    let (st, _) = a.json(Method::POST, &uri, None).await;
    assert_eq!(st, StatusCode::NOT_FOUND, "{uri}");
  }
  // System themes cannot be removed from here.
  let (st, body) = a.json(Method::DELETE, "/api/themes/default", None).await;
  assert_eq!(st, StatusCode::CONFLICT, "{body}");
  let (st, _) = a.json(Method::DELETE, "/api/themes/absent", None).await;
  assert_eq!(st, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_session_is_required_and_installation_can_be_disabled() {
  let a = App::new(true).await;
  let (st, _) = a.upload_as(Some(""), &sepia("1.0.0", "x")).await;
  assert_eq!(st, StatusCode::UNAUTHORIZED);
  let (_, t) = a
    .json(
      Method::POST,
      "/api/tokens",
      Some(json!({"name": "w", "scope": "write"})),
    )
    .await;
  let token = t["token"].as_str().unwrap().to_owned();
  let (st, _) = a.upload_as(Some(&token), &sepia("1.0.0", "x")).await;
  assert_eq!(
    st,
    StatusCode::FORBIDDEN,
    "an API token cannot install code"
  );
  a.install(&sepia("1.0.0", "x")).await;
  let (st, _) = a
    .json_as(Some(&token), Method::DELETE, "/api/themes/sepia", None)
    .await;
  assert_eq!(st, StatusCode::FORBIDDEN);

  let off = App::new(false).await;
  let (_, info) = off
    .json(Method::GET, "/api/themes/installation", None)
    .await;
  assert_eq!(info["enabled"], false);
  let (st, body) = off.upload(&sepia("1.0.0", "x")).await;
  assert_eq!(st, StatusCode::CONFLICT);
  assert!(body.to_string().contains("THEME_INSTALL"), "{body}");
  assert!(
    off
      .theme_names()
      .await
      .iter()
      .all(|(_, origin)| origin == "system")
  );
}

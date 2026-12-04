//! Site icon (favicon): upload, generated sizes, public URLs, `<link>` tags, the bundled default, permissions.

use std::io::Cursor;

use api::{auth::service, config::Config, routes, state::AppState};
use axum::{
  Router,
  body::Body,
  http::{HeaderMap, Method, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use serde_json::{Value, json};
use tower::ServiceExt;

const EMAIL: &str = "admin@example.com";
const PASSWORD: &str = "a-strong-password";
const BOUNDARY: &str = "----kuraCmsIconBoundary";

struct App {
  app: Router,
  storage: tempfile::TempDir,
  cookie: String,
}

impl App {
  async fn new() -> Self {
    let db = crate::db::migrated().await;
    service::create_user(&db, EMAIL, PASSWORD).await.unwrap();
    let storage = tempfile::tempdir().unwrap();
    let app = routes::router(AppState::new(
      db,
      Config::for_tests(storage.path().to_path_buf()),
    ));
    let mut a = Self {
      app,
      storage,
      cookie: String::new(),
    };
    let (st, headers, _) = a
      .send(
        Method::POST,
        "/api/sessions",
        None,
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

  /// `who`: `None` anonymous, `Some("cookie")` the session, otherwise a bearer token.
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
      None => {}
      Some("cookie") => req = req.header(header::COOKIE, &self.cookie),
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

  async fn get(&self, uri: &str) -> (StatusCode, HeaderMap, Vec<u8>) {
    self.send(Method::GET, uri, None, None, vec![]).await
  }

  async fn json(
    &self,
    method: Method,
    uri: &str,
    who: Option<&str>,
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

  async fn upload(&self, who: Option<&str>, name: &str, data: &[u8]) -> (StatusCode, Value) {
    let mut body = format!(
      "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: application/octet-stream\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(data);
    body.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());
    let ct = format!("multipart/form-data; boundary={BOUNDARY}");
    let (st, _, bytes) = self
      .send(Method::POST, "/api/site/icon", who, Some(&ct), body)
      .await;
    (st, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
  }

  async fn home(&self) -> String {
    let (st, _, body) = self.get("/").await;
    assert_eq!(st, StatusCode::OK);
    String::from_utf8(body).unwrap()
  }
}

fn png(w: u32, h: u32) -> Vec<u8> {
  let img = RgbaImage::from_pixel(w, h, Rgba([10, 120, 200, 255]));
  let mut buf = Cursor::new(Vec::new());
  DynamicImage::ImageRgba8(img)
    .write_to(&mut buf, ImageFormat::Png)
    .unwrap();
  buf.into_inner()
}

fn s(v: &Value) -> &str {
  v.as_str().unwrap_or_default()
}

#[tokio::test]
async fn bundled_icon_until_one_is_uploaded() {
  let a = App::new().await;
  let (st, info) = a
    .json(Method::GET, "/api/site/icon", Some("cookie"), None)
    .await;
  assert_eq!(st, StatusCode::OK);
  assert_eq!(info["source"], "theme", "{info}");

  let (st, headers, default_ico) = a.get("/favicon.ico").await;
  assert_eq!(st, StatusCode::OK);
  assert_eq!(headers[header::CONTENT_TYPE], "image/x-icon");
  assert!(image::load_from_memory(&default_ico).is_ok());
  let (st, _, _) = a.get("/apple-touch-icon.png").await;
  assert_eq!(st, StatusCode::OK);
  let home = a.home().await;
  assert!(
    home.contains(r#"<link rel="apple-touch-icon" href="/site-icon/icon-180.png?v=default-"#),
    "{home}"
  );
}

#[tokio::test]
async fn upload_makes_every_size_and_replaces_the_default() {
  let a = App::new().await;
  let (_, _, default_ico) = a.get("/favicon.ico").await;

  // A wide image: fitted whole on a transparent square.
  let (st, info) = a.upload(Some("cookie"), "logo.png", &png(300, 120)).await;
  assert_eq!(st, StatusCode::OK, "{info}");
  assert_eq!(info["source"], "uploaded");
  let v = s(&info["urls"]["png_512"])
    .split("v=")
    .nth(1)
    .unwrap()
    .to_owned();

  let (st, headers, big) = a.get(s(&info["urls"]["png_512"])).await;
  assert_eq!(st, StatusCode::OK);
  assert_eq!(
    headers[header::CACHE_CONTROL],
    "public, max-age=31536000, immutable"
  );
  let big = image::load_from_memory(&big).unwrap().to_rgba8();
  assert_eq!(big.dimensions(), (512, 512));
  assert_eq!(big.get_pixel(256, 5)[3], 0, "transparent margin");
  for size in [32, 180, 192] {
    let (st, _, bytes) = a.get(&format!("/site-icon/icon-{size}.png?v={v}")).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(image::load_from_memory(&bytes).unwrap().width(), size);
  }
  let (_, _, ico) = a.get("/favicon.ico").await;
  assert_ne!(ico, default_ico, "/favicon.ico serves the uploaded icon");

  let home = a.home().await;
  assert!(
    home.contains(&format!(
      r#"<link rel="icon" href="/favicon.ico?v={v}" sizes="48x48">"#
    )),
    "{home}"
  );
  assert_eq!(home.matches("rel=\"apple-touch-icon\"").count(), 1);

  // A second upload replaces the first: its folder is removed.
  let (st, second) = a.upload(Some("cookie"), "logo.jpg", &png(128, 128)).await;
  assert_eq!(st, StatusCode::OK);
  assert_ne!(second["urls"]["png_512"], info["urls"]["png_512"]);
  let folders = std::fs::read_dir(a.storage.path().join("site/icon"))
    .unwrap()
    .count();
  assert_eq!(folders, 1, "only the current version is kept");

  // Removed: back to the bundled icon, files deleted.
  let (st, _) = a
    .json(Method::DELETE, "/api/site/icon", Some("cookie"), None)
    .await;
  assert_eq!(st, StatusCode::NO_CONTENT);
  let (_, _, ico) = a.get("/favicon.ico").await;
  assert_eq!(ico, default_ico);
  assert_eq!(
    std::fs::read_dir(a.storage.path().join("site/icon"))
      .unwrap()
      .count(),
    0
  );
  let (st, _) = a
    .json(Method::DELETE, "/api/site/icon", Some("cookie"), None)
    .await;
  assert_eq!(st, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn refuses_svg_small_images_and_other_fields() {
  let a = App::new().await;
  let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512"><script>alert(1)</script></svg>"#;
  let (st, body) = a.upload(Some("cookie"), "logo.svg", svg).await;
  assert_eq!(st, StatusCode::UNSUPPORTED_MEDIA_TYPE, "{body}");
  let (st, _) = a.upload(Some("cookie"), "tiny.png", &png(32, 32)).await;
  assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
  let (st, _) = a.upload(Some("cookie"), "empty.png", b"").await;
  assert_eq!(st, StatusCode::BAD_REQUEST);
  // Nothing was installed.
  assert!(
    !a.storage.path().join("site/icon").exists()
      || std::fs::read_dir(a.storage.path().join("site/icon"))
        .unwrap()
        .count()
        == 0
  );
}

#[tokio::test]
async fn needs_a_session_and_keeps_its_setting_out_of_the_settings_api() {
  let a = App::new().await;
  let (st, _) = a.upload(None, "logo.png", &png(128, 128)).await;
  assert_eq!(st, StatusCode::UNAUTHORIZED);
  let (_, t) = a
    .json(
      Method::POST,
      "/api/tokens",
      Some("cookie"),
      Some(json!({"name": "w", "scope": "write"})),
    )
    .await;
  let (st, _) = a
    .upload(Some(s(&t["token"])), "logo.png", &png(128, 128))
    .await;
  assert_eq!(
    st,
    StatusCode::FORBIDDEN,
    "an API token cannot change the site icon"
  );

  // The setting points to files made by the upload: the settings API cannot write nor delete it.
  let (st, _) = a
    .json(
      Method::PUT,
      "/api/settings/site.icon",
      Some("cookie"),
      Some(json!({"value": {"version": "../../etc"}})),
    )
    .await;
  assert_eq!(st, StatusCode::BAD_REQUEST);
  let (st, _) = a
    .json(
      Method::DELETE,
      "/api/settings/site.icon",
      Some("cookie"),
      None,
    )
    .await;
  assert_eq!(st, StatusCode::BAD_REQUEST);

  // Only the files it makes are served.
  for uri in [
    "/site-icon/icon-64.png",
    "/site-icon/..%2Fsecret",
    "/site-icon/favicon.png",
  ] {
    let (st, _, _) = a.get(uri).await;
    assert_eq!(st, StatusCode::NOT_FOUND, "{uri}");
  }
}

//! Site logo: upload of the logo and its dark variant, generated heights, public URLs, the default theme's
//! `header_brand` setting (title, logo, both), refusals and permissions (`site/logo.rs`, `docs/THEMES.md` "Site logo").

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
const BOUNDARY: &str = "----kuraCmsLogoBoundary";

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

  async fn upload(&self, who: Option<&str>, variant: &str, data: &[u8]) -> (StatusCode, Value) {
    let mut body = format!(
      "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"logo.png\"\r\nContent-Type: application/octet-stream\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(data);
    body.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());
    let ct = format!("multipart/form-data; boundary={BOUNDARY}");
    let (st, _, bytes) = self
      .send(
        Method::POST,
        &format!("/api/site/logo/{variant}"),
        who,
        Some(&ct),
        body,
      )
      .await;
    (st, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
  }

  async fn home(&self) -> String {
    let (st, _, body) = self.get("/").await;
    assert_eq!(st, StatusCode::OK);
    String::from_utf8(body).unwrap()
  }

  async fn brand(&self, mode: &str) {
    let (st, body) = self
      .json(
        Method::PUT,
        "/api/themes/default/settings",
        Some("cookie"),
        Some(json!({"values": {"header_brand": mode}})),
      )
      .await;
    assert_eq!(st, StatusCode::OK, "{mode}: {body}");
  }
}

fn encoded(w: u32, h: u32, format: ImageFormat) -> Vec<u8> {
  let img = RgbaImage::from_pixel(w, h, Rgba([10, 120, 200, 255]));
  let mut buf = Cursor::new(Vec::new());
  let img =
    if format == ImageFormat::Gif || format == ImageFormat::Png || format == ImageFormat::WebP {
      DynamicImage::ImageRgba8(img)
    } else {
      DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(img).to_rgb8())
    };
  img.write_to(&mut buf, format).unwrap();
  buf.into_inner()
}

fn png(w: u32, h: u32) -> Vec<u8> {
  encoded(w, h, ImageFormat::Png)
}

fn s(v: &Value) -> &str {
  v.as_str().unwrap_or_default()
}

/// The header of a public page (the brand is also in the footer).
fn header_of(page: &str) -> &str {
  let start = page.find("<header").unwrap();
  &page[start..start + page[start..].find("</header>").unwrap()]
}

fn version_of(url: &str) -> String {
  url.split("v=").nth(1).unwrap().to_owned()
}

#[tokio::test]
async fn the_default_theme_shows_the_title_the_logo_or_both() {
  let a = App::new().await;
  a.json(
    Method::PUT,
    "/api/settings/site.title",
    Some("cookie"),
    Some(json!({"value": "Ciel profond"})),
  )
  .await;
  let (st, none) = a
    .json(Method::GET, "/api/site/logo", Some("cookie"), None)
    .await;
  assert_eq!((st, none), (StatusCode::OK, json!({})));

  // By default ("logo"), the title until a logo is uploaded.
  let home = a.home().await;
  assert!(!home.contains("site-brand__logo"), "no logo yet");
  assert!(header_of(&home).contains(r#"<span class="site-brand__title">Ciel profond</span>"#));

  let (st, dto) = a.upload(Some("cookie"), "light", &png(900, 300)).await;
  assert_eq!(st, StatusCode::OK, "{dto}");
  let src = s(&dto["light"]["src"]).to_owned();
  assert!(src.starts_with("/site-logo/light-192.png?v="), "{src}");
  assert_eq!(
    (
      dto["light"]["width"].clone(),
      dto["light"]["height"].clone()
    ),
    (json!(576), json!(192))
  );
  let srcset = s(&dto["light"]["srcset"]);
  assert!(
    srcset.contains("light-64.png") && srcset.ends_with(" 576w"),
    "{srcset}"
  );
  assert!(dto.get("dark").is_none());

  // Every height is served, as a PNG of the right size, cached for a year under its version.
  for (h, w) in [(64, 192), (128, 384), (192, 576)] {
    let (st, headers, bytes) = a
      .get(&format!("/site-logo/light-{h}.png?v={}", version_of(&src)))
      .await;
    assert_eq!(st, StatusCode::OK, "{h}");
    assert_eq!(headers[header::CONTENT_TYPE], "image/png");
    assert!(
      headers[header::CACHE_CONTROL]
        .to_str()
        .unwrap()
        .contains("immutable")
    );
    assert_eq!(headers["x-content-type-options"], "nosniff");
    let img = image::load_from_memory(&bytes).unwrap();
    assert_eq!((img.width(), img.height()), (w, h));
  }

  // Shown at once, without touching the theme settings. Logo alone: it carries the title as its text, sized for 40 px (56 px from 768 px) in the header, 32 px in the footer.
  let home = a.home().await;
  let header = header_of(&home);
  assert!(header.contains(&format!(r#"src="{src}""#)), "{header}");
  assert!(header.contains(r#"alt="Ciel profond""#), "{header}");
  assert!(
    header.contains(r#"sizes="(min-width: 768px) 168px, 120px""#),
    "{header}"
  );
  assert!(!header.contains("site-brand__title"), "{header}");
  assert!(home.contains(r#"sizes="96px""#), "footer logo");
  assert!(
    !home.contains("prefers-color-scheme: dark"),
    "no dark variant yet"
  );

  // Logo and title: the logo is decorative.
  a.brand("logo_title").await;
  let home = a.home().await;
  let header = header_of(&home);
  assert!(
    header.contains(r#"alt="""#)
      && header.contains(r#"<span class="site-brand__title">Ciel profond</span>"#),
    "{header}"
  );

  // Title: no logo.
  a.brand("title").await;
  assert!(!a.home().await.contains("site-brand__logo"));

  // The dark variant replaces it in dark mode.
  a.brand("logo").await;
  let (st, dto) = a.upload(Some("cookie"), "dark", &png(300, 300)).await;
  assert_eq!(st, StatusCode::OK, "{dto}");
  assert!(s(&dto["dark"]["src"]).starts_with("/site-logo/dark-192.png?v="));
  let home = a.home().await;
  let expected = format!(
    r#"<source media="(prefers-color-scheme: dark)" srcset="{}" sizes="(min-width: 768px) 56px, 40px" width="192" height="192">"#,
    s(&dto["dark"]["srcset"])
  );
  assert!(header_of(&home).contains(&expected), "{}", header_of(&home));

  // Replacing the logo removes the old files; an old URL gets the new file, briefly cached.
  let (_, dto) = a.upload(Some("cookie"), "light", &png(200, 100)).await;
  assert_eq!(
    (
      dto["light"]["width"].clone(),
      dto["light"]["height"].clone()
    ),
    (json!(200), json!(100))
  );
  assert!(
    s(&dto["light"]["srcset"]).contains("light-100.png"),
    "never enlarged: 64 and 100"
  );
  let (st, _, _) = a.get("/site-logo/light-192.png").await;
  assert_eq!(
    st,
    StatusCode::NOT_FOUND,
    "a height the new logo does not have"
  );
  let (st, headers, _) = a
    .get(&format!("/site-logo/light-64.png?v={}", version_of(&src)))
    .await;
  assert_eq!(st, StatusCode::OK);
  assert_eq!(headers[header::CACHE_CONTROL], "public, max-age=300");
  let folders = std::fs::read_dir(a.storage.path().join("site/logo/light"))
    .unwrap()
    .count();
  assert_eq!(folders, 1, "old versions removed");

  // Without the logo, its dark variant alone is not shown: back to the title.
  let (st, _) = a
    .json(Method::DELETE, "/api/site/logo/light", Some("cookie"), None)
    .await;
  assert_eq!(st, StatusCode::NO_CONTENT);
  let home = a.home().await;
  assert!(!home.contains("site-logo/"), "dark variant alone ignored");
  assert!(header_of(&home).contains("site-brand__title"));
  let (_, dto) = a
    .json(Method::GET, "/api/site/logo", Some("cookie"), None)
    .await;
  assert!(
    dto.get("light").is_none() && dto.get("dark").is_some(),
    "{dto}"
  );
  let (st, _) = a
    .json(Method::DELETE, "/api/site/logo/dark", Some("cookie"), None)
    .await;
  assert_eq!(st, StatusCode::NO_CONTENT);
  let (st, _) = a
    .json(Method::DELETE, "/api/site/logo/dark", Some("cookie"), None)
    .await;
  assert_eq!(st, StatusCode::NOT_FOUND);
  let (st, _, _) = a.get("/site-logo/dark-64.png").await;
  assert_eq!(st, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn refuses_svg_gif_small_too_wide_and_unknown_variants() {
  let a = App::new().await;
  let svg =
    br#"<svg xmlns="http://www.w3.org/2000/svg" width="512" height="128"><script>alert(1)</script></svg>"#.to_vec();
  for (data, expected) in [
    (svg.clone(), StatusCode::UNSUPPORTED_MEDIA_TYPE),
    (
      encoded(300, 100, ImageFormat::Gif),
      StatusCode::UNSUPPORTED_MEDIA_TYPE,
    ),
    (png(400, 40), StatusCode::UNPROCESSABLE_ENTITY),
    (png(1300, 100), StatusCode::UNPROCESSABLE_ENTITY),
    (b"not an image".to_vec(), StatusCode::UNSUPPORTED_MEDIA_TYPE),
  ] {
    let (st, body) = a.upload(Some("cookie"), "light", &data).await;
    assert_eq!(st, expected, "{body}");
  }
  let (_, body) = a.upload(Some("cookie"), "light", &svg).await;
  assert!(body.to_string().contains("PNG, JPEG or WebP"), "{body}");
  let (st, _) = a.upload(Some("cookie"), "sepia", &png(300, 100)).await;
  assert_eq!(st, StatusCode::NOT_FOUND);
  let (st, _) = a
    .json(Method::DELETE, "/api/site/logo/sepia", Some("cookie"), None)
    .await;
  assert_eq!(st, StatusCode::NOT_FOUND);
  assert!(
    !a.storage.path().join("site/logo").exists(),
    "nothing written"
  );
}

#[tokio::test]
async fn needs_a_session_and_keeps_its_settings_out_of_the_settings_api() {
  let a = App::new().await;
  let (st, _) = a.upload(None, "light", &png(300, 100)).await;
  assert_eq!(st, StatusCode::UNAUTHORIZED);
  let (st, _) = a.json(Method::GET, "/api/site/logo", None, None).await;
  assert_eq!(st, StatusCode::UNAUTHORIZED);
  let (_, t) = a
    .json(
      Method::POST,
      "/api/tokens",
      Some("cookie"),
      Some(json!({"name": "w", "scope": "write"})),
    )
    .await;
  let token = s(&t["token"]).to_owned();
  let (st, _) = a.upload(Some(&token), "light", &png(300, 100)).await;
  assert_eq!(
    st,
    StatusCode::FORBIDDEN,
    "an API token cannot change the logo"
  );
  let (st, _) = a
    .json(Method::DELETE, "/api/site/logo/light", Some(&token), None)
    .await;
  assert_eq!(st, StatusCode::FORBIDDEN);

  // The settings point to files made by the upload: the settings API cannot write nor delete them.
  for key in ["site.logo", "site.logo_dark"] {
    let (st, _) = a
      .json(
        Method::PUT,
        &format!("/api/settings/{key}"),
        Some("cookie"),
        Some(json!({"value": {"version": "../../etc", "width": 1, "height": 1}})),
      )
      .await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{key}");
    let (st, _) = a
      .json(
        Method::DELETE,
        &format!("/api/settings/{key}"),
        Some("cookie"),
        None,
      )
      .await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{key}");
  }

  // Only the files it makes are served.
  a.upload(Some("cookie"), "light", &png(300, 100)).await;
  for uri in [
    "/site-logo/light-65.png",
    "/site-logo/light-064.png",
    "/site-logo/..%2Fsecret",
    "/site-logo/light-64.webp",
    "/site-logo/sepia-64.png",
  ] {
    let (st, _, _) = a.get(uri).await;
    assert_eq!(st, StatusCode::NOT_FOUND, "{uri}");
  }
  let (st, _, _) = a.get("/site-logo/light-64.png").await;
  assert_eq!(st, StatusCode::OK);
}

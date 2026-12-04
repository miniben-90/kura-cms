//! Media pipeline tests: upload, formats, on-demand derivatives, visibility, cache, downloads.

use std::{io::Cursor, path::PathBuf};

use api::{
  auth::service,
  config::Config,
  media::metadata::testing::{jpeg_with_exif, jpeg_with_iptc},
  routes, seed,
  state::AppState,
};
use axum::{
  Router,
  body::Body,
  http::{HeaderMap, Method, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use image::{ExtendedColorType, GenericImageView, ImageEncoder, Rgb, RgbImage};
use serde_json::{Value, json};
use tower::ServiceExt;

const EMAIL: &str = "admin@example.com";
const PASSWORD: &str = "a-strong-password";
const BOUNDARY: &str = "----kuraCmsTestBoundary7MA4YWxk";

#[derive(Clone)]
enum Who {
  Anon,
  Cookie(String),
  Bearer(String),
}

struct Media {
  app: Router,
  storage: tempfile::TempDir,
  admin: Who,
  db: sea_orm::DatabaseConnection,
  media: api::media::service::Media,
}

async fn setup() -> Media {
  setup_with(|_| {}).await
}

async fn setup_with(tweak: impl FnOnce(&mut Config)) -> Media {
  let db = crate::db::migrated().await;
  service::create_user(&db, EMAIL, PASSWORD).await.unwrap();
  let storage = tempfile::tempdir().unwrap();
  let mut config = Config::for_tests(storage.path().to_path_buf());
  tweak(&mut config);
  let state = AppState::new(db.clone(), config);
  let media = state.media.clone();
  let app = routes::router(state);
  let mut m = Media {
    app,
    storage,
    admin: Who::Anon,
    db,
    media,
  };
  let (status, headers, _) = m
    .send(
      Method::POST,
      "/api/sessions",
      &Who::Anon,
      vec![(header::CONTENT_TYPE, "application/json".into())],
      json!({"email": EMAIL, "password": PASSWORD})
        .to_string()
        .into_bytes(),
    )
    .await;
  assert_eq!(status, StatusCode::OK);
  let set = headers.get(header::SET_COOKIE).unwrap().to_str().unwrap();
  m.admin = Who::Cookie(set.split(';').next().unwrap().to_owned());
  m
}

impl Media {
  async fn send(
    &self,
    method: Method,
    uri: &str,
    who: &Who,
    headers: Vec<(header::HeaderName, String)>,
    body: Vec<u8>,
  ) -> (StatusCode, HeaderMap, Vec<u8>) {
    let mut req = Request::builder().method(method).uri(uri);
    match who {
      Who::Anon => {}
      Who::Cookie(c) => req = req.header(header::COOKIE, c),
      Who::Bearer(t) => req = req.header(header::AUTHORIZATION, format!("Bearer {t}")),
    }
    for (k, v) in headers {
      req = req.header(k, v);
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

  async fn json(
    &self,
    method: Method,
    uri: &str,
    who: &Who,
    body: Option<Value>,
  ) -> (StatusCode, Value) {
    let headers = if body.is_some() {
      vec![(header::CONTENT_TYPE, "application/json".to_owned())]
    } else {
      vec![]
    };
    let (st, _, bytes) = self
      .send(
        method,
        uri,
        who,
        headers,
        body.map(|b| b.to_string().into_bytes()).unwrap_or_default(),
      )
      .await;
    (st, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
  }

  async fn upload_as(
    &self,
    who: &Who,
    parts: &[(&str, Option<&str>, &[u8])],
  ) -> (StatusCode, Value) {
    let mut body = Vec::new();
    for (name, filename, data) in parts {
      body.extend_from_slice(
        format!("--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{name}\"").as_bytes(),
      );
      if let Some(f) = filename {
        body.extend_from_slice(
          format!("; filename=\"{f}\"\r\nContent-Type: application/octet-stream").as_bytes(),
        );
      }
      body.extend_from_slice(b"\r\n\r\n");
      body.extend_from_slice(data);
      body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(format!("--{BOUNDARY}--\r\n").as_bytes());
    let ct = format!("multipart/form-data; boundary={BOUNDARY}");
    let (st, _, bytes) = self
      .send(
        Method::POST,
        "/api/photos",
        who,
        vec![(header::CONTENT_TYPE, ct)],
        body,
      )
      .await;
    (st, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
  }

  async fn upload(&self, name: &str, data: &[u8]) -> (StatusCode, Value) {
    self
      .upload_as(&self.admin.clone(), &[("file", Some(name), data)])
      .await
  }

  /// Uploads a file and returns the created photo (fails if the upload is rejected).
  async fn upload_ok(&self, name: &str, data: &[u8]) -> Value {
    let (st, photo) = self.upload(name, data).await;
    assert_eq!(st, StatusCode::CREATED, "{name} : {photo}");
    photo
  }

  async fn get(&self, uri: &str, who: &Who) -> (StatusCode, HeaderMap, Vec<u8>) {
    self.send(Method::GET, uri, who, vec![], vec![]).await
  }

  async fn patch(&self, id: i64, body: Value) -> (StatusCode, Value) {
    self
      .json(
        Method::PATCH,
        &format!("/api/photos/{id}"),
        &self.admin.clone(),
        Some(body),
      )
      .await
  }

  async fn make_public(&self, photo: &Value) {
    let (st, _) = self
      .patch(
        photo["id"].as_i64().unwrap(),
        json!({"visibility": "public"}),
      )
      .await;
    assert_eq!(st, StatusCode::OK);
  }

  fn tmp_is_empty(&self) -> bool {
    let tmp = self.storage.path().join("tmp");
    !tmp.exists() || std::fs::read_dir(tmp).unwrap().next().is_none()
  }

  fn cache_file(&self, iid: &str, name: &str) -> PathBuf {
    self
      .storage
      .path()
      .join("cache/images")
      .join(&iid[0..2])
      .join(&iid[2..4])
      .join(iid)
      .join(name)
  }

  fn original_file(&self, iid: &str, name: &str) -> PathBuf {
    self
      .storage
      .path()
      .join("originals")
      .join(&iid[0..2])
      .join(&iid[2..4])
      .join(iid)
      .join(name)
  }
}

// ---------------------------------------------------------------------------
// Building test images
// ---------------------------------------------------------------------------

fn gradient(w: u32, h: u32) -> RgbImage {
  RgbImage::from_fn(w, h, |x, y| {
    Rgb([(x * 255 / w.max(1)) as u8, (y * 255 / h.max(1)) as u8, 120])
  })
}

/// Deterministic noise: incompressible, hence sensitive to JPEG quality.
fn noise(w: u32, h: u32) -> RgbImage {
  let mut s = 0x2545_F491_4F6C_DD1Du64;
  RgbImage::from_fn(w, h, |_, _| {
    s ^= s << 13;
    s ^= s >> 7;
    s ^= s << 17;
    Rgb([s as u8, (s >> 8) as u8, (s >> 16) as u8])
  })
}

fn jpeg(img: &RgbImage, quality: u8) -> Vec<u8> {
  let mut out = Vec::new();
  image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality)
    .write_image(
      img.as_raw(),
      img.width(),
      img.height(),
      ExtendedColorType::Rgb8,
    )
    .unwrap();
  out
}

fn png(img: &RgbImage) -> Vec<u8> {
  let mut out = Vec::new();
  image::codecs::png::PngEncoder::new(&mut out)
    .write_image(
      img.as_raw(),
      img.width(),
      img.height(),
      ExtendedColorType::Rgb8,
    )
    .unwrap();
  out
}

fn tiff(img: &RgbImage) -> Vec<u8> {
  let mut out = Cursor::new(Vec::new());
  image::codecs::tiff::TiffEncoder::new(&mut out)
    .write_image(
      img.as_raw(),
      img.width(),
      img.height(),
      ExtendedColorType::Rgb8,
    )
    .unwrap();
  out.into_inner()
}

fn gif(img: &RgbImage) -> Vec<u8> {
  let mut out = Vec::new();
  image::codecs::gif::GifEncoder::new(&mut out)
    .encode(
      img.as_raw(),
      img.width(),
      img.height(),
      ExtendedColorType::Rgb8,
    )
    .unwrap();
  out
}

fn webp(img: &RgbImage) -> Vec<u8> {
  let mut out = Vec::new();
  image::codecs::webp::WebPEncoder::new_lossless(&mut out)
    .write_image(
      img.as_raw(),
      img.width(),
      img.height(),
      ExtendedColorType::Rgb8,
    )
    .unwrap();
  out
}

fn dims(bytes: &[u8]) -> (u32, u32) {
  image::load_from_memory(bytes)
    .expect("valid image")
    .dimensions()
}

fn s(v: &Value) -> &str {
  v.as_str()
    .unwrap_or_else(|| panic!("string expected, got {v}"))
}

// ---------------------------------------------------------------------------
// Upload
// ---------------------------------------------------------------------------

#[tokio::test]
async fn upload_reads_metadata_and_stores_original_and_thumbnails() {
  let m = setup().await;
  let file = jpeg_with_iptc(
    &jpeg_with_exif(
      &jpeg(&gradient(600, 400), 90),
      1,
      Some(("2024:01:14 21:30:00", "+02:00")),
    ),
    "Nébuleuse d'Orion",
    "Exposures of 120 s",
    &["ciel profond", "hiver"],
  );
  let photo = m.upload_ok("Nébuleuse Orion (final).JPG", &file).await;

  assert_eq!(photo["title"], "Nébuleuse d'Orion");
  assert_eq!(photo["slug"], "nebuleuse-d-orion");
  assert_eq!(photo["caption"], "Exposures of 120 s");
  assert_eq!(photo["filename"], "nebuleuse-orion-final.jpg");
  assert_eq!(
    (photo["width"].as_i64(), photo["height"].as_i64()),
    (Some(600), Some(400))
  );
  assert_eq!(
    (photo["has_exif"].clone(), photo["has_iptc"].clone()),
    (json!(true), json!(true))
  );
  assert_eq!(photo["captured_at"], "2024-01-14T21:30:00+02:00");
  assert_eq!(photo["visibility"], "private", "private by default");
  assert_eq!(photo["filesize"].as_u64().unwrap(), file.len() as u64);
  let iid = s(&photo["internal_id"]).to_owned();
  assert_eq!(iid.len(), 32);
  assert!(s(&photo["urls"]["medium"]).starts_with(&format!("/media/{iid}/medium.jpg?v=")));
  assert!(s(&photo["webp_urls"]["tiny"]).contains("/tiny.webp?v="));
  // The original, at the URL the API gives (single photo view, 100% zoom): the stored file, as is.
  let original = s(&photo["original_url"]);
  assert!(original.starts_with(&format!("/media/{iid}/original?v=")));
  let (st, _, body) = m.get(original, &m.admin.clone()).await;
  assert_eq!((st, body.len()), (StatusCode::OK, file.len()));
  let (st, _, _) = m.get(original, &Who::Anon).await;
  assert_eq!(
    st,
    StatusCode::NOT_FOUND,
    "private photo: invisible to the public"
  );

  // IPTC keywords → tags.
  let (_, detail) = m
    .json(
      Method::GET,
      &format!("/api/photos/{}", photo["id"]),
      &m.admin.clone(),
      None,
    )
    .await;
  assert_eq!(detail["tags"], json!(["ciel profond", "hiver"]));

  // Disk: original intact, thumbnails prepared, no temporary file.
  assert_eq!(
    std::fs::read(m.original_file(&iid, "nebuleuse-orion-final.jpg")).unwrap(),
    file
  );
  assert!(m.cache_file(&iid, "small.jpg").exists() && m.cache_file(&iid, "medium.jpg").exists());
  // The WebP the public grids ask for most, from the same decoding (`media::service::EAGER`).
  assert!(
    m.cache_file(&iid, "medium.webp").exists() && m.cache_file(&iid, "medium_large.webp").exists()
  );
  assert!(
    !m.cache_file(&iid, "huge.jpg").exists(),
    "the other sizes are on demand"
  );
  assert!(m.tmp_is_empty());
}

#[tokio::test]
async fn upload_applies_exif_orientation() {
  let m = setup().await;
  let rotated = jpeg_with_exif(&jpeg(&gradient(600, 400), 90), 6, None);
  let photo = m.upload_ok("portrait.jpg", &rotated).await;
  assert_eq!(
    (photo["width"].as_i64(), photo["height"].as_i64()),
    (Some(400), Some(600))
  );
  let iid = s(&photo["internal_id"]);
  assert_eq!(
    dims(&std::fs::read(m.cache_file(iid, "medium.jpg")).unwrap()),
    (320, 480)
  );
}

#[tokio::test]
async fn upload_accepts_every_supported_format() {
  let m = setup().await;
  let img = gradient(120, 80);
  let preview = jpeg(&gradient(320, 240), 85);
  let mut fake_raw = b"II*\0\x08\0\0\0".to_vec();
  fake_raw.extend_from_slice(&[0x31; 700]);
  fake_raw.extend_from_slice(&preview);
  fake_raw.extend_from_slice(&[0x32; 300]);

  let cases: Vec<(&str, Vec<u8>, (i64, i64))> = vec![
    ("a.jpg", jpeg(&img, 85), (120, 80)),
    ("b.png", png(&img), (120, 80)),
    ("c.tif", tiff(&img), (120, 80)),
    ("d.gif", gif(&img), (120, 80)),
    ("e.webp", webp(&img), (120, 80)),
    ("IMG_0001.CR2", fake_raw.clone(), (320, 240)),
  ];
  for (name, bytes, (w, h)) in cases {
    let photo = m.upload_ok(name, &bytes).await;
    assert_eq!(
      (photo["width"].as_i64(), photo["height"].as_i64()),
      (Some(w), Some(h)),
      "{name}"
    );
    let iid = s(&photo["internal_id"]).to_owned();
    let stored = std::fs::read(m.original_file(&iid, s(&photo["filename"]))).unwrap();
    assert_eq!(stored, bytes, "{name}: the original is kept byte for byte");
  }
  // The RAW keeps its extension and is downloaded as is.
  let (_, raw_photo) = m
    .json(
      Method::GET,
      "/api/photos?q=img&sort=title",
      &m.admin.clone(),
      None,
    )
    .await;
  assert_eq!(raw_photo["data"][0]["filename"], "img-0001.cr2");
}

#[tokio::test]
async fn upload_rejects_bad_files_cleanly() {
  let m = setup().await;
  let good = jpeg(&gradient(300, 300), 85);
  let mut truncated = good.clone();
  truncated.truncate(good.len() / 2);
  let mut fake_png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
  fake_png.extend_from_slice(&[0x11; 200]);

  for (name, bytes, expected) in [
    (
      "clip.mp4",
      b"\0\0\0\x18ftypmp42\0\0\0\0mp42isom".to_vec(),
      StatusCode::UNSUPPORTED_MEDIA_TYPE,
    ),
    (
      "notes.txt",
      b"bonjour".to_vec(),
      StatusCode::UNSUPPORTED_MEDIA_TYPE,
    ),
    (
      "faux.jpg",
      b"this is not an image".to_vec(),
      StatusCode::UNSUPPORTED_MEDIA_TYPE,
    ),
    ("coupe.jpg", truncated, StatusCode::UNPROCESSABLE_ENTITY),
    ("casse.png", fake_png, StatusCode::UNPROCESSABLE_ENTITY),
    (
      "sans-apercu.nef",
      b"II*\0 no jpeg here".to_vec(),
      StatusCode::UNSUPPORTED_MEDIA_TYPE,
    ),
    ("vide.jpg", Vec::new(), StatusCode::BAD_REQUEST),
  ] {
    let (st, body) = m.upload(name, &bytes).await;
    assert_eq!(st, expected, "{name} : {body}");
    assert!(
      body["error"]["code"].is_string(),
      "{name}: JSON error expected"
    );
  }
  // No "file" field; invalid form values.
  let (st, _) = m
    .upload_as(&m.admin.clone(), &[("title", None, b"x")])
    .await;
  assert_eq!(st, StatusCode::BAD_REQUEST);
  for (field, value) in [
    ("visibility", "secret"),
    ("album_id", "abc"),
    ("album_id", "9999"),
  ] {
    let (st, _) = m
      .upload_as(
        &m.admin.clone(),
        &[
          ("file", Some("a.jpg"), &good),
          (field, None, value.as_bytes()),
        ],
      )
      .await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{field}={value}");
  }
  // A set holds no photos: uploading to a set is rejected.
  let (_, set) = m
    .json(
      Method::POST,
      "/api/albums",
      &m.admin.clone(),
      Some(json!({"title": "A set", "album_type": "set"})),
    )
    .await;
  let set_id = set["id"].as_i64().unwrap().to_string();
  let (st, body) = m
    .upload_as(
      &m.admin.clone(),
      &[
        ("file", Some("a.jpg"), &good),
        ("album_id", None, set_id.as_bytes()),
      ],
    )
    .await;
  assert_eq!(st, StatusCode::BAD_REQUEST, "{body}");
  // The set created for this check does not count among "what remains".
  m.json(
    Method::DELETE,
    &format!("/api/albums/{set_id}"),
    &m.admin.clone(),
    None,
  )
  .await;

  // Nothing remains: no photo, no temporary file, no original.
  let (_, list) = m
    .json(Method::GET, "/api/photos", &m.admin.clone(), None)
    .await;
  assert_eq!(list["meta"]["total"], 0);
  assert!(m.tmp_is_empty());
  let originals = m.storage.path().join("originals");
  assert!(
    !originals.exists() || walk_files(&originals) == 0,
    "no orphan original"
  );
}

fn walk_files(dir: &std::path::Path) -> usize {
  std::fs::read_dir(dir)
    .unwrap()
    .map(|e| {
      let p = e.unwrap().path();
      if p.is_dir() { walk_files(&p) } else { 1 }
    })
    .sum()
}

#[tokio::test]
async fn upload_enforces_size_and_pixel_limits() {
  let m = setup_with(|c| c.max_upload_bytes = 60_000).await;
  let big = jpeg(&noise(400, 400), 95);
  assert!(
    big.len() > 60_000,
    "the test file must exceed the limit ({})",
    big.len()
  );
  let (st, body) = m.upload("gros.jpg", &big).await;
  assert_eq!(st, StatusCode::PAYLOAD_TOO_LARGE, "{body}");
  assert!(m.tmp_is_empty(), "the temporary file is deleted");

  let m = setup_with(|c| c.max_megapixels = 1).await;
  let (st, body) = m
    .upload("large.jpg", &jpeg(&gradient(2000, 1100), 80))
    .await;
  assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
  assert!(m.tmp_is_empty());
}

#[tokio::test]
async fn upload_requires_write_access() {
  let m = setup().await;
  let file = jpeg(&gradient(100, 100), 80);
  let (st, _) = m
    .upload_as(&Who::Anon, &[("file", Some("a.jpg"), &file)])
    .await;
  assert_eq!(st, StatusCode::UNAUTHORIZED);

  let (_, t) = m
    .json(
      Method::POST,
      "/api/tokens",
      &m.admin.clone(),
      Some(json!({"name": "lecture", "scope": "read"})),
    )
    .await;
  let read = Who::Bearer(s(&t["token"]).to_owned());
  let (st, _) = m.upload_as(&read, &[("file", Some("a.jpg"), &file)]).await;
  assert_eq!(st, StatusCode::FORBIDDEN);
  let (_, t) = m
    .json(
      Method::POST,
      "/api/tokens",
      &m.admin.clone(),
      Some(json!({"name": "write", "scope": "write"})),
    )
    .await;
  let write = Who::Bearer(s(&t["token"]).to_owned());
  let (st, _) = m.upload_as(&write, &[("file", Some("a.jpg"), &file)]).await;
  assert_eq!(st, StatusCode::CREATED);
  assert!(m.tmp_is_empty());
}

#[tokio::test]
async fn upload_can_set_form_fields_and_append_to_an_album() {
  let m = setup().await;
  let admin = m.admin.clone();
  let (_, album) = m
    .json(
      Method::POST,
      "/api/albums",
      &admin,
      Some(json!({"title": "Ciel profond"})),
    )
    .await;
  let album_id = album["id"].as_i64().unwrap().to_string();
  let file = jpeg(&gradient(300, 200), 85);

  let mut ids = vec![];
  for title in ["First", "Second"] {
    let (st, p) = m
      .upload_as(
        &admin,
        &[
          ("file", Some("x.jpg"), &file),
          ("title", None, title.as_bytes()),
          ("caption", None, b"A beautiful night"),
          ("visibility", None, b"public"),
          ("album_id", None, album_id.as_bytes()),
        ],
      )
      .await;
    assert_eq!(st, StatusCode::CREATED, "{p}");
    assert_eq!((s(&p["title"]), s(&p["visibility"])), (title, "public"));
    ids.push(p["id"].as_i64().unwrap());
  }
  // Same file name twice: no overwrite, distinct slugs.
  let (_, list) = m
    .json(
      Method::GET,
      &format!("/api/albums/{album_id}/photos"),
      &admin,
      None,
    )
    .await;
  let order: Vec<i64> = list["data"]
    .as_array()
    .unwrap()
    .iter()
    .map(|p| p["id"].as_i64().unwrap())
    .collect();
  assert_eq!(order, ids, "appended at the end, in upload order");
}

// ---------------------------------------------------------------------------
// Image serving
// ---------------------------------------------------------------------------

#[tokio::test]
async fn media_follows_photo_visibility_and_sets_cache_headers() {
  let m = setup().await;
  let photo = m.upload_ok("a.jpg", &jpeg(&gradient(800, 600), 85)).await;
  let iid = s(&photo["internal_id"]).to_owned();
  let uri = format!("/media/{iid}/medium.jpg");

  // Private: invisible to an anonymous visitor (even eager), visible to the admin.
  assert_eq!(m.get(&uri, &Who::Anon).await.0, StatusCode::NOT_FOUND);
  let (st, headers, body) = m.get(&uri, &m.admin.clone()).await;
  assert_eq!(st, StatusCode::OK);
  assert_eq!(headers[header::CONTENT_TYPE], "image/jpeg");
  assert_eq!(headers[header::CACHE_CONTROL], "private, no-cache");
  assert_eq!(&body[..3], &[0xFF, 0xD8, 0xFF]);
  assert_eq!(dims(&body), (480, 360));

  // Public: accessible to everyone, public cache; with `v`, immutable cache.
  m.make_public(&photo).await;
  let (st, headers, body) = m.get(&uri, &Who::Anon).await;
  assert_eq!(st, StatusCode::OK);
  assert_eq!(headers[header::CACHE_CONTROL], "public, max-age=3600");
  assert_eq!(headers["x-content-type-options"], "nosniff");
  let (_, versioned, _) = m.get(&format!("{uri}?v=123"), &Who::Anon).await;
  assert_eq!(
    versioned[header::CACHE_CONTROL],
    "public, max-age=31536000, immutable"
  );

  // Conditional validation.
  let etag = headers[header::ETAG].to_str().unwrap().to_owned();
  let (st, _, empty) = m
    .send(
      Method::GET,
      &uri,
      &Who::Anon,
      vec![(header::IF_NONE_MATCH, etag.clone())],
      vec![],
    )
    .await;
  assert_eq!((st, empty.len()), (StatusCode::NOT_MODIFIED, 0));
  let (st, _, _) = m
    .send(
      Method::GET,
      &uri,
      &Who::Anon,
      vec![(header::IF_NONE_MATCH, "\"autre\"".into())],
      vec![],
    )
    .await;
  assert_eq!(st, StatusCode::OK);
  assert_eq!(body.len().to_string(), headers[header::CONTENT_LENGTH]);

  // Unlisted or deleted: invisible again to the anonymous visitor.
  let id = photo["id"].as_i64().unwrap();
  m.patch(id, json!({"visibility": "unlisted"})).await;
  assert_eq!(m.get(&uri, &Who::Anon).await.0, StatusCode::NOT_FOUND);
  m.patch(id, json!({"visibility": "public"})).await;
  assert_eq!(m.get(&uri, &Who::Anon).await.0, StatusCode::OK);
  m.json(
    Method::DELETE,
    &format!("/api/photos/{id}"),
    &m.admin.clone(),
    None,
  )
  .await;
  assert_eq!(m.get(&uri, &Who::Anon).await.0, StatusCode::NOT_FOUND);
}

/// A browser keeps its cookie after its session is revoked (password changed elsewhere, database reset): the images
/// of the public site must still load for it, as for any anonymous visitor (never a 401), and nothing more.
#[tokio::test]
async fn a_dead_session_cookie_sees_media_as_an_anonymous_visitor() {
  let m = setup().await;
  let public = m.upload_ok("a.jpg", &jpeg(&gradient(800, 600), 85)).await;
  m.make_public(&public).await;
  let private = m.upload_ok("b.jpg", &jpeg(&gradient(800, 600), 85)).await;
  let dead = Who::Cookie("kura_cms_session=pcs_revoked".into());

  let (st, headers, _) = m
    .get(
      &format!("/media/{}/medium.jpg", s(&public["internal_id"])),
      &dead,
    )
    .await;
  assert_eq!(st, StatusCode::OK);
  assert_eq!(headers[header::CACHE_CONTROL], "public, max-age=3600");
  assert_eq!(
    m.get(
      &format!("/media/{}/medium.jpg", s(&private["internal_id"])),
      &dead
    )
    .await
    .0,
    StatusCode::NOT_FOUND,
    "a dead cookie must not see private photos"
  );
  // The API keeps answering 401 to invalid credentials (the administration then goes back to the login page).
  assert_eq!(
    m.json(Method::GET, "/api/photos", &dead, None).await.0,
    StatusCode::UNAUTHORIZED
  );
}

/// Occupies every image job (`MEDIA_CONCURRENCY` = 1) until the returned sender is used or dropped.
async fn hold_image_jobs(m: &Media) -> std::sync::mpsc::Sender<()> {
  let (started_tx, started) = tokio::sync::oneshot::channel();
  let (release, release_rx) = std::sync::mpsc::channel::<()>();
  let media = m.media.clone();
  tokio::spawn(async move {
    media
      .blocking(move || {
        let _ = started_tx.send(());
        let _ = release_rx.recv();
      })
      .await
      .unwrap();
  });
  started.await.unwrap();
  release
}

/// Anyone can ask for every variant of every public photo, each one decoding the original: when image jobs are
/// saturated, a visitor is refused at once beyond `MEDIA_QUEUE_MAX` waiting requests (503 + `Retry-After`) instead of
/// piling up; cached derivatives are still served, and the owner waits as long as needed.
#[tokio::test]
async fn a_saturated_image_queue_refuses_visitors_but_not_the_owner() {
  let m = setup_with(|c| {
    c.media_concurrency = 1;
    c.media_queue_max = 0;
  })
  .await;
  let photo = m.upload_ok("a.jpg", &jpeg(&gradient(1200, 800), 85)).await;
  m.make_public(&photo).await;
  let iid = s(&photo["internal_id"]).to_owned();
  let release = hold_image_jobs(&m).await;

  let (st, headers, body) = m.get(&format!("/media/{iid}/large.jpg"), &Who::Anon).await;
  assert_eq!(st, StatusCode::SERVICE_UNAVAILABLE);
  assert_eq!(headers[header::RETRY_AFTER], "5");
  let body: Value = serde_json::from_slice(&body).unwrap();
  assert_eq!(body["error"]["code"], "busy");
  // Produced at upload: no image job needed.
  assert_eq!(
    m.get(&format!("/media/{iid}/medium.jpg"), &Who::Anon)
      .await
      .0,
    StatusCode::OK
  );

  // The owner waits for the job, then gets the image.
  let admin = m.admin.clone();
  let uri = format!("/media/{iid}/large.jpg");
  let (app, waiting) = (m.app.clone(), {
    let mut req = Request::get(&uri);
    if let Who::Cookie(c) = &admin {
      req = req.header(header::COOKIE, c);
    }
    req.body(Body::empty()).unwrap()
  });
  let owner = tokio::spawn(async move { app.oneshot(waiting).await.unwrap().status() });
  tokio::time::sleep(std::time::Duration::from_millis(100)).await;
  assert!(
    !owner.is_finished(),
    "the owner's request must wait, not fail"
  );
  release.send(()).unwrap();
  assert_eq!(owner.await.unwrap(), StatusCode::OK);
  // Now cached: served to the visitor too.
  assert_eq!(m.get(&uri, &Who::Anon).await.0, StatusCode::OK);
}

#[tokio::test]
async fn a_visitor_waits_for_an_image_job_within_the_queue_timeout() {
  let m = setup_with(|c| {
    c.media_concurrency = 1;
    c.media_queue_timeout = std::time::Duration::from_millis(200);
  })
  .await;
  let photo = m.upload_ok("a.jpg", &jpeg(&gradient(1200, 800), 85)).await;
  m.make_public(&photo).await;
  let uri = format!("/media/{}/large.jpg", s(&photo["internal_id"]));

  let release = hold_image_jobs(&m).await;
  let started = std::time::Instant::now();
  assert_eq!(
    m.get(&uri, &Who::Anon).await.0,
    StatusCode::SERVICE_UNAVAILABLE
  );
  assert!(started.elapsed() >= std::time::Duration::from_millis(200));
  drop(release);
  // A free job: the visitor's request goes through.
  assert_eq!(m.get(&uri, &Who::Anon).await.0, StatusCode::OK);
}

#[tokio::test]
async fn derivatives_are_generated_on_demand_and_cached() {
  let m = setup().await;
  let photo = m
    .upload_ok("grande.jpg", &jpeg(&gradient(2000, 1500), 85))
    .await;
  m.make_public(&photo).await;
  let iid = s(&photo["internal_id"]).to_owned();
  let anon = Who::Anon;

  // Size not prepared: generated on the first request, then served from the cache.
  assert!(!m.cache_file(&iid, "large.jpg").exists());
  let (st, _, first) = m.get(&format!("/media/{iid}/large.jpg"), &anon).await;
  assert_eq!(st, StatusCode::OK);
  assert_eq!(dims(&first), (1024, 768));
  let path = m.cache_file(&iid, "large.jpg");
  assert!(path.exists());
  let mtime = std::fs::metadata(&path).unwrap().modified().unwrap();
  let (_, _, second) = m.get(&format!("/media/{iid}/large.jpg"), &anon).await;
  assert_eq!(first, second);
  assert_eq!(
    std::fs::metadata(&path).unwrap().modified().unwrap(),
    mtime,
    "no regeneration"
  );

  // WebP, square crop, double resolution.
  let (_, headers, webp_bytes) = m.get(&format!("/media/{iid}/medium.webp"), &anon).await;
  assert_eq!(headers[header::CONTENT_TYPE], "image/webp");
  assert_eq!(
    (&webp_bytes[0..4], &webp_bytes[8..12]),
    (&b"RIFF"[..], &b"WEBP"[..])
  );
  assert_eq!(dims(&webp_bytes), (480, 360));
  assert_eq!(
    dims(
      &m.get(&format!("/media/{iid}/small-crop.jpg"), &anon)
        .await
        .2
    ),
    (100, 100)
  );
  assert_eq!(
    dims(&m.get(&format!("/media/{iid}/medium@2x.jpg"), &anon).await.2),
    (960, 720)
  );
  // Never beyond the original (2000 px): huge@2x = 4096 capped to the original.
  assert_eq!(
    dims(&m.get(&format!("/media/{iid}/huge@2x.jpg"), &anon).await.2),
    (2000, 1500)
  );

  // Invalid variants or ids: 404.
  for bad in [
    format!("/media/{iid}/giant.jpg"),
    format!("/media/{iid}/medium.png"),
    format!("/media/{iid}/medium"),
    format!("/media/{iid}/medium@3x.jpg"),
    "/media/AAAA1111/medium.jpg".to_owned(),
    "/media/0000000000000000000000000000dead/medium.jpg".to_owned(),
  ] {
    assert_eq!(m.get(&bad, &anon).await.0, StatusCode::NOT_FOUND, "{bad}");
  }
}

#[tokio::test]
async fn concurrent_requests_produce_one_consistent_derivative() {
  let m = setup().await;
  let photo = m.upload_ok("c.jpg", &jpeg(&gradient(2400, 1600), 85)).await;
  m.make_public(&photo).await;
  let iid = s(&photo["internal_id"]).to_owned();

  let mut tasks = tokio::task::JoinSet::new();
  for _ in 0..8 {
    let app = m.app.clone();
    let uri = format!("/media/{iid}/xlarge.jpg");
    tasks.spawn(async move {
      let res = app
        .oneshot(Request::get(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
      let status = res.status();
      (
        status,
        res.into_body().collect().await.unwrap().to_bytes().to_vec(),
      )
    });
  }
  let mut bodies = vec![];
  while let Some(r) = tasks.join_next().await {
    let (st, body) = r.unwrap();
    assert_eq!(st, StatusCode::OK);
    bodies.push(body);
  }
  assert!(
    bodies.windows(2).all(|w| w[0] == w[1]),
    "all responses are identical"
  );
  assert_eq!(dims(&bodies[0]), (1600, 1067));
  let dir = m
    .cache_file(&iid, "xlarge.jpg")
    .parent()
    .unwrap()
    .to_path_buf();
  let leftovers = std::fs::read_dir(dir)
    .unwrap()
    .filter_map(|e| e.ok())
    .filter(|e| e.file_name().to_string_lossy().starts_with(".tmp"))
    .count();
  assert_eq!(leftovers, 0, "no forgotten temporary file");
}

#[tokio::test]
async fn downloads_respect_max_download() {
  let m = setup().await;
  let original = jpeg(&gradient(1500, 1000), 85);
  let photo = m.upload_ok("Ma Photo.jpg", &original).await;
  m.make_public(&photo).await;
  let (id, iid) = (
    photo["id"].as_i64().unwrap(),
    s(&photo["internal_id"]).to_owned(),
  );
  let anon = Who::Anon;

  // By default: no download for the public.
  assert_eq!(
    m.get(&format!("/media/{iid}/original"), &anon).await.0,
    StatusCode::FORBIDDEN
  );
  assert_eq!(
    m.get(&format!("/media/{iid}/medium.jpg?download=true"), &anon)
      .await
      .0,
    StatusCode::FORBIDDEN
  );
  assert_eq!(
    m.get(&format!("/media/{iid}/medium.jpg"), &anon).await.0,
    StatusCode::OK,
    "display stays free"
  );

  // The administrator always downloads the original, byte for byte.
  let (st, headers, body) = m
    .get(&format!("/media/{iid}/original"), &m.admin.clone())
    .await;
  assert_eq!(st, StatusCode::OK);
  assert_eq!(body, original);
  assert_eq!(
    headers[header::CONTENT_DISPOSITION],
    "attachment; filename=\"ma-photo.jpg\""
  );
  assert_eq!(headers[header::CONTENT_TYPE], "image/jpeg");

  // "medium" cap: medium allowed, larger rejected, original rejected.
  m.patch(id, json!({"max_download": "medium"})).await;
  let (st, headers, _) = m
    .get(&format!("/media/{iid}/medium.jpg?download=true"), &anon)
    .await;
  assert_eq!(st, StatusCode::OK);
  assert!(
    headers[header::CONTENT_DISPOSITION]
      .to_str()
      .unwrap()
      .starts_with("attachment; filename=\"ma-photo-medium.jpg\"")
  );
  assert_eq!(
    m.get(&format!("/media/{iid}/large.jpg?download=true"), &anon)
      .await
      .0,
    StatusCode::FORBIDDEN
  );
  assert_eq!(
    m.get(&format!("/media/{iid}/medium@2x.jpg?download=true"), &anon)
      .await
      .0,
    StatusCode::FORBIDDEN
  );
  assert_eq!(
    m.get(&format!("/media/{iid}/original"), &anon).await.0,
    StatusCode::FORBIDDEN
  );

  // "huge" cap: 2048 px, as the administration label says; neither @2x nor the original.
  m.patch(id, json!({"max_download": "huge"})).await;
  for (file, expected) in [
    ("huge.jpg?download=true", StatusCode::OK),
    ("huge@2x.jpg?download=true", StatusCode::FORBIDDEN),
    ("original", StatusCode::FORBIDDEN),
  ] {
    assert_eq!(
      m.get(&format!("/media/{iid}/{file}"), &anon).await.0,
      expected,
      "{file}"
    );
  }

  // "original" cap: everything is allowed.
  m.patch(id, json!({"max_download": "original"})).await;
  let (st, _, body) = m.get(&format!("/media/{iid}/original"), &anon).await;
  assert_eq!((st, body), (StatusCode::OK, original));
  assert_eq!(
    m.get(&format!("/media/{iid}/huge.jpg?download=true"), &anon)
      .await
      .0,
    StatusCode::OK
  );
}

/// The photo page of the bundled theme offers the download allowed by `max_download`, and its link works for a visitor.
#[tokio::test]
async fn photo_page_offers_the_allowed_download() {
  let m = setup().await;
  let photo = m
    .upload_ok("Ma Photo.jpg", &jpeg(&gradient(1500, 1000), 85))
    .await;
  m.make_public(&photo).await;
  let (id, iid, slug) = (
    photo["id"].as_i64().unwrap(),
    s(&photo["internal_id"]).to_owned(),
    s(&photo["slug"]).to_owned(),
  );
  let anon = Who::Anon;
  let page = || async {
    let (st, _, body) = m.get(&format!("/photos/{slug}"), &anon).await;
    assert_eq!(st, StatusCode::OK);
    String::from_utf8(body).unwrap()
  };
  /// `href` of the download button, unescaped.
  fn download_href(html: &str) -> Option<String> {
    let at = html.find("class=\"photo__download\"")?;
    let rest = &html[at..];
    let start = rest.find("href=\"")? + 6;
    let end = rest[start..].find('"')?;
    Some(rest[start..start + end].replace("&amp;", "&"))
  }

  // Default (`none`): no button.
  assert_eq!(download_href(&page().await), None);

  // `large`: the 1024 px JPEG, with its size, downloadable by a visitor.
  m.patch(id, json!({"max_download": "large"})).await;
  let html = page().await;
  let href = download_href(&html).expect("download button");
  assert!(
    href.starts_with(&format!("/media/{iid}/large.jpg?v=")) && href.ends_with("&download=true"),
    "{href}"
  );
  let button = &html[html.find("photo__download").unwrap()..];
  assert!(button.contains(">Download <") && button.contains("(1024 × 683 px)"));
  let (st, headers, body) = m.get(&href, &anon).await;
  assert_eq!(st, StatusCode::OK);
  assert!(
    headers[header::CONTENT_DISPOSITION]
      .to_str()
      .unwrap()
      .starts_with("attachment;")
  );
  assert_eq!(image::load_from_memory(&body).unwrap().width(), 1024);

  // `original`: the original file.
  m.patch(id, json!({"max_download": "original"})).await;
  let html = page().await;
  let href = download_href(&html).expect("download button");
  assert!(
    href.starts_with(&format!("/media/{iid}/original?v=")),
    "{href}"
  );
  assert!(html.contains("Download the original") && html.contains("(1500 × 1000 px)"));
  assert_eq!(m.get(&href, &anon).await.0, StatusCode::OK);
}

#[tokio::test]
async fn focal_point_drives_crops_and_clears_the_cache() {
  let m = setup().await;
  // Left half red, right half blue.
  let img = RgbImage::from_fn(400, 200, |x, _| {
    if x < 200 {
      Rgb([255, 0, 0])
    } else {
      Rgb([0, 0, 255])
    }
  });
  let photo = m.upload_ok("rb.jpg", &jpeg(&img, 100)).await;
  m.make_public(&photo).await;
  let (id, iid) = (
    photo["id"].as_i64().unwrap(),
    s(&photo["internal_id"]).to_owned(),
  );
  let crop = format!("/media/{iid}/small-crop.jpg");
  let center = |bytes: &[u8]| {
    image::load_from_memory(bytes)
      .unwrap()
      .to_rgb8()
      .get_pixel(50, 50)
      .0
  };

  let (st, p) = m.patch(id, json!({"focal_point": {"x": 0, "y": 50}})).await;
  assert_eq!(st, StatusCode::OK);
  assert_eq!(p["focal_point"], json!({"x": 0.0, "y": 50.0}));
  let [r, _, b] = center(&m.get(&crop, &Who::Anon).await.2);
  assert!(r > 200 && b < 60, "focal on the left: red");
  assert!(m.cache_file(&iid, "small-crop.jpg").exists());

  // Changing the focal point empties the cache: the crop is redone.
  let (st, _) = m
    .patch(id, json!({"focal_point": {"x": 100, "y": 50}}))
    .await;
  assert_eq!(st, StatusCode::OK);
  assert!(
    !m.cache_file(&iid, "small-crop.jpg").exists(),
    "cache purged"
  );
  let [r, _, b] = center(&m.get(&crop, &Who::Anon).await.2);
  assert!(b > 200 && r < 60, "focal on the right: blue");

  // Validation, then clearing.
  for bad in [json!({"x": 150, "y": 0}), json!({"x": -1, "y": 50})] {
    assert_eq!(
      m.patch(id, json!({"focal_point": bad})).await.0,
      StatusCode::BAD_REQUEST
    );
  }
  let (_, p) = m.patch(id, json!({"focal_point": null})).await;
  assert!(p["focal_point"].is_null());
}

#[tokio::test]
async fn jpeg_quality_is_a_setting() {
  let m = setup().await;
  let file = jpeg(&noise(900, 700), 95);
  let normal = m.upload_ok("n1.jpg", &file).await;
  let (st, _) = m
    .json(
      Method::PUT,
      "/api/settings/image.jpeg_quality",
      &m.admin.clone(),
      Some(json!({"value": 20})),
    )
    .await;
  assert_eq!(st, StatusCode::OK);
  let low = m.upload_ok("n2.jpg", &file).await;

  let size = |p: &Value| {
    std::fs::metadata(m.cache_file(s(&p["internal_id"]), "medium.jpg"))
      .unwrap()
      .len()
  };
  let (a, b) = (size(&normal), size(&low));
  assert!(
    b * 10 < a * 7,
    "quality 20 must be clearly lighter: {b} vs {a} bytes"
  );
}

#[tokio::test]
async fn exif_endpoint_follows_visibility() {
  let m = setup().await;
  let file = jpeg_with_iptc(
    &jpeg_with_exif(
      &jpeg(&gradient(300, 200), 85),
      3,
      Some(("2023:10:02 22:10:00", "-05:00")),
    ),
    "Andromède",
    "M31",
    &["galaxie"],
  );
  let photo = m.upload_ok("m31.jpg", &file).await;
  let id = photo["id"].as_i64().unwrap();
  let uri = format!("/api/photos/{id}/exif");

  let (st, exif) = m.json(Method::GET, &uri, &m.admin.clone(), None).await;
  assert_eq!(st, StatusCode::OK);
  assert_eq!(
    (exif["has_exif"].clone(), exif["orientation"].clone()),
    (json!(true), json!(3))
  );
  assert_eq!(exif["captured_at"], "2023-10-02T22:10:00-05:00");
  assert_eq!(exif["iptc"]["title"], "Andromède");
  assert_eq!(exif["iptc"]["keywords"], json!(["galaxie"]));

  assert_eq!(
    m.json(Method::GET, &uri, &Who::Anon, None).await.0,
    StatusCode::NOT_FOUND,
    "private photo"
  );
  m.make_public(&photo).await;
  let (st, exif) = m.json(Method::GET, &uri, &Who::Anon, None).await;
  assert_eq!(st, StatusCode::OK);
  assert!(exif.get("gps").is_none());
}

#[tokio::test]
async fn photos_without_a_file_are_a_clean_404() {
  use sea_orm::{ActiveModelTrait, Set};
  let m = setup().await;
  // Photo present in the database (e.g. imported) but whose file is missing: clean 404, no 500 error.
  let iid = "ghost000000000000000000000000001";
  let ghost = entity::photos::ActiveModel {
    internal_id: Set(iid.into()),
    title: Set(Some("Ghost".into())),
    slug: Set(Some("fantome".into())),
    filename: Set("fantome.jpg".into()),
    visibility: Set(entity::enums::Visibility::Public),
    ..Default::default()
  }
  .insert(&m.db)
  .await
  .unwrap();
  // Anonymous: display looks for the file (404), but downloading the original is rejected first (403).
  assert_eq!(
    m.get(&format!("/media/{iid}/medium.jpg"), &Who::Anon)
      .await
      .0,
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    m.get(&format!("/media/{iid}/original"), &Who::Anon).await.0,
    StatusCode::FORBIDDEN
  );
  for file in ["medium.jpg", "original"] {
    let (st, _, _) = m
      .get(&format!("/media/{iid}/{file}"), &m.admin.clone())
      .await;
    assert_eq!(st, StatusCode::NOT_FOUND, "{file}");
  }
  let (st, _) = m
    .json(
      Method::GET,
      &format!("/api/photos/{}/exif", ghost.id),
      &m.admin.clone(),
      None,
    )
    .await;
  assert_eq!(st, StatusCode::NOT_FOUND);
  // The sample data (without files) stays usable for development.
  let _ = seed::ADMIN_EMAIL;
}

// ---------------------------------------------------------------------------
// Streaming: partial reads, large files, interrupted uploads
// ---------------------------------------------------------------------------

/// Public photo whose original can be downloaded; returns `(photo, bytes of the original)`.
async fn public_downloadable(m: &Media, name: &str, bytes: Vec<u8>) -> (Value, Vec<u8>) {
  let photo = m.upload_ok(name, &bytes).await;
  let id = photo["id"].as_i64().unwrap();
  let (st, _) = m
    .patch(
      id,
      json!({"visibility": "public", "max_download": "original"}),
    )
    .await;
  assert_eq!(st, StatusCode::OK);
  (photo, bytes)
}

fn range_header(value: &str) -> Vec<(header::HeaderName, String)> {
  vec![(header::RANGE, value.to_owned())]
}

#[tokio::test]
async fn original_supports_range_requests() {
  let m = setup().await;
  let (photo, original) = public_downloadable(&m, "gros.jpg", jpeg(&noise(900, 700), 92)).await;
  let iid = s(&photo["internal_id"]).to_owned();
  let uri = format!("/media/{iid}/original");
  let len = original.len();
  assert!(len > 10_000, "test file large enough ({len})");

  // Full response: announces range support and the exact size.
  let (st, h, body) = m.get(&uri, &Who::Anon).await;
  assert_eq!((st, body.len()), (StatusCode::OK, len));
  assert_eq!(h[header::ACCEPT_RANGES], "bytes");
  assert_eq!(h[header::CONTENT_LENGTH], len.to_string());
  assert_eq!(body, original);
  let etag = h[header::ETAG].to_str().unwrap().to_owned();

  let ranged = |value: &str| {
    let m = &m;
    let uri = uri.clone();
    let value = range_header(value);
    async move { m.send(Method::GET, &uri, &Who::Anon, value, vec![]).await }
  };
  // Start, open range, suffix: exact bytes, consistent Content-Range and Content-Length.
  let (st, h, body) = ranged("bytes=0-99").await;
  assert_eq!(st, StatusCode::PARTIAL_CONTENT);
  assert_eq!(h[header::CONTENT_RANGE], format!("bytes 0-99/{len}"));
  assert_eq!(h[header::CONTENT_LENGTH], "100");
  assert_eq!(body, &original[..100]);

  let (st, h, body) = ranged(&format!("bytes={}-", len - 500)).await;
  assert_eq!(st, StatusCode::PARTIAL_CONTENT);
  assert_eq!(
    h[header::CONTENT_RANGE],
    format!("bytes {}-{}/{len}", len - 500, len - 1)
  );
  assert_eq!(body, &original[len - 500..]);

  let (st, _, body) = ranged("bytes=-64").await;
  assert_eq!(
    (st, body),
    (StatusCode::PARTIAL_CONTENT, original[len - 64..].to_vec())
  );

  let (_, _, middle) = ranged("bytes=4096-8191").await;
  assert_eq!(
    middle,
    &original[4096..8192],
    "read in the middle of the file"
  );

  // Resuming an interrupted download: the start + the rest rebuild the original.
  let (_, _, head) = ranged("bytes=0-4999").await;
  let (_, _, tail) = ranged("bytes=5000-").await;
  assert_eq!([head, tail].concat(), original);

  // Range outside the file: 416 with the real size.
  let (st, h, body) = ranged(&format!("bytes={len}-")).await;
  assert_eq!((st, body.len()), (StatusCode::RANGE_NOT_SATISFIABLE, 0));
  assert_eq!(h[header::CONTENT_RANGE], format!("bytes */{len}"));

  // Multiple ranges, unknown unit, reversed range: ignored, whole file served.
  for odd in ["bytes=0-1,5-6", "items=0-5", "bytes=10-5"] {
    let (st, _, body) = ranged(odd).await;
    assert_eq!((st, body.len()), (StatusCode::OK, len), "{odd}");
  }

  // If-Range: the range is only honored if the ETag matches.
  let with_if_range = |tag: &str| {
    vec![
      (header::RANGE, "bytes=0-9".to_owned()),
      (header::IF_RANGE, tag.to_owned()),
    ]
  };
  let (st, _, body) = m
    .send(Method::GET, &uri, &Who::Anon, with_if_range(&etag), vec![])
    .await;
  assert_eq!((st, body.len()), (StatusCode::PARTIAL_CONTENT, 10));
  let (st, _, body) = m
    .send(
      Method::GET,
      &uri,
      &Who::Anon,
      with_if_range("\"perime\""),
      vec![],
    )
    .await;
  assert_eq!(
    (st, body.len()),
    (StatusCode::OK, len),
    "different ETag: full file"
  );

  // Conditional validation and HEAD (without a body).
  let (st, _, body) = m
    .send(
      Method::GET,
      &uri,
      &Who::Anon,
      vec![(header::IF_NONE_MATCH, etag.clone())],
      vec![],
    )
    .await;
  assert_eq!((st, body.len()), (StatusCode::NOT_MODIFIED, 0));
  let (st, h, body) = m.send(Method::HEAD, &uri, &Who::Anon, vec![], vec![]).await;
  assert_eq!((st, body.len()), (StatusCode::OK, 0));
  assert_eq!(h[header::CONTENT_LENGTH], len.to_string());

  // Derivatives are streamed too, with ranges.
  let derived = format!("/media/{iid}/medium.jpg");
  let (_, _, full) = m.get(&derived, &Who::Anon).await;
  let (st, h, part) = m
    .send(
      Method::GET,
      &derived,
      &Who::Anon,
      range_header("bytes=0-31"),
      vec![],
    )
    .await;
  assert_eq!(
    (st, part.as_slice()),
    (StatusCode::PARTIAL_CONTENT, &full[..32])
  );
  assert_eq!(h[header::ACCEPT_RANGES], "bytes");
}

#[tokio::test]
async fn range_requests_respect_download_permissions() {
  let m = setup().await;
  let photo = m.upload_ok("p.jpg", &jpeg(&noise(300, 300), 90)).await;
  m.make_public(&photo).await;
  let uri = format!("/media/{}/original", s(&photo["internal_id"]));
  // A Range header does not bypass the download ban.
  let (st, _, body) = m
    .send(
      Method::GET,
      &uri,
      &Who::Anon,
      range_header("bytes=0-10"),
      vec![],
    )
    .await;
  assert_eq!((st, body.len() < 100), (StatusCode::FORBIDDEN, true));
}

#[tokio::test]
async fn large_files_stream_in_and_out() {
  let m = setup_with(|c| c.max_upload_bytes = 64 * 1024 * 1024).await;
  // Uncompressed 3000 × 2400 px TIFF (~21 MB): far beyond what we would want to keep in memory.
  let big = tiff(&gradient(3000, 2400));
  assert!(big.len() > 20_000_000, "{}", big.len());
  let (photo, original) = public_downloadable(&m, "panorama.tif", big).await;
  assert_eq!(
    (photo["width"].as_i64(), photo["height"].as_i64()),
    (Some(3000), Some(2400))
  );
  assert_eq!(photo["filesize"].as_u64().unwrap(), original.len() as u64);
  let iid = s(&photo["internal_id"]).to_owned();
  assert!(m.tmp_is_empty());

  // Full download: identical to the upload, byte for byte.
  let (st, h, body) = m.get(&format!("/media/{iid}/original"), &Who::Anon).await;
  assert_eq!((st, body.len()), (StatusCode::OK, original.len()));
  assert_eq!(h[header::CONTENT_TYPE], "image/tiff");
  assert!(body == original, "content modified");

  // Reading a slice in the middle, without reading everything again.
  let mid = original.len() / 2;
  let (st, _, part) = m
    .send(
      Method::GET,
      &format!("/media/{iid}/original"),
      &Who::Anon,
      range_header(&format!("bytes={mid}-{}", mid + 1023)),
      vec![],
    )
    .await;
  assert_eq!(
    (st, part.as_slice()),
    (StatusCode::PARTIAL_CONTENT, &original[mid..mid + 1024])
  );

  // Derivatives are produced from this large file.
  let (st, _, d) = m.get(&format!("/media/{iid}/large.jpg"), &Who::Anon).await;
  assert_eq!((st, dims(&d)), (StatusCode::OK, (1024, 819)));
}

/// Request body that only sends the start, then waits forever (client cutting off mid-upload).
fn stalled_multipart(head: Vec<u8>) -> (Body, tokio::io::DuplexStream) {
  let (client, server) = tokio::io::duplex(64 * 1024);
  let _ = &head;
  (
    Body::from_stream(tokio_util::io::ReaderStream::new(server)),
    client,
  )
}

#[tokio::test]
async fn an_abandoned_upload_leaves_nothing_behind() {
  use tokio::io::AsyncWriteExt;
  let m = setup().await;
  let jpg = jpeg(&noise(600, 600), 90);
  let head = format!(
    "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"coupe.jpg\"\r\nContent-Type: image/jpeg\r\n\r\n"
  );
  let (body, mut client) = stalled_multipart(vec![]);
  let Who::Cookie(cookie) = m.admin.clone() else {
    unreachable!()
  };
  let req = Request::builder()
    .method(Method::POST)
    .uri("/api/photos")
    .header(header::COOKIE, cookie)
    .header(
      header::CONTENT_TYPE,
      format!("multipart/form-data; boundary={BOUNDARY}"),
    )
    .body(body)
    .unwrap();
  let app = m.app.clone();
  let handle = tokio::spawn(async move { app.oneshot(req).await });

  // The client sends the start of the file, then says nothing more.
  client.write_all(head.as_bytes()).await.unwrap();
  client.write_all(&jpg[..jpg.len() / 2]).await.unwrap();
  let tmp = m.storage.path().join("tmp");
  let mut seen = false;
  for _ in 0..100 {
    if tmp.exists() && std::fs::read_dir(&tmp).unwrap().next().is_some() {
      seen = true;
      break;
    }
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
  }
  assert!(seen, "the temporary file must exist during the upload");

  // The request is dropped (the server would do the same if the connection dropped).
  handle.abort();
  let _ = handle.await;
  for _ in 0..100 {
    if m.tmp_is_empty() {
      break;
    }
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
  }
  assert!(
    m.tmp_is_empty(),
    "the temporary file must be deleted even if the request is dropped"
  );
  let (_, list) = m
    .json(Method::GET, "/api/photos", &m.admin.clone(), None)
    .await;
  assert_eq!(list["meta"]["total"], 0, "no photo created");
}

#[tokio::test]
async fn upload_text_fields_and_declared_size_are_bounded() {
  let m = setup_with(|c| c.max_upload_bytes = 200_000).await;
  let jpg = jpeg(&gradient(200, 200), 80);
  // Giant text field (the default body limit is disabled for uploads): rejected without accumulating it.
  let huge = vec![b'x'; 200 * 1024];
  let (st, body) = m
    .upload_as(
      &m.admin.clone(),
      &[("file", Some("a.jpg"), &jpg), ("title", None, &huge)],
    )
    .await;
  assert_eq!(st, StatusCode::BAD_REQUEST, "{body}");
  let (st, _) = m
    .upload_as(
      &m.admin.clone(),
      &[
        ("file", Some("a.jpg"), &jpg),
        ("caption", None, &vec![b'y'; 70_000]),
      ],
    )
    .await;
  assert_eq!(st, StatusCode::BAD_REQUEST);
  assert!(m.tmp_is_empty());
  // Unknown fields: a giant one, or too many of them, are refused too (they would stream without end).
  let (st, body) = m
    .upload_as(
      &m.admin.clone(),
      &[("file", Some("a.jpg"), &jpg), ("junk", None, &huge)],
    )
    .await;
  assert_eq!(st, StatusCode::BAD_REQUEST, "{body}");
  let many: Vec<(&str, Option<&str>, &[u8])> = std::iter::once(("file", Some("a.jpg"), &jpg[..]))
    .chain(std::iter::repeat_n(("junk", None, &b"x"[..]), 20))
    .collect();
  let (st, body) = m.upload_as(&m.admin.clone(), &many).await;
  assert_eq!(st, StatusCode::BAD_REQUEST, "{body}");
  assert!(m.tmp_is_empty());
  // A reasonable caption goes through.
  let (st, _) = m
    .upload_as(
      &m.admin.clone(),
      &[
        ("file", Some("a.jpg"), &jpg),
        ("caption", None, &vec![b'z'; 10_000]),
      ],
    )
    .await;
  assert_eq!(st, StatusCode::CREATED);

  // Excessive announced size: immediate rejection, before reading the body.
  let Who::Cookie(cookie) = m.admin.clone() else {
    unreachable!()
  };
  let res = m
    .send(
      Method::POST,
      "/api/photos",
      &Who::Cookie(cookie),
      vec![
        (
          header::CONTENT_TYPE,
          format!("multipart/form-data; boundary={BOUNDARY}"),
        ),
        (header::CONTENT_LENGTH, "900000000".into()),
      ],
      b"body too short for the announced size".to_vec(),
    )
    .await;
  assert_eq!(res.0, StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn stale_temp_files_are_swept() {
  let m = setup().await;
  let tmp = m.storage.path().join("tmp");
  std::fs::create_dir_all(&tmp).unwrap();
  let old = tmp.join("upload-ancien");
  let fresh = tmp.join("upload-recent");
  for p in [&old, &fresh] {
    std::fs::write(p, b"x").unwrap();
  }
  let two_hours_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(7200);
  std::fs::File::options()
    .write(true)
    .open(&old)
    .unwrap()
    .set_modified(two_hours_ago)
    .unwrap();
  m.media
    .sweep_tmp(std::time::Duration::from_secs(3600))
    .await;
  assert!(!old.exists(), "upload abandoned 2 h ago: deleted");
  assert!(
    fresh.exists(),
    "recent upload: kept (it may be in progress)"
  );
}

// ---------------------------------------------------------------------------
// Import defaults, system and image cache
// ---------------------------------------------------------------------------

async fn set_setting(m: &Media, key: &str, value: Value) {
  let (st, body) = m
    .json(
      Method::PUT,
      &format!("/api/settings/{key}"),
      &m.admin.clone(),
      Some(json!({"value": value})),
    )
    .await;
  assert_eq!(st, StatusCode::OK, "{key} : {body}");
}

#[tokio::test]
async fn import_defaults_come_from_the_settings() {
  let m = setup().await;
  let file = jpeg_with_exif(
    &jpeg(&gradient(300, 200), 90),
    1,
    Some(("2021:12:31 22:10:00", "+01:00")),
  );

  // Without settings: private, all rights reserved, no download, published at upload.
  let before = m.upload_ok("a.jpg", &file).await;
  assert_eq!(
    (
      before["visibility"].as_str(),
      before["license"].as_str(),
      before["max_download"].as_str()
    ),
    (Some("private"), Some("all"), Some("none"))
  );
  assert_ne!(
    before["published_at"].as_str().unwrap()[..4].to_owned(),
    "2021",
    "published at the upload date"
  );

  set_setting(&m, "import.visibility", json!("unlisted")).await;
  set_setting(&m, "import.license", json!("n,y")).await;
  set_setting(&m, "import.max_download", json!("huge")).await;
  set_setting(&m, "import.published_from_capture", json!(true)).await;
  let after = m.upload_ok("b.jpg", &file).await;
  assert_eq!(
    (
      after["visibility"].as_str(),
      after["license"].as_str(),
      after["max_download"].as_str()
    ),
    (Some("unlisted"), Some("n,y"), Some("huge"))
  );
  assert!(
    after["published_at"]
      .as_str()
      .unwrap()
      .starts_with("2021-12-31"),
    "capture date: {}",
    after["published_at"]
  );

  // An explicit visibility wins; without EXIF, the upload date is used as the publication date.
  let (st, explicit) = m
    .upload_as(
      &m.admin.clone(),
      &[
        ("file", Some("c.jpg"), &file),
        ("visibility", None, b"public"),
      ],
    )
    .await;
  assert_eq!(st, StatusCode::CREATED, "{explicit}");
  assert_eq!(explicit["visibility"], "public");
  let plain = m.upload_ok("d.png", &png(&gradient(100, 100))).await;
  assert_eq!(plain["captured_at"], Value::Null);
  assert_ne!(plain["published_at"], Value::Null);

  // Setting that became invalid in the database (changed outside the API): back to the default, never an error on import.
  use sea_orm::{ActiveModelTrait, EntityTrait, IntoActiveModel, Set};
  let row = entity::settings::Entity::find_by_id("import.visibility")
    .one(&m.db)
    .await
    .unwrap()
    .unwrap();
  let mut am = row.into_active_model();
  am.value = Set(json!("anything"));
  am.update(&m.db).await.unwrap();
  assert_eq!(m.upload_ok("e.jpg", &file).await["visibility"], "private");

  // Collections created without a visibility follow their own setting (private by default).
  let (_, album) = m
    .json(
      Method::POST,
      "/api/albums",
      &m.admin.clone(),
      Some(json!({"title": "A"})),
    )
    .await;
  assert_eq!(album["visibility"], "private");
  set_setting(&m, "import.collection_visibility", json!("public")).await;
  let (_, album) = m
    .json(
      Method::POST,
      "/api/albums",
      &m.admin.clone(),
      Some(json!({"title": "B"})),
    )
    .await;
  assert_eq!(album["visibility"], "public");
  let (_, album) = m
    .json(
      Method::POST,
      "/api/albums",
      &m.admin.clone(),
      Some(json!({"title": "C", "visibility": "unlisted"})),
    )
    .await;
  assert_eq!(
    album["visibility"], "unlisted",
    "explicit: takes precedence"
  );
}

#[tokio::test]
async fn system_info_and_image_cache_maintenance() {
  let m = setup().await;
  let admin = m.admin.clone();
  let (st, info) = m.json(Method::GET, "/api/system", &admin, None).await;
  assert_eq!(st, StatusCode::OK);
  assert_eq!(
    (
      info["database"].clone(),
      info["photos"].as_i64(),
      info["albums"].as_i64()
    ),
    (json!(true), Some(0), Some(0))
  );
  assert!(!info["version"].as_str().unwrap().is_empty());
  assert_eq!(info["license"], "AGPL-3.0-or-later");
  assert_eq!(info["source_url"], Value::Null, "not configured");
  let with_source = setup_with(|c| {
    c.source_url = Some("https://git.example.org/kura-cms".into());
  })
  .await;
  let (_, info) = with_source
    .json(Method::GET, "/api/system", &with_source.admin.clone(), None)
    .await;
  assert_eq!(info["source_url"], "https://git.example.org/kura-cms");
  assert_eq!(info["image_cache_files"], 0);

  let photo = m.upload_ok("p.jpg", &jpeg(&noise(900, 600), 90)).await;
  let iid = s(&photo["internal_id"]).to_owned();
  m.make_public(&photo).await;
  assert_eq!(
    m.get(&format!("/media/{iid}/large.jpg"), &Who::Anon)
      .await
      .0,
    StatusCode::OK
  );
  let (_, info) = m.json(Method::GET, "/api/system", &admin, None).await;
  let (files, bytes) = (
    info["image_cache_files"].as_u64().unwrap(),
    info["image_cache_bytes"].as_u64().unwrap(),
  );
  assert!(
    files >= 3 && bytes > 1000,
    "small, medium and large cached: {files} files, {bytes} bytes"
  );
  assert_eq!(info["photos"], 1);

  // Flush: the whole cache disappears, the original stays, derivatives are recreated on demand.
  let (st, purged) = m
    .json(
      Method::POST,
      "/api/maintenance/image-cache/purge",
      &admin,
      None,
    )
    .await;
  assert_eq!(st, StatusCode::OK);
  assert_eq!(
    (purged["files"].as_u64(), purged["bytes"].as_u64()),
    (Some(files), Some(bytes))
  );
  assert_eq!(
    m.json(Method::GET, "/api/system", &admin, None).await.1["image_cache_files"],
    0
  );
  let (st, _, original) = m.get(&format!("/media/{iid}/original"), &admin).await;
  assert_eq!(
    (st, original.is_empty()),
    (StatusCode::OK, false),
    "the original is intact"
  );
  assert_eq!(
    m.get(&format!("/media/{iid}/large.jpg"), &Who::Anon)
      .await
      .0,
    StatusCode::OK,
    "regenerated on demand"
  );
  assert!(
    m.json(Method::GET, "/api/system", &admin, None).await.1["image_cache_files"]
      .as_u64()
      .unwrap()
      >= 1
  );
  // Emptying an empty cache is not a problem.
  m.json(
    Method::POST,
    "/api/maintenance/image-cache/purge",
    &admin,
    None,
  )
  .await;
  assert_eq!(
    m.json(
      Method::POST,
      "/api/maintenance/image-cache/purge",
      &admin,
      None
    )
    .await
    .1["files"],
    0
  );

  // Page cache, and access control.
  assert_eq!(
    m.json(
      Method::POST,
      "/api/maintenance/page-cache/purge",
      &admin,
      None
    )
    .await
    .0,
    StatusCode::NO_CONTENT
  );
  for (method, uri) in [
    (Method::GET, "/api/system"),
    (Method::POST, "/api/maintenance/image-cache/purge"),
    (Method::POST, "/api/maintenance/page-cache/purge"),
  ] {
    assert_eq!(
      m.json(method, uri, &Who::Anon, None).await.0,
      StatusCode::UNAUTHORIZED,
      "{uri}"
    );
  }
}

// ---------------------------------------------------------------------------
// Corbeille
// ---------------------------------------------------------------------------

#[tokio::test]
async fn trash_lists_restores_and_purges_photos_with_their_files() {
  let m = setup().await;
  let admin = m.admin.clone();
  let photo = m.upload_ok("a.jpg", &jpeg(&gradient(120, 80), 85)).await;
  let id = photo["id"].as_i64().unwrap();
  let thumb = s(&photo["urls"]["small"]).to_owned();
  let (_, album) = m
    .json(
      Method::POST,
      "/api/albums",
      &admin,
      Some(json!({"title": "Ciel"})),
    )
    .await;
  let album_id = album["id"].as_i64().unwrap();
  m.json(
    Method::POST,
    &format!("/api/albums/{album_id}/photos"),
    &admin,
    Some(json!({"photo_ids": [id]})),
  )
  .await;

  // Deleted: absent from lists, present in the trash, preview still served to the backoffice.
  let (st, _) = m
    .json(Method::DELETE, &format!("/api/photos/{id}"), &admin, None)
    .await;
  assert_eq!(st, StatusCode::NO_CONTENT);
  let (_, trash) = m.json(Method::GET, "/api/trash", &admin, None).await;
  assert_eq!(trash["photos"].as_array().unwrap().len(), 1);
  assert_eq!(trash["photos"][0]["id"], id);
  assert!(trash["photos"][0]["deleted_at"].is_string());
  assert_eq!(m.get(&thumb, &admin).await.0, StatusCode::OK);
  assert_eq!(m.get(&thumb, &Who::Anon).await.0, StatusCode::NOT_FOUND);
  assert_eq!(
    m.json(Method::GET, "/api/trash", &Who::Anon, None).await.0,
    StatusCode::UNAUTHORIZED
  );

  // Restored: gets its album back.
  let (st, r) = m
    .json(
      Method::POST,
      "/api/trash/restore",
      &admin,
      Some(json!({"photo_ids": [id, 9999]})),
    )
    .await;
  assert_eq!((st, r["photos"].as_u64()), (StatusCode::OK, Some(1)), "{r}");
  let (_, list) = m
    .json(
      Method::GET,
      &format!("/api/albums/{album_id}/photos"),
      &admin,
      None,
    )
    .await;
  assert_eq!(list["data"].as_array().unwrap().len(), 1);
  let (_, trash) = m.json(Method::GET, "/api/trash", &admin, None).await;
  assert!(trash["photos"].as_array().unwrap().is_empty());

  // A photo that is not in the trash cannot be permanently deleted.
  let (_, r) = m
    .json(
      Method::POST,
      "/api/trash/delete",
      &admin,
      Some(json!({"photo_ids": [id]})),
    )
    .await;
  assert_eq!(r["photos"], 0);
  assert!(walk_files(&m.storage.path().join("originals")) > 0);

  // Permanent deletion: row, links and files disappear.
  m.json(Method::DELETE, &format!("/api/photos/{id}"), &admin, None)
    .await;
  let (st, r) = m
    .json(
      Method::POST,
      "/api/trash/delete",
      &admin,
      Some(json!({"photo_ids": [id]})),
    )
    .await;
  assert_eq!((st, r["photos"].as_u64()), (StatusCode::OK, Some(1)));
  assert_eq!(walk_files(&m.storage.path().join("originals")), 0);
  let (_, list) = m
    .json(
      Method::GET,
      &format!("/api/albums/{album_id}/photos"),
      &admin,
      None,
    )
    .await;
  assert!(list["data"].as_array().unwrap().is_empty());
  assert_eq!(m.get(&thumb, &admin).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn trash_handles_collections_and_can_be_emptied() {
  let m = setup().await;
  let admin = m.admin.clone();
  let create = |body: Value| {
    let (m, admin) = (&m, admin.clone());
    async move {
      let (st, v) = m
        .json(Method::POST, "/api/albums", &admin, Some(body))
        .await;
      assert_eq!(st, StatusCode::CREATED, "{v}");
      v["id"].as_i64().unwrap()
    }
  };
  let set = create(json!({"title": "Set", "album_type": "set"})).await;
  let child = create(json!({"title": "Enfant", "parent_id": set})).await;
  let other = create(json!({"title": "Other"})).await;

  // A set that still contains an album cannot be deleted; the child first.
  let (st, _) = m
    .json(Method::DELETE, &format!("/api/albums/{set}"), &admin, None)
    .await;
  assert_eq!(st, StatusCode::CONFLICT);
  m.json(
    Method::DELETE,
    &format!("/api/albums/{child}"),
    &admin,
    None,
  )
  .await;
  m.json(Method::DELETE, &format!("/api/albums/{set}"), &admin, None)
    .await;
  let (_, trash) = m.json(Method::GET, "/api/trash", &admin, None).await;
  assert_eq!(trash["albums"].as_array().unwrap().len(), 2);

  // The child restored alone, its parent staying in the trash, goes back to the root.
  let (_, r) = m
    .json(
      Method::POST,
      "/api/trash/restore",
      &admin,
      Some(json!({"album_ids": [child]})),
    )
    .await;
  assert_eq!(r["albums"], 1);
  let (_, a) = m
    .json(Method::GET, &format!("/api/albums/{child}"), &admin, None)
    .await;
  assert!(a["parent_id"].is_null(), "{a}");

  // Emptying the trash: the set disappears, the child and the other album stay.
  m.json(
    Method::DELETE,
    &format!("/api/albums/{other}"),
    &admin,
    None,
  )
  .await;
  let (st, r) = m.json(Method::DELETE, "/api/trash", &admin, None).await;
  assert_eq!((st, r["albums"].as_u64()), (StatusCode::OK, Some(2)), "{r}");
  let (_, trash) = m.json(Method::GET, "/api/trash", &admin, None).await;
  assert!(trash["albums"].as_array().unwrap().is_empty());
  assert_eq!(
    m.json(Method::GET, &format!("/api/albums/{child}"), &admin, None)
      .await
      .0,
    StatusCode::OK
  );
  assert_eq!(
    m.json(Method::GET, &format!("/api/albums/{set}"), &admin, None)
      .await
      .0,
    StatusCode::NOT_FOUND
  );
}

#[tokio::test]
async fn trash_writes_need_write_access() {
  let m = setup().await;
  for (method, uri) in [
    (Method::POST, "/api/trash/restore"),
    (Method::POST, "/api/trash/delete"),
    (Method::DELETE, "/api/trash"),
  ] {
    let (st, _) = m
      .json(method, uri, &Who::Anon, Some(json!({"photo_ids": []})))
      .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED, "{uri}");
  }
}

/// Upload request whose body sends `head` and then `tail` (a stream that may never end).
async fn upload_stream(
  m: &Media,
  head: Vec<u8>,
  tail: impl futures_util::Stream<Item = Result<Vec<u8>, std::io::Error>> + Send + 'static,
) -> StatusCode {
  use futures_util::StreamExt;
  let Who::Cookie(cookie) = m.admin.clone() else {
    panic!("admin session expected")
  };
  let body = Body::from_stream(futures_util::stream::iter([Ok(head)]).chain(tail));
  let req = Request::builder()
    .method(Method::POST)
    .uri("/api/photos")
    .header(header::COOKIE, cookie)
    .header(
      header::CONTENT_TYPE,
      format!("multipart/form-data; boundary={BOUNDARY}"),
    )
    .body(body)
    .unwrap();
  m.app.clone().oneshot(req).await.unwrap().status()
}

#[tokio::test]
async fn a_stalled_upload_is_aborted_and_cleaned() {
  let m = setup_with(|c| c.upload_idle_timeout = std::time::Duration::from_millis(300)).await;
  let mut head = format!(
    "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.jpg\"\r\n\r\n"
  )
  .into_bytes();
  head.extend_from_slice(&jpeg(&gradient(64, 64), 80)[..200]);
  let start = std::time::Instant::now();
  // The client sends the start of the file, then nothing more (connection kept open).
  let st = upload_stream(&m, head, futures_util::stream::pending()).await;
  assert_eq!(st, StatusCode::REQUEST_TIMEOUT);
  assert!(
    start.elapsed() < std::time::Duration::from_secs(5),
    "{:?}",
    start.elapsed()
  );
  assert!(m.tmp_is_empty(), "the temporary file is deleted");
}

#[tokio::test]
async fn an_upload_trickling_forever_hits_the_total_limit() {
  let m = setup_with(|c| {
    c.upload_idle_timeout = std::time::Duration::from_secs(5);
    c.upload_max_duration = std::time::Duration::from_millis(500);
  })
  .await;
  let head = format!(
    "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.jpg\"\r\n\r\n"
  )
  .into_bytes();
  // One byte every 50 ms: never idle long enough for the idle timeout, but endless.
  let drip = futures_util::stream::unfold((), |()| async {
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    Some((Ok(vec![0xAB]), ()))
  });
  let st = upload_stream(&m, head, drip).await;
  assert_eq!(st, StatusCode::REQUEST_TIMEOUT);
  assert!(m.tmp_is_empty());
}

/// One decode of the original per photo (`media::MASTER_NAME`): the upload also saves a 2048 px master, and every variant
/// it covers is cut from it; the original is only read again for the largest variants, or to rebuild a missing master.
#[tokio::test]
async fn derivatives_are_cut_from_the_master_without_reading_the_original() {
  let m = setup().await;
  let photo = m
    .upload_ok("vaste.jpg", &jpeg(&gradient(3000, 2000), 90))
    .await;
  m.make_public(&photo).await;
  let iid = s(&photo["internal_id"]).to_owned();
  let anon = Who::Anon;
  let master = m.cache_file(&iid, "master.jpg");
  assert!(master.exists(), "saved at upload");
  assert_eq!(dims(&std::fs::read(&master).unwrap()), (2048, 1365));
  assert_eq!(
    m.get(&format!("/media/{iid}/master.jpg"), &anon).await.0,
    StatusCode::NOT_FOUND,
    "never served"
  );

  // Without the original: what the master covers is still produced, with the dimensions of the original's plan.
  let original = m.original_file(&iid, s(&photo["filename"]));
  let away = original.with_extension("away");
  std::fs::rename(&original, &away).unwrap();
  for (file, expected) in [
    ("huge.jpg", (2048, 1365)),
    ("large.webp", (1024, 683)),
    ("xlarge.jpg", (1600, 1067)),
    ("medium-crop.jpg", (480, 480)),
    ("large@2x.jpg", (2048, 1365)),
  ] {
    let (st, _, bytes) = m.get(&format!("/media/{iid}/{file}"), &anon).await;
    assert_eq!(st, StatusCode::OK, "{file}");
    assert_eq!(dims(&bytes), expected, "{file}");
  }
  // Larger than the master: the original is needed.
  assert_ne!(
    m.get(&format!("/media/{iid}/huge@2x.jpg"), &anon).await.0,
    StatusCode::OK
  );
  std::fs::rename(&away, &original).unwrap();
  let (st, _, bytes) = m.get(&format!("/media/{iid}/huge@2x.jpg"), &anon).await;
  assert_eq!((st, dims(&bytes)), (StatusCode::OK, (3000, 2000)));

  // No master (photo uploaded before them, cache purged): the first miss decodes the original and saves one.
  std::fs::remove_file(&master).unwrap();
  assert_eq!(
    m.get(&format!("/media/{iid}/large.jpg"), &anon).await.0,
    StatusCode::OK
  );
  assert!(master.exists(), "rebuilt on the first miss");

  // An unreadable master: the original takes over and a valid master replaces it.
  std::fs::write(&master, b"not a jpeg").unwrap();
  let (st, _, bytes) = m.get(&format!("/media/{iid}/tiny.jpg"), &anon).await;
  assert_eq!((st, dims(&bytes)), (StatusCode::OK, (60, 40)));
  assert_eq!(dims(&std::fs::read(&master).unwrap()), (2048, 1365));

  // A photo that already fits in the master box has none (its original is cheap to decode).
  let small = m
    .upload_ok("petite.jpg", &jpeg(&gradient(1600, 1000), 90))
    .await;
  assert!(
    !m.cache_file(s(&small["internal_id"]), "master.jpg")
      .exists()
  );
}

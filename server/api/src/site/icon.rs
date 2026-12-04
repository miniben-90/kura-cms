//! Site icon (favicon), `docs/THEMES.md` "Site icon".
//!
//! Uploaded from the backoffice (`POST /api/site/icon`): every size is made **once**, at upload, from one image
//! (PNG, JPEG, WebP, GIF; **never SVG**: it can hold scripts and would be served from the site's origin):
//! `favicon.ico` (16, 32, 48 px) and PNGs of 32, 180 (Apple touch icon), 192 and 512 px. A non-square image is fitted,
//! whole, on a transparent square.
//!
//! Files: `{STORAGE_DIR}/site/icon/<version>/…`, the version being stored in the `site.icon` setting
//! (`{"version": "…"}`, written only here: the settings API refuses it). A new icon is written in a new folder, then
//! the setting switches to it, then the old folders are removed: a page never points to a half-written icon.
//!
//! Without an uploaded icon, the theme's own (`assets/icons/`, active theme → parents → `default`) is used: the
//! bundled default theme ships the kura icon.
//!
//! Public URLs (`urls.rs`): `/favicon.ico` and `/apple-touch-icon.png` (requested by browsers on their own, for every
//! page of the origin: admin pages and backoffice included) and `/site-icon/icon-{size}.png?v=…`. The `<link>` tags
//! are added to every public page by `site::render`, whatever the theme (unless the theme declares its own).

use std::path::{Path, PathBuf};

use axum::{
  body::Body,
  extract::{Path as UrlPath, State},
  http::{StatusCode, Uri, header},
  response::{IntoResponse, Response},
};
use entity::settings;
use image::{
  ExtendedColorType, ImageFormat, RgbaImage,
  codecs::ico::{IcoEncoder, IcoFrame},
  imageops::{self, FilterType},
};
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};
use serde_json::{Value, json};

use super::upload::{self, png, valid_version};
use crate::{error::AppResult, state::AppState, theme::Theme, urls};

pub use super::upload::UploadError as IconError;

/// Setting key (`{"version": "…"}`).
pub const KEY: &str = "site.icon";
/// Largest accepted upload.
pub const MAX_BYTES: usize = 5 * 1024 * 1024;
/// The longer side of the image must be at least this long (a smaller icon would be blurry everywhere).
pub const MIN_SIDE: u32 = 64;
/// PNG sizes made at upload.
pub const PNG_SIZES: [u32; 4] = [32, 180, 192, 512];
/// Sizes inside `favicon.ico`.
const ICO_SIZES: [u32; 3] = [16, 32, 48];
/// Folder of the theme assets holding a theme's own icon files (same names).
const THEME_ICONS: &str = "icons";

/// A file of the icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconFile {
  Ico,
  Png(u32),
}

impl IconFile {
  pub fn name(self) -> String {
    match self {
      Self::Ico => "favicon.ico".into(),
      Self::Png(size) => format!("icon-{size}.png"),
    }
  }

  /// `favicon.ico` or `icon-{size}.png` with a size that is made; anything else: `None`.
  pub fn parse(name: &str) -> Option<Self> {
    if name == "favicon.ico" {
      return Some(Self::Ico);
    }
    let size: u32 = name
      .strip_prefix("icon-")?
      .strip_suffix(".png")?
      .parse()
      .ok()?;
    PNG_SIZES.contains(&size).then_some(Self::Png(size))
  }

  fn content_type(self) -> &'static str {
    match self {
      Self::Ico => "image/x-icon",
      Self::Png(_) => "image/png",
    }
  }
}

/// Every file of an icon.
pub fn all_files() -> impl Iterator<Item = IconFile> {
  std::iter::once(IconFile::Ico).chain(PNG_SIZES.into_iter().map(IconFile::Png))
}

// ---------------------------------------------------------------------------
// Making the files
// ---------------------------------------------------------------------------

/// Makes every file of the icon from the uploaded image. Blocking (decoding, resizing): run it through
/// `Media::blocking`.
pub fn generate(bytes: &[u8]) -> Result<Vec<(IconFile, Vec<u8>)>, IconError> {
  let img = upload::decode(
    bytes,
    &[
      ImageFormat::Png,
      ImageFormat::Jpeg,
      ImageFormat::WebP,
      ImageFormat::Gif,
    ],
    |w, h| {
      if w.max(h) < MIN_SIDE {
        return Err(format!(
          "{w}×{h} px image: at least {MIN_SIDE} px expected (512×512 recommended)"
        ));
      }
      Ok(())
    },
  )?;
  let square = fit_square(&img.to_rgba8());

  let mut out = Vec::new();
  for size in PNG_SIZES {
    out.push((IconFile::Png(size), png(&resized(&square, size))?));
  }
  let frames = ICO_SIZES
    .iter()
    .map(|&s| {
      let img = resized(&square, s);
      IcoFrame::as_png(img.as_raw(), s, s, ExtendedColorType::Rgba8).map_err(|e| e.to_string())
    })
    .collect::<Result<Vec<_>, String>>()?;
  let mut ico = Vec::new();
  IcoEncoder::new(&mut ico)
    .encode_images(&frames)
    .map_err(|e| e.to_string())?;
  out.insert(0, (IconFile::Ico, ico));
  Ok(out)
}

/// The whole image centred on a transparent square (nothing is cut off; a wide logo gets margins).
fn fit_square(img: &RgbaImage) -> RgbaImage {
  let (w, h) = img.dimensions();
  let side = w.max(h);
  if w == h {
    return img.clone();
  }
  let mut square = RgbaImage::new(side, side);
  imageops::overlay(
    &mut square,
    img,
    i64::from((side - w) / 2),
    i64::from((side - h) / 2),
  );
  square
}

fn resized(square: &RgbaImage, size: u32) -> RgbaImage {
  if square.width() == size {
    return square.clone();
  }
  imageops::resize(square, size, size, FilterType::Lanczos3)
}

// ---------------------------------------------------------------------------
// Storage
// ---------------------------------------------------------------------------

fn icons_dir(storage_dir: &Path) -> PathBuf {
  storage_dir.join("site").join("icon")
}

/// Version of the uploaded icon (`site.icon` setting), if any.
pub fn version_of(value: Option<&Value>) -> Option<String> {
  value?
    .get("version")?
    .as_str()
    .filter(|v| valid_version(v))
    .map(str::to_owned)
}

/// Setting value of an installed version.
pub fn setting_value(version: &str) -> Value {
  json!({ "version": version })
}

/// Writes the files of a new version; returns the version (`upload::install`).
pub async fn install(
  storage_dir: &Path,
  files: Vec<(IconFile, Vec<u8>)>,
) -> std::io::Result<String> {
  let named: Vec<(String, Vec<u8>)> = files.into_iter().map(|(f, b)| (f.name(), b)).collect();
  upload::install(&icons_dir(storage_dir), &named).await
}

/// Removes every version folder except `keep` (after the setting has switched; `None`: all of them).
pub async fn remove_others(storage_dir: &Path, keep: Option<&str>) {
  upload::remove_others(&icons_dir(storage_dir), keep).await;
}

// ---------------------------------------------------------------------------
// Current icon
// ---------------------------------------------------------------------------

/// Where the current icon comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
  /// Uploaded (version).
  Uploaded(String),
  /// The theme's own icon (`assets/icons/` of the theme that has it, and its version: modification time).
  Theme { theme: String, version: String },
}

impl Source {
  /// Version parameter of the URLs (`v=`): changes with the icon.
  pub fn version(&self) -> String {
    match self {
      Self::Uploaded(v) => v.clone(),
      Self::Theme { theme, version } => format!("{theme}-{version}"),
    }
  }

  /// `true` for an uploaded icon.
  pub fn is_uploaded(&self) -> bool {
    matches!(self, Self::Uploaded(_))
  }
}

/// The uploaded icon if there is one, otherwise the first theme of the chain that ships `assets/icons/favicon.ico`.
pub fn current(state: &AppState, setting: Option<&Value>, theme: &Theme) -> Option<Source> {
  if let Some(v) = version_of(setting)
    && icons_dir(&state.config.storage_dir).join(&v).is_dir()
  {
    return Some(Source::Uploaded(v));
  }
  theme.chain.iter().find_map(|dir| {
    let file = state.themes.asset(
      &dir.name,
      &format!("{THEME_ICONS}/{}", IconFile::Ico.name()),
    )?;
    let version = std::fs::metadata(file)
      .ok()?
      .modified()
      .ok()?
      .duration_since(std::time::UNIX_EPOCH)
      .ok()?
      .as_secs();
    Some(Source::Theme {
      theme: dir.name.clone(),
      version: version.to_string(),
    })
  })
}

/// Reads the `site.icon` setting and the active theme, then [`current`].
pub async fn current_for(state: &AppState) -> AppResult<Option<Source>> {
  let rows = settings::Entity::find()
    .filter(settings::Column::Key.is_in([KEY, "site.theme"]))
    .all(&state.db)
    .await?;
  let get = |k: &str| rows.iter().find(|r| r.key == k).map(|r| r.value.clone());
  let theme_name = get("site.theme").and_then(|v| v.as_str().map(str::to_owned));
  let theme = state.themes.active(theme_name.as_deref())?;
  Ok(current(state, get(KEY).as_ref(), &theme))
}

/// `<link>` tags of the icon, for the end of `<head>`.
pub fn head_html(source: &Source) -> String {
  let v = source.version();
  format!(
    concat!(
      r#"<link rel="icon" href="{ico}" sizes="48x48">"#,
      r#"<link rel="icon" type="image/png" sizes="32x32" href="{p32}">"#,
      r#"<link rel="icon" type="image/png" sizes="192x192" href="{p192}">"#,
      r#"<link rel="apple-touch-icon" href="{p180}">"#
    ),
    ico = urls::site_icon(IconFile::Ico, &v),
    p32 = urls::site_icon(IconFile::Png(32), &v),
    p192 = urls::site_icon(IconFile::Png(192), &v),
    p180 = urls::site_icon(IconFile::Png(180), &v),
  )
}

/// Adds the icon tags before `</head>`, unless the theme already declares an icon (its own choice wins).
pub fn inject(html: &str, source: &Source) -> String {
  let Some(at) = html.find("</head>") else {
    return html.to_owned();
  };
  if html[..at].contains(r#"rel="icon""#) || html[..at].contains("rel=\"shortcut icon\"") {
    return html.to_owned();
  }
  let tags = head_html(source);
  let mut out = String::with_capacity(html.len() + tags.len());
  out.push_str(&html[..at]);
  out.push_str(&tags);
  out.push_str(&html[at..]);
  out
}

// ---------------------------------------------------------------------------
// Public routes
// ---------------------------------------------------------------------------

/// Path of a file of the current icon.
fn file_path(state: &AppState, source: &Source, file: IconFile) -> Option<PathBuf> {
  match source {
    Source::Uploaded(v) => {
      let path = icons_dir(&state.config.storage_dir)
        .join(v)
        .join(file.name());
      path.is_file().then_some(path)
    }
    Source::Theme { theme, .. } => state
      .themes
      .asset(theme, &format!("{THEME_ICONS}/{}", file.name())),
  }
}

async fn serve(state: &AppState, uri: &Uri, file: IconFile) -> Response {
  let not_found = || (StatusCode::NOT_FOUND, "File not found").into_response();
  let source = match current_for(state).await {
    Ok(Some(source)) => source,
    Ok(None) => return not_found(),
    Err(e) => return e.into_response(),
  };
  let Some(path) = file_path(state, &source, file) else {
    return not_found();
  };
  // A few KB: read whole (the media streaming rule is for originals and derivatives).
  let Ok(bytes) = tokio::fs::read(&path).await else {
    return not_found();
  };
  let versioned = uri
    .query()
    .is_some_and(|q| q.split('&').any(|p| p.starts_with("v=")));
  Response::builder()
    .header(header::CONTENT_TYPE, file.content_type())
    .header(
      header::CACHE_CONTROL,
      if versioned {
        "public, max-age=31536000, immutable"
      } else {
        // `/favicon.ico` requested by browsers without a version: a new icon shows up within the hour.
        "public, max-age=3600"
      },
    )
    .header("x-content-type-options", "nosniff")
    .body(Body::from(bytes))
    .unwrap_or_default()
}

/// `/favicon.ico`
pub async fn favicon(State(state): State<AppState>, uri: Uri) -> Response {
  serve(&state, &uri, IconFile::Ico).await
}

/// `/apple-touch-icon.png` (iOS asks for it at the root when a page declares none).
pub async fn apple_touch(State(state): State<AppState>, uri: Uri) -> Response {
  serve(&state, &uri, IconFile::Png(180)).await
}

/// `/site-icon/{file}`
pub async fn file(
  State(state): State<AppState>,
  uri: Uri,
  UrlPath(name): UrlPath<String>,
) -> Response {
  match IconFile::parse(&name) {
    Some(file) => serve(&state, &uri, file).await,
    None => (StatusCode::NOT_FOUND, "File not found").into_response(),
  }
}

#[cfg(test)]
mod tests {
  use std::io::Cursor;

  use image::DynamicImage;

  use super::*;

  fn encoded(w: u32, h: u32, format: ImageFormat) -> Vec<u8> {
    let img = RgbaImage::from_pixel(w, h, image::Rgba([200, 30, 30, 255]));
    let mut buf = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(img)
      .write_to(&mut buf, format)
      .expect("encode");
    buf.into_inner()
  }

  #[test]
  fn makes_every_size_and_the_ico() {
    let files = generate(&encoded(600, 600, ImageFormat::Png)).expect("generate");
    assert_eq!(files.len(), 5);
    for (file, bytes) in &files {
      let img = image::load_from_memory(bytes).expect("decodable");
      match file {
        IconFile::Png(size) => assert_eq!((img.width(), img.height()), (*size, *size)),
        // The ICO decoder returns its largest frame.
        IconFile::Ico => assert_eq!(img.width(), 48),
      }
    }
  }

  #[test]
  fn fits_a_wide_image_on_a_transparent_square() {
    let files = generate(&encoded(400, 100, ImageFormat::Png)).expect("generate");
    let (_, bytes) = files
      .iter()
      .find(|(f, _)| *f == IconFile::Png(512))
      .expect("512");
    let img = image::load_from_memory(bytes).expect("png").to_rgba8();
    assert_eq!(img.get_pixel(256, 10)[3], 0, "margin above: transparent");
    assert_eq!(
      img.get_pixel(256, 256)[3],
      255,
      "the image itself, whole, in the middle"
    );
    assert_eq!(
      img.get_pixel(2, 256)[3],
      255,
      "nothing cut off on the sides"
    );
  }

  #[test]
  fn refuses_svg_small_and_unreadable_files() {
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512"><script>alert(1)</script></svg>"#;
    assert!(matches!(generate(svg), Err(IconError::Format)));
    assert!(
      generate(&encoded(40, 40, ImageFormat::Png))
        .unwrap_err()
        .to_string()
        .contains("64")
    );
    assert!(generate(b"not an image").is_err());
    assert!(generate(&encoded(300, 200, ImageFormat::Jpeg)).is_ok());
  }

  #[test]
  fn parses_only_the_files_it_makes() {
    for file in all_files() {
      assert_eq!(IconFile::parse(&file.name()), Some(file));
    }
    for bad in [
      "icon-33.png",
      "icon-.png",
      "../favicon.ico",
      "icon-32.png.exe",
      "favicon.png",
    ] {
      assert_eq!(IconFile::parse(bad), None, "{bad}");
    }
  }

  #[test]
  fn versions_are_digits_only() {
    assert_eq!(
      version_of(Some(&json!({"version": "1732"}))),
      Some("1732".into())
    );
    assert_eq!(version_of(Some(&json!({"version": "../x"}))), None);
    assert_eq!(version_of(Some(&json!("1732"))), None);
  }

  #[test]
  fn injects_the_tags_unless_the_theme_has_its_own() {
    let source = Source::Uploaded("42".into());
    let page = inject(
      "<html><head><title>x</title></head><body></body></html>",
      &source,
    );
    assert!(
      page.contains(r#"<link rel="apple-touch-icon" href="/site-icon/icon-180.png?v=42"></head>"#),
      "{page}"
    );
    assert!(page.contains(r#"href="/favicon.ico?v=42""#), "{page}");
    let own = r#"<html><head><link rel="icon" href="/x.png"></head></html>"#;
    assert_eq!(inject(own, &source), own);
  }

  #[tokio::test]
  async fn installs_a_version_then_removes_the_old_ones() {
    let dir = tempfile::tempdir().expect("tmp");
    let files = generate(&encoded(128, 128, ImageFormat::Png)).expect("generate");
    let first = install(dir.path(), files.clone()).await.expect("install");
    let second = install(dir.path(), files).await.expect("install");
    assert_ne!(first, second);
    remove_others(dir.path(), Some(&second)).await;
    let root = icons_dir(dir.path());
    assert!(!root.join(&first).exists());
    assert!(root.join(&second).join("icon-512.png").is_file());
    assert!(root.join(&second).join("favicon.ico").is_file());
  }
}

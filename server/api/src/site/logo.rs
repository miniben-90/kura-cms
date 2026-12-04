//! Site logo, `docs/THEMES.md` "Site logo".
//!
//! Uploaded from the backoffice (Site → Site publication, `POST /api/site/logo/{variant}`): the **logo**, and optionally
//! a **dark** variant that themes show when the visitor's system is in dark mode (a dark logo would vanish on a dark
//! page). PNG, JPEG or WebP (never SVG, `upload.rs`); every file is made **once**, at upload: PNGs (transparency kept) of
//! 64, 128 and 192 px high, never enlarged (a smaller original gives its own height instead of the larger ones), enough
//! for a header logo up to 64 CSS px high on screens of density 3.
//!
//! Files: `{STORAGE_DIR}/site/logo/<variant>/<version>/<height>.png`; settings `site.logo` and `site.logo_dark`
//! (`{"version", "width", "height"}`: the original's size, written only here: the settings API refuses them).
//!
//! Templates get `site.logo` (`None` without a logo; a dark variant alone is ignored): `src`, `srcset` (`w` descriptors),
//! `width` and `height` (of the largest file, for the aspect ratio), and `dark` (same fields, or `None`).
//! Public URLs (`urls.rs`): `/site-logo/{variant}-{height}.png?v=…`, cached for a year.

use std::path::{Path, PathBuf};

use axum::{
  body::Body,
  extract::{Path as UrlPath, State},
  http::{StatusCode, Uri, header},
  response::{IntoResponse, Response},
};
use entity::settings;
use image::{ImageFormat, imageops::FilterType};
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};
use serde::Serialize;
use serde_json::{Value, json};
use utoipa::ToSchema;

use super::upload::{self, UploadError, png, valid_version};
use crate::{error::AppResult, state::AppState, urls};

/// Largest accepted upload.
pub const MAX_BYTES: usize = 5 * 1024 * 1024;
/// The original must be at least this high (a smaller logo would be blurry in any header).
pub const MIN_HEIGHT: u32 = 48;
/// Heights made at upload (those not above the original's).
pub const HEIGHTS: [u32; 3] = [64, 128, 192];
/// Message of a refused format ([`UploadError::Format`]; the icon's names GIF, which a logo does not accept).
pub const FORMAT_MESSAGE: &str = "PNG, JPEG or WebP image expected (SVG is not accepted)";
/// Widest accepted logo, as a multiple of its height (bounds the width of the files).
pub const MAX_RATIO: u32 = 12;

/// The logo, or its variant for dark mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
  Light,
  Dark,
}

impl Variant {
  pub const ALL: [Variant; 2] = [Variant::Light, Variant::Dark];

  /// Name in the URLs: `light`, `dark`.
  pub fn name(self) -> &'static str {
    match self {
      Self::Light => "light",
      Self::Dark => "dark",
    }
  }

  pub fn parse(name: &str) -> Option<Self> {
    Self::ALL.into_iter().find(|v| v.name() == name)
  }

  /// Setting key.
  pub fn key(self) -> &'static str {
    match self {
      Self::Light => "site.logo",
      Self::Dark => "site.logo_dark",
    }
  }

  /// Whether `key` is the setting of a variant (refused by the settings API).
  pub fn is_key(key: &str) -> bool {
    Self::ALL.iter().any(|v| v.key() == key)
  }
}

// ---------------------------------------------------------------------------
// Making the files
// ---------------------------------------------------------------------------

/// Files of an uploaded logo: the original's size, and a PNG per height.
#[derive(Debug, Clone)]
pub struct Generated {
  pub width: u32,
  pub height: u32,
  pub files: Vec<(u32, Vec<u8>)>,
}

/// Heights made for an original `height` px high: those of [`HEIGHTS`] not above it, and its own if it is smaller than
/// the largest (a 100 px logo gives 64 and 100).
pub fn heights_for(height: u32) -> Vec<u32> {
  let mut out: Vec<u32> = HEIGHTS.into_iter().filter(|&h| h <= height).collect();
  let largest = HEIGHTS[HEIGHTS.len() - 1];
  if height < largest && !out.contains(&height) {
    out.push(height);
  }
  out
}

/// Width of the file `h` px high of a `width`×`height` original (at least 1).
pub fn width_at(width: u32, height: u32, h: u32) -> u32 {
  ((u64::from(width) * u64::from(h) + u64::from(height) / 2) / u64::from(height)).max(1) as u32
}

/// Makes every file of the logo from the uploaded image. Blocking: run it through `Media::blocking`.
pub fn generate(bytes: &[u8]) -> Result<Generated, UploadError> {
  let img = upload::decode(
    bytes,
    &[ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::WebP],
    |w, h| {
      if h < MIN_HEIGHT {
        return Err(format!(
          "{w}×{h} px image: at least {MIN_HEIGHT} px high expected (192 px or more recommended)"
        ));
      }
      if w > h.saturating_mul(MAX_RATIO) {
        return Err(format!(
          "{w}×{h} px image: a logo at most {MAX_RATIO} times wider than high expected"
        ));
      }
      Ok(())
    },
  )?;
  let rgba = img.to_rgba8();
  let (width, height) = rgba.dimensions();
  let files = heights_for(height)
    .into_iter()
    .map(|h| {
      let resized = if h == height {
        rgba.clone()
      } else {
        image::imageops::resize(&rgba, width_at(width, height, h), h, FilterType::Lanczos3)
      };
      Ok((h, png(&resized)?))
    })
    .collect::<Result<Vec<_>, String>>()?;
  Ok(Generated {
    width,
    height,
    files,
  })
}

// ---------------------------------------------------------------------------
// Storage
// ---------------------------------------------------------------------------

fn variant_dir(storage_dir: &Path, variant: Variant) -> PathBuf {
  storage_dir.join("site").join("logo").join(variant.name())
}

fn file_name(h: u32) -> String {
  format!("{h}.png")
}

/// An installed logo: the setting of a variant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
  pub version: String,
  /// Size of the original.
  pub width: u32,
  pub height: u32,
}

impl Installed {
  /// From the setting value; `None` if it is missing or not one this module wrote.
  pub fn from_setting(value: Option<&Value>) -> Option<Self> {
    let value = value?;
    let version = value
      .get("version")?
      .as_str()
      .filter(|v| valid_version(v))?;
    let dim = |k: &str| {
      value
        .get(k)?
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .filter(|&n| n > 0)
    };
    Some(Self {
      version: version.to_owned(),
      width: dim("width")?,
      height: dim("height")?,
    })
  }

  pub fn setting_value(&self) -> Value {
    json!({ "version": self.version, "width": self.width, "height": self.height })
  }

  fn heights(&self) -> Vec<u32> {
    heights_for(self.height)
  }

  /// The public description of this logo.
  pub fn image(&self, variant: Variant) -> LogoImage {
    let heights = self.heights();
    let url = |h: u32| urls::site_logo(variant.name(), h, &self.version);
    let largest = heights.iter().copied().max().unwrap_or(self.height);
    LogoImage {
      src: url(largest),
      srcset: heights
        .iter()
        .map(|&h| format!("{} {}w", url(h), width_at(self.width, self.height, h)))
        .collect::<Vec<_>>()
        .join(", "),
      width: width_at(self.width, self.height, largest),
      height: largest,
    }
  }
}

/// Writes the files of a new version; returns the installed logo.
pub async fn install(
  storage_dir: &Path,
  variant: Variant,
  generated: Generated,
) -> std::io::Result<Installed> {
  let named: Vec<(String, Vec<u8>)> = generated
    .files
    .into_iter()
    .map(|(h, bytes)| (file_name(h), bytes))
    .collect();
  let version = upload::install(&variant_dir(storage_dir, variant), &named).await?;
  Ok(Installed {
    version,
    width: generated.width,
    height: generated.height,
  })
}

/// Removes every version folder of `variant` except `keep` (`None`: all of them).
pub async fn remove_others(storage_dir: &Path, variant: Variant, keep: Option<&str>) {
  upload::remove_others(&variant_dir(storage_dir, variant), keep).await;
}

// ---------------------------------------------------------------------------
// Current logo
// ---------------------------------------------------------------------------

/// A logo as templates and the administration see it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct LogoImage {
  /// URL of the largest file.
  pub src: String,
  /// Every file, with its width (`url 128w, …`): give `sizes` the displayed width.
  pub srcset: String,
  /// Size of the largest file (its aspect ratio is the logo's).
  pub width: u32,
  pub height: u32,
}

/// `site.logo` of the templates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SiteLogo {
  #[serde(flatten)]
  pub light: LogoImage,
  /// For dark mode (`prefers-color-scheme: dark`), if one was uploaded.
  pub dark: Option<LogoImage>,
}

/// The installed variant whose files exist (`setting`: its setting value).
pub fn installed(state: &AppState, variant: Variant, setting: Option<&Value>) -> Option<Installed> {
  Installed::from_setting(setting).filter(|i| {
    variant_dir(&state.config.storage_dir, variant)
      .join(&i.version)
      .is_dir()
  })
}

/// `site.logo` from the settings rows (`key` → value): `None` without a logo (a dark variant alone is not a logo).
pub fn current(state: &AppState, setting: impl Fn(&str) -> Option<Value>) -> Option<SiteLogo> {
  let light = installed(
    state,
    Variant::Light,
    setting(Variant::Light.key()).as_ref(),
  )?;
  let dark = installed(state, Variant::Dark, setting(Variant::Dark.key()).as_ref());
  Some(SiteLogo {
    light: light.image(Variant::Light),
    dark: dark.map(|d| d.image(Variant::Dark)),
  })
}

/// Reads the setting of `variant`, then [`installed`].
pub async fn installed_for(state: &AppState, variant: Variant) -> AppResult<Option<Installed>> {
  let row = settings::Entity::find()
    .filter(settings::Column::Key.eq(variant.key()))
    .one(&state.db)
    .await?;
  Ok(installed(state, variant, row.as_ref().map(|r| &r.value)))
}

// ---------------------------------------------------------------------------
// Public route
// ---------------------------------------------------------------------------

/// `light-128.png` → (variant, height); anything else: `None`.
fn parse_file(name: &str) -> Option<(Variant, u32)> {
  let (variant, rest) = name.strip_suffix(".png")?.split_once('-')?;
  let h: u32 = rest.parse().ok()?;
  (rest == h.to_string()).then_some(())?;
  Some((Variant::parse(variant)?, h))
}

/// `/site-logo/{variant}-{height}.png`: a file of the current logo (404 for a height it does not have).
pub async fn file(
  State(state): State<AppState>,
  uri: Uri,
  UrlPath(name): UrlPath<String>,
) -> Response {
  let not_found = || (StatusCode::NOT_FOUND, "File not found").into_response();
  let Some((variant, h)) = parse_file(&name) else {
    return not_found();
  };
  let installed = match installed_for(&state, variant).await {
    Ok(Some(i)) => i,
    Ok(None) => return not_found(),
    Err(e) => return e.into_response(),
  };
  if !installed.heights().contains(&h) {
    return not_found();
  }
  let path = variant_dir(&state.config.storage_dir, variant)
    .join(&installed.version)
    .join(file_name(h));
  // A few KB to a few hundred: read whole (the media streaming rule is for originals and derivatives).
  let Ok(bytes) = tokio::fs::read(&path).await else {
    return not_found();
  };
  // Only the current version is cached for long: an old URL (`v=` of a replaced logo) gets the new file, briefly.
  let current = uri.query().is_some_and(|q| {
    q.split('&')
      .any(|p| p == format!("v={}", installed.version))
  });
  Response::builder()
    .header(header::CONTENT_TYPE, "image/png")
    .header(
      header::CACHE_CONTROL,
      if current {
        "public, max-age=31536000, immutable"
      } else {
        "public, max-age=300"
      },
    )
    .header("x-content-type-options", "nosniff")
    .body(Body::from(bytes))
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
  use std::io::Cursor;

  use image::{DynamicImage, RgbaImage};

  use super::*;

  fn encoded(w: u32, h: u32, format: ImageFormat) -> Vec<u8> {
    let img = RgbaImage::from_pixel(w, h, image::Rgba([20, 30, 200, 255]));
    let mut buf = Cursor::new(Vec::new());
    let img = if format == ImageFormat::Jpeg {
      DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(img).to_rgb8())
    } else {
      DynamicImage::ImageRgba8(img)
    };
    img.write_to(&mut buf, format).expect("encode");
    buf.into_inner()
  }

  #[test]
  fn makes_each_height_never_enlarged() {
    assert_eq!(heights_for(600), [64, 128, 192]);
    assert_eq!(heights_for(192), [64, 128, 192]);
    assert_eq!(heights_for(100), [64, 100]);
    assert_eq!(heights_for(48), [48]);
    assert_eq!(heights_for(64), [64]);

    let g = generate(&encoded(900, 300, ImageFormat::Png)).expect("generate");
    assert_eq!((g.width, g.height), (900, 300));
    let sizes: Vec<(u32, u32)> = g
      .files
      .iter()
      .map(|(_, b)| {
        let img = image::load_from_memory(b).expect("png");
        (img.width(), img.height())
      })
      .collect();
    assert_eq!(sizes, [(192, 64), (384, 128), (576, 192)]);
    assert!(generate(&encoded(300, 100, ImageFormat::Jpeg)).is_ok());
    assert!(generate(&encoded(300, 100, ImageFormat::WebP)).is_ok());
  }

  #[test]
  fn refuses_svg_gif_tiny_too_wide_and_unreadable_files() {
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="512" height="128"><script>alert(1)</script></svg>"#;
    assert!(matches!(generate(svg), Err(UploadError::Format)));
    assert!(matches!(
      generate(&encoded(300, 100, ImageFormat::Gif)),
      Err(UploadError::Format)
    ));
    assert!(
      generate(&encoded(400, 40, ImageFormat::Png))
        .unwrap_err()
        .to_string()
        .contains("48 px high")
    );
    assert!(
      generate(&encoded(1300, 100, ImageFormat::Png))
        .unwrap_err()
        .to_string()
        .contains("12 times")
    );
    assert!(generate(b"not an image").is_err());
  }

  #[test]
  fn describes_the_files_for_templates() {
    let installed = Installed {
      version: "42".into(),
      width: 1000,
      height: 400,
    };
    let image = installed.image(Variant::Dark);
    assert_eq!(image.src, "/site-logo/dark-192.png?v=42");
    assert_eq!(
      image.srcset,
      "/site-logo/dark-64.png?v=42 160w, /site-logo/dark-128.png?v=42 320w, /site-logo/dark-192.png?v=42 480w"
    );
    assert_eq!((image.width, image.height), (480, 192));
    assert_eq!(
      Installed::from_setting(Some(&installed.setting_value())),
      Some(installed)
    );
  }

  #[test]
  fn settings_and_file_names_are_strict() {
    for bad in [
      json!({"version": "../x", "width": 10, "height": 10}),
      json!({"version": "1", "width": 0, "height": 10}),
      json!({"version": "1", "height": 10}),
      json!("1"),
    ] {
      assert_eq!(Installed::from_setting(Some(&bad)), None, "{bad}");
    }
    assert_eq!(parse_file("light-128.png"), Some((Variant::Light, 128)));
    assert_eq!(parse_file("dark-64.png"), Some((Variant::Dark, 64)));
    for bad in [
      "light-0128.png",
      "other-64.png",
      "light-64.webp",
      "light-.png",
      "../light-64.png",
      "light-+64.png",
    ] {
      assert_eq!(parse_file(bad), None, "{bad}");
    }
  }

  #[tokio::test]
  async fn installs_a_version_then_removes_the_old_ones() {
    let dir = tempfile::tempdir().expect("tmp");
    let g = generate(&encoded(300, 100, ImageFormat::Png)).expect("generate");
    let first = install(dir.path(), Variant::Light, g.clone())
      .await
      .expect("install");
    let second = install(dir.path(), Variant::Light, g)
      .await
      .expect("install");
    assert_ne!(first.version, second.version);
    remove_others(dir.path(), Variant::Light, Some(&second.version)).await;
    let root = variant_dir(dir.path(), Variant::Light);
    assert!(!root.join(&first.version).exists());
    assert_eq!(heights_for(100), [64, 100]);
    assert!(root.join(&second.version).join("100.png").is_file());
    assert!(root.join(&second.version).join("64.png").is_file());
  }
}

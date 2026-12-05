//! Media pipeline: formats, metadata, image processing, storage.
//!
//! Supported formats: JPEG, PNG, TIFF, GIF, WebP, and RAW (through the embedded JPEG preview).
//! Original files are never modified; derivatives (JPEG/WebP, sRGB, without
//! metadata) are generated on demand, then cached.

pub mod memory;
pub mod metadata;
pub mod processor;
pub mod raw;
pub mod service;
pub mod storage;

use serde::Serialize;
use utoipa::ToSchema;

use crate::error::AppError;

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

#[derive(Debug, thiserror::Error)]
pub enum MediaError {
  /// Format we cannot process (415).
  #[error("{0}")]
  Unsupported(String),
  /// Recognized file, but unreadable or corrupt (422).
  #[error("{0}")]
  Corrupt(String),
  /// Decoded image too large (422).
  #[error("{0}")]
  TooLarge(String),
  #[error(transparent)]
  Io(#[from] std::io::Error),
  #[error(transparent)]
  Internal(#[from] anyhow::Error),
}

impl From<MediaError> for AppError {
  fn from(e: MediaError) -> Self {
    match e {
      MediaError::Unsupported(m) => Self::UnsupportedMedia(m),
      MediaError::Corrupt(m) | MediaError::TooLarge(m) => Self::Unprocessable(m),
      MediaError::Io(e) => Self::Internal(e.into()),
      MediaError::Internal(e) => Self::Internal(e),
    }
  }
}

// ---------------------------------------------------------------------------
// Source file formats
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceKind {
  Jpeg,
  Png,
  Tiff,
  Gif,
  WebP,
  /// Camera RAW file: its embedded JPEG preview is used.
  Raw,
}

const RAW_EXTENSIONS: &[&str] = &[
  "cr2", "cr3", "crw", "nef", "nrw", "arw", "srf", "sr2", "dng", "orf", "rw2", "raf", "pef", "srw",
  "3fr", "erf", "kdc", "mrw", "raw", "rwl", "x3f", "dcr", "iiq",
];

/// Detects the format from the name and the first bytes. RAW files are identified by
/// their extension first: most are disguised TIFFs and would otherwise be decoded wrongly.
pub fn detect(filename: &str, head: &[u8]) -> Option<SourceKind> {
  let ext = filename
    .rsplit_once('.')
    .map(|(_, e)| e.to_ascii_lowercase());
  if ext.as_deref().is_some_and(|e| RAW_EXTENSIONS.contains(&e)) {
    return Some(SourceKind::Raw);
  }
  if head.starts_with(&[0xFF, 0xD8, 0xFF]) {
    Some(SourceKind::Jpeg)
  } else if head.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
    Some(SourceKind::Png)
  } else if head.starts_with(b"II*\0") || head.starts_with(b"MM\0*") {
    Some(SourceKind::Tiff)
  } else if head.starts_with(b"GIF87a") || head.starts_with(b"GIF89a") {
    Some(SourceKind::Gif)
  } else if head.len() >= 12 && &head[0..4] == b"RIFF" && &head[8..12] == b"WEBP" {
    Some(SourceKind::WebP)
  } else {
    None
  }
}

// ---------------------------------------------------------------------------
// Derivative presets and variants
// ---------------------------------------------------------------------------

/// Koken presets: the image fits in a square of `box_size` pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Preset {
  Tiny,
  Small,
  Medium,
  MediumLarge,
  Large,
  Xlarge,
  Huge,
}

impl Preset {
  pub const ALL: [Self; 7] = [
    Self::Tiny,
    Self::Small,
    Self::Medium,
    Self::MediumLarge,
    Self::Large,
    Self::Xlarge,
    Self::Huge,
  ];

  pub fn name(self) -> &'static str {
    match self {
      Self::Tiny => "tiny",
      Self::Small => "small",
      Self::Medium => "medium",
      Self::MediumLarge => "medium_large",
      Self::Large => "large",
      Self::Xlarge => "xlarge",
      Self::Huge => "huge",
    }
  }

  pub fn parse(s: &str) -> Option<Self> {
    Self::ALL.into_iter().find(|p| p.name() == s)
  }

  /// Side of the square the image fits in (pixels).
  pub fn box_size(self) -> u32 {
    match self {
      Self::Tiny => 60,
      Self::Small => 100,
      Self::Medium => 480,
      Self::MediumLarge => 800,
      Self::Large => 1024,
      Self::Xlarge => 1600,
      Self::Huge => 2048,
    }
  }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OutFormat {
  Jpeg,
  WebP,
}

impl OutFormat {
  pub fn ext(self) -> &'static str {
    match self {
      Self::Jpeg => "jpg",
      Self::WebP => "webp",
    }
  }
  pub fn content_type(self) -> &'static str {
    match self {
      Self::Jpeg => "image/jpeg",
      Self::WebP => "image/webp",
    }
  }
}

/// A precise derivative: `medium.jpg`, `small-crop.webp`, `large@2x.jpg`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Variant {
  pub preset: Preset,
  /// Square crop centered on the focal point (otherwise the image simply fits in the box).
  pub crop: bool,
  /// Double resolution (`@2x`), never exceeding the size of the original.
  pub hires: bool,
  pub format: OutFormat,
}

impl Variant {
  pub fn new(preset: Preset, format: OutFormat) -> Self {
    Self {
      preset,
      crop: false,
      hires: false,
      format,
    }
  }

  /// `medium.jpg`, `small-crop@2x.webp`…
  pub fn file_name(&self) -> String {
    format!(
      "{}{}{}.{}",
      self.preset.name(),
      if self.crop { "-crop" } else { "" },
      if self.hires { "@2x" } else { "" },
      self.format.ext()
    )
  }

  pub fn parse(s: &str) -> Option<Self> {
    let (stem, ext) = s.rsplit_once('.')?;
    let format = match ext {
      "jpg" | "jpeg" => OutFormat::Jpeg,
      "webp" => OutFormat::WebP,
      _ => return None,
    };
    let (stem, hires) = stem
      .strip_suffix("@2x")
      .map_or((stem, false), |s| (s, true));
    let (stem, crop) = stem
      .strip_suffix("-crop")
      .map_or((stem, false), |s| (s, true));
    Some(Self {
      preset: Preset::parse(stem)?,
      crop,
      hires,
      format,
    })
  }

  /// Side of the target square, in pixels.
  pub fn target_box(&self) -> u32 {
    self.preset.box_size() * if self.hires { 2 } else { 1 }
  }
}

/// Box of the **master** of a photo (`processor::Master`), the largest preset: every variant the themes' `srcset`
/// lists (medium to huge) is cut from it instead of decoding the original again.
pub const MASTER_BOX: u32 = 2048;
/// Cache file of the master. Not a [`Variant`] name, so never served (`Variant::parse` refuses it).
pub const MASTER_NAME: &str = "master.jpg";

/// Dimensions of a "fit in the box" derivative (`box_size` px): never upscaled.
/// Single source, shared by image processing and the themes' `srcset`.
pub fn fit_dims(box_size: u32, sw: u32, sh: u32) -> (u32, u32) {
  let scale = (f64::from(box_size) / f64::from(sw.max(1)))
    .min(f64::from(box_size) / f64::from(sh.max(1)))
    .min(1.0);
  (
    ((f64::from(sw) * scale).round() as u32).max(1),
    ((f64::from(sh) * scale).round() as u32).max(1),
  )
}

// ---------------------------------------------------------------------------
// URLs exposed by the API
// ---------------------------------------------------------------------------

/// URL of each preset. The `v` parameter changes when the file or the focal point changes,
/// which allows an "immutable" browser cache.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct MediaUrls {
  pub tiny: String,
  pub small: String,
  pub medium: String,
  pub medium_large: String,
  pub large: String,
  pub xlarge: String,
  pub huge: String,
}

impl MediaUrls {
  pub fn new(internal_id: &str, version: i64, format: OutFormat) -> Self {
    let url = |p: Preset| {
      format!(
        "/media/{internal_id}/{}.{}?v={version}",
        p.name(),
        format.ext()
      )
    };
    Self {
      tiny: url(Preset::Tiny),
      small: url(Preset::Small),
      medium: url(Preset::Medium),
      medium_large: url(Preset::MediumLarge),
      large: url(Preset::Large),
      xlarge: url(Preset::Xlarge),
      huge: url(Preset::Huge),
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn detects_formats_by_magic_bytes_and_raw_by_extension() {
    assert_eq!(
      detect("a.jpg", &[0xFF, 0xD8, 0xFF, 0xE0]),
      Some(SourceKind::Jpeg)
    );
    assert_eq!(
      detect("a.png", &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]),
      Some(SourceKind::Png)
    );
    assert_eq!(detect("a.tif", b"II*\0rest"), Some(SourceKind::Tiff));
    assert_eq!(detect("a.tif", b"MM\0*rest"), Some(SourceKind::Tiff));
    assert_eq!(detect("a.gif", b"GIF89a.."), Some(SourceKind::Gif));
    assert_eq!(
      detect("a.webp", b"RIFF\0\0\0\0WEBPVP8 "),
      Some(SourceKind::WebP)
    );
    // A RAW is a disguised TIFF: the extension wins over the magic bytes.
    assert_eq!(detect("IMG_0001.CR2", b"II*\0"), Some(SourceKind::Raw));
    assert_eq!(detect("DSC.NEF", b"MM\0*"), Some(SourceKind::Raw));
    assert_eq!(detect("clip.mp4", b"\0\0\0\x18ftyp"), None);
    assert_eq!(detect("note.txt", b"hello"), None);
  }

  #[test]
  fn fit_dims_never_upscales() {
    assert_eq!(fit_dims(480, 6000, 4000), (480, 320));
    assert_eq!(fit_dims(480, 4000, 6000), (320, 480));
    assert_eq!(fit_dims(2048, 100, 80), (100, 80));
    assert_eq!(fit_dims(100, 1, 1), (1, 1));
    assert_eq!(fit_dims(60, 6000, 1), (60, 1));
  }

  #[test]
  fn variant_names_round_trip() {
    for name in [
      "medium.jpg",
      "small-crop.webp",
      "large@2x.jpg",
      "tiny-crop@2x.webp",
      "medium_large.jpg",
    ] {
      assert_eq!(Variant::parse(name).unwrap().file_name(), name);
    }
    assert_eq!(
      Variant::parse("medium.jpeg").unwrap().file_name(),
      "medium.jpg"
    );
    for bad in [
      "",
      "medium",
      "medium.png",
      "huge2.jpg",
      "../etc.jpg",
      "medium@3x.jpg",
      "crop.jpg",
    ] {
      assert!(Variant::parse(bad).is_none(), "{bad}");
    }
    let v = Variant::parse("small@2x.jpg").unwrap();
    assert_eq!(v.target_box(), 200);
  }
}

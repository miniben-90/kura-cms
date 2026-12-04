//! Images uploaded for the site itself (the icon, `icon.rs`; the logo, `logo.rs`): decoding with limits, and the
//! versioned folders their files are written to.
//!
//! Only PNG, JPEG, WebP and GIF are decoded, **never SVG** (it can hold scripts and would be served from the site's
//! origin). The size is checked before the pixels are decoded (decompression bombs) and the EXIF orientation applied.
//! Every file is made once, at upload, re-encoded (no metadata of the original survives).
//!
//! A new image is written to a new folder `<root>/<version>/` (a temporary folder renamed at the end), then its setting
//! switches to it, then the old folders are removed: a page never points to a half-written image.

use std::{io::Cursor, path::Path};

use image::{
  DynamicImage, ExtendedColorType, ImageFormat, ImageReader, Limits, RgbaImage,
  codecs::png::PngEncoder,
};

/// Largest accepted image (pixels), against decompression bombs.
const MAX_PIXELS: u64 = 40_000_000;

/// Why an uploaded image cannot be used (the message is for the user).
#[derive(Debug, thiserror::Error)]
pub enum UploadError {
  #[error("PNG, JPEG, WebP or GIF image expected (SVG is not accepted)")]
  Format,
  #[error("{0}")]
  Unusable(String),
}

impl From<String> for UploadError {
  fn from(message: String) -> Self {
    Self::Unusable(message)
  }
}

/// Decodes an uploaded image of one of `formats`, oriented; `check(width, height)` refuses a size before the pixels are
/// decoded (its message is for the user). Blocking: run it through `Media::blocking`.
pub fn decode(
  bytes: &[u8],
  formats: &[ImageFormat],
  check: impl Fn(u32, u32) -> Result<(), String>,
) -> Result<DynamicImage, UploadError> {
  let mut reader = ImageReader::new(Cursor::new(bytes))
    .with_guessed_format()
    .map_err(|_| "unreadable image".to_string())?;
  if !reader.format().is_some_and(|f| formats.contains(&f)) {
    return Err(UploadError::Format);
  }
  let mut limits = Limits::default();
  limits.max_alloc = Some(MAX_PIXELS * 4 + (16 << 20));
  reader.limits(limits);
  let mut decoder = reader
    .into_decoder()
    .map_err(|_| "unreadable image".to_string())?;
  let (w, h) = image::ImageDecoder::dimensions(&decoder);
  if u64::from(w) * u64::from(h) > MAX_PIXELS {
    return Err(format!("{w}×{h} px image: too large").into());
  }
  let orientation = image::ImageDecoder::orientation(&mut decoder).ok();
  // Checked on the displayed size (a portrait photo stored sideways has its sides swapped by the orientation).
  let (dw, dh) = {
    use image::metadata::Orientation::{Rotate90, Rotate90FlipH, Rotate270, Rotate270FlipH};
    match orientation {
      Some(Rotate90 | Rotate270 | Rotate90FlipH | Rotate270FlipH) => (h, w),
      _ => (w, h),
    }
  };
  check(dw, dh)?;
  let mut img = DynamicImage::from_decoder(decoder).map_err(|_| "unreadable image".to_string())?;
  if let Some(o) = orientation {
    img.apply_orientation(o);
  }
  Ok(img)
}

/// PNG of an RGBA image (keeps transparency).
pub fn png(img: &RgbaImage) -> Result<Vec<u8>, String> {
  let mut buf = Vec::new();
  image::ImageEncoder::write_image(
    PngEncoder::new(&mut buf),
    img.as_raw(),
    img.width(),
    img.height(),
    ExtendedColorType::Rgba8,
  )
  .map_err(|e| e.to_string())?;
  Ok(buf)
}

/// A version is a folder name: digits only (no path traversal through a setting).
pub fn valid_version(v: &str) -> bool {
  !v.is_empty() && v.len() <= 24 && v.bytes().all(|b| b.is_ascii_digit())
}

/// Writes the files of a new version under `root` (in a temporary folder renamed at the end); returns the version.
pub async fn install(root: &Path, files: &[(String, Vec<u8>)]) -> std::io::Result<String> {
  tokio::fs::create_dir_all(root).await?;
  // Milliseconds, then the next free number: two uploads in the same millisecond do not share a folder.
  let mut stamp = chrono::Utc::now().timestamp_millis().max(1);
  while tokio::fs::try_exists(root.join(stamp.to_string())).await? {
    stamp += 1;
  }
  let version = stamp.to_string();
  let tmp = root.join(format!(".tmp-{version}"));
  tokio::fs::create_dir_all(&tmp).await?;
  let written = async {
    for (name, bytes) in files {
      tokio::fs::write(tmp.join(name), bytes).await?;
    }
    tokio::fs::rename(&tmp, root.join(&version)).await
  }
  .await;
  if let Err(e) = written {
    let _ = tokio::fs::remove_dir_all(&tmp).await;
    return Err(e);
  }
  Ok(version)
}

/// Removes every version folder of `root` except `keep` (after the setting has switched; `None`: all of them).
pub async fn remove_others(root: &Path, keep: Option<&str>) {
  let Ok(mut entries) = tokio::fs::read_dir(root).await else {
    return;
  };
  while let Ok(Some(entry)) = entries.next_entry().await {
    let name = entry.file_name();
    if Some(name.to_string_lossy().as_ref()) != keep
      && let Err(e) = tokio::fs::remove_dir_all(entry.path()).await
    {
      tracing::warn!(error = %e, path = %entry.path().display(), "old site image not removed");
    }
  }
}

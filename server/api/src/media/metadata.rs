//! Reads a file's metadata: EXIF (camera, date, GPS, orientation) and IPTC
//! (title, caption, keywords, author) for JPEGs.

use std::{
  fs::File,
  io::{BufReader, Read},
  path::Path,
};

use chrono::{DateTime, FixedOffset, NaiveDateTime, TimeZone};
use exif::{In, Reader, Tag, Value};
use serde::Serialize;
use utoipa::ToSchema;

use super::SourceKind;

#[derive(Debug, Default, Clone, Serialize, ToSchema)]
pub struct Camera {
  pub make: Option<String>,
  pub model: Option<String>,
  pub lens_model: Option<String>,
  /// Actual focal length, in millimeters.
  pub focal_length: Option<f64>,
  /// Aperture (e.g. 2.8 for f/2.8).
  pub f_number: Option<f64>,
  /// Readable exposure time ("1/250", "30 s").
  pub exposure_time: Option<String>,
  pub iso: Option<u32>,
  /// Exposure compensation, in EV.
  pub exposure_bias: Option<f64>,
  pub software: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub struct Gps {
  pub latitude: f64,
  pub longitude: f64,
  /// Altitude in meters.
  pub altitude: Option<f64>,
}

#[derive(Debug, Default, Clone, Serialize, ToSchema)]
pub struct Iptc {
  pub title: Option<String>,
  pub caption: Option<String>,
  pub creator: Option<String>,
  pub copyright: Option<String>,
  pub keywords: Vec<String>,
}

#[derive(Debug, Default, Clone)]
pub struct Metadata {
  /// EXIF orientation (1 to 8).
  pub orientation: Option<u8>,
  pub captured_at: Option<DateTime<FixedOffset>>,
  pub camera: Camera,
  pub gps: Option<Gps>,
  /// `ImageDescription` EXIF.
  pub description: Option<String>,
  pub has_exif: bool,
  pub has_iptc: bool,
  pub iptc: Iptc,
}

/// Reads the metadata; for a file without metadata or an unreadable one, returns empty values.
pub fn read(path: &Path, kind: SourceKind) -> Metadata {
  let mut meta = Metadata::default();
  read_exif(path, &mut meta);
  if kind == SourceKind::Jpeg
    && let Some(iptc) = read_iptc(path)
  {
    meta.has_iptc = true;
    meta.iptc = iptc;
  }
  meta
}

// ---------------------------------------------------------------------------
// EXIF
// ---------------------------------------------------------------------------

fn ascii(exif: &exif::Exif, tag: Tag) -> Option<String> {
  match &exif.get_field(tag, In::PRIMARY)?.value {
    Value::Ascii(parts) => {
      let s = String::from_utf8_lossy(parts.first()?)
        .trim_matches(|c: char| c == '\0' || c.is_whitespace())
        .to_owned();
      (!s.is_empty()).then_some(s)
    }
    _ => None,
  }
}

fn rational(exif: &exif::Exif, tag: Tag) -> Option<f64> {
  match &exif.get_field(tag, In::PRIMARY)?.value {
    Value::Rational(v) => v.first().filter(|r| r.denom != 0).map(|r| r.to_f64()),
    Value::SRational(v) => v.first().filter(|r| r.denom != 0).map(|r| r.to_f64()),
    _ => None,
  }
}

fn dms(exif: &exif::Exif, tag: Tag, ref_tag: Tag, negative: char) -> Option<f64> {
  let Value::Rational(v) = &exif.get_field(tag, In::PRIMARY)?.value else {
    return None;
  };
  if v.len() < 3 || v.iter().any(|r| r.denom == 0) {
    return None;
  }
  let deg = v[0].to_f64() + v[1].to_f64() / 60.0 + v[2].to_f64() / 3600.0;
  let sign = if ascii(exif, ref_tag).is_some_and(|r| r.starts_with(negative)) {
    -1.0
  } else {
    1.0
  };
  Some(sign * deg)
}

fn exposure_label(seconds: f64) -> String {
  if seconds >= 1.0 {
    format!("{} s", (seconds * 10.0).round() / 10.0)
  } else if seconds > 0.0 {
    format!("1/{}", (1.0 / seconds).round() as u64)
  } else {
    "0 s".into()
  }
}

/// `+02:00` → offset; missing or unreadable: UTC.
fn parse_offset(s: &str) -> FixedOffset {
  let s = s.trim();
  let (sign, rest) = match s.as_bytes().first() {
    Some(b'+') => (1, &s[1..]),
    Some(b'-') => (-1, &s[1..]),
    _ => return FixedOffset::east_opt(0).expect("UTC"),
  };
  let mut parts = rest.split(':');
  let h: i32 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
  let m: i32 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
  FixedOffset::east_opt(sign * (h * 3600 + m * 60))
    .unwrap_or_else(|| FixedOffset::east_opt(0).expect("UTC"))
}

fn read_exif(path: &Path, meta: &mut Metadata) {
  let Ok(file) = File::open(path) else { return };
  let Ok(exif) = Reader::new().read_from_container(&mut BufReader::new(file)) else {
    return;
  };
  meta.has_exif = exif.fields().next().is_some();

  meta.orientation = exif
    .get_field(Tag::Orientation, In::PRIMARY)
    .and_then(|f| f.value.get_uint(0))
    .and_then(|o| u8::try_from(o).ok())
    .filter(|o| (1..=8).contains(o));
  meta.description = ascii(&exif, Tag::ImageDescription);

  let date = ascii(&exif, Tag::DateTimeOriginal).or_else(|| ascii(&exif, Tag::DateTime));
  if let Some(naive) =
    date.and_then(|d| NaiveDateTime::parse_from_str(&d, "%Y:%m:%d %H:%M:%S").ok())
  {
    // Without `OffsetTimeOriginal`, the camera time is assumed to be UTC (its time zone is unknown).
    let offset =
      ascii(&exif, Tag::OffsetTimeOriginal).map_or_else(|| parse_offset(""), |o| parse_offset(&o));
    meta.captured_at = offset.from_local_datetime(&naive).single();
  }

  meta.camera = Camera {
    make: ascii(&exif, Tag::Make),
    model: ascii(&exif, Tag::Model),
    lens_model: ascii(&exif, Tag::LensModel),
    focal_length: rational(&exif, Tag::FocalLength),
    f_number: rational(&exif, Tag::FNumber),
    exposure_time: rational(&exif, Tag::ExposureTime).map(exposure_label),
    iso: exif
      .get_field(Tag::PhotographicSensitivity, In::PRIMARY)
      .and_then(|f| f.value.get_uint(0)),
    exposure_bias: rational(&exif, Tag::ExposureBiasValue),
    software: ascii(&exif, Tag::Software),
  };

  let lat = dms(&exif, Tag::GPSLatitude, Tag::GPSLatitudeRef, 'S');
  let lon = dms(&exif, Tag::GPSLongitude, Tag::GPSLongitudeRef, 'W');
  if let (Some(latitude), Some(longitude)) = (lat, lon) {
    let below_sea = exif
      .get_field(Tag::GPSAltitudeRef, In::PRIMARY)
      .and_then(|f| f.value.get_uint(0))
      == Some(1);
    let altitude = rational(&exif, Tag::GPSAltitude).map(|a| if below_sea { -a } else { a });
    meta.gps = Some(Gps {
      latitude,
      longitude,
      altitude,
    });
  }
}

// ---------------------------------------------------------------------------
// IPTC (JPEG, APP13 "Photoshop 3.0" segment, resource 0x0404)
// ---------------------------------------------------------------------------

fn read_iptc(path: &Path) -> Option<Iptc> {
  // Header segments come before the image data: 2 MB is plenty.
  let mut buf = Vec::new();
  File::open(path)
    .ok()?
    .take(2 * 1024 * 1024)
    .read_to_end(&mut buf)
    .ok()?;
  parse_iptc_jpeg(&buf)
}

pub fn parse_iptc_jpeg(data: &[u8]) -> Option<Iptc> {
  if !data.starts_with(&[0xFF, 0xD8]) {
    return None;
  }
  let mut pos = 2;
  while pos + 4 <= data.len() {
    if data[pos] != 0xFF {
      return None;
    }
    let marker = data[pos + 1];
    match marker {
      0xFF => {
        pos += 1;
        continue;
      }
      0xDA | 0xD9 => return None,
      0x00 | 0x01 | 0xD0..=0xD8 => {
        pos += 2;
        continue;
      }
      _ => {}
    }
    let len = usize::from(u16::from_be_bytes([data[pos + 2], data[pos + 3]]));
    let segment = data.get(pos + 4..pos + 2 + len)?;
    if marker == 0xED
      && segment.starts_with(b"Photoshop 3.0\0")
      && let Some(iptc) = parse_resources(&segment[14..])
    {
      return Some(iptc);
    }
    pos += 2 + len;
  }
  None
}

fn parse_resources(mut d: &[u8]) -> Option<Iptc> {
  while d.len() >= 12 && &d[0..4] == b"8BIM" {
    let id = u16::from_be_bytes([d[4], d[5]]);
    // Pascal name (length byte included), padded to an even number of bytes.
    let name_total = (1 + usize::from(d[6])).next_multiple_of(2);
    let size_at = 6 + name_total;
    let size = u32::from_be_bytes(d.get(size_at..size_at + 4)?.try_into().ok()?) as usize;
    let start = size_at + 4;
    let payload = d.get(start..start + size)?;
    if id == 0x0404 {
      return Some(parse_iim(payload));
    }
    d = d.get(start + size.next_multiple_of(2)..)?;
  }
  None
}

fn text(bytes: &[u8]) -> String {
  // IPTC does not mandate an encoding: UTF-8 if valid, otherwise Latin-1.
  match std::str::from_utf8(bytes) {
    Ok(s) => s.trim().to_owned(),
    Err(_) => bytes
      .iter()
      .map(|&b| char::from(b))
      .collect::<String>()
      .trim()
      .to_owned(),
  }
}

fn parse_iim(d: &[u8]) -> Iptc {
  let mut iptc = Iptc::default();
  let mut i = 0;
  while i + 5 <= d.len() && d[i] == 0x1C {
    let (record, dataset) = (d[i + 1], d[i + 2]);
    let len = u16::from_be_bytes([d[i + 3], d[i + 4]]);
    if len & 0x8000 != 0 {
      break; // extended length: not supported
    }
    let len = usize::from(len);
    let Some(value) = d.get(i + 5..i + 5 + len) else {
      break;
    };
    if record == 2 {
      let value = text(value);
      if !value.is_empty() {
        match dataset {
          5 => iptc.title = Some(value),
          120 => iptc.caption = Some(value),
          80 => iptc.creator = Some(value),
          116 => iptc.copyright = Some(value),
          25 => iptc.keywords.push(value),
          _ => {}
        }
      }
    }
    i += 5 + len;
  }
  iptc
}

// ---------------------------------------------------------------------------
// Building test files (JPEG with EXIF / IPTC)
// ---------------------------------------------------------------------------

/// Helpers to build test files; useless in production.
#[doc(hidden)]
pub mod testing {
  fn insert_after_soi(jpeg: &[u8], segment: &[u8]) -> Vec<u8> {
    let mut out = jpeg[..2].to_vec();
    out.extend_from_slice(segment);
    out.extend_from_slice(&jpeg[2..]);
    out
  }

  /// JPEG + EXIF segment with `orientation` and, if given, `(DateTimeOriginal, OffsetTimeOriginal)`.
  pub fn jpeg_with_exif(jpeg: &[u8], orientation: u16, date: Option<(&str, &str)>) -> Vec<u8> {
    let mut tiff: Vec<u8> = b"MM\0*\0\0\0\x08".to_vec();
    match date {
      None => {
        tiff.extend_from_slice(&[0, 1, 0x01, 0x12, 0, 3, 0, 0, 0, 1]);
        tiff.extend_from_slice(&orientation.to_be_bytes());
        tiff.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
      }
      Some((dt, off)) => {
        // IFD0 (2 entries) at 8, Exif IFD at 38, ASCII data after.
        tiff.extend_from_slice(&[0, 2, 0x01, 0x12, 0, 3, 0, 0, 0, 1]);
        tiff.extend_from_slice(&orientation.to_be_bytes());
        tiff.extend_from_slice(&[0, 0]);
        tiff.extend_from_slice(&[0x87, 0x69, 0, 4, 0, 0, 0, 1, 0, 0, 0, 38]);
        tiff.extend_from_slice(&[0, 0, 0, 0]);
        let dt_bytes = format!("{dt}\0");
        let off_bytes = format!("{off}\0");
        let dt_at = 38 + 2 + 24 + 4;
        let off_at = dt_at + dt_bytes.len() as u32;
        tiff.extend_from_slice(&[0, 2]);
        tiff.extend_from_slice(&[0x90, 0x03, 0, 2]);
        tiff.extend_from_slice(&(dt_bytes.len() as u32).to_be_bytes());
        tiff.extend_from_slice(&dt_at.to_be_bytes());
        tiff.extend_from_slice(&[0x90, 0x11, 0, 2]);
        tiff.extend_from_slice(&(off_bytes.len() as u32).to_be_bytes());
        tiff.extend_from_slice(&off_at.to_be_bytes());
        tiff.extend_from_slice(&[0, 0, 0, 0]);
        tiff.extend_from_slice(dt_bytes.as_bytes());
        tiff.extend_from_slice(off_bytes.as_bytes());
      }
    }
    let mut seg = vec![0xFF, 0xE1];
    seg.extend_from_slice(&((2 + 6 + tiff.len()) as u16).to_be_bytes());
    seg.extend_from_slice(b"Exif\0\0");
    seg.extend_from_slice(&tiff);
    insert_after_soi(jpeg, &seg)
  }

  /// JPEG + IPTC segment (title, caption, keywords).
  pub fn jpeg_with_iptc(jpeg: &[u8], title: &str, caption: &str, keywords: &[&str]) -> Vec<u8> {
    let mut iim = Vec::new();
    let mut put = |dataset: u8, value: &str| {
      iim.extend_from_slice(&[0x1C, 2, dataset]);
      iim.extend_from_slice(&(value.len() as u16).to_be_bytes());
      iim.extend_from_slice(value.as_bytes());
    };
    put(5, title);
    put(120, caption);
    for k in keywords {
      put(25, k);
    }
    let mut res = b"Photoshop 3.0\0".to_vec();
    res.extend_from_slice(b"8BIM\x04\x04\0\0");
    res.extend_from_slice(&(iim.len() as u32).to_be_bytes());
    res.extend_from_slice(&iim);
    if iim.len() % 2 == 1 {
      res.push(0);
    }
    let mut seg = vec![0xFF, 0xED];
    seg.extend_from_slice(&((res.len() + 2) as u16).to_be_bytes());
    seg.extend_from_slice(&res);
    insert_after_soi(jpeg, &seg)
  }
}

#[cfg(test)]
mod tests {
  use super::testing::*;
  use super::*;
  use image::{ImageEncoder, RgbImage, codecs::jpeg::JpegEncoder};

  fn plain_jpeg() -> Vec<u8> {
    let img = RgbImage::from_pixel(40, 30, image::Rgb([10, 120, 200]));
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, 80)
      .write_image(img.as_raw(), 40, 30, image::ExtendedColorType::Rgb8)
      .unwrap();
    out
  }

  fn write(bytes: &[u8], name: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(name);
    std::fs::write(&path, bytes).unwrap();
    (dir, path)
  }

  #[test]
  fn reads_orientation_and_capture_date_with_offset() {
    let bytes = jpeg_with_exif(&plain_jpeg(), 6, Some(("2024:01:14 21:30:00", "+02:00")));
    let (_d, path) = write(&bytes, "a.jpg");
    let meta = read(&path, SourceKind::Jpeg);
    assert!(meta.has_exif);
    assert_eq!(meta.orientation, Some(6));
    assert_eq!(
      meta.captured_at.unwrap().to_rfc3339(),
      "2024-01-14T21:30:00+02:00"
    );
  }

  #[test]
  fn date_without_offset_is_treated_as_utc() {
    let bytes = jpeg_with_exif(&plain_jpeg(), 1, Some(("2023:10:02 22:10:00", "")));
    let (_d, path) = write(&bytes, "a.jpg");
    let meta = read(&path, SourceKind::Jpeg);
    assert_eq!(
      meta.captured_at.unwrap().to_rfc3339(),
      "2023-10-02T22:10:00+00:00"
    );
  }

  #[test]
  fn file_without_metadata_gives_empty_values() {
    let (_d, path) = write(&plain_jpeg(), "plain.jpg");
    let meta = read(&path, SourceKind::Jpeg);
    assert!(!meta.has_exif && !meta.has_iptc);
    assert!(meta.orientation.is_none() && meta.captured_at.is_none());
    let (_d2, junk) = write(b"not an image", "junk.jpg");
    assert!(!read(&junk, SourceKind::Jpeg).has_exif);
  }

  #[test]
  fn reads_iptc_title_caption_and_keywords() {
    let bytes = jpeg_with_iptc(
      &plain_jpeg(),
      "Nébuleuse d'Orion",
      "Exposures of 120 s",
      &["ciel profond", "hiver"],
    );
    let (_d, path) = write(&bytes, "i.jpg");
    let meta = read(&path, SourceKind::Jpeg);
    assert!(meta.has_iptc);
    assert_eq!(meta.iptc.title.as_deref(), Some("Nébuleuse d'Orion"));
    assert_eq!(meta.iptc.caption.as_deref(), Some("Exposures of 120 s"));
    assert_eq!(meta.iptc.keywords, ["ciel profond", "hiver"]);
  }

  #[test]
  fn latin1_iptc_is_decoded() {
    let mut jpeg = jpeg_with_iptc(&plain_jpeg(), "x", "", &[]);
    // Replaces "x" with "é" in Latin-1 (byte 0xE9, invalid in UTF-8).
    let at = jpeg.windows(4).position(|w| w == [0x1C, 2, 5, 0]).unwrap() + 5;
    jpeg[at] = 0xE9;
    assert_eq!(parse_iptc_jpeg(&jpeg).unwrap().title.as_deref(), Some("é"));
  }

  #[test]
  fn exposure_labels_and_offsets() {
    assert_eq!(exposure_label(0.004), "1/250");
    assert_eq!(exposure_label(30.0), "30 s");
    assert_eq!(exposure_label(2.5), "2.5 s");
    assert_eq!(
      parse_offset("-05:30").local_minus_utc(),
      -(5 * 3600 + 30 * 60)
    );
    assert_eq!(parse_offset("anything").local_minus_utc(), 0);
  }
}

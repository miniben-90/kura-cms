//! RAW files: extraction of the embedded JPEG preview.
//!
//! Almost all RAW files (CR2, CR3, NEF, ARW, DNG, ORF, RW2, RAF, PEF…) embed a JPEG preview,
//! often at full resolution. It is used as is: that is what fast viewers
//! do. It is **not** a development of the sensor data (no demosaicing nor camera
//! profile): the rendering is the camera's. A real development could be added
//! behind the `ImageProcessor` trait.

/// A JPEG found in the file, with its dimensions.
#[derive(Debug, PartialEq, Eq)]
pub struct EmbeddedJpeg<'a> {
  pub bytes: &'a [u8],
  pub width: u32,
  pub height: u32,
}

/// Largest embedded JPEG preview (at least 64 × 64 to skip icons).
pub fn largest_embedded_jpeg(data: &[u8]) -> Option<EmbeddedJpeg<'_>> {
  let mut best: Option<EmbeddedJpeg<'_>> = None;
  let mut i = 0;
  while i + 3 <= data.len() {
    if data[i] == 0xFF
      && data[i + 1] == 0xD8
      && data[i + 2] == 0xFF
      && let Some((end, width, height)) = scan_jpeg(&data[i..])
    {
      let area = u64::from(width) * u64::from(height);
      let best_area = best
        .as_ref()
        .map_or(0, |b| u64::from(b.width) * u64::from(b.height));
      if width >= 64 && height >= 64 && area > best_area {
        best = Some(EmbeddedJpeg {
          bytes: &data[i..i + end],
          width,
          height,
        });
      }
      // Skip the whole JPEG: its inner thumbnails are of no interest.
      i += end;
      continue;
    }
    i += 1;
  }
  best
}

/// Is the JPEG stream complete (well formed up to the end marker)? Common decoders accept
/// a truncated JPEG and fill the rest with grey: a cut photo is rejected instead.
/// Extra data after the end marker (e.g. Multi-Picture) is tolerated.
pub fn jpeg_is_complete(data: &[u8]) -> bool {
  data.starts_with(&[0xFF, 0xD8, 0xFF]) && scan_jpeg(data).is_some()
}

/// Walks a JPEG from its SOI marker. Returns `(length, width, height)` if the stream
/// is well formed up to the EOI marker.
fn scan_jpeg(data: &[u8]) -> Option<(usize, u32, u32)> {
  let mut pos = 2;
  let mut dims: Option<(u32, u32)> = None;
  loop {
    // Next marker: 0xFF followed by a non-zero byte (fill 0xFF bytes are ignored).
    while *data.get(pos)? != 0xFF {
      pos += 1;
    }
    while *data.get(pos)? == 0xFF {
      pos += 1;
    }
    let marker = *data.get(pos)?;
    pos += 1;
    match marker {
      0xD9 => return dims.map(|(w, h)| (pos, w, h)),
      0x01 | 0xD0..=0xD7 | 0xD8 | 0x00 => continue,
      _ => {}
    }
    let len = usize::from(u16::from_be_bytes([*data.get(pos)?, *data.get(pos + 1)?]));
    if len < 2 {
      return None;
    }
    // SOFn (except DHT 0xC4, JPG 0xC8, DAC 0xCC): precision, height, width.
    if matches!(marker, 0xC0..=0xCF) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
      let h = u32::from(u16::from_be_bytes([
        *data.get(pos + 3)?,
        *data.get(pos + 4)?,
      ]));
      let w = u32::from(u16::from_be_bytes([
        *data.get(pos + 5)?,
        *data.get(pos + 6)?,
      ]));
      dims = Some((w, h));
    }
    pos += len;
    if marker == 0xDA {
      // Entropy-coded data: up to the next real marker (except 0xFF00 and RSTn).
      loop {
        let b = *data.get(pos)?;
        if b == 0xFF {
          let next = *data.get(pos + 1)?;
          if next != 0x00 && !(0xD0..=0xD7).contains(&next) {
            break;
          }
          pos += 2;
        } else {
          pos += 1;
        }
      }
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use image::{ImageEncoder, RgbImage, codecs::jpeg::JpegEncoder};

  pub fn jpeg(w: u32, h: u32) -> Vec<u8> {
    let img = RgbImage::from_fn(w, h, |x, y| image::Rgb([(x * 3) as u8, (y * 5) as u8, 90]));
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, 80)
      .write_image(img.as_raw(), w, h, image::ExtendedColorType::Rgb8)
      .unwrap();
    out
  }

  #[test]
  fn picks_the_largest_jpeg_in_a_fake_raw_container() {
    let thumb = jpeg(32, 24);
    let preview = jpeg(320, 240);
    let mut file = b"II*\0\x08\0\0\0".to_vec();
    file.extend_from_slice(&[0xFF, 0xD8, 0xFF, 0x00, 0x01]); // fake truncated start
    file.extend_from_slice(&[0x13; 500]);
    file.extend_from_slice(&thumb);
    file.extend_from_slice(&[0x42; 300]);
    file.extend_from_slice(&preview);
    file.extend_from_slice(&[0x99; 100]);

    let found = largest_embedded_jpeg(&file).expect("preview found");
    assert_eq!((found.width, found.height), (320, 240));
    assert_eq!(found.bytes, preview.as_slice());
    // And it really decodes.
    let img = image::load_from_memory(found.bytes).unwrap();
    assert_eq!((img.width(), img.height()), (320, 240));
  }

  #[test]
  fn completeness_check() {
    let full = jpeg(120, 90);
    assert!(jpeg_is_complete(&full));
    let mut with_trailer = full.clone();
    with_trailer.extend_from_slice(b"data appended by the camera");
    assert!(jpeg_is_complete(&with_trailer));
    let mut cut = full.clone();
    cut.truncate(full.len() - 10);
    assert!(!jpeg_is_complete(&cut));
    assert!(!jpeg_is_complete(b"not a jpeg"));
    assert!(!jpeg_is_complete(&[]));
  }

  #[test]
  fn ignores_tiny_icons_and_garbage() {
    assert!(largest_embedded_jpeg(&jpeg(16, 16)).is_none(), "too small");
    assert!(largest_embedded_jpeg(b"nothing useful here").is_none());
    assert!(largest_embedded_jpeg(&[0xFF, 0xD8, 0xFF]).is_none());
    let mut truncated = jpeg(200, 200);
    truncated.truncate(truncated.len() / 2);
    assert!(
      largest_embedded_jpeg(&truncated).is_none(),
      "truncated JPEG"
    );
  }
}

//! Image processing: decoding, orientation, ICC profile → sRGB, resizing, encoding.
//!
//! The [`ImageProcessor`] trait isolates the rest of the code from the library in use: the current
//! implementation ([`NativeProcessor`]) is in Rust (`image`, `fast_image_resize`, `moxcms`, `jpeg-encoder`,
//! `webp`); libvips could replace it without touching the rest.

use std::{
  io::{BufRead, Cursor, Seek},
  path::Path,
  sync::Arc,
};

use fast_image_resize::{FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer, images::Image};
use image::{
  DynamicImage, ImageDecoder, ImageError, ImageFormat, ImageReader, Limits, metadata::Orientation,
};
use moxcms::{ColorProfile, DataColorSpace, Layout, Transform8BitExecutor, TransformOptions};

use super::{MediaError, OutFormat, SourceKind, Variant, raw};

/// Settings of a render.
#[derive(Debug, Clone)]
pub struct RenderOptions {
  pub jpeg_quality: u8,
  pub webp_quality: f32,
  /// Focal point in percentages `(x, y)`; center if missing. Used for cropping.
  pub focal_point: Option<(f32, f32)>,
  /// EXIF orientation from the original file (useful for RAW files, whose preview does not always carry its own).
  pub orientation_hint: Option<u8>,
  /// Refuses to decode a larger image (megapixels).
  pub max_megapixels: u32,
  /// Size (after orientation) of the original when `path` is its **master**: variants are planned on the original, so
  /// they keep the dimensions announced to the themes (`fit_dims` of the original), then cut from the master.
  pub source_size: Option<(u32, u32)>,
  /// Also produce the master (`media::MASTER_BOX`) when the source is larger than this box.
  pub master_box: Option<u32>,
}

impl Default for RenderOptions {
  fn default() -> Self {
    Self {
      jpeg_quality: 85,
      webp_quality: 80.0,
      focal_point: None,
      orientation_hint: None,
      max_megapixels: 200,
      source_size: None,
      master_box: None,
    }
  }
}

pub struct Rendered {
  pub variant: Variant,
  pub bytes: Vec<u8>,
  pub width: u32,
  pub height: u32,
}

impl std::fmt::Debug for Rendered {
  // Without the content: the bytes of an image would make error messages unreadable.
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(
      f,
      "Rendered({} {}×{}, {} bytes)",
      self.variant.file_name(),
      self.width,
      self.height,
      self.bytes.len()
    )
  }
}

/// Working copy of an original (`media::MASTER_NAME`): sRGB, upright, fitted in `master_box`, JPEG at
/// [`MASTER_QUALITY`] without chroma subsampling. Derivatives are cut from it instead of decoding the original again.
pub struct Master {
  pub bytes: Vec<u8>,
  pub width: u32,
  pub height: u32,
}

impl std::fmt::Debug for Master {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(
      f,
      "Master({}×{}, {} bytes)",
      self.width,
      self.height,
      self.bytes.len()
    )
  }
}

/// JPEG quality of the master: high, and 4:4:4, so that the derivatives cut from it do not show a second compression.
pub const MASTER_QUALITY: u8 = 95;

#[derive(Debug)]
pub struct RenderOutput {
  /// Dimensions of the original image **after** orientation (those the visitor sees).
  pub source_width: u32,
  pub source_height: u32,
  pub files: Vec<Rendered>,
  /// The master, when [`RenderOptions::master_box`] asked for it and the source is larger than that box.
  pub master: Option<Master>,
}

/// Can a master of `master` pixels produce `v` for an original of `source` pixels without upscaling? The rare large
/// variants (`xlarge@2x`, `huge@2x`, large square crops of a landscape photo) need the original.
pub fn master_covers(v: &Variant, source: (u32, u32), master: (u32, u32)) -> bool {
  let ((_, _, cw, ch), tw, th) = plan(v, source.0, source.1, (50.0, 50.0));
  let kx = f64::from(master.0) / f64::from(source.0.max(1));
  let ky = f64::from(master.1) / f64::from(source.1.max(1));
  cw * kx + 0.5 >= f64::from(tw) && ch * ky + 0.5 >= f64::from(th)
}

pub trait ImageProcessor: Send + Sync {
  /// Decodes `path` only once and produces every requested variant (the list may be empty:
  /// then only the dimensions and the file validation are obtained). Blocking and
  /// expensive: call it from `spawn_blocking`.
  fn render(
    &self,
    path: &Path,
    kind: SourceKind,
    jobs: &[Variant],
    opts: &RenderOptions,
  ) -> Result<RenderOutput, MediaError>;
}

pub struct NativeProcessor;

struct Decoded {
  /// 8-bit RGB pixels, row by row.
  rgb: Vec<u8>,
  width: u32,
  height: u32,
  icc: Option<Vec<u8>>,
}

fn map_image_error(e: ImageError) -> MediaError {
  match e {
    ImageError::Unsupported(u) => {
      MediaError::Unsupported(format!("unsupported image format ({u})"))
    }
    ImageError::Limits(l) => MediaError::TooLarge(format!("image too large ({l})")),
    other => MediaError::Corrupt(format!("unreadable image ({other})")),
  }
}

fn decode<R: BufRead + Seek>(
  mut reader: ImageReader<R>,
  opts: &RenderOptions,
  hint: Option<u8>,
) -> Result<Decoded, MediaError> {
  let mut limits = Limits::default();
  // Up to 8 bytes per pixel (16-bit RGBA TIFF) + margin.
  limits.max_alloc = Some(u64::from(opts.max_megapixels) * 1_000_000 * 8 + (64 << 20));
  reader.limits(limits);

  let mut decoder = reader.into_decoder().map_err(map_image_error)?;
  let (w, h) = decoder.dimensions();
  if u64::from(w) * u64::from(h) > u64::from(opts.max_megapixels) * 1_000_000 {
    return Err(MediaError::TooLarge(format!(
      "{w}×{h} px image: the limit is {} megapixels",
      opts.max_megapixels
    )));
  }
  let icc = decoder.icc_profile().ok().flatten();
  let orientation = hint
    .and_then(Orientation::from_exif)
    .or_else(|| decoder.orientation().ok())
    .unwrap_or(Orientation::NoTransforms);
  let mut img = DynamicImage::from_decoder(decoder).map_err(map_image_error)?;
  img.apply_orientation(orientation);
  let (width, height) = (img.width(), img.height());

  let rgb = if img.color().has_alpha() {
    // Transparency is flattened onto white (JPEG has no alpha).
    let rgba = img.into_rgba8();
    let mut out = Vec::with_capacity(rgba.len() / 4 * 3);
    for px in rgba.pixels() {
      let a = u32::from(px[3]);
      for c in 0..3 {
        out.push(((u32::from(px[c]) * a + 255 * (255 - a) + 127) / 255) as u8);
      }
    }
    out
  } else {
    img.into_rgb8().into_raw()
  };
  Ok(Decoded {
    rgb,
    width,
    height,
    icc,
  })
}

fn decode_file(path: &Path, kind: SourceKind, opts: &RenderOptions) -> Result<Decoded, MediaError> {
  if kind == SourceKind::Raw {
    let data = std::fs::read(path)?;
    let preview = raw::largest_embedded_jpeg(&data).ok_or_else(|| {
      MediaError::Unsupported("RAW file without a usable embedded JPEG preview".into())
    })?;
    let reader = ImageReader::with_format(Cursor::new(preview.bytes), ImageFormat::Jpeg);
    return decode(reader, opts, opts.orientation_hint);
  }
  if kind == SourceKind::Jpeg {
    let t = std::time::Instant::now();
    let data = std::fs::read(path)?;
    let read_ms = t.elapsed().as_millis();
    let complete = raw::jpeg_is_complete(&data);
    tracing::debug!(target: "media", read_ms, check_ms = t.elapsed().as_millis() - read_ms, "JPEG read and checked");
    if !complete {
      return Err(MediaError::Corrupt(
        "incomplete JPEG file (truncated or corrupt)".into(),
      ));
    }
    let reader = ImageReader::with_format(Cursor::new(data), ImageFormat::Jpeg);
    return decode(reader, opts, None);
  }
  let reader = ImageReader::open(path)?.with_guessed_format()?;
  decode(reader, opts, None)
}

/// Transform to sRGB, unless the profile is missing, unreadable, not RGB, or already (almost) sRGB.
fn srgb_transform(icc: &[u8]) -> Option<Arc<Transform8BitExecutor>> {
  let src = ColorProfile::new_from_slice(icc).ok()?;
  if src.color_space != DataColorSpace::Rgb {
    return None;
  }
  let transform = src
    .create_transform_8bit(
      Layout::Rgb,
      &ColorProfile::new_srgb(),
      Layout::Rgb,
      TransformOptions::default(),
    )
    .ok()?;
  // Sample: if nothing changes, no need to convert the whole image.
  let probe: [u8; 15] = [255, 0, 0, 0, 255, 0, 0, 0, 255, 128, 128, 128, 200, 100, 50];
  let mut out = [0u8; 15];
  transform.transform(&probe, &mut out).ok()?;
  let changed = probe.iter().zip(&out).any(|(a, b)| a.abs_diff(*b) > 1);
  changed.then_some(transform)
}

/// Source rectangle `(x, y, width, height)` and output size for a variant.
fn plan(v: &Variant, sw: u32, sh: u32, focal: (f32, f32)) -> ((f64, f64, f64, f64), u32, u32) {
  let bx = v.target_box();
  if v.crop {
    // Largest possible square, centered on the focal point, never upscaled beyond the original.
    let side = sw.min(sh);
    let out = bx.min(side);
    let max_left = (sw - side) as f32;
    let max_top = (sh - side) as f32;
    let left = (focal.0 / 100.0 * sw as f32 - side as f32 / 2.0).clamp(0.0, max_left);
    let top = (focal.1 / 100.0 * sh as f32 - side as f32 / 2.0).clamp(0.0, max_top);
    (
      (
        f64::from(left),
        f64::from(top),
        f64::from(side),
        f64::from(side),
      ),
      out,
      out,
    )
  } else {
    let (tw, th) = super::fit_dims(bx, sw, sh);
    ((0.0, 0.0, f64::from(sw), f64::from(sh)), tw, th)
  }
}

fn internal<E: std::fmt::Display>(what: &'static str) -> impl Fn(E) -> MediaError {
  move |e| MediaError::Internal(anyhow::anyhow!("{what} : {e}"))
}

/// JPEG of the master: baseline (faster to decode than progressive), no chroma subsampling.
fn encode_master(pixels: &[u8], w: u32, h: u32) -> Result<Vec<u8>, MediaError> {
  let mut out = Vec::new();
  let mut enc = jpeg_encoder::Encoder::new(&mut out, MASTER_QUALITY);
  enc.set_sampling_factor(jpeg_encoder::SamplingFactor::F_1_1);
  let (w16, h16) = (
    u16::try_from(w).map_err(internal("JPEG width"))?,
    u16::try_from(h).map_err(internal("JPEG height"))?,
  );
  enc
    .encode(pixels, w16, h16, jpeg_encoder::ColorType::Rgb)
    .map_err(internal("JPEG encoding"))?;
  Ok(out)
}

fn encode(
  pixels: &[u8],
  w: u32,
  h: u32,
  v: &Variant,
  opts: &RenderOptions,
) -> Result<Vec<u8>, MediaError> {
  match v.format {
    OutFormat::Jpeg => {
      let mut out = Vec::new();
      let mut enc = jpeg_encoder::Encoder::new(&mut out, opts.jpeg_quality.clamp(1, 100));
      enc.set_progressive(true);
      let (w16, h16) = (
        u16::try_from(w).map_err(internal("JPEG width"))?,
        u16::try_from(h).map_err(internal("JPEG height"))?,
      );
      enc
        .encode(pixels, w16, h16, jpeg_encoder::ColorType::Rgb)
        .map_err(internal("JPEG encoding"))?;
      Ok(out)
    }
    OutFormat::WebP => Ok(
      webp::Encoder::from_rgb(pixels, w, h)
        .encode(opts.webp_quality)
        .to_vec(),
    ),
  }
}

impl ImageProcessor for NativeProcessor {
  fn render(
    &self,
    path: &Path,
    kind: SourceKind,
    jobs: &[Variant],
    opts: &RenderOptions,
  ) -> Result<RenderOutput, MediaError> {
    // Declared first, so dropped last: after the decoded image and the buffers are freed.
    let _job = super::memory::ImageJob::start();
    let started = std::time::Instant::now();
    let mut decoded = decode_file(path, kind, opts)?;
    let (sw, sh) = (decoded.width, decoded.height);
    // Plan on the original (`source_size`, when `path` is its master), cut from the pixels at hand.
    let (lw, lh) = opts.source_size.unwrap_or((sw, sh));
    let (kx, ky) = (
      f64::from(sw) / f64::from(lw.max(1)),
      f64::from(sh) / f64::from(lh.max(1)),
    );
    let decode_ms = started.elapsed().as_millis();
    let transform = decoded.icc.as_deref().and_then(srgb_transform);
    let focal = opts.focal_point.map_or((50.0, 50.0), |(x, y)| {
      (x.clamp(0.0, 100.0), y.clamp(0.0, 100.0))
    });

    let mut resizer = Resizer::new();
    let master = match opts.master_box {
      Some(bx) if sw > bx || sh > bx => {
        let (mw, mh) = super::fit_dims(bx, sw, sh);
        let src = Image::from_slice_u8(sw, sh, &mut decoded.rgb, PixelType::U8x3)
          .map_err(internal("source buffer"))?;
        let mut dst = Image::new(mw, mh, PixelType::U8x3);
        let options = ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FilterType::Lanczos3));
        resizer
          .resize(&src, &mut dst, &options)
          .map_err(internal("resizing"))?;
        let mut pixels = dst.into_vec();
        if let Some(t) = &transform {
          let mut converted = vec![0u8; pixels.len()];
          t.transform(&pixels, &mut converted)
            .map_err(internal("conversion ICC"))?;
          pixels = converted;
        }
        Some(Master {
          bytes: encode_master(&pixels, mw, mh)?,
          width: mw,
          height: mh,
        })
      }
      _ => None,
    };
    let mut files = Vec::with_capacity(jobs.len());
    for variant in jobs {
      let step = std::time::Instant::now();
      let ((left, top, cw, ch), tw, th) = plan(variant, lw, lh, focal);
      let (left, top, cw, ch) = (
        left * kx,
        top * ky,
        (cw * kx).min(f64::from(sw) - left * kx),
        (ch * ky).min(f64::from(sh) - top * ky),
      );
      let src = Image::from_slice_u8(sw, sh, &mut decoded.rgb, PixelType::U8x3)
        .map_err(internal("source buffer"))?;
      let mut dst = Image::new(tw, th, PixelType::U8x3);
      let options = ResizeOptions::new()
        .resize_alg(ResizeAlg::Convolution(FilterType::Lanczos3))
        .crop(left, top, cw, ch);
      resizer
        .resize(&src, &mut dst, &options)
        .map_err(internal("resizing"))?;
      let resize_ms = step.elapsed().as_millis();

      let mut pixels = dst.into_vec();
      if let Some(t) = &transform {
        let mut converted = vec![0u8; pixels.len()];
        t.transform(&pixels, &mut converted)
          .map_err(internal("conversion ICC"))?;
        pixels = converted;
      }
      let convert_ms = step.elapsed().as_millis();
      let bytes = encode(&pixels, tw, th, variant, opts)?;
      tracing::debug!(
          target: "media",
          variant = %variant.file_name(),
          source = %format!("{sw}x{sh}"),
          decode_ms,
          resize_ms,
          convert_ms = convert_ms - resize_ms,
          encode_ms = step.elapsed().as_millis() - convert_ms,
          bytes = bytes.len(),
          "derivative produced"
      );
      files.push(Rendered {
        variant: *variant,
        bytes,
        width: tw,
        height: th,
      });
    }
    Ok(RenderOutput {
      source_width: lw,
      source_height: lh,
      files,
      master,
    })
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::media::{Preset, metadata::testing::jpeg_with_exif};
  use image::{ExtendedColorType, ImageEncoder, Rgb, RgbImage, Rgba, RgbaImage};

  fn jpeg_of(img: &RgbImage, icc: Option<Vec<u8>>, quality: u8) -> Vec<u8> {
    let mut out = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality);
    if let Some(icc) = icc {
      enc.set_icc_profile(icc).unwrap();
    }
    enc
      .write_image(
        img.as_raw(),
        img.width(),
        img.height(),
        ExtendedColorType::Rgb8,
      )
      .unwrap();
    out
  }

  fn file(bytes: &[u8], name: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(name);
    std::fs::write(&path, bytes).unwrap();
    (dir, path)
  }

  fn v(preset: Preset, crop: bool, hires: bool, format: OutFormat) -> Variant {
    Variant {
      preset,
      crop,
      hires,
      format,
    }
  }

  fn render(
    bytes: &[u8],
    name: &str,
    kind: SourceKind,
    jobs: &[Variant],
    opts: &RenderOptions,
  ) -> Result<RenderOutput, MediaError> {
    let (_d, path) = file(bytes, name);
    NativeProcessor.render(&path, kind, jobs, opts)
  }

  fn pixel(bytes: &[u8], x: u32, y: u32) -> [u8; 3] {
    image::load_from_memory(bytes)
      .unwrap()
      .to_rgb8()
      .get_pixel(x, y)
      .0
  }

  #[test]
  fn fits_inside_the_box_and_never_upscales() {
    let big = RgbImage::from_pixel(3000, 2000, Rgb([90, 90, 90]));
    let jpg = jpeg_of(&big, None, 80);
    let out = render(
      &jpg,
      "a.jpg",
      SourceKind::Jpeg,
      &[v(Preset::Medium, false, false, OutFormat::Jpeg)],
      &RenderOptions::default(),
    )
    .unwrap();
    assert_eq!((out.source_width, out.source_height), (3000, 2000));
    assert_eq!((out.files[0].width, out.files[0].height), (480, 320));

    let small = jpeg_of(&RgbImage::from_pixel(100, 80, Rgb([1, 2, 3])), None, 80);
    let out = render(
      &small,
      "s.jpg",
      SourceKind::Jpeg,
      &[v(Preset::Huge, false, false, OutFormat::Jpeg)],
      &RenderOptions::default(),
    )
    .unwrap();
    assert_eq!(
      (out.files[0].width, out.files[0].height),
      (100, 80),
      "no upscaling"
    );
  }

  #[test]
  fn hires_doubles_the_box_but_not_beyond_the_source() {
    let img = jpeg_of(&RgbImage::from_pixel(1000, 1000, Rgb([5, 5, 5])), None, 80);
    let out = render(
      &img,
      "a.jpg",
      SourceKind::Jpeg,
      &[v(Preset::Small, false, true, OutFormat::Jpeg)],
      &RenderOptions::default(),
    )
    .unwrap();
    assert_eq!((out.files[0].width, out.files[0].height), (200, 200));
    let tiny_src = jpeg_of(&RgbImage::from_pixel(150, 150, Rgb([5, 5, 5])), None, 80);
    let out = render(
      &tiny_src,
      "a.jpg",
      SourceKind::Jpeg,
      &[v(Preset::Small, false, true, OutFormat::Jpeg)],
      &RenderOptions::default(),
    )
    .unwrap();
    assert_eq!((out.files[0].width, out.files[0].height), (150, 150));
  }

  #[test]
  fn crop_follows_the_focal_point() {
    // Left half red, right half blue.
    let img = RgbImage::from_fn(400, 200, |x, _| {
      if x < 200 {
        Rgb([255, 0, 0])
      } else {
        Rgb([0, 0, 255])
      }
    });
    let jpg = jpeg_of(&img, None, 100);
    let job = [v(Preset::Small, true, false, OutFormat::Jpeg)];
    let left = RenderOptions {
      focal_point: Some((0.0, 50.0)),
      ..Default::default()
    };
    let right = RenderOptions {
      focal_point: Some((100.0, 50.0)),
      ..Default::default()
    };

    let l = render(&jpg, "a.jpg", SourceKind::Jpeg, &job, &left).unwrap();
    let r = render(&jpg, "a.jpg", SourceKind::Jpeg, &job, &right).unwrap();
    assert_eq!((l.files[0].width, l.files[0].height), (100, 100), "square");
    let [lr, _, lb] = pixel(&l.files[0].bytes, 50, 50);
    let [rr, _, rb] = pixel(&r.files[0].bytes, 50, 50);
    assert!(lr > 200 && lb < 60, "focal on the left: red");
    assert!(rb > 200 && rr < 60, "focal on the right: blue");
  }

  #[test]
  fn exif_orientation_is_applied() {
    let landscape = jpeg_of(&RgbImage::from_pixel(60, 40, Rgb([10, 200, 30])), None, 90);
    let rotated = jpeg_with_exif(&landscape, 6, None);
    let out = render(
      &rotated,
      "a.jpg",
      SourceKind::Jpeg,
      &[v(Preset::Medium, false, false, OutFormat::Jpeg)],
      &RenderOptions::default(),
    )
    .unwrap();
    assert_eq!((out.source_width, out.source_height), (40, 60));
    assert_eq!((out.files[0].width, out.files[0].height), (40, 60));
    // Without EXIF, the image stays in landscape.
    let out = render(
      &landscape,
      "a.jpg",
      SourceKind::Jpeg,
      &[],
      &RenderOptions::default(),
    )
    .unwrap();
    assert_eq!((out.source_width, out.source_height), (60, 40));
    assert!(out.files.is_empty());
  }

  #[test]
  fn adobe_rgb_profile_is_converted_to_srgb() {
    let icc = ColorProfile::new_adobe_rgb().encode().unwrap();
    let img = RgbImage::from_pixel(64, 64, Rgb([200, 100, 50]));
    let tagged = jpeg_of(&img, Some(icc), 100);
    let job = [v(Preset::Small, false, false, OutFormat::Jpeg)];

    let out = render(
      &tagged,
      "a.jpg",
      SourceKind::Jpeg,
      &job,
      &RenderOptions::default(),
    )
    .unwrap();
    let [r, g, b] = pixel(&out.files[0].bytes, 20, 20);
    // Reference computed independently: (227, 100, 42).
    assert!(
      r.abs_diff(227) <= 5 && g.abs_diff(100) <= 5 && b.abs_diff(42) <= 6,
      "got {r},{g},{b}"
    );

    // Without a profile: the color is kept as is.
    let plain = jpeg_of(&img, None, 100);
    let out = render(
      &plain,
      "a.jpg",
      SourceKind::Jpeg,
      &job,
      &RenderOptions::default(),
    )
    .unwrap();
    let [r, g, b] = pixel(&out.files[0].bytes, 20, 20);
    assert!(
      r.abs_diff(200) <= 5 && g.abs_diff(100) <= 5 && b.abs_diff(50) <= 5,
      "got {r},{g},{b}"
    );

    // An explicit sRGB profile changes nothing either.
    let srgb = jpeg_of(&img, Some(ColorProfile::new_srgb().encode().unwrap()), 100);
    let out = render(
      &srgb,
      "a.jpg",
      SourceKind::Jpeg,
      &job,
      &RenderOptions::default(),
    )
    .unwrap();
    let [r, ..] = pixel(&out.files[0].bytes, 20, 20);
    assert!(r.abs_diff(200) <= 5);
  }

  #[test]
  fn png_tiff_gif_and_webp_sources_decode() {
    let rgb = RgbImage::from_pixel(80, 60, Rgb([30, 60, 90]));
    let mut cases: Vec<(&str, SourceKind, Vec<u8>)> = Vec::new();

    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
      .write_image(rgb.as_raw(), 80, 60, ExtendedColorType::Rgb8)
      .unwrap();
    cases.push(("a.png", SourceKind::Png, png));

    let mut tiff = Cursor::new(Vec::new());
    image::codecs::tiff::TiffEncoder::new(&mut tiff)
      .write_image(rgb.as_raw(), 80, 60, ExtendedColorType::Rgb8)
      .unwrap();
    cases.push(("a.tif", SourceKind::Tiff, tiff.into_inner()));

    let mut gif = Vec::new();
    image::codecs::gif::GifEncoder::new(&mut gif)
      .encode(rgb.as_raw(), 80, 60, ExtendedColorType::Rgb8)
      .unwrap();
    cases.push(("a.gif", SourceKind::Gif, gif));

    let mut webp = Vec::new();
    image::codecs::webp::WebPEncoder::new_lossless(&mut webp)
      .write_image(rgb.as_raw(), 80, 60, ExtendedColorType::Rgb8)
      .unwrap();
    cases.push(("a.webp", SourceKind::WebP, webp));

    for (name, kind, bytes) in cases {
      let out = render(
        &bytes,
        name,
        kind,
        &[v(Preset::Medium, false, false, OutFormat::Jpeg)],
        &RenderOptions::default(),
      )
      .unwrap_or_else(|e| panic!("{name} : {e}"));
      assert_eq!((out.source_width, out.source_height), (80, 60), "{name}");
      let [r, g, b] = pixel(&out.files[0].bytes, 10, 10);
      assert!(
        r.abs_diff(30) < 12 && g.abs_diff(60) < 12 && b.abs_diff(90) < 12,
        "{name} : {r},{g},{b}"
      );
    }
  }

  #[test]
  fn sixteen_bit_tiff_is_supported() {
    let img = image::ImageBuffer::<Rgb<u16>, Vec<u16>>::from_pixel(50, 40, Rgb([65535, 0, 32768]));
    let mut tiff = Cursor::new(Vec::new());
    image::codecs::tiff::TiffEncoder::new(&mut tiff)
      .write_image(bytemuck_u16(img.as_raw()), 50, 40, ExtendedColorType::Rgb16)
      .unwrap();
    let out = render(
      &tiff.into_inner(),
      "p.tif",
      SourceKind::Tiff,
      &[v(Preset::Medium, false, false, OutFormat::Jpeg)],
      &RenderOptions::default(),
    )
    .unwrap();
    let [r, g, b] = pixel(&out.files[0].bytes, 10, 10);
    assert!(r > 240 && g < 15 && b.abs_diff(128) < 15, "{r},{g},{b}");
  }

  fn jpg_full() -> Vec<u8> {
    jpeg_of(
      &RgbImage::from_fn(300, 300, |x, y| Rgb([x as u8, y as u8, 7])),
      None,
      80,
    )
  }

  fn bytemuck_u16(v: &[u16]) -> &[u8] {
    // SAFETY: a `[u16]` is always a valid `[u8]` of double length (alignment 1).
    unsafe { std::slice::from_raw_parts(v.as_ptr().cast::<u8>(), v.len() * 2) }
  }

  #[test]
  fn transparency_is_flattened_on_white() {
    let mut img = RgbaImage::from_pixel(40, 40, Rgba([255, 0, 0, 255]));
    for x in 0..20 {
      for y in 0..40 {
        img.put_pixel(x, y, Rgba([0, 0, 0, 0]));
      }
    }
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
      .write_image(img.as_raw(), 40, 40, ExtendedColorType::Rgba8)
      .unwrap();
    let out = render(
      &png,
      "a.png",
      SourceKind::Png,
      &[v(Preset::Medium, false, false, OutFormat::Jpeg)],
      &RenderOptions::default(),
    )
    .unwrap();
    let [r, g, b] = pixel(&out.files[0].bytes, 5, 20);
    assert!(
      r > 240 && g > 240 && b > 240,
      "transparent → white, got {r},{g},{b}"
    );
    let [r, g, ..] = pixel(&out.files[0].bytes, 35, 20);
    assert!(r > 200 && g < 60, "opaque kept");
  }

  #[test]
  fn webp_output_is_valid() {
    let jpg = jpeg_of(
      &RgbImage::from_pixel(300, 200, Rgb([20, 120, 220])),
      None,
      90,
    );
    let out = render(
      &jpg,
      "a.jpg",
      SourceKind::Jpeg,
      &[v(Preset::Medium, false, false, OutFormat::WebP)],
      &RenderOptions::default(),
    )
    .unwrap();
    let f = &out.files[0];
    assert_eq!(&f.bytes[0..4], b"RIFF");
    assert_eq!(&f.bytes[8..12], b"WEBP");
    let decoded = image::load_from_memory(&f.bytes).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (300, 200));
  }

  #[test]
  fn raw_uses_the_embedded_preview_and_hint_orientation() {
    let preview = jpeg_of(
      &RgbImage::from_pixel(320, 240, Rgb([200, 40, 40])),
      None,
      85,
    );
    let mut raw_file = b"II*\0\x08\0\0\0".to_vec();
    raw_file.extend_from_slice(&[0x55; 400]);
    raw_file.extend_from_slice(&preview);
    raw_file.extend_from_slice(&[0x77; 200]);

    let opts = RenderOptions {
      orientation_hint: Some(6),
      ..Default::default()
    };
    let out = render(
      &raw_file,
      "IMG_0001.CR2",
      SourceKind::Raw,
      &[v(Preset::Medium, false, false, OutFormat::Jpeg)],
      &opts,
    )
    .unwrap();
    assert_eq!(
      (out.source_width, out.source_height),
      (240, 320),
      "RAW orientation applied to the preview"
    );

    let no_preview = render(
      b"II*\0\x08\0\0\0 nothing usable",
      "x.nef",
      SourceKind::Raw,
      &[],
      &RenderOptions::default(),
    );
    assert!(matches!(no_preview, Err(MediaError::Unsupported(_))));
  }

  #[test]
  fn corrupt_and_oversized_files_are_rejected_cleanly() {
    let mut jpg = jpeg_of(&RgbImage::from_pixel(300, 300, Rgb([1, 2, 3])), None, 80);
    jpg.truncate(jpg.len() / 3);
    let job = [v(Preset::Medium, false, false, OutFormat::Jpeg)];
    let err = render(
      &jpg,
      "a.jpg",
      SourceKind::Jpeg,
      &job,
      &RenderOptions::default(),
    )
    .unwrap_err();
    assert!(matches!(err, MediaError::Corrupt(_)), "{err:?}");

    // A progressive JPEG produced by our own renders is recognized as complete.
    let ok = render(
      &jpg_full(),
      "ok.jpg",
      SourceKind::Jpeg,
      &job,
      &RenderOptions::default(),
    )
    .unwrap();
    assert!(
      raw::jpeg_is_complete(&ok.files[0].bytes),
      "complete progressive output"
    );

    // Truncated PNG and TIFF: rejected too.
    let rgb = RgbImage::from_fn(200, 200, |x, y| Rgb([(x ^ y) as u8, x as u8, y as u8]));
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
      .write_image(rgb.as_raw(), 200, 200, ExtendedColorType::Rgb8)
      .unwrap();
    png.truncate(png.len() / 2);
    assert!(
      render(
        &png,
        "a.png",
        SourceKind::Png,
        &job,
        &RenderOptions::default()
      )
      .is_err(),
      "truncated PNG"
    );
    let mut tiff = Cursor::new(Vec::new());
    image::codecs::tiff::TiffEncoder::new(&mut tiff)
      .write_image(rgb.as_raw(), 200, 200, ExtendedColorType::Rgb8)
      .unwrap();
    let mut tiff = tiff.into_inner();
    tiff.truncate(tiff.len() / 2);
    assert!(
      render(
        &tiff,
        "a.tif",
        SourceKind::Tiff,
        &job,
        &RenderOptions::default()
      )
      .is_err(),
      "truncated TIFF"
    );

    let err = render(
      b"this is not an image",
      "a.jpg",
      SourceKind::Jpeg,
      &job,
      &RenderOptions::default(),
    )
    .unwrap_err();
    assert!(
      matches!(err, MediaError::Corrupt(_) | MediaError::Unsupported(_)),
      "{err:?}"
    );

    let big = jpeg_of(&RgbImage::from_pixel(2000, 1100, Rgb([1, 2, 3])), None, 80);
    let opts = RenderOptions {
      max_megapixels: 1,
      ..Default::default()
    };
    let err = render(&big, "a.jpg", SourceKind::Jpeg, &job, &opts).unwrap_err();
    assert!(matches!(err, MediaError::TooLarge(_)), "{err:?}");
  }

  /// A gradient with detail: resizing differences would show on it (a flat image hides them).
  fn gradient(w: u32, h: u32) -> RgbImage {
    RgbImage::from_fn(w, h, |x, y| {
      Rgb([
        (x * 255 / w) as u8,
        (y * 255 / h) as u8,
        (((x / 40) + (y / 40)) % 2 * 200) as u8,
      ])
    })
  }

  fn mean_abs_diff(a: &[u8], b: &[u8]) -> f64 {
    let (a, b) = (
      image::load_from_memory(a).unwrap().to_rgb8(),
      image::load_from_memory(b).unwrap().to_rgb8(),
    );
    assert_eq!(a.dimensions(), b.dimensions());
    let sum: u64 = a
      .as_raw()
      .iter()
      .zip(b.as_raw())
      .map(|(x, y)| u64::from(x.abs_diff(*y)))
      .sum();
    sum as f64 / a.as_raw().len() as f64
  }

  #[test]
  fn the_master_covers_every_srcset_preset_but_not_the_largest_variants() {
    let (landscape, portrait) = ((6000, 4000), (4000, 6000));
    for source in [landscape, portrait] {
      let master = crate::media::fit_dims(2048, source.0, source.1);
      let covers =
        |p, crop, hires| master_covers(&v(p, crop, hires, OutFormat::Jpeg), source, master);
      for p in Preset::ALL {
        assert!(covers(p, false, false), "{} {source:?}", p.name());
      }
      assert!(
        covers(Preset::Large, false, true),
        "large@2x: 2048 box, the master itself"
      );
      assert!(
        !covers(Preset::Xlarge, false, true) && !covers(Preset::Huge, false, true),
        "@2x beyond 2048 px"
      );
      assert!(
        covers(Preset::Medium, true, false) && covers(Preset::Large, true, false),
        "small square crops"
      );
      // A square crop takes the short side: 1365 px in the master, 4000 in the original.
      assert!(
        !covers(Preset::Xlarge, true, false) && !covers(Preset::Huge, true, false),
        "large square crops"
      );
    }
  }

  #[test]
  fn a_master_is_made_only_for_a_source_larger_than_its_box() {
    let opts = RenderOptions {
      master_box: Some(2048),
      ..RenderOptions::default()
    };
    let big = jpeg_of(&gradient(3000, 2000), None, 90);
    let out = render(&big, "a.jpg", SourceKind::Jpeg, &[], &opts).unwrap();
    let m = out.master.expect("master of a 3000×2000 photo");
    assert_eq!((m.width, m.height), (2048, 1365));
    let decoded = image::load_from_memory(&m.bytes).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (2048, 1365));

    let small = jpeg_of(&gradient(1600, 1000), None, 90);
    let out = render(&small, "b.jpg", SourceKind::Jpeg, &[], &opts).unwrap();
    assert!(
      out.master.is_none(),
      "the original is already small: decoding it is cheap"
    );
    let out = render(
      &big,
      "a.jpg",
      SourceKind::Jpeg,
      &[],
      &RenderOptions::default(),
    )
    .unwrap();
    assert!(out.master.is_none(), "not asked");
  }

  #[test]
  fn variants_cut_from_the_master_match_those_of_the_original() {
    let original = jpeg_of(&gradient(4500, 3000), None, 95);
    let jobs = [
      v(Preset::Medium, false, false, OutFormat::Jpeg),
      v(Preset::Huge, false, false, OutFormat::Jpeg),
      v(Preset::Small, true, false, OutFormat::Jpeg),
      v(Preset::Large, true, false, OutFormat::Jpeg),
    ];
    let focal = RenderOptions {
      focal_point: Some((80.0, 30.0)),
      master_box: Some(2048),
      ..RenderOptions::default()
    };
    let direct = render(&original, "o.jpg", SourceKind::Jpeg, &jobs, &focal).unwrap();
    let master = direct.master.as_ref().unwrap();
    let from_master = render(
      &master.bytes,
      "master.jpg",
      SourceKind::Jpeg,
      &jobs,
      &RenderOptions {
        source_size: Some((4500, 3000)),
        master_box: None,
        ..focal.clone()
      },
    )
    .unwrap();
    assert_eq!(
      (from_master.source_width, from_master.source_height),
      (4500, 3000),
      "the original's size"
    );
    for (a, b) in direct.files.iter().zip(&from_master.files) {
      let name = a.variant.file_name();
      assert_eq!(
        (a.width, a.height),
        (b.width, b.height),
        "{name}: same dimensions as announced to the themes"
      );
      let diff = mean_abs_diff(&a.bytes, &b.bytes);
      assert!(diff < 3.0, "{name}: mean difference {diff:.2} / 255");
    }
  }
}

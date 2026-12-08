//! Compression of responses: brotli or gzip, as the client accepts (`Accept-Encoding`).
//!
//! - **Pages of the page cache** (`site/cache.rs`): compressed **once**, when stored ([`Precompressed`], brotli and gzip
//!   at a level close to the best ratio), then replayed as is. A client accepting neither gets the gzip copy decompressed.
//! - **Everything else** (API JSON, administration, theme CSS and JS, pages that are not cached): compressed on the fly by
//!   tower-http's `CompressionLayer` ([`layer`], a fast level), except images, fonts, archives, unknown binaries and
//!   byte ranges. It never compresses a response that already has a `Content-Encoding` (the cached pages).
//! - A compressed response carries a **weak** ETag (`W/"…"`, [`weak_etag_when_encoded`]): its bytes differ from the
//!   uncompressed ones. Every `If-None-Match` comparison of the server ignores `W/`.
//!
//! A reverse proxy in front no longer needs to compress (it leaves responses with a `Content-Encoding` alone).

use std::io::{Read, Write};

use axum::{
  body::Bytes,
  extract::Request,
  http::{HeaderValue, header},
  middleware::Next,
  response::Response,
};
use tower_http::compression::{
  CompressionLayer, CompressionLevel, DefaultPredicate, Predicate,
  predicate::{And, NotForContentType},
};

/// Smaller bodies are not worth compressing (and may grow).
pub const MIN_BYTES: usize = 1024;

/// Levels for a page compressed once and replayed many times (`Precompressed`). Measured on a 42 KB gallery page:
/// brotli 6 + gzip 6 take 2.7 ms for the same sizes as brotli 9 + gzip 9 (12 ms, paid by the visitor of a cache miss).
const BROTLI_QUALITY: i32 = 6;
const GZIP_LEVEL: u32 = 6;

/// Level of on-the-fly compression ([`layer`]): brotli 4 / gzip 4, fast with most of the gain.
const ON_THE_FLY_LEVEL: i32 = 4;

/// Encoding chosen for a response.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
  Brotli,
  Gzip,
  Identity,
}

impl Encoding {
  pub fn header(self) -> Option<HeaderValue> {
    match self {
      Self::Brotli => Some(HeaderValue::from_static("br")),
      Self::Gzip => Some(HeaderValue::from_static("gzip")),
      Self::Identity => None,
    }
  }
}

/// Preferred encoding among those accepted (`Accept-Encoding`, with its `q` weights): brotli, then gzip, else none.
pub fn negotiate(accept_encoding: Option<&str>) -> Encoding {
  let (mut br, mut gzip, mut any) = (None, None, None);
  for part in accept_encoding.unwrap_or("").split(',') {
    let mut fields = part.split(';');
    let name = fields.next().unwrap_or("").trim().to_ascii_lowercase();
    let q = fields
      .find_map(|f| {
        let f = f.trim();
        f.strip_prefix("q=").or_else(|| f.strip_prefix("Q="))
      })
      .map_or(1.0, |q| q.trim().parse::<f32>().unwrap_or(0.0));
    match name.as_str() {
      "br" => br = Some(q),
      "gzip" | "x-gzip" => gzip = Some(q),
      "*" => any = Some(q),
      _ => {}
    }
  }
  let br = br.or(any).unwrap_or(0.0);
  let gzip = gzip.or(any).unwrap_or(0.0);
  if br > 0.0 && br >= gzip {
    Encoding::Brotli
  } else if gzip > 0.0 {
    Encoding::Gzip
  } else {
    Encoding::Identity
  }
}

/// A body kept compressed in both encodings (the uncompressed one is not kept: it is rarely asked for, and
/// decompressing the gzip copy is fast).
pub struct Precompressed {
  pub br: Bytes,
  pub gzip: Bytes,
}

impl Precompressed {
  /// `None` when compression fails (the caller keeps the body as is). CPU-bound: call it from `spawn_blocking`.
  pub fn new(body: &[u8]) -> Option<Self> {
    let mut br = Vec::with_capacity(body.len() / 4);
    let params = brotli::enc::BrotliEncoderParams {
      quality: BROTLI_QUALITY,
      ..Default::default()
    };
    brotli::BrotliCompress(&mut &body[..], &mut br, &params).ok()?;
    let mut gzip = flate2::write::GzEncoder::new(
      Vec::with_capacity(body.len() / 3),
      flate2::Compression::new(GZIP_LEVEL),
    );
    gzip.write_all(body).ok()?;
    Some(Self {
      br: br.into(),
      gzip: gzip.finish().ok()?.into(),
    })
  }

  /// Bytes held in memory.
  pub fn weight(&self) -> usize {
    self.br.len() + self.gzip.len()
  }

  /// The body in `encoding`; `None` only if the gzip copy cannot be decompressed (never for a copy made by [`Self::new`]).
  pub fn get(&self, encoding: Encoding) -> Option<Bytes> {
    match encoding {
      Encoding::Brotli => Some(self.br.clone()),
      Encoding::Gzip => Some(self.gzip.clone()),
      Encoding::Identity => {
        let mut out = Vec::with_capacity(self.gzip.len() * 4);
        flate2::read::GzDecoder::new(&self.gzip[..])
          .read_to_end(&mut out)
          .ok()?;
        Some(out.into())
      }
    }
  }
}

type OnTheFly = And<
  And<And<And<DefaultPredicate, NotForContentType>, NotForContentType>, NotForContentType>,
  NotForContentType,
>;

/// On-the-fly compression of the responses that are not precompressed. `DefaultPredicate`: above 32 bytes, not
/// images (SVG excepted), gRPC or server-sent events; also not fonts (WOFF and WOFF2 are compressed already),
/// archives and unknown binaries (RAW originals).
pub fn layer() -> CompressionLayer<OnTheFly> {
  CompressionLayer::new()
    .quality(CompressionLevel::Precise(ON_THE_FLY_LEVEL))
    .compress_when(
      DefaultPredicate::new()
        .and(NotForContentType::const_new("font/woff"))
        .and(NotForContentType::const_new("application/zip"))
        .and(NotForContentType::const_new("application/gzip"))
        .and(NotForContentType::const_new("application/octet-stream")),
    )
}

/// `W/"…"` from `"…"`; a weak ETag is kept as is.
pub fn weak(etag: &HeaderValue) -> HeaderValue {
  if etag.as_bytes().starts_with(b"W/") {
    return etag.clone();
  }
  HeaderValue::from_bytes(&[b"W/", etag.as_bytes()].concat()).unwrap_or_else(|_| etag.clone())
}

/// Makes the ETag of a compressed response weak (set outside [`layer`]).
pub async fn weak_etag_when_encoded(req: Request, next: Next) -> Response {
  let mut res = next.run(req).await;
  if res.headers().contains_key(header::CONTENT_ENCODING)
    && let Some(etag) = res.headers().get(header::ETAG)
  {
    let weak = weak(etag);
    res.headers_mut().insert(header::ETAG, weak);
  }
  res
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn negotiation_follows_the_weights() {
    use Encoding::*;
    for (accept, expected) in [
      (None, Identity),
      (Some(""), Identity),
      (Some("gzip, deflate, br, zstd"), Brotli),
      (Some("gzip, deflate"), Gzip),
      (Some("GZIP"), Gzip),
      (Some("br;q=0, gzip"), Gzip),
      (Some("br;q=0.5, gzip;q=0.8"), Gzip),
      (Some("br;q=0.8, gzip;q=0.8"), Brotli),
      (Some("identity"), Identity),
      (Some("*"), Brotli),
      (Some("*;q=0, gzip"), Gzip),
      (Some("gzip;q=0, br;q=0"), Identity),
      (Some("deflate"), Identity),
      (Some("br; q=garbage, gzip"), Gzip),
    ] {
      assert_eq!(negotiate(accept), expected, "{accept:?}");
    }
  }

  #[test]
  fn precompressed_bodies_decode_to_the_original() {
    let page = "<p>Galaxie d’Andromède — M31</p>\n".repeat(400);
    let c = Precompressed::new(page.as_bytes()).unwrap();
    assert!(
      c.br.len() * 10 < page.len() && c.gzip.len() * 10 < page.len(),
      "compressed"
    );
    assert_eq!(c.get(Encoding::Identity).unwrap(), page.as_bytes());
    let mut gunzipped = String::new();
    flate2::read::GzDecoder::new(&c.get(Encoding::Gzip).unwrap()[..])
      .read_to_string(&mut gunzipped)
      .unwrap();
    assert_eq!(gunzipped, page);
    let mut unbrotli = Vec::new();
    brotli::BrotliDecompress(&mut &c.get(Encoding::Brotli).unwrap()[..], &mut unbrotli).unwrap();
    assert_eq!(unbrotli, page.as_bytes());
  }

  #[test]
  fn etags_become_weak_once() {
    let strong = HeaderValue::from_static("\"abc\"");
    assert_eq!(weak(&strong), "W/\"abc\"");
    assert_eq!(weak(&weak(&strong)), "W/\"abc\"");
  }
}

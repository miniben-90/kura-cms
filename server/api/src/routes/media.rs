//! Image serving: `GET /media/{internal_id}/{variant}` (e.g. `medium.jpg`, `small-crop.webp`,
//! `large@2x.jpg`) and `GET /media/{internal_id}/original`.
//!
//! Outside `/api` (binary responses), hence absent from the OpenAPI contract; described in `docs/ROADMAP.md`.
//! Derivatives are produced on demand, then cached. Access follows the photo's visibility:
//! an anonymous visitor only gets public photos (404 otherwise). A dead session cookie counts as anonymous (`EmbedViewer`):
//! never a 401 for an image of a public page.
//!
//! **Files are always streamed** (never loaded in memory), in 64 KiB blocks, with
//! support for `Range` (resumed downloads, partial reads), `If-Range` and `ETag`: an
//! original of several hundred MB costs a few KB of memory, and a network cut does not force
//! a full download again.

use std::{io::SeekFrom, path::Path as FsPath};

use axum::{
  Router,
  body::Body,
  extract::{Path, Query, State},
  http::{HeaderMap, HeaderValue, StatusCode, header},
  response::Response,
  routing::get,
};
use entity::{
  enums::{FileType, MaxDownload},
  photos,
};
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};
use serde::Deserialize;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio_util::io::ReaderStream;

use crate::{
  error::{AppError, AppResult},
  media::{
    Variant,
    service::{Queue, download_allowed, raw_content_type},
  },
  state::AppState,
  visibility::{EmbedViewer, photo_condition, photo_is_public},
};

/// Size of the blocks sent to the client (and thus of the memory used per download).
const CHUNK: usize = 64 * 1024;

pub fn routes() -> Router<AppState> {
  Router::new().route("/media/{internal_id}/{file}", get(serve))
}

#[derive(Debug, Deserialize)]
struct MediaQuery {
  /// `true`: response as an attachment (subject to `max_download` for anonymous visitors).
  download: Option<bool>,
  /// Version (changing): allows an "immutable" browser cache.
  v: Option<String>,
}

fn cache_control(public: bool, versioned: bool) -> &'static str {
  match (public, versioned) {
    (true, true) => "public, max-age=31536000, immutable",
    (true, false) => "public, max-age=3600",
    (false, _) => "private, no-cache",
  }
}

fn internal(e: impl Into<anyhow::Error>) -> AppError {
  AppError::Internal(e.into())
}

fn fs_error(e: std::io::Error) -> AppError {
  if e.kind() == std::io::ErrorKind::NotFound {
    AppError::NotFound
  } else {
    internal(e)
  }
}

fn if_none_match(headers: &HeaderMap, etag: &str) -> bool {
  headers
    .get(header::IF_NONE_MATCH)
    .and_then(|v| v.to_str().ok())
    .is_some_and(|v| {
      v.split(',')
        .any(|t| t.trim().trim_start_matches("W/") == etag || t.trim() == "*")
    })
}

// ---------------------------------------------------------------------------
// Byte ranges (RFC 9110, §14)
// ---------------------------------------------------------------------------

/// Requested range, clamped to the file size.
#[derive(Debug, PartialEq, Eq)]
pub enum ByteRange {
  /// No `Range`, unintelligible `Range`, or several ranges: the whole file is sent (allowed by the RFC).
  Full,
  /// Bytes `start..=end` (inclusive bounds, `end < size`).
  Partial { start: u64, end: u64 },
  /// Range outside the file: 416.
  Unsatisfiable,
}

/// Parses a `Range` header. A single range is supported (`a-b`, `a-`, `-n`); the rest is ignored.
pub fn parse_range(header: Option<&str>, len: u64) -> ByteRange {
  let Some(spec) = header.and_then(|h| h.trim().strip_prefix("bytes=")) else {
    return ByteRange::Full;
  };
  if spec.contains(',') {
    return ByteRange::Full;
  }
  let Some((first, last)) = spec.split_once('-') else {
    return ByteRange::Full;
  };
  let (first, last) = (first.trim(), last.trim());
  match (first.is_empty(), last.is_empty()) {
    (true, true) => ByteRange::Full,
    // `-n`: the last n bytes.
    (true, false) => match last.parse::<u64>() {
      Ok(0) => ByteRange::Unsatisfiable,
      Ok(_) if len == 0 => ByteRange::Unsatisfiable,
      Ok(n) => ByteRange::Partial {
        start: len.saturating_sub(n),
        end: len - 1,
      },
      Err(_) => ByteRange::Full,
    },
    (false, _) => {
      let Ok(start) = first.parse::<u64>() else {
        return ByteRange::Full;
      };
      if start >= len {
        return ByteRange::Unsatisfiable;
      }
      let end = if last.is_empty() {
        len - 1
      } else {
        match last.parse::<u64>() {
          Ok(e) if e >= start => e.min(len - 1),
          // End before start: invalid range, ignored.
          _ => return ByteRange::Full,
        }
      };
      ByteRange::Partial { start, end }
    }
  }
}

/// `If-Range`: the range is only honored if the resource has not changed (strong ETag comparison).
fn if_range_allows(headers: &HeaderMap, etag: &str) -> bool {
  headers
    .get(header::IF_RANGE)
    .and_then(|v| v.to_str().ok())
    .is_none_or(|v| v.trim() == etag)
}

/// Response for a file at `path`, streamed, with `Range`, `ETag` and cache headers. Also serves the files of the
/// themes (`site/assets.rs`).
pub(crate) struct FileReply<'a> {
  pub path: &'a FsPath,
  pub content_type: &'static str,
  pub cache_control: &'static str,
  /// `Content-Disposition` value, for a download.
  pub disposition: Option<String>,
}

pub(crate) async fn serve_file(request: &HeaderMap, reply: FileReply<'_>) -> AppResult<Response> {
  let mut file = tokio::fs::File::open(reply.path).await.map_err(fs_error)?;
  let meta = file.metadata().await.map_err(fs_error)?;
  let len = meta.len();
  let modified = meta
    .modified()
    .ok()
    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
    .map_or(0, |d| d.as_secs());
  let etag = format!("\"{len:x}-{modified:x}\"");

  let mut res = Response::builder()
    .header(header::ETAG, &etag)
    .header(header::CACHE_CONTROL, reply.cache_control)
    .header(header::ACCEPT_RANGES, "bytes")
    .header("x-content-type-options", "nosniff");
  if let Some(d) = reply.disposition {
    res = res.header(header::CONTENT_DISPOSITION, d);
  }
  if if_none_match(request, &etag) {
    return res
      .status(StatusCode::NOT_MODIFIED)
      .body(Body::empty())
      .map_err(internal);
  }

  let range = if if_range_allows(request, &etag) {
    parse_range(
      request.get(header::RANGE).and_then(|v| v.to_str().ok()),
      len,
    )
  } else {
    ByteRange::Full
  };
  let res = res.header(
    header::CONTENT_TYPE,
    HeaderValue::from_static(reply.content_type),
  );
  match range {
    ByteRange::Unsatisfiable => res
      .status(StatusCode::RANGE_NOT_SATISFIABLE)
      .header(header::CONTENT_RANGE, format!("bytes */{len}"))
      .body(Body::empty())
      .map_err(internal),
    ByteRange::Partial { start, end } => {
      let count = end - start + 1;
      file.seek(SeekFrom::Start(start)).await.map_err(internal)?;
      res
        .status(StatusCode::PARTIAL_CONTENT)
        .header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{len}"))
        .header(header::CONTENT_LENGTH, count)
        .body(Body::from_stream(ReaderStream::with_capacity(
          file.take(count),
          CHUNK,
        )))
        .map_err(internal)
    }
    ByteRange::Full => res
      .status(StatusCode::OK)
      .header(header::CONTENT_LENGTH, len)
      .body(Body::from_stream(ReaderStream::with_capacity(file, CHUNK)))
      .map_err(internal),
  }
}

async fn serve(
  State(state): State<AppState>,
  EmbedViewer(viewer): EmbedViewer,
  Path((internal_id, file)): Path<(String, String)>,
  Query(q): Query<MediaQuery>,
  headers: HeaderMap,
) -> AppResult<Response> {
  // A logged-in user also sees photos in the trash (backoffice previews).
  let visible = if viewer.is_authenticated() {
    sea_orm::Condition::all()
  } else {
    photo_condition(viewer)
  };
  let photo = photos::Entity::find()
    .filter(photos::Column::InternalId.eq(internal_id.as_str()))
    .filter(visible)
    .one(&state.db)
    .await?
    .ok_or(AppError::NotFound)?;
  if photo.file_type != FileType::Image {
    return Err(AppError::NotFound);
  }
  let cache = cache_control(photo_is_public(&photo), q.v.is_some());

  if file == "original" {
    if !viewer.is_authenticated() && photo.max_download != MaxDownload::Original {
      return Err(AppError::Forbidden);
    }
    let path = state
      .media
      .storage
      .original_path(&photo.internal_id, &photo.filename)
      .await
      .map_err(fs_error)?;
    return serve_file(
      &headers,
      FileReply {
        path: &path,
        content_type: raw_content_type(&photo.filename),
        cache_control: cache,
        disposition: Some(format!("attachment; filename=\"{}\"", photo.filename)),
      },
    )
    .await;
  }

  let variant = Variant::parse(&file).ok_or(AppError::NotFound)?;
  let download = q.download.unwrap_or(false);
  if download && !viewer.is_authenticated() && !download_allowed(photo.max_download, &variant) {
    return Err(AppError::Forbidden);
  }
  // A visitor's request waits for an image job within bounds (503 beyond, `media::service::Queue`).
  let queue = if viewer.is_authenticated() {
    Queue::Owner
  } else {
    Queue::Visitor
  };
  let path = state
    .media
    .derivative(&state.db, &photo, variant, queue)
    .await?;
  let disposition = download.then(|| {
    let stem = photo
      .filename
      .rsplit_once('.')
      .map_or(photo.filename.as_str(), |(s, _)| s);
    format!("attachment; filename=\"{stem}-{}\"", variant.file_name())
  });
  serve_file(
    &headers,
    FileReply {
      path: &path,
      content_type: variant.format.content_type(),
      cache_control: cache,
      disposition,
    },
  )
  .await
}

#[cfg(test)]
mod tests {
  use super::*;

  fn r(h: &str, len: u64) -> ByteRange {
    parse_range(Some(h), len)
  }

  #[test]
  fn single_ranges() {
    assert_eq!(
      r("bytes=0-99", 1000),
      ByteRange::Partial { start: 0, end: 99 }
    );
    assert_eq!(
      r("bytes=500-", 1000),
      ByteRange::Partial {
        start: 500,
        end: 999
      }
    );
    assert_eq!(
      r("bytes=-100", 1000),
      ByteRange::Partial {
        start: 900,
        end: 999
      }
    );
    assert_eq!(
      r("bytes=-5000", 1000),
      ByteRange::Partial { start: 0, end: 999 },
      "suffix longer than the file"
    );
    assert_eq!(
      r("bytes=990-5000", 1000),
      ByteRange::Partial {
        start: 990,
        end: 999
      },
      "truncated end"
    );
    assert_eq!(
      r(" bytes= 0 - 9 ", 1000),
      ByteRange::Partial { start: 0, end: 9 }
    );
    assert_eq!(r("bytes=0-0", 1), ByteRange::Partial { start: 0, end: 0 });
  }

  #[test]
  fn unsatisfiable_ranges() {
    assert_eq!(r("bytes=1000-", 1000), ByteRange::Unsatisfiable);
    assert_eq!(r("bytes=2000-3000", 1000), ByteRange::Unsatisfiable);
    assert_eq!(r("bytes=-0", 1000), ByteRange::Unsatisfiable);
    assert_eq!(r("bytes=0-10", 0), ByteRange::Unsatisfiable, "empty file");
    assert_eq!(r("bytes=-5", 0), ByteRange::Unsatisfiable);
  }

  #[test]
  fn ignored_ranges_are_served_in_full() {
    assert_eq!(parse_range(None, 1000), ByteRange::Full);
    for h in [
      "bytes=0-1,5-6", // several ranges
      "items=0-5",     // unknown unit
      "bytes=abc-def",
      "bytes=10-5", // end before start
      "bytes=-",
      "bytes=5",
      "0-5",
      "",
    ] {
      assert_eq!(r(h, 1000), ByteRange::Full, "{h:?}");
    }
    // Huge values: no overflow.
    assert_eq!(
      r("bytes=0-18446744073709551615", 1000),
      ByteRange::Partial { start: 0, end: 999 }
    );
    assert_eq!(r("bytes=99999999999999999999999-", 1000), ByteRange::Full);
  }
}

//! Objects given to templates: what an anonymous visitor sees, with their canonical URLs.
//! It is the themes' **data contract** (see `docs/THEMES.md`, `theme::API_VERSION`).

use chrono::Datelike;
use entity::{albums, photos, texts};
use serde::Serialize;

use crate::{
  dto::{AlbumDto, PhotoDto, TextDto},
  media::service::{Download, Media},
  theme::{excerpt, render_markdown},
  urls,
  visibility::Viewer,
};

/// Photo: every public field of the API, plus `url`, `alt` and what is needed to build image URLs
/// (`media_id`, `media_version`, used by `image_url` and `srcset`).
#[derive(Debug, Serialize)]
pub struct PhotoView {
  #[serde(flatten)]
  pub photo: PhotoDto,
  /// Photo page (`/photos/{slug}`).
  pub url: String,
  /// Alternative text: title, otherwise the start of the caption, otherwise `photo` of the theme catalogs.
  pub alt: String,
  pub media_id: String,
  pub media_version: i64,
  /// Download offered to visitors (`max_download` of the photo): `{url, width, height, original}`, `null` if none.
  pub download: Option<Download>,
  /// Year of the copyright: capture year, otherwise publication, otherwise upload.
  pub copyright_year: i32,
  /// Creative Commons license of the photo (`license`): `{name, url}`; `null` = all rights reserved.
  pub creative_commons: Option<CreativeCommons>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CreativeCommons {
  /// `CC BY-SA 4.0`…
  pub name: &'static str,
  /// Official page of the license.
  pub url: &'static str,
}

impl PhotoView {
  /// `fallback_alt`: alternative text of a photo without title nor caption, in the page language.
  pub fn new(m: photos::Model, fallback_alt: &str) -> Self {
    let media_id = m.internal_id.clone();
    let media_version = m.file_modified_at.unwrap_or(m.uploaded_at).timestamp();
    let url = m
      .slug
      .as_deref()
      .map_or_else(|| "#".to_owned(), urls::photo);
    let alt = m
      .title
      .clone()
      .filter(|t| !t.trim().is_empty())
      .or_else(|| {
        m.caption
          .as_deref()
          .map(|c| excerpt(c, 120))
          .filter(|c| !c.is_empty())
      })
      .unwrap_or_else(|| fallback_alt.to_owned());
    let download = Media::public_download(&m);
    let copyright_year = m
      .captured_local()
      .or(m.published_at)
      .unwrap_or(m.uploaded_at)
      .year();
    let creative_commons = crate::defaults::creative_commons(&m.license)
      .map(|(name, url)| CreativeCommons { name, url });
    Self {
      photo: PhotoDto::new(m, Viewer::Anonymous),
      url,
      alt,
      media_id,
      media_version,
      download,
      copyright_year,
      creative_commons,
    }
  }
}

#[derive(Debug, Serialize)]
pub struct AlbumView {
  #[serde(flatten)]
  pub album: AlbumDto,
  pub url: String,
  /// Cover (first visible cover, otherwise first visible photo of the album).
  pub cover: Option<PhotoView>,
  pub photo_count: u64,
}

impl AlbumView {
  pub fn new(
    m: albums::Model,
    cover: Option<photos::Model>,
    photo_count: u64,
    fallback_alt: &str,
  ) -> Self {
    let url = m
      .slug
      .as_deref()
      .map_or_else(|| "#".to_owned(), urls::album);
    Self {
      album: AlbumDto::new(m, Viewer::Anonymous),
      url,
      cover: cover.map(|p| PhotoView::new(p, fallback_alt)),
      photo_count,
    }
  }
}

#[derive(Debug, Serialize)]
pub struct TextView {
  #[serde(flatten)]
  pub text: TextDto,
  pub url: String,
  /// HTML of the text, **already safe**: render it with `{{ text.body|safe }}`. Only present on the text page
  /// (not in lists, which do not need it).
  #[serde(skip_serializing_if = "Option::is_none")]
  pub body: Option<String>,
}

/// HTML of a text: the blocks' HTML if any, otherwise the rendered Markdown (raw HTML removed).
pub fn text_body_html(m: &texts::Model) -> String {
  match m.content_html.as_deref() {
    Some(html) => html.to_owned(),
    None => m
      .content
      .as_deref()
      .map(render_markdown)
      .unwrap_or_default(),
  }
}

impl TextView {
  pub fn new(m: texts::Model) -> Self {
    Self::build(m, None)
  }

  /// With the HTML body (text page).
  pub fn full(m: texts::Model) -> Self {
    let body = text_body_html(&m);
    Self::build(m, Some(body))
  }

  /// With a forced body (draft preview in the editor).
  pub fn with_body(m: texts::Model, body: String) -> Self {
    Self::build(m, Some(body))
  }

  fn build(m: texts::Model, body: Option<String>) -> Self {
    let url = m
      .slug
      .as_deref()
      .map_or_else(|| "#".to_owned(), |s| urls::text(m.kind, s));
    Self {
      text: TextDto::new(m, Viewer::Anonymous),
      url,
      body,
    }
  }
}

#[derive(Debug, Serialize)]
pub struct Crumb {
  pub title: String,
  pub url: String,
}

#[derive(Debug, Serialize)]
pub struct PageLink {
  pub number: u64,
  pub url: String,
  pub current: bool,
}

/// Pagination of a list (`?page=n`). Page 1 has no parameter (a single canonical URL).
#[derive(Debug, Serialize)]
pub struct Pagination {
  pub page: u64,
  pub per_page: u64,
  pub total: u64,
  pub total_pages: u64,
  pub prev_url: Option<String>,
  pub next_url: Option<String>,
  /// Pages close to the current page, plus the first and the last.
  pub pages: Vec<PageLink>,
}

pub fn page_url(base: &str, page: u64) -> String {
  if page <= 1 {
    base.to_owned()
  } else if base.contains('?') {
    format!("{base}&page={page}")
  } else {
    format!("{base}?page={page}")
  }
}

impl Pagination {
  pub fn new(base: &str, page: u64, per_page: u64, total: u64) -> Self {
    let total_pages = total.div_ceil(per_page.max(1)).max(1);
    let shown = |n: u64| n == 1 || n == total_pages || n.abs_diff(page) <= 2;
    Self {
      page,
      per_page,
      total,
      total_pages,
      prev_url: (page > 1).then(|| page_url(base, page - 1)),
      next_url: (page < total_pages).then(|| page_url(base, page + 1)),
      pages: (1..=total_pages)
        .filter(|n| shown(*n))
        .map(|n| PageLink {
          number: n,
          url: page_url(base, n),
          current: n == page,
        })
        .collect(),
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn pagination_links_and_window() {
    let p = Pagination::new("/photos", 1, 24, 100);
    assert_eq!(
      (p.total_pages, p.prev_url.as_deref(), p.next_url.as_deref()),
      (5, None, Some("/photos?page=2"))
    );
    let p = Pagination::new("/photos", 3, 24, 100);
    assert_eq!(
      (p.prev_url.as_deref(), p.next_url.as_deref()),
      (Some("/photos?page=2"), Some("/photos?page=4"))
    );
    assert_eq!(
      Pagination::new("/photos", 2, 24, 100).prev_url.as_deref(),
      Some("/photos"),
      "page 1 without a parameter"
    );

    let p = Pagination::new("/albums/x", 10, 10, 1000);
    let numbers: Vec<u64> = p.pages.iter().map(|l| l.number).collect();
    assert_eq!(numbers, [1, 8, 9, 10, 11, 12, 100]);
    assert!(
      p.pages
        .iter()
        .find(|l| l.current)
        .is_some_and(|l| l.number == 10)
    );

    let p = Pagination::new("/photos", 1, 24, 0);
    assert_eq!((p.total_pages, p.pages.len(), p.next_url), (1, 1, None));
    assert_eq!(page_url("/photos/x?album=y", 3), "/photos/x?album=y&page=3");
  }
}

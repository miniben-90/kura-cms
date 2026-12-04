//! API objects: what the client sees, distinct from the database entities.
//! Internal fields (`internal_id`, `filename`, drafts, `deleted_at`) are only
//! returned to authenticated users.

use chrono::{DateTime, FixedOffset};
use entity::{
  albums, api_tokens, categories,
  enums::{AlbumType, FileType, MaxDownload, TextKind, TokenScope, Visibility},
  photos, redirects, settings, tags, texts, users,
};
use serde::Serialize;
use utoipa::ToSchema;

use crate::{
  media::{
    MediaUrls,
    metadata::{Camera, Gps, Iptc, Metadata},
    service::{FocalPoint, Media},
  },
  visibility::Viewer,
};

fn auth_only<T>(viewer: Viewer, value: T) -> Option<T> {
  viewer.is_authenticated().then_some(value)
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PhotoDto {
  pub id: i32,
  /// Authenticated only.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub internal_id: Option<String>,
  pub title: Option<String>,
  pub slug: Option<String>,
  /// Original file name. Authenticated only.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub filename: Option<String>,
  pub caption: Option<String>,
  pub visibility: Visibility,
  pub max_download: MaxDownload,
  /// `all` (all rights reserved) or `x,y` Creative Commons style.
  pub license: String,
  pub file_type: FileType,
  pub featured: bool,
  /// When the photo was last marked as featured (`null` if it is not featured). Read-only.
  pub featured_at: Option<DateTime<FixedOffset>>,
  pub favorite: bool,
  pub uploaded_at: DateTime<FixedOffset>,
  pub captured_at: Option<DateTime<FixedOffset>>,
  pub published_at: Option<DateTime<FixedOffset>>,
  pub modified_at: DateTime<FixedOffset>,
  pub width: Option<i32>,
  pub height: Option<i32>,
  /// Focal point (percentages), used for crops.
  pub focal_point: Option<FocalPoint>,
  pub filesize: i64,
  pub has_exif: bool,
  pub has_iptc: bool,
  /// URLs of the JPEG derivatives. The `v` parameter changes when the file or the focal point changes.
  pub urls: MediaUrls,
  /// URLs of the WebP derivatives.
  pub webp_urls: MediaUrls,
  /// URL of the original file (full resolution, any format: RAW and TIFF included). Authenticated only.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub original_url: Option<String>,
  /// Only present for a deleted photo (authenticated).
  #[serde(skip_serializing_if = "Option::is_none")]
  pub deleted_at: Option<DateTime<FixedOffset>>,
}

impl PhotoDto {
  pub fn new(m: photos::Model, viewer: Viewer) -> Self {
    let (urls, webp_urls) = Media::urls(&m);
    let original_url = auth_only(viewer, Media::original_url(&m));
    // In the camera's time zone (PostgreSQL returns UTC).
    let captured_at = m.captured_local();
    Self {
      id: m.id,
      internal_id: auth_only(viewer, m.internal_id),
      title: m.title,
      slug: m.slug,
      filename: auth_only(viewer, m.filename),
      caption: m.caption,
      visibility: m.visibility,
      max_download: m.max_download,
      license: m.license,
      file_type: m.file_type,
      featured: m.featured,
      featured_at: m.featured_at,
      favorite: m.favorite,
      uploaded_at: m.uploaded_at,
      captured_at,
      published_at: m.published_at,
      modified_at: m.modified_at,
      width: m.width,
      height: m.height,
      focal_point: m.focal_point.as_deref().and_then(FocalPoint::parse),
      filesize: m.filesize,
      has_exif: m.has_exif,
      has_iptc: m.has_iptc,
      urls,
      webp_urls,
      original_url,
      deleted_at: m.deleted_at,
    }
  }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PhotoDetail {
  #[serde(flatten)]
  pub photo: PhotoDto,
  pub tags: Vec<String>,
  pub categories: Vec<CategoryDto>,
  /// Albums (visible to the caller) that contain this photo.
  pub album_ids: Vec<i32>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AlbumDto {
  pub id: i32,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub internal_id: Option<String>,
  pub parent_id: Option<i32>,
  /// Rank among albums with the same parent.
  pub position: i32,
  pub title: Option<String>,
  pub slug: Option<String>,
  pub summary: Option<String>,
  pub description: Option<String>,
  /// Photo sort: `manual` or a field (`captured_at DESC`, `title ASC`…).
  pub sort: String,
  pub visibility: Visibility,
  pub album_type: AlbumType,
  pub featured: bool,
  /// When the album was last marked as featured (`null` if it is not featured). Read-only.
  pub featured_at: Option<DateTime<FixedOffset>>,
  pub published_at: Option<DateTime<FixedOffset>>,
  pub created_at: DateTime<FixedOffset>,
  pub modified_at: DateTime<FixedOffset>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub deleted_at: Option<DateTime<FixedOffset>>,
}

impl AlbumDto {
  pub fn new(m: albums::Model, viewer: Viewer) -> Self {
    Self {
      id: m.id,
      internal_id: auth_only(viewer, m.internal_id),
      parent_id: m.parent_id,
      position: m.position,
      title: m.title,
      slug: m.slug,
      summary: m.summary,
      description: m.description,
      sort: m.sort,
      visibility: m.visibility,
      album_type: m.album_type,
      featured: m.featured,
      featured_at: m.featured_at,
      published_at: m.published_at,
      created_at: m.created_at,
      modified_at: m.modified_at,
      deleted_at: m.deleted_at,
    }
  }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AlbumDetail {
  #[serde(flatten)]
  pub album: AlbumDto,
  pub tags: Vec<String>,
  pub categories: Vec<CategoryDto>,
  /// Cover photos (visible to the caller).
  pub cover_photo_ids: Vec<i32>,
  /// Number of photos visible to the caller.
  pub photo_count: u64,
  /// Number of sub-albums visible to the caller.
  pub child_count: u64,
  /// Effective cover for the caller (`queries::album_cover`): chosen, otherwise first photo, otherwise that of a
  /// child collection. Missing if the album and its descendants have no visible photo.
  pub cover: Option<EffectiveCover>,
  /// Cover photo shown by the public site. May differ from `cover` (or be missing) when that one is not
  /// public: the site never shows a private photo.
  pub public_cover_photo_id: Option<i32>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct EffectiveCover {
  pub photo: PhotoDto,
  pub source: crate::queries::CoverSource,
  /// Collection that provides the photo: the album itself, or a descendant (`source = child`).
  pub album_id: i32,
}

/// Node of the album tree.
#[derive(Debug, Serialize, ToSchema)]
pub struct AlbumNode {
  pub id: i32,
  pub title: Option<String>,
  pub slug: Option<String>,
  pub visibility: Visibility,
  pub album_type: AlbumType,
  pub position: i32,
  #[schema(no_recursion)]
  pub children: Vec<AlbumNode>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TextDto {
  pub id: i32,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub internal_id: Option<String>,
  pub kind: TextKind,
  /// Language of the text (BCP 47 code).
  pub locale: String,
  /// Original text this one translates (`null` for an original).
  pub source_id: Option<i32>,
  pub title: Option<String>,
  pub slug: Option<String>,
  /// Published content (Markdown).
  pub content: Option<String>,
  pub excerpt: Option<String>,
  pub published: bool,
  pub featured_image_id: Option<i32>,
  pub custom_featured_image: Option<String>,
  pub featured: bool,
  pub published_at: Option<DateTime<FixedOffset>>,
  pub created_at: DateTime<FixedOffset>,
  pub modified_at: DateTime<FixedOffset>,
  /// Draft being edited. Authenticated only.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub draft_title: Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub draft: Option<String>,
  /// The draft (block editor) changed since the last publication. Authenticated only.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub unpublished_changes: Option<bool>,
}

impl TextDto {
  pub fn new(m: texts::Model, viewer: Viewer) -> Self {
    let auth = viewer.is_authenticated();
    Self {
      id: m.id,
      internal_id: auth_only(viewer, m.internal_id),
      kind: m.kind,
      locale: m.locale,
      source_id: m.source_id,
      title: m.title,
      slug: m.slug,
      content: m.content,
      excerpt: m.excerpt,
      published: m.published,
      featured_image_id: m.featured_image_id,
      custom_featured_image: m.custom_featured_image,
      featured: m.featured,
      published_at: m.published_at,
      created_at: m.created_at,
      modified_at: m.modified_at,
      draft_title: if auth { m.draft_title } else { None },
      draft: if auth { m.draft } else { None },
      unpublished_changes: auth.then(|| {
        m.draft_saved_at
          .is_some_and(|saved| m.html_published_at.is_none_or(|html| saved > html))
      }),
    }
  }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TextDetail {
  #[serde(flatten)]
  pub text: TextDto,
  pub tags: Vec<String>,
  pub categories: Vec<CategoryDto>,
  /// The other languages of the text (same group) visible to the caller.
  pub translations: Vec<TextTranslationDto>,
}

/// Another language of a text.
#[derive(Debug, Serialize, ToSchema)]
pub struct TextTranslationDto {
  pub id: i32,
  pub locale: String,
  pub title: Option<String>,
  pub slug: Option<String>,
  pub published: bool,
}

impl From<texts::Model> for TextTranslationDto {
  fn from(m: texts::Model) -> Self {
    Self {
      id: m.id,
      locale: m.locale,
      title: m.title,
      slug: m.slug,
      published: m.published,
    }
  }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TagDto {
  pub id: i32,
  pub name: String,
  /// What carries the tag (`GET /tags` for a logged-in user only: it counts private content).
  #[serde(skip_serializing_if = "Option::is_none")]
  pub usage: Option<ContentUsage>,
}

impl From<tags::Model> for TagDto {
  fn from(m: tags::Model) -> Self {
    Self {
      id: m.id,
      name: m.name,
      usage: None,
    }
  }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CategoryDto {
  pub id: i32,
  pub title: String,
  pub slug: String,
  /// What is filed under the category (`GET /categories` for a logged-in user only: it counts private content).
  #[serde(skip_serializing_if = "Option::is_none")]
  pub usage: Option<ContentUsage>,
}

/// Content carrying a tag or filed under a category; photos and albums in the trash are not counted.
#[derive(Debug, Clone, Copy, Default, Serialize, ToSchema)]
pub struct ContentUsage {
  pub photos: u64,
  pub albums: u64,
  pub texts: u64,
}

impl From<categories::Model> for CategoryDto {
  fn from(m: categories::Model) -> Self {
    Self {
      id: m.id,
      title: m.title,
      slug: m.slug,
      usage: None,
    }
  }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SettingDto {
  pub key: String,
  #[schema(value_type = Object)]
  pub value: serde_json::Value,
  pub modified_at: DateTime<FixedOffset>,
}

impl From<settings::Model> for SettingDto {
  fn from(m: settings::Model) -> Self {
    Self {
      key: m.key,
      value: m.value,
      modified_at: m.modified_at,
    }
  }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UserDto {
  pub id: i32,
  pub internal_id: String,
  pub email: String,
  pub first_name: Option<String>,
  pub last_name: Option<String>,
  pub public_first_name: Option<String>,
  pub public_last_name: Option<String>,
  pub public_display: String,
  pub public_email: Option<String>,
  pub created_at: DateTime<FixedOffset>,
  pub modified_at: DateTime<FixedOffset>,
}

impl From<users::Model> for UserDto {
  fn from(m: users::Model) -> Self {
    Self {
      id: m.id,
      internal_id: m.internal_id,
      email: m.email,
      first_name: m.first_name,
      last_name: m.last_name,
      public_first_name: m.public_first_name,
      public_last_name: m.public_last_name,
      public_display: m.public_display,
      public_email: m.public_email,
      created_at: m.created_at,
      modified_at: m.modified_at,
    }
  }
}

/// API token (without its secret, which is only shown at creation).
#[derive(Debug, Serialize, ToSchema)]
pub struct ApiTokenDto {
  pub id: i32,
  pub name: String,
  pub scope: TokenScope,
  pub created_at: DateTime<FixedOffset>,
  pub last_used_at: Option<DateTime<FixedOffset>>,
  pub expires_at: Option<DateTime<FixedOffset>>,
}

impl From<api_tokens::Model> for ApiTokenDto {
  fn from(m: api_tokens::Model) -> Self {
    Self {
      id: m.id,
      name: m.name,
      scope: m.scope,
      created_at: m.created_at,
      last_used_at: m.last_used_at,
      expires_at: m.expires_at,
    }
  }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CreatedToken {
  /// Plain secret: copy it now, it will not be shown again.
  pub token: String,
  pub api_token: ApiTokenDto,
}

/// 301 redirect: an old path to the new one.
#[derive(Debug, Serialize, ToSchema)]
pub struct RedirectDto {
  pub id: i32,
  pub from_path: String,
  /// Site path or absolute URL.
  pub to_path: String,
  /// 301, 302, 307 or 308.
  pub status: i16,
  /// `slug_change` (automatic), `import` or `manual`.
  pub source: String,
  /// Number of times the old URL was followed.
  pub hits: i32,
  pub created_at: DateTime<FixedOffset>,
  pub last_hit_at: Option<DateTime<FixedOffset>>,
}

impl From<redirects::Model> for RedirectDto {
  fn from(m: redirects::Model) -> Self {
    Self {
      id: m.id,
      from_path: m.from_path,
      to_path: m.to_path,
      status: m.status,
      source: m.source,
      hits: m.hits,
      created_at: m.created_at,
      last_hit_at: m.last_hit_at,
    }
  }
}

/// Metadata read from the original file. The GPS position is only shown to logged-in users.
#[derive(Debug, Serialize, ToSchema)]
pub struct ExifDto {
  pub has_exif: bool,
  pub has_iptc: bool,
  /// EXIF orientation (1 to 8).
  pub orientation: Option<u8>,
  pub captured_at: Option<DateTime<FixedOffset>>,
  pub description: Option<String>,
  pub camera: Camera,
  pub iptc: Iptc,
  /// Authenticated only.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub gps: Option<Gps>,
}

impl ExifDto {
  pub fn new(m: Metadata, viewer: Viewer) -> Self {
    Self {
      has_exif: m.has_exif,
      has_iptc: m.has_iptc,
      orientation: m.orientation,
      captured_at: m.captured_at,
      description: m.description,
      camera: m.camera,
      iptc: m.iptc,
      gps: if viewer.is_authenticated() {
        m.gps
      } else {
        None
      },
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn gps_is_hidden_from_anonymous_visitors() {
    let meta = || Metadata {
      gps: Some(Gps {
        latitude: 48.85,
        longitude: 2.35,
        altitude: Some(35.0),
      }),
      has_exif: true,
      ..Default::default()
    };
    assert!(ExifDto::new(meta(), Viewer::Anonymous).gps.is_none());
    let json = serde_json::to_string(&ExifDto::new(meta(), Viewer::Anonymous)).unwrap();
    assert!(!json.contains("gps") && !json.contains("48.85"), "{json}");
    assert!(ExifDto::new(meta(), Viewer::Authenticated).gps.is_some());
  }
}

/// An installed theme (valid or not).
#[derive(Debug, Serialize, ToSchema)]
pub struct ThemeInfo {
  pub name: String,
  pub version: Option<String>,
  pub author: Option<String>,
  pub description: Option<String>,
  /// Version of the data contract targeted by the theme.
  pub api_version: Option<u32>,
  /// Theme this one inherits from.
  pub parent: Option<String>,
  /// Theme currently shown on the public site.
  pub active: bool,
  /// `false`: unusable theme (see `error`).
  pub valid: bool,
  pub error: Option<String>,
  /// `system` (shipped with the server, such as `default`: read only here) or `installed` (can be updated and removed).
  pub origin: crate::theme::ThemeOrigin,
  /// Installed themes: version an update replaced, kept to be restored (`POST /api/themes/{name}/rollback`).
  pub previous_version: Option<String>,
}

/// A theme with its settings schema and their values.
#[derive(Debug, Serialize, ToSchema)]
pub struct ThemeDetail {
  #[serde(flatten)]
  pub info: ThemeInfo,
  pub schema: crate::theme::SettingsSchema,
  /// Effective values (stored ones if valid, otherwise the schema defaults).
  #[schema(value_type = Object)]
  pub values: serde_json::Map<String, serde_json::Value>,
  /// Stored values as is, or `null` if the settings were never changed.
  #[schema(value_type = Option<Object>)]
  pub stored: Option<serde_json::Value>,
  /// Stored translations of the `translatable` fields (`{"en": {"tagline": "…"}}`), or `null`: `values` and
  /// `stored` hold the default language.
  #[schema(value_type = Option<Object>)]
  pub translations: Option<serde_json::Value>,
}

/// Date used to group photos in the archive.
#[derive(Debug, Default, Clone, Copy, serde::Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ArchiveBy {
  /// Publication date (default).
  #[default]
  Published,
  /// Capture date.
  Captured,
  /// Upload date.
  Uploaded,
}

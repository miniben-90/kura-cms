//! Media service: upload (ingestion) of originals and on-demand production of derivatives.

use std::{
  path::PathBuf,
  sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
  },
  time::Duration,
};

use entity::{album_photos, albums, enums::Visibility, photos, settings};
use sea_orm::{
  ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, QueryOrder, Set,
  TransactionTrait,
};
use serde::{Deserialize, Serialize};
use tokio::{
  io::AsyncReadExt,
  sync::{Semaphore, SemaphorePermit},
};
use utoipa::ToSchema;

use super::{
  MASTER_BOX, MASTER_NAME, MediaUrls, OutFormat, Preset, SourceKind, Variant, detect, fit_dims,
  metadata,
  processor::{
    ImageProcessor, Master, NativeProcessor, RenderOptions, RenderOutput, master_covers,
  },
  storage::{LocalStorage, Storage},
};
use crate::{
  auth::{service::now, token},
  config::Config,
  error::{AppError, AppResult},
  links, slug,
};

/// Derivatives produced at upload, from the same decoding: the administration thumbnails (JPEG) and the WebP that the
/// public grids ask for most (`srcset` of the bundled theme: 480 and 800 px). The others are produced on demand, each
/// decoding the original again.
const EAGER: [(Preset, OutFormat); 4] = [
  (Preset::Small, OutFormat::Jpeg),
  (Preset::Medium, OutFormat::Jpeg),
  (Preset::Medium, OutFormat::WebP),
  (Preset::MediumLarge, OutFormat::WebP),
];

/// Download offered to visitors (`Media::public_download`); `photo.download` in the theme templates.
#[derive(Debug, Clone, Serialize)]
pub struct Download {
  pub url: String,
  /// Size of the downloaded image, when the dimensions of the original are known.
  pub width: Option<u32>,
  pub height: Option<u32>,
  /// `true`: the original file itself (any format, RAW included).
  pub original: bool,
}

/// Who asks for an on-demand derivative, hence how long it may wait for an image job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Queue {
  /// An anonymous visitor: anyone can ask for every variant of every public photo, and each one not cached yet
  /// decodes the original again. The wait is bounded (`MEDIA_QUEUE_MAX` waiting, `MEDIA_QUEUE_TIMEOUT_SECS` each):
  /// beyond that, 503 with `Retry-After`, instead of requests (and connections) piling up without limit.
  Visitor,
  /// A logged-in user (backoffice previews): waits as long as needed, like uploads.
  Owner,
}

/// Seconds suggested to a visitor refused by a full image queue.
const BUSY_RETRY_SECS: u64 = 5;

/// Counts a waiting visitor request for as long as it lives.
struct Waiting<'a>(&'a AtomicUsize);

impl Drop for Waiting<'_> {
  fn drop(&mut self) {
    self.0.fetch_sub(1, Ordering::SeqCst);
  }
}

#[derive(Clone)]
pub struct Media {
  pub storage: Arc<dyn Storage>,
  processor: Arc<dyn ImageProcessor>,
  /// Limits concurrent image jobs (resizing is CPU and memory hungry).
  gate: Arc<Semaphore>,
  /// Visitor requests waiting for `gate` (see [`Queue::Visitor`]).
  waiting: Arc<AtomicUsize>,
  queue_timeout: Duration,
  queue_max: usize,
  max_megapixels: u32,
  max_upload_bytes: u64,
}

/// Focal point in percentages of the width and height, as in Koken (`{"x":50,"y":50}`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct FocalPoint {
  /// 0 (left) to 100 (right).
  pub x: f32,
  /// 0 (top) to 100 (bottom).
  pub y: f32,
}

impl FocalPoint {
  pub fn parse(json: &str) -> Option<Self> {
    serde_json::from_str::<Self>(json)
      .ok()
      .filter(Self::is_valid)
  }

  pub fn is_valid(&self) -> bool {
    (0.0..=100.0).contains(&self.x) && (0.0..=100.0).contains(&self.y)
  }

  pub fn to_json(self) -> String {
    serde_json::to_string(&self).unwrap_or_default()
  }
}

fn io_error(e: std::io::Error) -> AppError {
  if e.kind() == std::io::ErrorKind::NotFound {
    AppError::NotFound
  } else {
    AppError::Internal(e.into())
  }
}

/// File name cleaned the Koken way: no accents nor spaces, lowercase, extension kept.
pub fn clean_filename(original: &str) -> String {
  let name = original.rsplit(['/', '\\']).next().unwrap_or(original);
  let (stem, ext) = name.rsplit_once('.').unwrap_or((name, ""));
  let stem = slug::slugify(stem);
  let stem = if stem.is_empty() {
    "photo".to_owned()
  } else {
    stem
  };
  let ext: String = ext
    .chars()
    .filter(char::is_ascii_alphanumeric)
    .take(8)
    .collect::<String>()
    .to_lowercase();
  if ext.is_empty() {
    stem
  } else {
    format!("{stem}.{ext}")
  }
}

/// Temporary file **deleted on drop**: even if the client cuts the connection in the middle of an upload
/// (the request is then dropped without going through error handling), nothing stays on disk.
#[derive(Debug)]
pub struct TmpFile(PathBuf);

impl TmpFile {
  /// Reserves a path; the file will be created by the caller and deleted when the guard is dropped.
  pub fn new(path: PathBuf) -> Self {
    Self(path)
  }

  pub fn path(&self) -> &std::path::Path {
    &self.0
  }
}

impl Drop for TmpFile {
  fn drop(&mut self) {
    // Already moved (successful upload): the "not found" error is expected.
    let _ = std::fs::remove_file(&self.0);
  }
}

/// Parameters of an upload.
pub struct Ingest {
  /// Received file, in the storage's temporary folder.
  pub tmp: TmpFile,
  pub original_name: String,
  pub size: u64,
  pub title: Option<String>,
  pub caption: Option<String>,
  /// `None`: the settings default (`import.visibility`, otherwise private).
  pub visibility: Option<Visibility>,
  pub album_id: Option<i32>,
}

impl Media {
  pub fn new(config: &Config) -> Self {
    Self::with(
      Arc::new(LocalStorage::new(&config.storage_dir)),
      Arc::new(NativeProcessor),
      config,
    )
  }

  pub fn with(
    storage: Arc<dyn Storage>,
    processor: Arc<dyn ImageProcessor>,
    config: &Config,
  ) -> Self {
    Self {
      storage,
      processor,
      gate: Arc::new(Semaphore::new(config.media_concurrency.max(1))),
      waiting: Arc::new(AtomicUsize::new(0)),
      queue_timeout: config.media_queue_timeout,
      queue_max: config.media_queue_max,
      max_megapixels: config.max_megapixels,
      max_upload_bytes: config.max_upload_bytes,
    }
  }

  pub fn max_upload_bytes(&self) -> u64 {
    self.max_upload_bytes
  }

  /// Runs an image job other than a photo's (e.g. the site icon) like the others: on a blocking thread, under the
  /// semaphore that limits concurrent image work (`MEDIA_CONCURRENCY`).
  pub async fn blocking<T: Send + 'static>(
    &self,
    job: impl FnOnce() -> T + Send + 'static,
  ) -> AppResult<T> {
    let _permit = self
      .gate
      .acquire()
      .await
      .map_err(|e| AppError::Internal(e.into()))?;
    tokio::task::spawn_blocking(|| {
      let _job = super::memory::ImageJob::start();
      job()
    })
    .await
    .map_err(|e| AppError::Internal(e.into()))
  }

  /// Version parameter of the media URLs: changes when the file or the focal point changes.
  fn url_version(photo: &photos::Model) -> i64 {
    photo
      .file_modified_at
      .unwrap_or(photo.uploaded_at)
      .timestamp()
  }

  /// What a visitor may download (`max_download`): the original, or the largest JPEG the limit allows.
  /// `None` when downloads are off or the file is not an image. The URL is accepted by `routes/media.rs`
  /// (`download_allowed`, checked by the `offered_downloads_are_allowed` test).
  pub fn public_download(photo: &photos::Model) -> Option<Download> {
    use entity::enums::{FileType, MaxDownload};
    if photo.file_type != FileType::Image {
      return None;
    }
    let dims = |w: Option<i32>, h: Option<i32>| match (w, h) {
      (Some(w), Some(h)) if w > 0 && h > 0 => Some((w as u32, h as u32)),
      _ => None,
    };
    let source = dims(photo.width, photo.height);
    match photo.max_download {
      MaxDownload::None => return None,
      MaxDownload::Original => {
        return Some(Download {
          url: Self::original_url(photo),
          width: source.map(|d| d.0),
          height: source.map(|d| d.1),
          original: true,
        });
      }
      _ => {}
    }
    let variant = download_variant(photo.max_download)?;
    let fitted = source.map(|(w, h)| super::fit_dims(variant.preset.box_size(), w, h));
    Some(Download {
      url: format!(
        "/media/{}/{}?v={}&download=true",
        photo.internal_id,
        variant.file_name(),
        Self::url_version(photo)
      ),
      width: fitted.map(|d| d.0),
      height: fitted.map(|d| d.1),
      original: false,
    })
  }

  /// URL of the original file (`routes/media.rs`: authenticated, or allowed by `max_download`).
  pub fn original_url(photo: &photos::Model) -> String {
    format!(
      "/media/{}/original?v={}",
      photo.internal_id,
      Self::url_version(photo)
    )
  }

  /// URLs of the JPEG and WebP derivatives of a photo.
  pub fn urls(photo: &photos::Model) -> (MediaUrls, MediaUrls) {
    let version = Self::url_version(photo);
    (
      MediaUrls::new(&photo.internal_id, version, OutFormat::Jpeg),
      MediaUrls::new(&photo.internal_id, version, OutFormat::WebP),
    )
  }

  async fn setting_number(db: &DatabaseConnection, key: &str) -> Option<f64> {
    settings::Entity::find_by_id(key)
      .one(db)
      .await
      .ok()
      .flatten()?
      .value
      .as_f64()
  }

  /// Settings common to every render: qualities (`image.jpeg_quality`, `image.webp_quality`) and size limit.
  async fn base_options(&self, db: &DatabaseConnection) -> RenderOptions {
    let mut opts = RenderOptions {
      max_megapixels: self.max_megapixels,
      ..Default::default()
    };
    if let Some(q) = Self::setting_number(db, "image.jpeg_quality").await {
      opts.jpeg_quality = q.clamp(1.0, 100.0) as u8;
    }
    if let Some(q) = Self::setting_number(db, "image.webp_quality").await {
      opts.webp_quality = q.clamp(1.0, 100.0) as f32;
    }
    opts
  }

  /// Render settings of a photo: common settings and focal point.
  async fn render_options(&self, db: &DatabaseConnection, photo: &photos::Model) -> RenderOptions {
    let mut opts = self.base_options(db).await;
    opts.focal_point = photo
      .focal_point
      .as_deref()
      .and_then(FocalPoint::parse)
      .map(|f| (f.x, f.y));
    opts
  }

  /// Format of the source file, from its name and first bytes.
  async fn sniff(path: &std::path::Path, name: &str) -> AppResult<SourceKind> {
    let mut head = [0u8; 16];
    let mut file = tokio::fs::File::open(path).await.map_err(io_error)?;
    let n = file.read(&mut head).await.map_err(io_error)?;
    detect(name, &head[..n]).ok_or_else(|| {
      AppError::UnsupportedMedia(
        "expected an image: JPEG, PNG, TIFF, GIF, WebP or camera RAW".into(),
      )
    })
  }

  /// Permit to run an image job, waiting according to `queue` (see [`Queue`]).
  async fn permit(&self, queue: Queue) -> AppResult<SemaphorePermit<'_>> {
    let internal = |e: tokio::sync::AcquireError| AppError::Internal(e.into());
    if queue == Queue::Owner {
      return self.gate.acquire().await.map_err(internal);
    }
    if let Ok(permit) = self.gate.try_acquire() {
      return Ok(permit);
    }
    let before = self.waiting.fetch_add(1, Ordering::SeqCst);
    let _waiting = Waiting(&self.waiting);
    if before >= self.queue_max {
      tracing::warn!(
        waiting = before,
        "image queue full (MEDIA_QUEUE_MAX): visitor request refused"
      );
      return Err(AppError::Busy(BUSY_RETRY_SECS));
    }
    match tokio::time::timeout(self.queue_timeout, self.gate.acquire()).await {
      Ok(permit) => permit.map_err(internal),
      Err(_) => {
        tracing::warn!(
          "no image job free within {} s (MEDIA_QUEUE_TIMEOUT_SECS): visitor request refused",
          self.queue_timeout.as_secs()
        );
        Err(AppError::Busy(BUSY_RETRY_SECS))
      }
    }
  }

  /// Path of a derivative, produced (and cached) if it does not exist yet. A visitor's request may be refused
  /// with [`AppError::Busy`] when image jobs are saturated ([`Queue`]); a cached derivative is always served.
  pub async fn derivative(
    &self,
    db: &DatabaseConnection,
    photo: &photos::Model,
    variant: Variant,
    queue: Queue,
  ) -> AppResult<PathBuf> {
    let name = variant.file_name();
    if let Some(path) = self
      .storage
      .derivative_path(&photo.internal_id, &name)
      .await
      .map_err(io_error)?
    {
      return Ok(path);
    }
    let _permit = self.permit(queue).await?;
    // Another request may have produced this derivative while waiting.
    if let Some(path) = self
      .storage
      .derivative_path(&photo.internal_id, &name)
      .await
      .map_err(io_error)?
    {
      return Ok(path);
    }

    let opts = self.render_options(db, photo).await;
    // Original larger than the master box: the variant is cut from the master when it covers it (one decode of the
    // original per photo, at upload or on the first miss, instead of one per variant).
    let source = photo
      .width
      .zip(photo.height)
      .and_then(|(w, h)| Some((u32::try_from(w).ok()?, u32::try_from(h).ok()?)))
      .filter(|(w, h)| *w > MASTER_BOX || *h > MASTER_BOX);
    let master = match source {
      Some(dims) => self
        .storage
        .derivative_path(&photo.internal_id, MASTER_NAME)
        .await
        .map_err(io_error)?
        .map(|path| (path, dims)),
      None => None,
    };
    let mut master_usable = master.is_some();
    if let Some((path, dims)) = &master
      && master_covers(&variant, *dims, fit_dims(MASTER_BOX, dims.0, dims.1))
    {
      let (path, dims, processor) = (path.clone(), *dims, self.processor.clone());
      let mut opts = opts.clone();
      opts.source_size = Some(dims);
      let rendered = tokio::task::spawn_blocking(move || {
        processor.render(&path, SourceKind::Jpeg, &[variant], &opts)
      })
      .await
      .map_err(|e| AppError::Internal(e.into()))?;
      match rendered {
        Ok(output) => return self.save_first(photo, &name, output).await,
        // An unreadable master (disk damage, killed write): the original, which writes a new master.
        Err(e) => {
          tracing::warn!(photo = photo.id, error = %e, "master unusable: the original is decoded again");
          master_usable = false;
        }
      }
    }

    let original = self
      .storage
      .original_path(&photo.internal_id, &photo.filename)
      .await
      .map_err(io_error)?;
    let kind = Self::sniff(&original, &photo.filename).await?;
    let processor = self.processor.clone();
    // No usable master (photo uploaded before masters existed, cache purged, unreadable file): made from this decode.
    let make_master = source.is_some() && !master_usable;
    let output = tokio::task::spawn_blocking(move || {
      let mut opts = opts;
      if kind == SourceKind::Raw {
        opts.orientation_hint = metadata::read(&original, kind).orientation;
      }
      opts.master_box = make_master.then_some(MASTER_BOX);
      processor.render(&original, kind, &[variant], &opts)
    })
    .await
    .map_err(|e| AppError::Internal(e.into()))??;
    self.save_master(photo, output.master.as_ref()).await;
    self.save_first(photo, &name, output).await
  }

  /// Saves the only file of a render under `name`.
  async fn save_first(
    &self,
    photo: &photos::Model,
    name: &str,
    output: RenderOutput,
  ) -> AppResult<PathBuf> {
    let file = output
      .files
      .into_iter()
      .next()
      .ok_or_else(|| AppError::Internal(anyhow::anyhow!("no render produced")))?;
    self
      .storage
      .save_derivative(&photo.internal_id, name, &file.bytes)
      .await
      .map_err(io_error)
  }

  /// Caches the master of a photo; a failure only costs a decode of the original later (logged, not an error).
  async fn save_master(&self, photo: &photos::Model, master: Option<&Master>) {
    if let Some(m) = master
      && let Err(e) = self
        .storage
        .save_derivative(&photo.internal_id, MASTER_NAME, &m.bytes)
        .await
    {
      tracing::warn!(photo = photo.id, error = %e, "master not saved");
    }
  }

  /// EXIF/IPTC metadata read from the original.
  pub async fn read_metadata(&self, photo: &photos::Model) -> AppResult<metadata::Metadata> {
    let original = self
      .storage
      .original_path(&photo.internal_id, &photo.filename)
      .await
      .map_err(io_error)?;
    let kind = Self::sniff(&original, &photo.filename).await?;
    tokio::task::spawn_blocking(move || metadata::read(&original, kind))
      .await
      .map_err(|e| AppError::Internal(e.into()))
  }

  /// Deletes the derivatives of a photo (the next access regenerates them).
  pub async fn purge_derivatives(&self, photo: &photos::Model) -> AppResult<()> {
    self
      .storage
      .purge_derivatives(&photo.internal_id)
      .await
      .map_err(io_error)
  }

  /// Receives a file: validates it by decoding it, stores the original, prepares the thumbnails and creates the photo.
  /// On failure, nothing stays on disk.
  pub async fn ingest(&self, db: &DatabaseConnection, req: Ingest) -> AppResult<photos::Model> {
    // The temporary file is deleted by `TmpFile` when `req` is dropped (success, failure or abort).
    self.ingest_inner(db, &req).await
  }

  /// Deletes abandoned uploads (crash, network cut) older than `max_age`.
  pub async fn sweep_tmp(&self, max_age: std::time::Duration) {
    let Ok(mut dir) = tokio::fs::read_dir(self.storage.temp_dir()).await else {
      return;
    };
    while let Ok(Some(entry)) = dir.next_entry().await {
      let old = entry
        .metadata()
        .await
        .ok()
        .filter(|m| m.is_file())
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age > max_age);
      if old {
        let _ = tokio::fs::remove_file(entry.path()).await;
      }
    }
  }

  async fn ingest_inner(&self, db: &DatabaseConnection, req: &Ingest) -> AppResult<photos::Model> {
    let kind = Self::sniff(req.tmp.path(), &req.original_name).await?;
    let filename = clean_filename(&req.original_name);

    // Single decoding: validates the file, gives the dimensions and produces the thumbnails.
    let _permit = self
      .gate
      .acquire()
      .await
      .map_err(|e| AppError::Internal(e.into()))?;
    let path = req.tmp.path().to_path_buf();
    let processor = self.processor.clone();
    // Same settings (quality, limits) as for derivatives produced on demand.
    let opts = self.base_options(db).await;
    let (meta, output) = tokio::task::spawn_blocking(move || {
      let meta = metadata::read(&path, kind);
      let mut opts = opts;
      if kind == SourceKind::Raw {
        opts.orientation_hint = meta.orientation;
      }
      opts.master_box = Some(MASTER_BOX);
      let jobs: Vec<Variant> = EAGER
        .iter()
        .map(|(preset, format)| Variant::new(*preset, *format))
        .collect();
      processor
        .render(&path, kind, &jobs, &opts)
        .map(|o| (meta, o))
    })
    .await
    .map_err(|e| AppError::Internal(e.into()))??;
    drop(_permit);

    // Title: entered, otherwise IPTC, otherwise file name. Caption: entered, IPTC, otherwise EXIF description.
    let stem = filename
      .rsplit_once('.')
      .map_or(filename.as_str(), |(s, _)| s)
      .to_owned();
    let title = req
      .title
      .clone()
      .filter(|t| !t.trim().is_empty())
      .or_else(|| meta.iptc.title.clone())
      .unwrap_or(stem);
    let caption = req
      .caption
      .clone()
      .filter(|c| !c.trim().is_empty())
      .or_else(|| meta.iptc.caption.clone())
      .or_else(|| meta.description.clone());
    let slug = slug::resolve::<photos::Entity, _>(
      db,
      photos::Column::Slug,
      photos::Column::Id,
      None,
      Some(&title),
      None,
    )
    .await?;

    if let Some(album_id) = req.album_id {
      let album = albums::Entity::find_by_id(album_id)
        .filter(albums::Column::DeletedAt.is_null())
        .one(db)
        .await?
        .ok_or_else(|| AppError::BadRequest("album_id: album not found".into()))?;
      crate::routes::albums::ensure_holds_photos(&album)?;
    }

    let internal_id = token::internal_id()?;
    self
      .storage
      .save_original(&internal_id, &filename, req.tmp.path())
      .await
      .map_err(io_error)?;
    for file in &output.files {
      self
        .storage
        .save_derivative(&internal_id, &file.variant.file_name(), &file.bytes)
        .await
        .map_err(io_error)?;
    }
    // The master: every later derivative the themes ask for is cut from it (one decode of the original per photo).
    if let Some(m) = &output.master {
      self
        .storage
        .save_derivative(&internal_id, MASTER_NAME, &m.bytes)
        .await
        .map_err(io_error)?;
    }

    let defaults = crate::defaults::ImportDefaults::load(db).await;
    let visibility = req.visibility.unwrap_or(defaults.visibility);
    let stamp = now();
    let published = if defaults.published_from_capture {
      meta.captured_at.unwrap_or(stamp)
    } else {
      stamp
    };
    let created = async {
      let tx = db.begin().await?;
      let photo = photos::ActiveModel {
        internal_id: Set(internal_id.clone()),
        title: Set(Some(title)),
        slug: Set(slug),
        filename: Set(filename.clone()),
        caption: Set(caption),
        visibility: Set(visibility),
        license: Set(defaults.license.clone()),
        max_download: Set(defaults.max_download),
        captured_at: Set(meta.captured_at),
        // PostgreSQL keeps the instant, not the offset: stored apart (`photos::Model::captured_local`).
        captured_offset: Set(meta.captured_at.as_ref().map(photos::offset_of)),
        published_at: Set(Some(published)),
        file_modified_at: Set(Some(stamp)),
        filesize: Set(i64::try_from(req.size).unwrap_or(i64::MAX)),
        width: Set(i32::try_from(output.source_width).ok()),
        height: Set(i32::try_from(output.source_height).ok()),
        has_exif: Set(meta.has_exif),
        has_iptc: Set(meta.has_iptc),
        ..Default::default()
      }
      .insert(&tx)
      .await?;

      let keywords: Vec<String> = meta
        .iptc
        .keywords
        .iter()
        .map(|k| k.trim().to_owned())
        .filter(|k| !k.is_empty() && k.chars().count() <= 60)
        .take(50)
        .collect();
      if !keywords.is_empty() {
        links::set_tags(&tx, "photo_tags", "photo_id", photo.id, &keywords).await?;
      }
      if let Some(album_id) = req.album_id {
        let last = album_photos::Entity::find()
          .filter(album_photos::Column::AlbumId.eq(album_id))
          .order_by_desc(album_photos::Column::Position)
          .one(&tx)
          .await?;
        album_photos::ActiveModel {
          album_id: Set(album_id),
          photo_id: Set(photo.id),
          position: Set(last.map_or(0, |l| l.position + 1)),
        }
        .insert(&tx)
        .await?;
      }
      tx.commit().await?;
      Ok::<_, AppError>(photo)
    }
    .await;

    if created.is_err() {
      let _ = self.storage.delete_photo(&internal_id).await;
    }
    created
  }
}

pub fn raw_content_type(filename: &str) -> &'static str {
  match filename
    .rsplit_once('.')
    .map(|(_, e)| e.to_ascii_lowercase())
    .as_deref()
  {
    Some("jpg" | "jpeg") => "image/jpeg",
    Some("png") => "image/png",
    Some("gif") => "image/gif",
    Some("webp") => "image/webp",
    Some("tif" | "tiff") => "image/tiff",
    _ => "application/octet-stream",
  }
}

/// May the visitor download this size? `max_download` caps what is offered to the public.
pub fn download_allowed(max: entity::enums::MaxDownload, variant: &Variant) -> bool {
  use entity::enums::MaxDownload::*;
  let limit = match max {
    None => return false,
    // `original` allows the original file itself, hence every derivative (up to `huge@2x`).
    Original => Preset::Huge.box_size() * 2,
    Huge => 2048,
    Xlarge => 1600,
    Large => 1024,
    MediumLarge => 800,
    Medium => 480,
  };
  variant.target_box() <= limit
}

/// Derivative offered for download under a `max_download` limit: the largest plain JPEG it allows (labels of the
/// administration: "Large (1024 px)"…). `None` for `none` and `original` (the original file, not a derivative).
fn download_variant(max: entity::enums::MaxDownload) -> Option<Variant> {
  use entity::enums::MaxDownload::*;
  let preset = match max {
    None | Original => return Option::None,
    Huge => Preset::Huge,
    Xlarge => Preset::Xlarge,
    Large => Preset::Large,
    MediumLarge => Preset::MediumLarge,
    Medium => Preset::Medium,
  };
  Some(Variant {
    preset,
    crop: false,
    hires: false,
    format: OutFormat::Jpeg,
  })
}

#[cfg(test)]
mod tests {
  use super::*;
  use entity::enums::MaxDownload;

  #[test]
  fn offered_downloads_are_allowed() {
    use sea_orm::Iterable;
    for max in MaxDownload::iter() {
      if let Some(v) = download_variant(max) {
        assert!(
          download_allowed(max, &v),
          "{max:?} offers {}",
          v.file_name()
        );
        assert_eq!(Variant::parse(&v.file_name()), Some(v), "{max:?}");
      }
    }
    assert!(download_variant(MaxDownload::None).is_none());
    assert_eq!(
      download_variant(MaxDownload::Large).map(|v| v.file_name()),
      Some("large.jpg".to_owned())
    );
  }

  #[test]
  fn filenames_are_cleaned_like_koken() {
    assert_eq!(
      clean_filename("Nébuleuse d'Orion (final).JPG"),
      "nebuleuse-d-orion-final.jpg"
    );
    assert_eq!(clean_filename("C:\\Photos\\IMG_0001.CR2"), "img-0001.cr2");
    assert_eq!(clean_filename("../../etc/passwd"), "passwd");
    assert_eq!(clean_filename("???.png"), "photo.png");
    assert_eq!(clean_filename("no-extension"), "no-extension");
  }

  #[test]
  fn focal_point_json_round_trip_and_validation() {
    let f = FocalPoint::parse(r#"{"x":30.5,"y":70}"#).unwrap();
    assert_eq!(f, FocalPoint { x: 30.5, y: 70.0 });
    assert_eq!(FocalPoint::parse(&f.to_json()), Some(f));
    assert!(FocalPoint::parse(r#"{"x":150,"y":0}"#).is_none());
    assert!(FocalPoint::parse("50,50").is_none());
  }

  #[test]
  fn download_limits() {
    let v = |p, hires| Variant {
      preset: p,
      crop: false,
      hires,
      format: OutFormat::Jpeg,
    };
    assert!(!download_allowed(
      MaxDownload::None,
      &v(Preset::Tiny, false)
    ));
    assert!(download_allowed(
      MaxDownload::Medium,
      &v(Preset::Medium, false)
    ));
    assert!(!download_allowed(
      MaxDownload::Medium,
      &v(Preset::MediumLarge, false)
    ));
    assert!(
      !download_allowed(MaxDownload::Medium, &v(Preset::Medium, true)),
      "@2x exceeds the limit"
    );
    assert!(download_allowed(
      MaxDownload::Large,
      &v(Preset::Large, false)
    ));
    assert!(!download_allowed(
      MaxDownload::Large,
      &v(Preset::Xlarge, false)
    ));
    assert!(download_allowed(MaxDownload::Huge, &v(Preset::Huge, false)));
    assert!(
      !download_allowed(MaxDownload::Huge, &v(Preset::Huge, true)),
      "Huge = 2048 px, as its label says: huge@2x (4096) is refused"
    );
    assert!(download_allowed(
      MaxDownload::Original,
      &v(Preset::Huge, true)
    ));
  }
}

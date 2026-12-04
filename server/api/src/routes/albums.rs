use std::collections::HashMap;

use axum::{
  Json,
  extract::{Path, Query, State},
  http::StatusCode,
};
use chrono::{DateTime, FixedOffset};
use entity::{
  album_covers, album_photos, albums, categories,
  enums::{AlbumType, Visibility},
  photos, tags,
};
use sea_orm::{
  ActiveModelTrait, ColumnTrait, EntityTrait, IntoActiveModel, ModelTrait, Order, PaginatorTrait,
  QueryFilter, QueryOrder, QuerySelect, Set, TransactionTrait,
  sea_query::{Expr, ExprTrait, Func},
};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

use super::shared::{PhotoIds, SetCategories, SetTags};
use crate::{
  auth::{Auth, service::now, token},
  dto::{AlbumDetail, AlbumDto, AlbumNode, CategoryDto, EffectiveCover, PhotoDto},
  error::{AppError, AppResult, ErrorBody},
  links,
  pagination::{Page, PageParams, apply_sort, check_len, contains_ci, fetch_page, parse_sort},
  queries::{
    COVER_DEPTH, album_cover, album_covers, child_counts, descendant_album_ids, photo_counts,
  },
  redirects,
  serde_helpers::double_option,
  slug,
  state::AppState,
  urls,
  visibility::{Viewer, album_condition, photo_condition, visible_album_ids},
};

pub fn routes() -> OpenApiRouter<AppState> {
  OpenApiRouter::new()
    .routes(routes!(list_albums, create_album))
    .routes(routes!(album_tree))
    .routes(routes!(get_album, patch_album, delete_album))
    .routes(routes!(
      list_album_photos,
      set_album_photos,
      add_album_photos
    ))
    .routes(routes!(remove_album_photo))
    .routes(routes!(album_cards))
    .routes(routes!(move_album_photos))
    .routes(routes!(move_featured_albums))
    .routes(routes!(move_album))
    .routes(routes!(set_album_covers))
    .routes(routes!(set_album_tags))
    .routes(routes!(set_album_categories))
}

// ---------------------------------------------------------------------------
// Reading
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AlbumFilter {
  /// Albums whose parent is this id.
  pub parent_id: Option<i32>,
  /// `true`: root albums only.
  pub root: Option<bool>,
  pub slug: Option<String>,
  /// Ignored for an anonymous visitor (who only sees public content).
  pub visibility: Option<Visibility>,
  pub album_type: Option<AlbumType>,
  /// `true`: featured albums.
  pub featured: Option<bool>,
  /// Tag name (case ignored).
  pub tag: Option<String>,
  /// Category slug.
  pub category: Option<String>,
  /// Search in the title.
  pub q: Option<String>,
  /// `position` (default), `title`, `created_at`, `modified_at`, `published_at`; `-` prefix for descending.
  /// `featured`: the order of featured albums on the site (manual order, see `POST /albums/featured/move`).
  pub sort: Option<String>,
}

/// List of the albums visible to the caller.
#[utoipa::path(
    get, path = "/albums", tag = "albums",
    params(PageParams, AlbumFilter),
    responses((status = 200, body = Page<AlbumDto>), (status = 400, body = ErrorBody)),
    security((), ("session" = []), ("bearer" = []))
)]
async fn list_albums(
  State(state): State<AppState>,
  viewer: Viewer,
  Query(page): Query<PageParams>,
  Query(f): Query<AlbumFilter>,
) -> AppResult<Json<Page<AlbumDto>>> {
  let mut sel = albums::Entity::find().filter(album_condition(viewer));
  if let Some(ids) = visible_album_ids(&state.db, viewer).await? {
    sel = sel.filter(albums::Column::Id.is_in(ids));
  }
  if f.root == Some(true) {
    sel = sel.filter(albums::Column::ParentId.is_null());
  }
  if let Some(p) = f.parent_id {
    sel = sel.filter(albums::Column::ParentId.eq(p));
  }
  if let Some(s) = &f.slug {
    sel = sel.filter(albums::Column::Slug.eq(s.as_str()));
  }
  if let Some(v) = f.visibility {
    sel = sel.filter(albums::Column::Visibility.eq(v));
  }
  if let Some(t) = f.album_type {
    sel = sel.filter(albums::Column::AlbumType.eq(t));
  }
  if let Some(v) = f.featured {
    sel = sel.filter(albums::Column::Featured.eq(v));
  }
  if let Some(tag) = &f.tag {
    sel = sel
      .inner_join(tags::Entity)
      .filter(Expr::expr(Func::lower(Expr::col(tags::Column::Name))).eq(tag.to_lowercase()));
  }
  if let Some(cat) = &f.category {
    sel = sel
      .inner_join(categories::Entity)
      .filter(categories::Column::Slug.eq(cat.as_str()));
  }
  if let Some(q) = f.q.as_deref().filter(|q| !q.trim().is_empty()) {
    sel = sel.filter(contains_ci(albums::Column::Title, q.trim()));
  }
  if f.sort.as_deref() == Some("featured") {
    let sel = crate::queries::featured_albums_order(sel);
    return Ok(Json(
      fetch_page(sel, &state.db, &page, |m| AlbumDto::new(m, viewer)).await?,
    ));
  }
  let order = parse_sort(
    f.sort.as_deref(),
    &[
      ("position", albums::Column::Position),
      ("title", albums::Column::Title),
      ("created_at", albums::Column::CreatedAt),
      ("modified_at", albums::Column::ModifiedAt),
      ("published_at", albums::Column::PublishedAt),
    ],
    (albums::Column::Position, Order::Asc),
  )?;
  let sel = apply_sort(sel, order, albums::Column::Id);
  Ok(Json(
    fetch_page(sel, &state.db, &page, |m| AlbumDto::new(m, viewer)).await?,
  ))
}

/// Full tree of visible albums (an album with a hidden ancestor does not appear).
#[utoipa::path(
    get, path = "/albums/tree", tag = "albums",
    responses((status = 200, body = Vec<AlbumNode>)),
    security((), ("session" = []), ("bearer" = []))
)]
async fn album_tree(
  State(state): State<AppState>,
  viewer: Viewer,
) -> AppResult<Json<Vec<AlbumNode>>> {
  let mut sel = albums::Entity::find().filter(album_condition(viewer));
  if let Some(ids) = visible_album_ids(&state.db, viewer).await? {
    sel = sel.filter(albums::Column::Id.is_in(ids));
  }
  let rows = sel
    .order_by_asc(albums::Column::Position)
    .order_by_asc(albums::Column::Id)
    .all(&state.db)
    .await?;
  let mut by_parent: HashMap<Option<i32>, Vec<albums::Model>> = HashMap::new();
  for a in rows {
    by_parent.entry(a.parent_id).or_default().push(a);
  }
  fn build(
    parent: Option<i32>,
    map: &mut HashMap<Option<i32>, Vec<albums::Model>>,
  ) -> Vec<AlbumNode> {
    map
      .remove(&parent)
      .unwrap_or_default()
      .into_iter()
      .map(|a| AlbumNode {
        id: a.id,
        title: a.title,
        slug: a.slug,
        visibility: a.visibility,
        album_type: a.album_type,
        position: a.position,
        children: build(Some(a.id), map),
      })
      .collect()
  }
  Ok(Json(build(None, &mut by_parent)))
}

/// Loads an album visible to the caller (404 otherwise, without revealing its existence).
async fn load_visible(state: &AppState, viewer: Viewer, id: i32) -> AppResult<albums::Model> {
  let album = albums::Entity::find_by_id(id)
    .filter(album_condition(viewer))
    .one(&state.db)
    .await?
    .ok_or(AppError::NotFound)?;
  if let Some(ids) = visible_album_ids(&state.db, viewer).await?
    && !ids.contains(&album.id)
  {
    return Err(AppError::NotFound);
  }
  Ok(album)
}

/// A set holds collections, never photos: otherwise they would be invisible in the administration (a set
/// is shown as collection thumbnails) and yet become its cover.
pub(crate) fn ensure_holds_photos(album: &albums::Model) -> AppResult<()> {
  if album.album_type == AlbumType::Set {
    return Err(AppError::BadRequest(
      "a set holds collections, not photos".into(),
    ));
  }
  Ok(())
}

/// Changing a collection's type must not leave anything behind: an album with photos does not become a set,
/// a set with collections (even in the trash) does not become an album.
async fn ensure_type_change(
  state: &AppState,
  album: &albums::Model,
  to: AlbumType,
) -> AppResult<()> {
  if to == album.album_type {
    return Ok(());
  }
  if to == AlbumType::Set {
    let photos = album_photos::Entity::find()
      .filter(album_photos::Column::AlbumId.eq(album.id))
      .count(&state.db)
      .await?;
    if photos > 0 {
      return Err(AppError::BadRequest(
        "an album that contains photos cannot become a set".into(),
      ));
    }
  } else {
    let children = albums::Entity::find()
      .filter(albums::Column::ParentId.eq(album.id))
      .count(&state.db)
      .await?;
    if children > 0 {
      return Err(AppError::BadRequest(
        "a set that contains collections cannot become an album".into(),
      ));
    }
  }
  Ok(())
}

async fn load_for_write(state: &AppState, id: i32) -> AppResult<albums::Model> {
  albums::Entity::find_by_id(id)
    .filter(albums::Column::DeletedAt.is_null())
    .one(&state.db)
    .await?
    .ok_or(AppError::NotFound)
}

async fn detail(state: &AppState, viewer: Viewer, album: albums::Model) -> AppResult<AlbumDetail> {
  let db = &state.db;
  let tag_names = album
    .find_related(tags::Entity)
    .order_by_asc(tags::Column::Name)
    .all(db)
    .await?
    .into_iter()
    .map(|t| t.name)
    .collect();
  let cats = album
    .find_related(categories::Entity)
    .order_by_asc(categories::Column::Title)
    .all(db)
    .await?
    .into_iter()
    .map(CategoryDto::from)
    .collect();
  let cover_photo_ids: Vec<i32> = photos::Entity::find()
    .inner_join(album_covers::Entity)
    .filter(album_covers::Column::AlbumId.eq(album.id))
    .filter(photo_condition(viewer))
    .select_only()
    .column(photos::Column::Id)
    .order_by_asc(photos::Column::Id)
    .into_tuple()
    .all(db)
    .await?;
  let photo_count = photos::Entity::find()
    .inner_join(album_photos::Entity)
    .filter(album_photos::Column::AlbumId.eq(album.id))
    .filter(photo_condition(viewer))
    .count(db)
    .await?;
  let child_count = albums::Entity::find()
    .filter(albums::Column::ParentId.eq(album.id))
    .filter(album_condition(viewer))
    .count(db)
    .await?;
  let cover = album_cover(db, &album, viewer, COVER_DEPTH)
    .await?
    .map(|c| EffectiveCover {
      photo: PhotoDto::new(c.photo, viewer),
      source: c.source,
      album_id: c.album_id,
    });
  let public_cover_photo_id = album_cover(db, &album, Viewer::Anonymous, COVER_DEPTH)
    .await?
    .map(|c| c.photo.id);
  Ok(AlbumDetail {
    album: AlbumDto::new(album, viewer),
    tags: tag_names,
    categories: cats,
    cover_photo_ids,
    cover,
    public_cover_photo_id,
    photo_count,
    child_count,
  })
}

/// Album detail, with tags, categories, covers and counters.
#[utoipa::path(
    get, path = "/albums/{id}", tag = "albums",
    params(("id" = i32, Path, description = "Album id")),
    responses((status = 200, body = AlbumDetail), (status = 404, body = ErrorBody)),
    security((), ("session" = []), ("bearer" = []))
)]
async fn get_album(
  State(state): State<AppState>,
  viewer: Viewer,
  Path(id): Path<i32>,
) -> AppResult<Json<AlbumDetail>> {
  let album = load_visible(&state, viewer, id).await?;
  Ok(Json(detail(&state, viewer, album).await?))
}

/// Photos of an album, in the album's order (manual or by field), filtered by visibility.
#[utoipa::path(
    get, path = "/albums/{id}/photos", tag = "albums",
    params(("id" = i32, Path, description = "Album id"), PageParams),
    responses((status = 200, body = Page<PhotoDto>), (status = 404, body = ErrorBody)),
    security((), ("session" = []), ("bearer" = []))
)]
async fn list_album_photos(
  State(state): State<AppState>,
  viewer: Viewer,
  Path(id): Path<i32>,
  Query(page): Query<PageParams>,
) -> AppResult<Json<Page<PhotoDto>>> {
  let album = load_visible(&state, viewer, id).await?;
  let sel = crate::queries::album_photos(&album, viewer);
  Ok(Json(
    fetch_page(sel, &state.db, &page, |m| PhotoDto::new(m, viewer)).await?,
  ))
}

// ---------------------------------------------------------------------------
// Writing
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateAlbum {
  pub title: Option<String>,
  /// Derived from the title if missing.
  pub slug: Option<String>,
  pub parent_id: Option<i32>,
  /// At the end of the albums with the same parent if missing.
  pub position: Option<i32>,
  pub summary: Option<String>,
  pub description: Option<String>,
  pub sort: Option<String>,
  /// Missing: `import.collection_visibility` (private by default).
  pub visibility: Option<Visibility>,
  #[serde(default)]
  pub album_type: AlbumType,
  pub featured: Option<bool>,
  pub published_at: Option<DateTime<FixedOffset>>,
}

/// Partial update: a missing field is kept, a `null` field is cleared.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PatchAlbum {
  #[serde(default, deserialize_with = "double_option")]
  #[schema(value_type = Option<String>)]
  pub title: Option<Option<String>>,
  pub slug: Option<String>,
  #[serde(default, deserialize_with = "double_option")]
  #[schema(value_type = Option<i32>)]
  pub parent_id: Option<Option<i32>>,
  pub position: Option<i32>,
  #[serde(default, deserialize_with = "double_option")]
  #[schema(value_type = Option<String>)]
  pub summary: Option<Option<String>>,
  #[serde(default, deserialize_with = "double_option")]
  #[schema(value_type = Option<String>)]
  pub description: Option<Option<String>>,
  pub sort: Option<String>,
  pub visibility: Option<Visibility>,
  pub album_type: Option<AlbumType>,
  pub featured: Option<bool>,
  #[serde(default, deserialize_with = "double_option")]
  #[schema(value_type = Option<String>, format = DateTime)]
  pub published_at: Option<Option<DateTime<FixedOffset>>>,
}

fn validate_text(title: Option<&str>, summary: Option<&str>, sort: Option<&str>) -> AppResult<()> {
  check_len("title", title, 255)?;
  check_len("summary", summary, 255)?;
  check_len("sort", sort, 50)
}

/// The parent must exist, and be neither the album itself nor one of its descendants.
async fn ensure_valid_parent(
  state: &AppState,
  album_id: Option<i32>,
  parent_id: i32,
) -> AppResult<()> {
  let mut current = Some(parent_id);
  for _ in 0..64 {
    let Some(pid) = current else { return Ok(()) };
    if Some(pid) == album_id {
      return Err(AppError::BadRequest(
        "an album cannot be placed inside itself or one of its descendants".into(),
      ));
    }
    let parent = albums::Entity::find_by_id(pid)
      .filter(albums::Column::DeletedAt.is_null())
      .one(&state.db)
      .await?
      .ok_or_else(|| AppError::BadRequest("parent album not found".into()))?;
    current = parent.parent_id;
  }
  Err(AppError::BadRequest("album hierarchy too deep".into()))
}

async fn next_position(state: &AppState, parent_id: Option<i32>) -> AppResult<i32> {
  let mut q = albums::Entity::find().filter(albums::Column::DeletedAt.is_null());
  q = match parent_id {
    Some(p) => q.filter(albums::Column::ParentId.eq(p)),
    None => q.filter(albums::Column::ParentId.is_null()),
  };
  let last = q
    .order_by_desc(albums::Column::Position)
    .one(&state.db)
    .await?;
  Ok(last.map_or(0, |a| a.position + 1))
}

/// Creates an album.
#[utoipa::path(
    post, path = "/albums", tag = "albums", request_body = CreateAlbum,
    responses((status = 201, body = AlbumDto), (status = 400, body = ErrorBody), (status = 409, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn create_album(
  State(state): State<AppState>,
  auth: Auth,
  crate::extract::AppJson(body): crate::extract::AppJson<CreateAlbum>,
) -> AppResult<(StatusCode, Json<AlbumDto>)> {
  auth.require_write()?;
  validate_text(
    body.title.as_deref(),
    body.summary.as_deref(),
    body.sort.as_deref(),
  )?;
  if let Some(p) = body.parent_id {
    ensure_valid_parent(&state, None, p).await?;
  }
  let slug = slug::resolve::<albums::Entity, _>(
    &state.db,
    albums::Column::Slug,
    albums::Column::Id,
    body.slug.as_deref(),
    body.title.as_deref(),
    None,
  )
  .await?;
  let position = match body.position {
    Some(p) => p,
    None => next_position(&state, body.parent_id).await?,
  };
  let created = albums::ActiveModel {
    internal_id: Set(token::internal_id()?),
    parent_id: Set(body.parent_id),
    position: Set(position),
    title: Set(body.title),
    slug: Set(slug),
    summary: Set(body.summary),
    description: Set(body.description),
    sort: Set(body.sort.unwrap_or_else(|| "manual".into())),
    visibility: Set(match body.visibility {
      Some(v) => v,
      None => {
        crate::defaults::ImportDefaults::load(&state.db)
          .await
          .collection_visibility
      }
    }),
    album_type: Set(body.album_type),
    featured: Set(body.featured.unwrap_or(false)),
    featured_at: Set(super::shared::featured_since(
      false,
      None,
      body.featured.unwrap_or(false),
    )),
    published_at: Set(body.published_at),
    ..Default::default()
  }
  .insert(&state.db)
  .await?;
  Ok((
    StatusCode::CREATED,
    Json(AlbumDto::new(created, Viewer::Authenticated)),
  ))
}

/// Updates an album (partial update).
#[utoipa::path(
    patch, path = "/albums/{id}", tag = "albums", request_body = PatchAlbum,
    params(("id" = i32, Path, description = "Album id")),
    responses((status = 200, body = AlbumDto), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn patch_album(
  State(state): State<AppState>,
  auth: Auth,
  Path(id): Path<i32>,
  crate::extract::AppJson(body): crate::extract::AppJson<PatchAlbum>,
) -> AppResult<Json<AlbumDto>> {
  auth.require_write()?;
  let album = load_for_write(&state, id).await?;
  validate_text(
    body.title.as_ref().and_then(|t| t.as_deref()),
    body.summary.as_ref().and_then(|t| t.as_deref()),
    body.sort.as_deref(),
  )?;
  if let Some(to) = body.album_type {
    ensure_type_change(&state, &album, to).await?;
  }
  let mut am = album.clone().into_active_model();
  if let Some(Some(parent)) = body.parent_id {
    ensure_valid_parent(&state, Some(id), parent).await?;
  }
  if let Some(parent) = body.parent_id {
    am.parent_id = Set(parent);
    if body.position.is_none() && parent != album.parent_id {
      am.position = Set(next_position(&state, parent).await?);
    }
  }
  if let Some(slug_value) = body.slug.as_deref() {
    am.slug = Set(
      slug::resolve::<albums::Entity, _>(
        &state.db,
        albums::Column::Slug,
        albums::Column::Id,
        Some(slug_value),
        None,
        Some(id),
      )
      .await?,
    );
  }
  if let Some(v) = body.title {
    am.title = Set(v);
  }
  if let Some(v) = body.position {
    am.position = Set(v);
  }
  if let Some(v) = body.summary {
    am.summary = Set(v);
  }
  if let Some(v) = body.description {
    am.description = Set(v);
  }
  if let Some(v) = body.sort {
    am.sort = Set(v);
  }
  if let Some(v) = body.visibility {
    am.visibility = Set(v);
  }
  if let Some(v) = body.album_type {
    am.album_type = Set(v);
  }
  if let Some(v) = body.featured {
    am.featured = Set(v);
    am.featured_at = Set(super::shared::featured_since(
      album.featured,
      album.featured_at,
      v,
    ));
    if v != album.featured {
      am.featured_order = Set(None);
    }
  }
  if let Some(v) = body.published_at {
    am.published_at = Set(v);
  }
  am.modified_at = Set(now());
  let updated = am.update(&state.db).await?;
  if let (Some(old), Some(new)) = (&album.slug, &updated.slug) {
    redirects::record_move(&state.db, &urls::album(old), &urls::album(new)).await?;
  }
  Ok(Json(AlbumDto::new(updated, Viewer::Authenticated)))
}

/// Deletes an album (soft delete). Rejected if it still contains sub-albums.
#[utoipa::path(
    delete, path = "/albums/{id}", tag = "albums",
    params(("id" = i32, Path, description = "Album id")),
    responses((status = 204), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn delete_album(
  State(state): State<AppState>,
  auth: Auth,
  Path(id): Path<i32>,
) -> AppResult<StatusCode> {
  auth.require_write()?;
  let album = load_for_write(&state, id).await?;
  let children = albums::Entity::find()
    .filter(albums::Column::ParentId.eq(id))
    .filter(albums::Column::DeletedAt.is_null())
    .count(&state.db)
    .await?;
  if children > 0 {
    return Err(AppError::Conflict(
      "the album contains sub-albums: move or delete them first".into(),
    ));
  }
  let mut am = album.into_active_model();
  am.deleted_at = Set(Some(now()));
  am.modified_at = Set(now());
  am.update(&state.db).await?;
  Ok(StatusCode::NO_CONTENT)
}

/// Replaces the photos of an album (the given order becomes the manual order).
#[utoipa::path(
    put, path = "/albums/{id}/photos", tag = "albums", request_body = PhotoIds,
    params(("id" = i32, Path, description = "Album id")),
    responses((status = 204), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn set_album_photos(
  State(state): State<AppState>,
  auth: Auth,
  Path(id): Path<i32>,
  crate::extract::AppJson(body): crate::extract::AppJson<PhotoIds>,
) -> AppResult<StatusCode> {
  auth.require_write()?;
  ensure_holds_photos(&load_for_write(&state, id).await?)?;
  links::ensure_exist::<photos::Entity, _>(
    &state.db,
    photos::Column::Id,
    &body.photo_ids,
    "photos",
  )
  .await?;
  let tx = state.db.begin().await?;
  links::replace_ordered_links(
    &tx,
    "album_photos",
    "album_id",
    id,
    "photo_id",
    &body.photo_ids,
  )
  .await?;
  tx.commit().await?;
  Ok(StatusCode::NO_CONTENT)
}

/// Appends photos to the end of an album (those already there are ignored; the existing order is kept).
#[utoipa::path(
    post, path = "/albums/{id}/photos", tag = "albums", request_body = PhotoIds,
    params(("id" = i32, Path, description = "Album id")),
    responses((status = 204), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn add_album_photos(
  State(state): State<AppState>,
  auth: Auth,
  Path(id): Path<i32>,
  crate::extract::AppJson(body): crate::extract::AppJson<PhotoIds>,
) -> AppResult<StatusCode> {
  auth.require_write()?;
  ensure_holds_photos(&load_for_write(&state, id).await?)?;
  links::ensure_exist::<photos::Entity, _>(
    &state.db,
    photos::Column::Id,
    &body.photo_ids,
    "photos",
  )
  .await?;
  let tx = state.db.begin().await?;
  let existing: std::collections::HashSet<i32> = album_photos::Entity::find()
    .filter(album_photos::Column::AlbumId.eq(id))
    .all(&tx)
    .await?
    .into_iter()
    .map(|l| l.photo_id)
    .collect();
  let mut next = album_photos::Entity::find()
    .filter(album_photos::Column::AlbumId.eq(id))
    .order_by_desc(album_photos::Column::Position)
    .one(&tx)
    .await?
    .map_or(0, |l| l.position + 1);
  let mut seen = std::collections::HashSet::new();
  for photo_id in body.photo_ids {
    if existing.contains(&photo_id) || !seen.insert(photo_id) {
      continue;
    }
    album_photos::ActiveModel {
      album_id: Set(id),
      photo_id: Set(photo_id),
      position: Set(next),
    }
    .insert(&tx)
    .await?;
    next += 1;
  }
  tx.commit().await?;
  Ok(StatusCode::NO_CONTENT)
}

/// Removes a photo from an album (without deleting it). Idempotent.
#[utoipa::path(
    delete, path = "/albums/{id}/photos/{photo_id}", tag = "albums",
    params(("id" = i32, Path, description = "Album id"), ("photo_id" = i32, Path, description = "Photo id")),
    responses((status = 204), (status = 404, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn remove_album_photo(
  State(state): State<AppState>,
  auth: Auth,
  Path((id, photo_id)): Path<(i32, i32)>,
) -> AppResult<StatusCode> {
  auth.require_write()?;
  load_for_write(&state, id).await?;
  album_photos::Entity::delete_many()
    .filter(album_photos::Column::AlbumId.eq(id))
    .filter(album_photos::Column::PhotoId.eq(photo_id))
    .exec(&state.db)
    .await?;
  Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, serde::Serialize, ToSchema)]
pub struct AlbumCard {
  #[serde(flatten)]
  pub album: AlbumDto,
  /// Photos of the album (for a set: 0).
  pub photo_count: u64,
  /// Direct sub-collections.
  pub child_count: u64,
  /// Cover: the album's cover photo, otherwise its first photo; for a set, that of its first child that has one.
  pub cover: Option<PhotoDto>,
}

#[derive(Debug, Default, serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct CardsQuery {
  /// Collections of this parent (a set); missing: the root collections.
  pub parent_id: Option<i32>,
  pub visibility: Option<Visibility>,
}

/// Collections (albums and sets) of one level, with cover and counters: enough to show them as thumbnails in the administration.
#[utoipa::path(
    get, path = "/albums/cards", tag = "albums", params(CardsQuery),
    responses((status = 200, body = Vec<AlbumCard>), (status = 401, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn album_cards(
  State(state): State<AppState>,
  _auth: Auth,
  Query(q): Query<CardsQuery>,
) -> AppResult<Json<Vec<AlbumCard>>> {
  let mut sel = albums::Entity::find().filter(albums::Column::DeletedAt.is_null());
  sel = match q.parent_id {
    Some(p) => sel.filter(albums::Column::ParentId.eq(p)),
    None => sel.filter(albums::Column::ParentId.is_null()),
  };
  if let Some(v) = q.visibility {
    sel = sel.filter(albums::Column::Visibility.eq(v));
  }
  let rows = sel
    .order_by_asc(albums::Column::Position)
    .order_by_asc(albums::Column::Id)
    .limit(500)
    .all(&state.db)
    .await?;
  // A fixed number of queries, whatever the number of albums (the library shows up to 500 of them).
  let ids: Vec<i32> = rows.iter().map(|a| a.id).collect();
  let photo_counts = photo_counts(&state.db, &ids, Viewer::Authenticated, false).await?;
  let child_counts = child_counts(&state.db, &ids).await?;
  let mut covers = album_covers(&state.db, &rows, Viewer::Authenticated, COVER_DEPTH).await?;
  let cards: Vec<AlbumCard> = rows
    .into_iter()
    .map(|album| AlbumCard {
      photo_count: photo_counts.get(&album.id).copied().unwrap_or(0),
      child_count: child_counts.get(&album.id).copied().unwrap_or(0),
      cover: covers
        .remove(&album.id)
        .map(|c| PhotoDto::new(c.photo, Viewer::Authenticated)),
      album: AlbumDto::new(album, Viewer::Authenticated),
    })
    .collect();
  Ok(Json(cards))
}

/// New order after moving `moved` (in the given order) just before `before`, or to the end.
/// Items that are not moved keep their relative order. Pure function, tested separately.
pub(crate) fn reorder(
  current: &[i32],
  moved: &[i32],
  before: Option<i32>,
) -> Result<Vec<i32>, String> {
  let moved_set: std::collections::HashSet<i32> = moved.iter().copied().collect();
  if moved_set.len() != moved.len() {
    return Err("duplicate ids".into());
  }
  if let Some(m) = moved.iter().find(|m| !current.contains(m)) {
    return Err(format!("item {m} does not belong to this set"));
  }
  let mut rest: Vec<i32> = current
    .iter()
    .copied()
    .filter(|c| !moved_set.contains(c))
    .collect();
  let at = match before {
    None => rest.len(),
    Some(b) if moved_set.contains(&b) => {
      return Err("the destination cannot be a moved item".into());
    }
    Some(b) => rest
      .iter()
      .position(|c| *c == b)
      .ok_or_else(|| format!("destination {b} does not belong to this set"))?,
  };
  rest.splice(at..at, moved.iter().copied());
  Ok(rest)
}

#[derive(Debug, serde::Deserialize, ToSchema)]
pub struct MovePhotos {
  /// Photos to move, in the order they must follow each other; all must already belong to the album.
  pub photo_ids: Vec<i32>,
  /// The photos are placed just before this one; missing or `null`: at the end.
  pub before_photo_id: Option<i32>,
  /// The album is sorted by a field (date, title…) and the move was made on what the screen shows: first turn that
  /// order into the manual order (every photo, trashed ones included) and switch the album to `manual`, then move.
  /// Ignored when the album is already `manual`.
  #[serde(default)]
  pub from_current_sort: bool,
}

/// Moves featured albums in the manual featured order (home, `/featured`); every featured album is renumbered, so
/// the caller does not need the whole list. 400 if an album is not featured (or in the trash).
#[utoipa::path(
    post, path = "/albums/featured/move", tag = "albums", request_body = super::shared::MoveFeatured,
    responses((status = 204), (status = 400, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn move_featured_albums(
  State(state): State<AppState>,
  auth: Auth,
  crate::extract::AppJson(body): crate::extract::AppJson<super::shared::MoveFeatured>,
) -> AppResult<StatusCode> {
  auth.require_write()?;
  crate::featured::move_albums(&state.db, &body.ids, body.before_id).await?;
  Ok(StatusCode::NO_CONTENT)
}

/// Moves photos within an album's manual order, without having to know the whole album (lists are paginated).
/// The manual order is only visible if the album's sort is `manual` (see `from_current_sort`).
#[utoipa::path(
    post, path = "/albums/{id}/photos/move", tag = "albums", request_body = MovePhotos,
    params(("id" = i32, Path, description = "Album id")),
    responses((status = 204), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn move_album_photos(
  State(state): State<AppState>,
  auth: Auth,
  Path(id): Path<i32>,
  crate::extract::AppJson(body): crate::extract::AppJson<MovePhotos>,
) -> AppResult<StatusCode> {
  auth.require_write()?;
  let album = load_for_write(&state, id).await?;
  if body.photo_ids.is_empty() || body.photo_ids.len() > 10_000 {
    return Err(AppError::BadRequest(
      "photo_ids: from 1 to 10,000 photos".into(),
    ));
  }
  let tx = state.db.begin().await?;
  let links = album_photos::Entity::find()
    .filter(album_photos::Column::AlbumId.eq(id))
    .order_by_asc(album_photos::Column::Position)
    .order_by_asc(album_photos::Column::PhotoId)
    .all(&tx)
    .await?;
  let mut current: Vec<i32> = links.iter().map(|l| l.photo_id).collect();
  if body.from_current_sort && !crate::queries::is_manual_sort(&album.sort) {
    // Same set of photos, in the order the album showed; the album now uses it as its manual order.
    current = crate::queries::album_photo_ids_in_sort(&tx, &album).await?;
    let mut am: albums::ActiveModel = album.into();
    am.sort = Set("manual".into());
    am.modified_at = Set(now());
    am.update(&tx).await?;
  }
  let order =
    reorder(&current, &body.photo_ids, body.before_photo_id).map_err(AppError::BadRequest)?;
  let old: std::collections::HashMap<i32, i32> =
    links.iter().map(|l| (l.photo_id, l.position)).collect();
  for (index, photo_id) in order.iter().enumerate() {
    let position =
      i32::try_from(index).map_err(|_| AppError::BadRequest("album too large".into()))?;
    if old.get(photo_id) != Some(&position) {
      album_photos::Entity::update_many()
        .col_expr(
          album_photos::Column::Position,
          sea_orm::sea_query::Expr::value(position),
        )
        .filter(album_photos::Column::AlbumId.eq(id))
        .filter(album_photos::Column::PhotoId.eq(*photo_id))
        .exec(&tx)
        .await?;
    }
  }
  tx.commit().await?;
  Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, serde::Deserialize, ToSchema)]
pub struct MoveAlbum {
  /// New parent (a set); missing or `null`: at the root.
  pub parent_id: Option<i32>,
  /// The album is placed just before this sibling (child of the new parent); missing or `null`: at the end.
  pub before_id: Option<i32>,
}

/// Moves an album: changes its parent (a set, or the root) and/or its order among its siblings.
#[utoipa::path(
    post, path = "/albums/{id}/move", tag = "albums", request_body = MoveAlbum,
    params(("id" = i32, Path, description = "Album id")),
    responses((status = 204), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn move_album(
  State(state): State<AppState>,
  auth: Auth,
  Path(id): Path<i32>,
  crate::extract::AppJson(body): crate::extract::AppJson<MoveAlbum>,
) -> AppResult<StatusCode> {
  auth.require_write()?;
  let album = load_for_write(&state, id).await?;
  if let Some(parent_id) = body.parent_id {
    ensure_valid_parent(&state, Some(id), parent_id).await?;
    let parent = albums::Entity::find_by_id(parent_id)
      .filter(albums::Column::DeletedAt.is_null())
      .one(&state.db)
      .await?
      .ok_or_else(|| AppError::BadRequest("parent album not found".into()))?;
    if parent.album_type != AlbumType::Set {
      return Err(AppError::BadRequest("only sets can contain albums".into()));
    }
  }
  let tx = state.db.begin().await?;
  let mut siblings = albums::Entity::find().filter(albums::Column::DeletedAt.is_null());
  siblings = match body.parent_id {
    Some(p) => siblings.filter(albums::Column::ParentId.eq(p)),
    None => siblings.filter(albums::Column::ParentId.is_null()),
  };
  let siblings = siblings
    .order_by_asc(albums::Column::Position)
    .order_by_asc(albums::Column::Id)
    .all(&tx)
    .await?;
  // The moved album is removed from its current list (same parent) so that `reorder` only sees it once.
  let mut current: Vec<i32> = siblings.iter().map(|a| a.id).filter(|a| *a != id).collect();
  current.push(id);
  let order = reorder(&current, &[id], body.before_id).map_err(AppError::BadRequest)?;
  let old: std::collections::HashMap<i32, i32> =
    siblings.iter().map(|a| (a.id, a.position)).collect();
  for (index, album_id) in order.iter().enumerate() {
    let position =
      i32::try_from(index).map_err(|_| AppError::BadRequest("too many albums".into()))?;
    let moved = *album_id == id;
    if moved || old.get(album_id) != Some(&position) {
      let mut am = albums::ActiveModel {
        id: Set(*album_id),
        position: Set(position),
        ..Default::default()
      };
      if moved && album.parent_id != body.parent_id {
        am.parent_id = Set(body.parent_id);
      }
      am.update(&tx).await?;
    }
  }
  tx.commit().await?;
  Ok(StatusCode::NO_CONTENT)
}

/// Replaces the cover photos of an album.
#[utoipa::path(
    put, path = "/albums/{id}/covers", tag = "albums", request_body = PhotoIds,
    params(("id" = i32, Path, description = "Album id")),
    responses((status = 204), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn set_album_covers(
  State(state): State<AppState>,
  auth: Auth,
  Path(id): Path<i32>,
  crate::extract::AppJson(body): crate::extract::AppJson<PhotoIds>,
) -> AppResult<StatusCode> {
  auth.require_write()?;
  let album = load_for_write(&state, id).await?;
  links::ensure_exist::<photos::Entity, _>(
    &state.db,
    photos::Column::Id,
    &body.photo_ids,
    "photos",
  )
  .await?;
  // A set has no photos of its own: its cover is chosen among those of its collections (same depth as the cover
  // rule), so as not to show a photo unrelated to its content.
  if album.album_type == AlbumType::Set && !body.photo_ids.is_empty() {
    let inside = descendant_album_ids(&state.db, album.id, COVER_DEPTH).await?;
    let allowed: std::collections::HashSet<i32> = album_photos::Entity::find()
      .filter(album_photos::Column::AlbumId.is_in(inside))
      .filter(album_photos::Column::PhotoId.is_in(body.photo_ids.clone()))
      .all(&state.db)
      .await?
      .into_iter()
      .map(|l| l.photo_id)
      .collect();
    if let Some(outside) = body.photo_ids.iter().find(|p| !allowed.contains(p)) {
      return Err(AppError::BadRequest(format!(
        "photo {outside} does not belong to any collection of this set"
      )));
    }
  }
  let tx = state.db.begin().await?;
  links::replace_links(
    &tx,
    "album_covers",
    "album_id",
    id,
    "photo_id",
    &body.photo_ids,
  )
  .await?;
  tx.commit().await?;
  Ok(StatusCode::NO_CONTENT)
}

/// Replaces the tags of an album.
#[utoipa::path(
    put, path = "/albums/{id}/tags", tag = "albums", request_body = SetTags,
    params(("id" = i32, Path, description = "Album id")),
    responses((status = 204), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn set_album_tags(
  State(state): State<AppState>,
  auth: Auth,
  Path(id): Path<i32>,
  crate::extract::AppJson(body): crate::extract::AppJson<SetTags>,
) -> AppResult<StatusCode> {
  auth.require_write()?;
  load_for_write(&state, id).await?;
  let tx = state.db.begin().await?;
  links::set_tags(&tx, "album_tags", "album_id", id, &body.tags).await?;
  tx.commit().await?;
  Ok(StatusCode::NO_CONTENT)
}

/// Replaces the categories of an album.
#[utoipa::path(
    put, path = "/albums/{id}/categories", tag = "albums", request_body = SetCategories,
    params(("id" = i32, Path, description = "Album id")),
    responses((status = 204), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn set_album_categories(
  State(state): State<AppState>,
  auth: Auth,
  Path(id): Path<i32>,
  crate::extract::AppJson(body): crate::extract::AppJson<SetCategories>,
) -> AppResult<StatusCode> {
  auth.require_write()?;
  load_for_write(&state, id).await?;
  let tx = state.db.begin().await?;
  links::set_categories(&tx, "album_categories", "album_id", id, &body.category_ids).await?;
  tx.commit().await?;
  Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod reorder_tests {
  use super::reorder;

  #[test]
  fn moves_before_a_target_or_to_the_end() {
    let cur = [1, 2, 3, 4, 5];
    assert_eq!(reorder(&cur, &[4], Some(2)).unwrap(), [1, 4, 2, 3, 5]);
    assert_eq!(reorder(&cur, &[1], None).unwrap(), [2, 3, 4, 5, 1]);
    assert_eq!(reorder(&cur, &[5], Some(1)).unwrap(), [5, 1, 2, 3, 4]);
    assert_eq!(
      reorder(&cur, &[2, 4], Some(1)).unwrap(),
      [2, 4, 1, 3, 5],
      "the given order is kept"
    );
    assert_eq!(reorder(&cur, &[4, 2], Some(5)).unwrap(), [1, 3, 4, 2, 5]);
    assert_eq!(
      reorder(&cur, &[2, 3], Some(4)).unwrap(),
      cur,
      "already in place: unchanged"
    );
  }

  #[test]
  fn rejects_inconsistent_requests() {
    let cur = [1, 2, 3];
    assert!(reorder(&cur, &[9], None).is_err(), "unknown item");
    assert!(reorder(&cur, &[1], Some(9)).is_err(), "unknown destination");
    assert!(
      reorder(&cur, &[1, 2], Some(2)).is_err(),
      "destination among the moved items"
    );
    assert!(reorder(&cur, &[1, 1], None).is_err(), "duplicates");
    assert_eq!(reorder(&cur, &[], None).unwrap(), cur, "nothing to move");
  }
}

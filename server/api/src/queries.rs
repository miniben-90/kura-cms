//! Queries shared by the JSON API and the public pages.

use std::collections::HashMap;

use entity::{album_covers, album_photos, albums, photos};
use sea_orm::{
  ColumnTrait, ConnectionTrait, DbErr, EntityTrait, Order, QueryFilter, QueryOrder, QuerySelect,
  QueryTrait, Select,
  sea_query::{Alias, Expr, ExprTrait, Func, NullOrdering, Query, SimpleExpr, WindowStatement},
};

use crate::visibility::{Viewer, album_condition, photo_condition};

/// Order of featured content, **the same** in the administration (`?sort=featured`) and on the site (home,
/// `/featured`): items not placed by hand yet first (`featured_order` unset, most recently featured first: a newly
/// featured item shows on top), then the manual order (`featured_order`), then the newest.
pub fn featured_order<E: EntityTrait>(
  sel: Select<E>,
  order: E::Column,
  since: E::Column,
  id: E::Column,
) -> Select<E> {
  sel
    .order_by_with_nulls(order, Order::Asc, NullOrdering::First)
    .order_by_with_nulls(since, Order::Desc, NullOrdering::Last)
    .order_by_desc(id)
}

pub fn featured_photos_order(sel: Select<photos::Entity>) -> Select<photos::Entity> {
  featured_order(
    sel,
    photos::Column::FeaturedOrder,
    photos::Column::FeaturedAt,
    photos::Column::Id,
  )
}

pub fn featured_albums_order(sel: Select<albums::Entity>) -> Select<albums::Entity> {
  featured_order(
    sel,
    albums::Column::FeaturedOrder,
    albums::Column::FeaturedAt,
    albums::Column::Id,
  )
}

/// Order of an album's photos, according to its `sort` field.
enum PhotoOrder {
  Manual,
  Field(photos::Column, Order),
}

fn photo_order(sort: &str) -> PhotoOrder {
  let mut parts = sort.split_whitespace();
  let field = parts.next().unwrap_or("manual");
  let order = if parts.next().is_some_and(|d| d.eq_ignore_ascii_case("desc")) {
    Order::Desc
  } else {
    Order::Asc
  };
  let col = match field {
    "captured_on" | "captured_at" => photos::Column::CapturedAt,
    "uploaded_on" | "uploaded_at" => photos::Column::UploadedAt,
    "published_on" | "published_at" => photos::Column::PublishedAt,
    "title" => photos::Column::Title,
    "filename" => photos::Column::Filename,
    _ => return PhotoOrder::Manual,
  };
  PhotoOrder::Field(col, order)
}

/// Sort expression of a photo column. The capture date falls back to the upload date when missing (photo without
/// EXIF): that is the date shown under the thumbnail, and without it PostgreSQL would put these photos first in
/// descending order. Columns are qualified: the expression is also used in joins and window functions.
fn photo_sort_expr(col: photos::Column) -> SimpleExpr {
  if matches!(col, photos::Column::CapturedAt) {
    Func::coalesce([
      Expr::col((photos::Entity, photos::Column::CapturedAt)),
      Expr::col((photos::Entity, photos::Column::UploadedAt)),
    ])
    .into()
  } else {
    Expr::col((photos::Entity, col))
  }
}

/// Sorts by column (see [`photo_sort_expr`]).
pub fn order_photos_by(
  sel: Select<photos::Entity>,
  col: photos::Column,
  order: Order,
) -> Select<photos::Entity> {
  sel.order_by(photo_sort_expr(col), order)
}

/// **The** order of an album's photos (`sort` field: manual or by field), photo id last so that it is stable.
/// Used by the album pages, the covers and the reordering, so that they always agree.
fn album_photo_order(sort: &str) -> [(SimpleExpr, Order); 2] {
  let first = match photo_order(sort) {
    PhotoOrder::Manual => (
      Expr::col((album_photos::Entity, album_photos::Column::Position)),
      Order::Asc,
    ),
    PhotoOrder::Field(col, order) => (photo_sort_expr(col), order),
  };
  [
    first,
    (Expr::col((photos::Entity, photos::Column::Id)), Order::Asc),
  ]
}

fn in_album_order(sel: Select<photos::Entity>, sort: &str) -> Select<photos::Entity> {
  album_photo_order(sort)
    .into_iter()
    .fold(sel, |sel, (expr, order)| sel.order_by(expr, order))
}

/// Photos of an album, in the album's order (manual or by field), filtered by visibility.
pub fn album_photos(album: &albums::Model, viewer: Viewer) -> Select<photos::Entity> {
  let sel = photos::Entity::find()
    .inner_join(album_photos::Entity)
    .filter(album_photos::Column::AlbumId.eq(album.id))
    .filter(photo_condition(viewer));
  in_album_order(sel, &album.sort)
}

/// `true` when the album shows its photos in their manual order (`album_photos.position`).
pub fn is_manual_sort(sort: &str) -> bool {
  matches!(photo_order(sort), PhotoOrder::Manual)
}

/// Ids of **every** photo linked to an album (trashed ones included: they keep their place for a restore), in the
/// order the album's sort gives. Used to turn a sort by field into the same manual order.
pub async fn album_photo_ids_in_sort<C: sea_orm::ConnectionTrait>(
  db: &C,
  album: &albums::Model,
) -> Result<Vec<i32>, sea_orm::DbErr> {
  let sel = photos::Entity::find()
    .inner_join(album_photos::Entity)
    .filter(album_photos::Column::AlbumId.eq(album.id));
  in_album_order(sel, &album.sort)
    .select_only()
    .column(photos::Column::Id)
    .into_tuple::<i32>()
    .all(db)
    .await
}

/// Where the effective cover of an album comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CoverSource {
  /// Chosen (`album_covers`).
  Chosen,
  /// First photo of the album, according to its sort.
  Own,
  /// Cover of a child collection (a set has no photos of its own).
  Child,
}

/// Effective cover: the photo, its origin, and the collection that provided it (the album itself, or a descendant).
#[derive(Debug, Clone)]
pub struct Cover {
  pub photo: photos::Model,
  pub source: CoverSource,
  pub album_id: i32,
}

/// Search depth in child collections (same value in the administration and on the site).
pub const COVER_DEPTH: u8 = 3;

/// **The** cover rule, for the administration (`Viewer::Authenticated`) as well as for the site (`Viewer::Anonymous`):
/// chosen photo if visible, otherwise first photo of the album (according to its sort), otherwise cover of the first visible child
/// (up to `depth` levels). A photo not visible to `viewer` is never used. It is [`album_covers`] with a list of one.
pub async fn album_cover<C: ConnectionTrait>(
  db: &C,
  album: &albums::Model,
  viewer: Viewer,
  depth: u8,
) -> Result<Option<Cover>, DbErr> {
  Ok(
    album_covers(db, std::slice::from_ref(album), viewer, depth)
      .await?
      .remove(&album.id),
  )
}

/// [`album_cover`] of several albums at once, by album id (albums without a cover are missing). A fixed number of
/// queries per level, whatever the number of albums: chosen covers, first photos (one per distinct sort), the photos
/// themselves, then the children for the albums still without a cover.
pub async fn album_covers<C: ConnectionTrait>(
  db: &C,
  albums: &[albums::Model],
  viewer: Viewer,
  depth: u8,
) -> Result<HashMap<i32, Cover>, DbErr> {
  let mut covers = HashMap::new();
  if albums.is_empty() {
    return Ok(covers);
  }
  let ids: Vec<i32> = albums.iter().map(|a| a.id).collect();

  // Chosen: the visible chosen photo with the lowest id.
  let chosen: Vec<(i32, i32)> = album_covers::Entity::find()
    .inner_join(photos::Entity)
    .filter(album_covers::Column::AlbumId.is_in(ids.clone()))
    .filter(photo_condition(viewer))
    .select_only()
    .column(album_covers::Column::AlbumId)
    .column(album_covers::Column::PhotoId)
    .order_by_asc(album_covers::Column::PhotoId)
    .into_tuple()
    .all(db)
    .await?;
  let mut picked: HashMap<i32, (i32, CoverSource)> = HashMap::new();
  for (album_id, photo_id) in chosen {
    picked
      .entry(album_id)
      .or_insert((photo_id, CoverSource::Chosen));
  }

  // Own: the first visible photo in the album's order, one query per distinct sort.
  let mut by_sort: HashMap<&str, Vec<i32>> = HashMap::new();
  for a in albums.iter().filter(|a| !picked.contains_key(&a.id)) {
    by_sort.entry(a.sort.as_str()).or_default().push(a.id);
  }
  for (sort, album_ids) in by_sort {
    for (album_id, photo_id) in first_photos(db, sort, album_ids, viewer).await? {
      picked.insert(album_id, (photo_id, CoverSource::Own));
    }
  }

  if !picked.is_empty() {
    let photo_ids: Vec<i32> = picked.values().map(|(p, _)| *p).collect();
    let found: HashMap<i32, photos::Model> = photos::Entity::find()
      .filter(photos::Column::Id.is_in(photo_ids))
      .all(db)
      .await?
      .into_iter()
      .map(|p| (p.id, p))
      .collect();
    for (album_id, (photo_id, source)) in picked {
      // The same photo can be the cover of several albums: cloned.
      if let Some(photo) = found.get(&photo_id) {
        covers.insert(
          album_id,
          Cover {
            photo: photo.clone(),
            source,
            album_id,
          },
        );
      }
    }
  }

  // Child: the cover of the first visible child (in the manual order) that has one.
  let without: Vec<i32> = ids
    .into_iter()
    .filter(|id| !covers.contains_key(id))
    .collect();
  if depth == 0 || without.is_empty() {
    return Ok(covers);
  }
  let children = albums::Entity::find()
    .filter(album_condition(viewer))
    .filter(albums::Column::ParentId.is_in(without))
    .order_by_asc(albums::Column::Position)
    .order_by_asc(albums::Column::Id)
    .all(db)
    .await?;
  let child_covers = Box::pin(album_covers(db, &children, viewer, depth - 1)).await?;
  for child in &children {
    let Some(parent) = child.parent_id else {
      continue;
    };
    if covers.contains_key(&parent) {
      continue;
    }
    if let Some(found) = child_covers.get(&child.id) {
      covers.insert(
        parent,
        Cover {
          photo: found.photo.clone(),
          source: CoverSource::Child,
          album_id: found.album_id,
        },
      );
    }
  }
  Ok(covers)
}

/// `(album id, photo id)` of the first visible photo of each album, all sharing the order `sort`
/// (`ROW_NUMBER()` per album: PostgreSQL, and SQLite since 3.25).
async fn first_photos<C: ConnectionTrait>(
  db: &C,
  sort: &str,
  album_ids: Vec<i32>,
  viewer: Viewer,
) -> Result<Vec<(i32, i32)>, DbErr> {
  let mut window =
    WindowStatement::partition_by((album_photos::Entity, album_photos::Column::AlbumId));
  for (expr, order) in album_photo_order(sort) {
    window.order_by_expr(expr, order);
  }
  let mut ranked = photos::Entity::find()
    .inner_join(album_photos::Entity)
    .filter(album_photos::Column::AlbumId.is_in(album_ids))
    .filter(photo_condition(viewer))
    .select_only()
    .column_as(album_photos::Column::AlbumId, "album_id")
    .column_as(photos::Column::Id, "photo_id")
    .into_query();
  ranked.expr_window_as(Expr::cust("ROW_NUMBER()"), window, Alias::new("rn"));
  let first = Query::select()
    .column(Alias::new("album_id"))
    .column(Alias::new("photo_id"))
    .from_subquery(ranked, Alias::new("ranked"))
    .and_where(Expr::col(Alias::new("rn")).eq(1))
    .to_owned();
  db.query_all(&first)
    .await?
    .iter()
    .map(|row| Ok((row.try_get("", "album_id")?, row.try_get("", "photo_id")?)))
    .collect()
}

/// Visible photos of each album, by album id (albums without photos are missing). `with_slug`: only the photos
/// that have a page (what the public album page lists).
pub async fn photo_counts<C: ConnectionTrait>(
  db: &C,
  album_ids: &[i32],
  viewer: Viewer,
  with_slug: bool,
) -> Result<HashMap<i32, u64>, DbErr> {
  if album_ids.is_empty() {
    return Ok(HashMap::new());
  }
  let mut sel = photos::Entity::find()
    .inner_join(album_photos::Entity)
    .filter(album_photos::Column::AlbumId.is_in(album_ids.to_vec()))
    .filter(photo_condition(viewer));
  if with_slug {
    sel = sel.filter(photos::Column::Slug.is_not_null());
  }
  let rows: Vec<(i32, i64)> = sel
    .select_only()
    .column(album_photos::Column::AlbumId)
    .column_as(photos::Column::Id.count(), "n")
    .group_by(album_photos::Column::AlbumId)
    .into_tuple()
    .all(db)
    .await?;
  Ok(counts(rows))
}

/// Child collections of each album (trash excluded), by album id.
pub async fn child_counts<C: ConnectionTrait>(
  db: &C,
  album_ids: &[i32],
) -> Result<HashMap<i32, u64>, DbErr> {
  if album_ids.is_empty() {
    return Ok(HashMap::new());
  }
  let rows: Vec<(i32, i64)> = albums::Entity::find()
    .filter(albums::Column::ParentId.is_in(album_ids.to_vec()))
    .filter(albums::Column::DeletedAt.is_null())
    .select_only()
    .column(albums::Column::ParentId)
    .column_as(albums::Column::Id.count(), "n")
    .group_by(albums::Column::ParentId)
    .into_tuple()
    .all(db)
    .await?;
  Ok(counts(rows))
}

fn counts(rows: Vec<(i32, i64)>) -> HashMap<i32, u64> {
  rows
    .into_iter()
    .map(|(id, n)| (id, u64::try_from(n).unwrap_or(0)))
    .collect()
}

/// Ids of an album's descendant collections, up to `depth` levels (trash excluded).
pub async fn descendant_album_ids<C: ConnectionTrait>(
  db: &C,
  album_id: i32,
  depth: u8,
) -> Result<Vec<i32>, DbErr> {
  let mut all = Vec::new();
  let mut level = vec![album_id];
  for _ in 0..depth {
    if level.is_empty() {
      break;
    }
    level = albums::Entity::find()
      .filter(albums::Column::ParentId.is_in(level))
      .filter(albums::Column::DeletedAt.is_null())
      .select_only()
      .column(albums::Column::Id)
      .into_tuple()
      .all(db)
      .await?;
    all.extend_from_slice(&level);
  }
  Ok(all)
}

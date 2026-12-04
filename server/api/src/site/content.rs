//! Public content as the pages read it: visible photos, albums and essays, pagination, translations in the page
//! language, featured photos and albums.

use entity::{
  album_translations, albums, categories, category_translations, enums::TextKind,
  photo_translations, photos, texts,
};
use sea_orm::{
  ColumnTrait, DatabaseConnection, EntityTrait, Order, PaginatorTrait, QueryFilter, QueryOrder,
  QuerySelect, Select,
  sea_query::{Expr, Func, SimpleExpr},
};
use std::collections::HashMap;

use serde::Deserialize;
use serde_json::Value;

use crate::{
  error::AppResult,
  i18n::{self, Languages},
  queries,
  visibility::{Viewer, album_condition, photo_condition, text_condition, visible_album_ids},
};

use super::context::Common;
use super::render::to_value;
use super::views::{AlbumView, PhotoView};

/// `?page=` read leniently: an unreadable value (`abc`, `-1`) falls back to page 1 rather than a 400 error.
#[derive(Debug, Deserialize)]
pub(super) struct PageQuery {
  pub(super) page: Option<String>,
}

pub(super) fn current_page(q: &PageQuery) -> u64 {
  q.page
    .as_deref()
    .and_then(|p| p.trim().parse::<u64>().ok())
    .unwrap_or(1)
    .clamp(1, crate::pagination::MAX_PAGE)
}

/// Public photos (with a slug, hence with a URL).
pub(super) fn public_photos() -> Select<photos::Entity> {
  photos::Entity::find()
    .filter(photo_condition(Viewer::Anonymous))
    .filter(photos::Column::Slug.is_not_null())
}

/// Most recent first: capture date, otherwise publication date, otherwise upload date.
pub(super) fn newest_first(sel: Select<photos::Entity>) -> Select<photos::Entity> {
  let when: SimpleExpr = Func::coalesce([
    Expr::col(photos::Column::CapturedAt),
    Expr::col(photos::Column::PublishedAt),
    Expr::col(photos::Column::UploadedAt),
  ])
  .into();
  sel
    .order_by(when, Order::Desc)
    .order_by_desc(photos::Column::Id)
}

/// Published essays of a language.
pub(super) fn public_essays(locale: &str) -> Select<texts::Entity> {
  texts::Entity::find()
    .filter(text_condition(Viewer::Anonymous))
    .filter(texts::Column::Locale.eq(locale))
    .filter(texts::Column::Kind.eq(TextKind::Essay))
    .filter(texts::Column::Slug.is_not_null())
    .order_by_desc(texts::Column::PublishedAt)
    .order_by_desc(texts::Column::Id)
}

pub(super) async fn paged<E>(
  sel: Select<E>,
  db: &DatabaseConnection,
  page: u64,
  per_page: u64,
) -> AppResult<(Vec<E::Model>, u64)>
where
  E: EntityTrait,
  E::Model: Send + Sync,
{
  let paginator = sel.paginate(db, per_page);
  let total = paginator.num_items().await?;
  Ok((paginator.fetch_page(page - 1).await?, total))
}

pub(super) async fn photo_views(
  db: &DatabaseConnection,
  c: &Common,
  mut rows: Vec<photos::Model>,
) -> AppResult<Value> {
  translate_photos(db, &mut rows).await?;
  Ok(to_value(
    &rows
      .into_iter()
      .map(|p| PhotoView::new(p, &c.photo_alt))
      .collect::<Vec<_>>(),
  ))
}

/// Language of the page being rendered (`i18n::current`, otherwise the default language).
pub(super) async fn page_locale(db: &DatabaseConnection) -> AppResult<String> {
  match i18n::current() {
    Some(l) => Ok(l.code),
    None => Ok(Languages::load(db).await?.default),
  }
}

/// Applies the translations of the page language to photos (missing field: base column, i.e. default language).
pub(super) async fn translate_photos(
  db: &DatabaseConnection,
  rows: &mut [photos::Model],
) -> AppResult<()> {
  let Some(l) = i18n::current() else {
    return Ok(());
  };
  if rows.is_empty() {
    return Ok(());
  }
  let found = photo_translations::Entity::find()
    .filter(photo_translations::Column::Locale.eq(l.code))
    .filter(photo_translations::Column::PhotoId.is_in(rows.iter().map(|p| p.id)))
    .all(db)
    .await?;
  for t in found {
    for p in rows.iter_mut().filter(|p| p.id == t.photo_id) {
      if t.title.is_some() {
        p.title.clone_from(&t.title);
      }
      if t.caption.is_some() {
        p.caption.clone_from(&t.caption);
      }
    }
  }
  Ok(())
}

/// Same as [`translate_photos`] for categories (their title).
pub(super) async fn translate_categories(
  db: &DatabaseConnection,
  rows: &mut [categories::Model],
) -> AppResult<()> {
  let Some(l) = i18n::current() else {
    return Ok(());
  };
  if rows.is_empty() {
    return Ok(());
  }
  let found = category_translations::Entity::find()
    .filter(category_translations::Column::Locale.eq(l.code))
    .filter(category_translations::Column::CategoryId.is_in(rows.iter().map(|c| c.id)))
    .all(db)
    .await?;
  for t in found {
    if let Some(title) = t.title.filter(|t| !t.trim().is_empty()) {
      for c in rows.iter_mut().filter(|c| c.id == t.category_id) {
        c.title.clone_from(&title);
      }
    }
  }
  Ok(())
}

/// Same as [`translate_photos`] for albums and sets.
pub(super) async fn translate_albums(
  db: &DatabaseConnection,
  rows: &mut [albums::Model],
) -> AppResult<()> {
  let Some(l) = i18n::current() else {
    return Ok(());
  };
  if rows.is_empty() {
    return Ok(());
  }
  let found = album_translations::Entity::find()
    .filter(album_translations::Column::Locale.eq(l.code))
    .filter(album_translations::Column::AlbumId.is_in(rows.iter().map(|a| a.id)))
    .all(db)
    .await?;
  for t in found {
    for a in rows.iter_mut().filter(|a| a.id == t.album_id) {
      if t.title.is_some() {
        a.title.clone_from(&t.title);
      }
      if t.summary.is_some() {
        a.summary.clone_from(&t.summary);
      }
      if t.description.is_some() {
        a.description.clone_from(&t.description);
      }
    }
  }
  Ok(())
}

pub(super) async fn translate_photo(
  db: &DatabaseConnection,
  p: photos::Model,
) -> AppResult<photos::Model> {
  let mut one = [p];
  translate_photos(db, &mut one).await?;
  let [p] = one;
  Ok(p)
}

pub(super) async fn translate_album(
  db: &DatabaseConnection,
  a: albums::Model,
) -> AppResult<albums::Model> {
  let mut one = [a];
  translate_albums(db, &mut one).await?;
  let [a] = one;
  Ok(a)
}

pub(super) async fn album_visible(
  db: &DatabaseConnection,
  album: &albums::Model,
) -> AppResult<bool> {
  Ok(
    visible_album_ids(db, Viewer::Anonymous)
      .await?
      .is_none_or(|ids| ids.contains(&album.id)),
  )
}

/// Cover (translated) and number of photos with a page, for each album, in their order. A fixed number of queries,
/// whatever the number of albums (`queries::album_covers`, `queries::photo_counts`). The albums are not translated.
pub(super) async fn album_entries(
  db: &DatabaseConnection,
  albums: Vec<albums::Model>,
) -> AppResult<Vec<(albums::Model, Option<photos::Model>, u64)>> {
  let ids: Vec<i32> = albums.iter().map(|a| a.id).collect();
  // Same rule as the administration, seen by the public.
  let mut covers =
    queries::album_covers(db, &albums, Viewer::Anonymous, queries::COVER_DEPTH).await?;
  // Only the photos the album page lists (with a page): the count matches what the visitor finds there.
  let counts = queries::photo_counts(db, &ids, Viewer::Anonymous, true).await?;
  let (with_cover, mut cover_photos): (Vec<i32>, Vec<photos::Model>) = ids
    .iter()
    .filter_map(|id| covers.remove(id).map(|c| (*id, c.photo)))
    .unzip();
  translate_photos(db, &mut cover_photos).await?;
  let mut cover_of: HashMap<i32, photos::Model> =
    with_cover.into_iter().zip(cover_photos).collect();
  Ok(
    albums
      .into_iter()
      .map(|a| {
        let (cover, count) = (
          cover_of.remove(&a.id),
          counts.get(&a.id).copied().unwrap_or(0),
        );
        (a, cover, count)
      })
      .collect(),
  )
}

pub(super) async fn album_views(
  db: &DatabaseConnection,
  c: &Common,
  mut albums: Vec<albums::Model>,
) -> AppResult<Vec<AlbumView>> {
  translate_albums(db, &mut albums).await?;
  Ok(
    album_entries(db, albums)
      .await?
      .into_iter()
      .map(|(a, cover, count)| AlbumView::new(a, cover, count, &c.photo_alt))
      .collect(),
  )
}

/// Visible albums of a parent (or roots), in manual order.
pub(super) async fn child_albums(
  db: &DatabaseConnection,
  parent: Option<i32>,
  limit: u64,
) -> AppResult<Vec<albums::Model>> {
  let mut sel = albums::Entity::find()
    .filter(album_condition(Viewer::Anonymous))
    .filter(albums::Column::Slug.is_not_null());
  sel = match parent {
    Some(id) => sel.filter(albums::Column::ParentId.eq(id)),
    None => sel.filter(albums::Column::ParentId.is_null()),
  };
  Ok(
    sel
      .order_by_asc(albums::Column::Position)
      .order_by_asc(albums::Column::Id)
      .limit(limit)
      .all(db)
      .await?,
  )
}

/// Most featured albums shown by `/featured` (no pagination: albums are few, photos are paginated).
pub(super) const FEATURED_ALBUMS_MAX: u64 = 60;

/// Featured public photos, in the featured order shared with the administration (`queries::featured_order`).
pub(crate) fn featured_photos() -> Select<photos::Entity> {
  crate::queries::featured_photos_order(public_photos().filter(photos::Column::Featured.eq(true)))
}

/// Featured albums an anonymous visitor can reach, at any depth (an album inside a hidden album stays hidden), in the
/// same order as [`featured_photos`].
pub(crate) async fn featured_albums(
  db: &DatabaseConnection,
  limit: u64,
) -> AppResult<Vec<albums::Model>> {
  let mut sel = albums::Entity::find()
    .filter(album_condition(Viewer::Anonymous))
    .filter(albums::Column::Slug.is_not_null())
    .filter(albums::Column::Featured.eq(true));
  if let Some(visible) = visible_album_ids(db, Viewer::Anonymous).await? {
    sel = sel.filter(albums::Column::Id.is_in(visible));
  }
  Ok(
    crate::queries::featured_albums_order(sel)
      .limit(limit)
      .all(db)
      .await?,
  )
}

pub(super) fn og_image(
  c: &Common,
  p: &photos::Model,
) -> (Option<String>, Option<i32>, Option<i32>) {
  let view = crate::media::service::Media::urls(p).0;
  (Some(c.abs(&view.large)), p.width, p.height)
}

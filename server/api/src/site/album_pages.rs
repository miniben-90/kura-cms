//! Pages of albums: index and an album (its photos, or the albums of a set).

use axum::{
  extract::{Path, Query, State},
  http::{HeaderMap, StatusCode, Uri},
  response::Response,
};
use entity::{albums, enums::AlbumType, photos};
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};

use serde_json::json;

use crate::{
  error::AppResult,
  queries,
  state::AppState,
  theme::excerpt,
  urls,
  visibility::{Viewer, album_condition},
};

use super::content::{
  PageQuery, album_entries, album_views, album_visible, child_albums, current_page, og_image,
  paged, photo_views, translate_album,
};
use super::context::{Seo, common};
use super::render::{missing, render, to_value};
use super::views::{AlbumView, Crumb, Pagination, page_url};

pub(super) async fn albums_index(
  State(state): State<AppState>,
  headers: HeaderMap,
) -> AppResult<Response> {
  let c = common(&state, &headers).await?;
  let albums = album_views(&state.db, &c, child_albums(&state.db, None, 200).await?).await?;
  let seo = Seo {
    title: Some(c.t("albums")),
    description: c.site.description.clone(),
    canonical: Some(c.abs(&urls::albums())),
    og_type: "website",
    ..Default::default()
  };
  render(
    &c,
    "albums.html",
    StatusCode::OK,
    seo,
    vec![("albums", to_value(&albums))],
    &headers,
  )
}

pub(super) async fn album_page(
  State(state): State<AppState>,
  headers: HeaderMap,
  uri: Uri,
  Path(slug): Path<String>,
  Query(q): Query<PageQuery>,
) -> AppResult<Response> {
  let found = albums::Entity::find()
    .filter(album_condition(Viewer::Anonymous))
    .filter(albums::Column::Slug.eq(slug.as_str()))
    .one(&state.db)
    .await?;
  let album = match found {
    Some(a) if album_visible(&state.db, &a).await? => translate_album(&state.db, a).await?,
    _ => return Ok(missing(&state, &headers, &uri).await),
  };
  let c = common(&state, &headers).await?;
  let db = &state.db;
  let (page, per_page) = (current_page(&q), c.number("photos_per_page", 24, 6, 100));
  let base = urls::album(&slug);
  let (rows, total) = paged(
    queries::album_photos(&album, Viewer::Anonymous).filter(photos::Column::Slug.is_not_null()),
    db,
    page,
    per_page,
  )
  .await?;
  if rows.is_empty() && page > 1 {
    return Ok(missing(&state, &headers, &uri).await);
  }
  let pagination = Pagination::new(&base, page, per_page, total);

  // Breadcrumb: visible ancestors, from the farthest to the closest.
  let mut crumbs = Vec::new();
  let mut parent = album.parent_id;
  for _ in 0..10 {
    let Some(pid) = parent else { break };
    let Some(p) = albums::Entity::find_by_id(pid)
      .filter(album_condition(Viewer::Anonymous))
      .one(db)
      .await?
    else {
      break;
    };
    let p = translate_album(db, p).await?;
    if let Some(s) = &p.slug {
      crumbs.push(Crumb {
        title: p.title.clone().unwrap_or_default(),
        url: urls::album(s),
      });
    }
    parent = p.parent_id;
  }
  crumbs.reverse();

  let children = album_views(db, &c, child_albums(db, Some(album.id), 200).await?).await?;
  let title = album.title.clone().filter(|t| !t.trim().is_empty());
  let description = album
    .summary
    .clone()
    .filter(|s| !s.trim().is_empty())
    .or_else(|| album.description.as_deref().map(|d| excerpt(d, 160)))
    .filter(|d| !d.is_empty());
  let (_, cover, count) = album_entries(db, vec![album.clone()])
    .await?
    .pop()
    .unwrap_or((album.clone(), None, 0));
  // Sharing image: the album cover (chosen, otherwise the first photo, otherwise that of a child album).
  let og_source = cover.clone().or_else(|| rows.first().cloned());
  let (og, w, h) = og_source
    .as_ref()
    .map_or((None, None, None), |p| og_image(&c, p));
  let seo = Seo {
    title: title.clone(),
    description,
    canonical: Some(c.abs(&page_url(&base, page))),
    og_type: "website",
    og_image: og,
    og_image_width: w,
    og_image_height: h,
    prev: pagination.prev_url.as_deref().map(|u| c.abs(u)),
    next: pagination.next_url.as_deref().map(|u| c.abs(u)),
    ..Default::default()
  };
  let view = AlbumView::new(album.clone(), cover, count, &c.photo_alt);
  render(
    &c,
    "album.html",
    StatusCode::OK,
    seo,
    vec![
      ("album", to_value(&view)),
      ("is_set", json!(album.album_type == AlbumType::Set)),
      ("breadcrumbs", to_value(&crumbs)),
      ("children", to_value(&children)),
      ("photos", photo_views(&state.db, &c, rows).await?),
      ("pagination", to_value(&pagination)),
    ],
    &headers,
  )
}

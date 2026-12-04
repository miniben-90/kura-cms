//! Pages of a tag and of a category.

use axum::{
  extract::{Path, Query, State},
  http::{HeaderMap, StatusCode, Uri},
  response::Response,
};
use entity::{categories, tags};
use sea_orm::{
  ColumnTrait, EntityTrait, QueryFilter, QuerySelect,
  sea_query::{Expr, ExprTrait, Func},
};

use serde_json::json;

use crate::{error::AppResult, state::AppState, urls};

use super::content::{
  PageQuery, current_page, newest_first, page_locale, paged, photo_views, public_essays,
  public_photos, translate_categories,
};
use super::context::{Seo, common};
use super::render::{missing, render, to_value};
use super::views::{Pagination, TextView, page_url};

pub(super) async fn tag_page(
  State(state): State<AppState>,
  headers: HeaderMap,
  uri: Uri,
  Path(name): Path<String>,
  Query(q): Query<PageQuery>,
) -> AppResult<Response> {
  let Some(tag) = tags::Entity::find()
    .filter(Expr::expr(Func::lower(Expr::col(tags::Column::Name))).eq(name.to_lowercase()))
    .one(&state.db)
    .await?
  else {
    return Ok(missing(&state, &headers, &uri).await);
  };
  let c = common(&state, &headers).await?;
  let (page, per_page) = (current_page(&q), c.number("photos_per_page", 24, 6, 100));
  let (rows, total) = paged(
    newest_first(
      public_photos()
        .inner_join(tags::Entity)
        .filter(tags::Column::Id.eq(tag.id)),
    ),
    &state.db,
    page,
    per_page,
  )
  .await?;
  let essays = public_essays(&page_locale(&state.db).await?)
    .inner_join(tags::Entity)
    .filter(tags::Column::Id.eq(tag.id))
    .limit(20)
    .all(&state.db)
    .await?;
  if (rows.is_empty() && essays.is_empty()) || (rows.is_empty() && page > 1) {
    return Ok(missing(&state, &headers, &uri).await); // a tag that leads to nothing public does not exist
  }
  let base = urls::tag(&tag.name);
  let pagination = Pagination::new(&base, page, per_page, total);
  let seo = Seo {
    title: Some(format!("#{}", tag.name)),
    canonical: Some(c.abs(&page_url(&base, page))),
    // Low-value archive pages: followed, but not indexed.
    robots: Some("noindex,follow".into()),
    og_type: "website",
    prev: pagination.prev_url.as_deref().map(|u| c.abs(u)),
    next: pagination.next_url.as_deref().map(|u| c.abs(u)),
    ..Default::default()
  };
  render(
    &c,
    "tag.html",
    StatusCode::OK,
    seo,
    vec![
      ("tag", json!({ "name": tag.name, "url": base })),
      ("photos", photo_views(&state.db, &c, rows).await?),
      (
        "essays",
        to_value(&essays.into_iter().map(TextView::new).collect::<Vec<_>>()),
      ),
      ("pagination", to_value(&pagination)),
    ],
    &headers,
  )
}

pub(super) async fn category_page(
  State(state): State<AppState>,
  headers: HeaderMap,
  uri: Uri,
  Path(slug): Path<String>,
  Query(q): Query<PageQuery>,
) -> AppResult<Response> {
  let Some(cat) = categories::Entity::find()
    .filter(categories::Column::Slug.eq(slug.as_str()))
    .one(&state.db)
    .await?
  else {
    return Ok(missing(&state, &headers, &uri).await);
  };
  let mut one = [cat];
  translate_categories(&state.db, &mut one).await?;
  let [cat] = one;
  let c = common(&state, &headers).await?;
  let (page, per_page) = (current_page(&q), c.number("photos_per_page", 24, 6, 100));
  let (rows, total) = paged(
    newest_first(
      public_photos()
        .inner_join(categories::Entity)
        .filter(categories::Column::Id.eq(cat.id)),
    ),
    &state.db,
    page,
    per_page,
  )
  .await?;
  let essays = public_essays(&page_locale(&state.db).await?)
    .inner_join(categories::Entity)
    .filter(categories::Column::Id.eq(cat.id))
    .limit(20)
    .all(&state.db)
    .await?;
  if (rows.is_empty() && essays.is_empty()) || (rows.is_empty() && page > 1) {
    return Ok(missing(&state, &headers, &uri).await);
  }
  let base = urls::category(&cat.slug);
  let pagination = Pagination::new(&base, page, per_page, total);
  let seo = Seo {
    title: Some(cat.title.clone()),
    canonical: Some(c.abs(&page_url(&base, page))),
    og_type: "website",
    prev: pagination.prev_url.as_deref().map(|u| c.abs(u)),
    next: pagination.next_url.as_deref().map(|u| c.abs(u)),
    ..Default::default()
  };
  render(
    &c,
    "category.html",
    StatusCode::OK,
    seo,
    vec![
      (
        "category",
        json!({ "title": cat.title, "slug": cat.slug, "url": base }),
      ),
      ("photos", photo_views(&state.db, &c, rows).await?),
      (
        "essays",
        to_value(&essays.into_iter().map(TextView::new).collect::<Vec<_>>()),
      ),
      ("pagination", to_value(&pagination)),
    ],
    &headers,
  )
}

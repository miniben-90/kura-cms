//! Administration of 301 redirects (slug change redirects are created automatically).

use axum::{
  Json,
  extract::{Path, Query, State},
  http::StatusCode,
};
use entity::redirects;
use sea_orm::{ActiveModelTrait, ColumnTrait, Condition, EntityTrait, Order, QueryFilter, Set};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{
  auth::Auth,
  dto::RedirectDto,
  error::{AppError, AppResult, ErrorBody},
  extract::AppJson,
  pagination::{Page, PageParams, apply_sort, contains_ci, fetch_page, parse_sort},
  redirects as service,
  state::AppState,
};

pub fn routes() -> OpenApiRouter<AppState> {
  OpenApiRouter::new()
    .routes(routes!(list_redirects, create_redirect))
    .routes(routes!(delete_redirect))
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct RedirectFilter {
  /// Search in the old and the new path.
  pub q: Option<String>,
  /// `slug_change`, `import` or `manual`.
  pub source: Option<String>,
  /// `created_at` (default, descending), `hits` or `from_path`; `-` prefix for descending.
  pub sort: Option<String>,
}

/// List of redirects. Reserved to logged-in users.
#[utoipa::path(
    get, path = "/redirects", tag = "redirects", params(PageParams, RedirectFilter),
    responses((status = 200, body = Page<RedirectDto>), (status = 401, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn list_redirects(
  State(state): State<AppState>,
  _auth: Auth,
  Query(page): Query<PageParams>,
  Query(f): Query<RedirectFilter>,
) -> AppResult<Json<Page<RedirectDto>>> {
  let mut sel = redirects::Entity::find();
  if let Some(src) = f.source.as_deref() {
    sel = sel.filter(redirects::Column::Source.eq(src));
  }
  if let Some(q) = f.q.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
    sel = sel.filter(
      Condition::any()
        .add(contains_ci(redirects::Column::FromPath, q))
        .add(contains_ci(redirects::Column::ToPath, q)),
    );
  }
  let order = parse_sort(
    f.sort.as_deref(),
    &[
      ("created_at", redirects::Column::CreatedAt),
      ("hits", redirects::Column::Hits),
      ("from_path", redirects::Column::FromPath),
    ],
    (redirects::Column::CreatedAt, Order::Desc),
  )?;
  let sel = apply_sort(sel, order, redirects::Column::Id);
  Ok(Json(
    fetch_page(sel, &state.db, &page, RedirectDto::from).await?,
  ))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateRedirect {
  /// Old path (`/old-page`); the trailing slash is ignored.
  pub from_path: String,
  /// New path (`/about`) or absolute URL.
  pub to_path: String,
  /// 301 (default), 302, 307 or 308.
  pub status: Option<i16>,
}

/// Creates a manual redirect.
#[utoipa::path(
    post, path = "/redirects", tag = "redirects", request_body = CreateRedirect,
    responses((status = 201, body = RedirectDto), (status = 400, body = ErrorBody), (status = 409, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn create_redirect(
  State(state): State<AppState>,
  auth: Auth,
  AppJson(body): AppJson<CreateRedirect>,
) -> AppResult<(StatusCode, Json<RedirectDto>)> {
  auth.require_write()?;
  let (from, to) = service::validate(&body.from_path, &body.to_path)?;
  let status = body.status.unwrap_or(301);
  if ![301, 302, 307, 308].contains(&status) {
    return Err(AppError::BadRequest("status: 301, 302, 307 or 308".into()));
  }
  let taken = redirects::Entity::find()
    .filter(redirects::Column::FromPath.eq(from.as_str()))
    .one(&state.db)
    .await?
    .is_some();
  if taken {
    return Err(AppError::Conflict(format!(
      "a redirect already exists from \"{from}\""
    )));
  }
  let created = redirects::ActiveModel {
    from_path: Set(from),
    to_path: Set(to),
    status: Set(status),
    source: Set("manual".into()),
    ..Default::default()
  }
  .insert(&state.db)
  .await?;
  Ok((StatusCode::CREATED, Json(created.into())))
}

/// Deletes a redirect.
#[utoipa::path(
    delete, path = "/redirects/{id}", tag = "redirects",
    params(("id" = i32, Path, description = "Redirect id")),
    responses((status = 204), (status = 404, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn delete_redirect(
  State(state): State<AppState>,
  auth: Auth,
  Path(id): Path<i32>,
) -> AppResult<StatusCode> {
  auth.require_write()?;
  let res = redirects::Entity::delete_by_id(id).exec(&state.db).await?;
  if res.rows_affected == 0 {
    return Err(AppError::NotFound);
  }
  Ok(StatusCode::NO_CONTENT)
}

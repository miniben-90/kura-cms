//! Tags and categories.

use axum::{
  Json,
  extract::{Path, Query, State},
  http::StatusCode,
};
use std::collections::HashMap;

use entity::{albums, categories, photos, tags, texts};
use sea_orm::{
  ActiveModelTrait, ColumnTrait, Condition, ConnectionTrait, EntityTrait, IntoActiveModel, Order,
  QueryFilter, QuerySelect, QueryTrait, Set, TransactionTrait,
  sea_query::{Expr, ExprTrait, Func, Query as SqlQuery, SelectStatement},
};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{
  auth::{Auth, service::now},
  dto::{CategoryDto, ContentUsage, TagDto},
  error::{AppError, AppResult, ErrorBody},
  extract::AppJson,
  pagination::{Page, PageParams, apply_sort, check_len, contains_ci, fetch_page, parse_sort},
  slug,
  state::AppState,
  visibility::{Viewer, album_condition, photo_condition, text_condition},
};

pub fn routes() -> OpenApiRouter<AppState> {
  OpenApiRouter::new()
    .routes(routes!(list_tags))
    .routes(routes!(patch_tag, delete_tag))
    .routes(routes!(merge_tag))
    .routes(routes!(list_categories, create_category))
    .routes(routes!(patch_category, delete_category))
}

/// `SELECT other_col FROM join_table WHERE owner_col IN (owners)`.
fn linked(
  join_table: &'static str,
  other_col: &'static str,
  owner_col: &'static str,
  owners: SelectStatement,
) -> SelectStatement {
  SqlQuery::select()
    .column(other_col)
    .from(join_table)
    .and_where(Expr::col(owner_col).in_subquery(owners))
    .to_owned()
}

/// For an anonymous visitor: only tags/categories attached to visible content. Names of tags
/// only linked to private content therefore do not leak.
fn used_by_visible_content(
  id_col: impl ColumnTrait,
  photo_join: (&'static str, &'static str),
  album_join: (&'static str, &'static str),
  text_join: (&'static str, &'static str),
  other_col: &'static str,
) -> Condition {
  let anon = Viewer::Anonymous;
  let photo_ids = photos::Entity::find()
    .filter(photo_condition(anon))
    .select_only()
    .column(photos::Column::Id)
    .into_query();
  let album_ids = albums::Entity::find()
    .filter(album_condition(anon))
    .select_only()
    .column(albums::Column::Id)
    .into_query();
  let text_ids = texts::Entity::find()
    .filter(text_condition(anon))
    .select_only()
    .column(texts::Column::Id)
    .into_query();
  Condition::any()
    .add(Expr::col(id_col).in_subquery(linked(photo_join.0, other_col, photo_join.1, photo_ids)))
    .add(Expr::col(id_col).in_subquery(linked(album_join.0, other_col, album_join.1, album_ids)))
    .add(Expr::col(id_col).in_subquery(linked(text_join.0, other_col, text_join.1, text_ids)))
}

/// Join tables of a taxonomy (tags or categories) and the column naming it in them.
struct Joins {
  photos: &'static str,
  albums: &'static str,
  texts: &'static str,
  col: &'static str,
}

const TAG_JOINS: Joins = Joins {
  photos: "photo_tags",
  albums: "album_tags",
  texts: "text_tags",
  col: "tag_id",
};

const CATEGORY_JOINS: Joins = Joins {
  photos: "photo_categories",
  albums: "album_categories",
  texts: "text_categories",
  col: "category_id",
};

/// `(tag or category id, number)`: how many items of `owner_table` (through `join`) each of `ids` holds,
/// items in the trash excluded when the table has one.
async fn count_links<C: ConnectionTrait>(
  db: &C,
  (join, owner_col, owner_table, trash): (&'static str, &'static str, &'static str, bool),
  col: &'static str,
  ids: &[i32],
) -> AppResult<Vec<(i32, i64)>> {
  let mut q = SqlQuery::select();
  q.column((join, col))
    .expr(Expr::col((join, owner_col)).count())
    .from(join)
    .inner_join(
      owner_table,
      Expr::col((owner_table, "id")).equals((join, owner_col)),
    )
    .and_where(Expr::col((join, col)).is_in(ids.iter().copied()))
    .group_by_col((join, col));
  if trash {
    q.and_where(Expr::col((owner_table, "deleted_at")).is_null());
  }
  let rows = db.query_all(&q).await?;
  rows
    .iter()
    .map(|r| Ok((r.try_get_by_index(0)?, r.try_get_by_index(1)?)))
    .collect()
}

/// What each of `ids` (tags or categories) is attached to: photos and albums not in the trash, texts.
async fn usage<C: ConnectionTrait>(
  db: &C,
  joins: &Joins,
  ids: &[i32],
) -> AppResult<HashMap<i32, ContentUsage>> {
  let mut usage: HashMap<i32, ContentUsage> = ids
    .iter()
    .map(|id| (*id, ContentUsage::default()))
    .collect();
  if ids.is_empty() {
    return Ok(usage);
  }
  let n = |c: i64| u64::try_from(c).unwrap_or(0);
  for (id, c) in count_links(
    db,
    (joins.photos, "photo_id", "photos", true),
    joins.col,
    ids,
  )
  .await?
  {
    usage.entry(id).or_default().photos = n(c);
  }
  for (id, c) in count_links(
    db,
    (joins.albums, "album_id", "albums", true),
    joins.col,
    ids,
  )
  .await?
  {
    usage.entry(id).or_default().albums = n(c);
  }
  for (id, c) in count_links(db, (joins.texts, "text_id", "texts", false), joins.col, ids).await? {
    usage.entry(id).or_default().texts = n(c);
  }
  Ok(usage)
}

// ---------------------------------------------------------------------------
// Tags
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct TagFilter {
  /// Search in the name.
  pub q: Option<String>,
  /// `name` (default) or `created_at`; `-` prefix for descending.
  pub sort: Option<String>,
}

/// List of tags (for an anonymous visitor: those used by visible content). A logged-in user also gets what each
/// one is attached to (`usage`).
#[utoipa::path(
    get, path = "/tags", tag = "tags", params(PageParams, TagFilter),
    responses((status = 200, body = Page<TagDto>), (status = 400, body = ErrorBody)),
    security((), ("session" = []), ("bearer" = []))
)]
async fn list_tags(
  State(state): State<AppState>,
  viewer: Viewer,
  Query(page): Query<PageParams>,
  Query(f): Query<TagFilter>,
) -> AppResult<Json<Page<TagDto>>> {
  let mut sel = tags::Entity::find();
  if !viewer.is_authenticated() {
    sel = sel.filter(used_by_visible_content(
      tags::Column::Id,
      ("photo_tags", "photo_id"),
      ("album_tags", "album_id"),
      ("text_tags", "text_id"),
      "tag_id",
    ));
  }
  if let Some(q) = f.q.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
    sel = sel.filter(contains_ci(tags::Column::Name, q));
  }
  let order = parse_sort(
    f.sort.as_deref(),
    &[
      ("name", tags::Column::Name),
      ("created_at", tags::Column::CreatedAt),
    ],
    (tags::Column::Name, Order::Asc),
  )?;
  let sel = apply_sort(sel, order, tags::Column::Id);
  let mut page = fetch_page(sel, &state.db, &page, TagDto::from).await?;
  if viewer.is_authenticated() {
    let ids: Vec<i32> = page.data.iter().map(|t| t.id).collect();
    let usage = usage(&state.db, &TAG_JOINS, &ids).await?;
    for t in &mut page.data {
      t.usage = usage.get(&t.id).copied();
    }
  }
  Ok(Json(page))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RenameTag {
  pub name: String,
}

/// Renames a tag.
#[utoipa::path(
    patch, path = "/tags/{id}", tag = "tags", request_body = RenameTag,
    params(("id" = i32, Path, description = "Tag id")),
    responses((status = 200, body = TagDto), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn patch_tag(
  State(state): State<AppState>,
  auth: Auth,
  Path(id): Path<i32>,
  AppJson(body): AppJson<RenameTag>,
) -> AppResult<Json<TagDto>> {
  auth.require_write()?;
  let tag = tags::Entity::find_by_id(id)
    .one(&state.db)
    .await?
    .ok_or(AppError::NotFound)?;
  let name = body.name.split_whitespace().collect::<Vec<_>>().join(" ");
  if name.is_empty() || name.chars().count() > 60 {
    return Err(AppError::BadRequest(
      "a tag must be between 1 and 60 characters long".into(),
    ));
  }
  let clash = tags::Entity::find()
    .filter(Expr::expr(Func::lower(Expr::col(tags::Column::Name))).eq(name.to_lowercase()))
    .filter(tags::Column::Id.ne(id))
    .one(&state.db)
    .await?;
  if clash.is_some() {
    return Err(AppError::Conflict(format!(
      "the tag \"{name}\" already exists"
    )));
  }
  let mut am = tag.into_active_model();
  am.name = Set(name);
  am.modified_at = Set(now());
  Ok(Json(am.update(&state.db).await?.into()))
}

/// Deletes a tag (it is removed from every content item).
#[utoipa::path(
    delete, path = "/tags/{id}", tag = "tags",
    params(("id" = i32, Path, description = "Tag id")),
    responses((status = 204), (status = 404, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn delete_tag(
  State(state): State<AppState>,
  auth: Auth,
  Path(id): Path<i32>,
) -> AppResult<StatusCode> {
  auth.require_write()?;
  let res = tags::Entity::delete_by_id(id).exec(&state.db).await?;
  if res.rows_affected == 0 {
    return Err(AppError::NotFound);
  }
  Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct MergeTag {
  /// Tag that takes over the photos, albums and texts of the merged one.
  pub into: i32,
}

/// Merges a tag into another one: whatever carried it carries `into` (once), then it is deleted. The answer is
/// `into`, with its new `usage`.
#[utoipa::path(
    post, path = "/tags/{id}/merge", tag = "tags", request_body = MergeTag,
    params(("id" = i32, Path, description = "Tag merged (deleted)")),
    responses((status = 200, body = TagDto), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn merge_tag(
  State(state): State<AppState>,
  auth: Auth,
  Path(id): Path<i32>,
  AppJson(body): AppJson<MergeTag>,
) -> AppResult<Json<TagDto>> {
  auth.require_write()?;
  if body.into == id {
    return Err(AppError::BadRequest(
      "a tag cannot be merged into itself".into(),
    ));
  }
  let tx = state.db.begin().await?;
  tags::Entity::find_by_id(id)
    .one(&tx)
    .await?
    .ok_or(AppError::NotFound)?;
  let target = tags::Entity::find_by_id(body.into)
    .one(&tx)
    .await?
    .ok_or_else(|| AppError::BadRequest(format!("unknown tag {}", body.into)))?;
  for (join, owner) in [
    (TAG_JOINS.photos, "photo_id"),
    (TAG_JOINS.albums, "album_id"),
    (TAG_JOINS.texts, "text_id"),
  ] {
    // What carries the merged tag and not yet the target gets the target.
    let already = SqlQuery::select()
      .column(owner)
      .from(join)
      .and_where(Expr::col("tag_id").eq(body.into))
      .to_owned();
    let moved = SqlQuery::select()
      .column(owner)
      .expr(Expr::val(body.into))
      .from(join)
      .and_where(Expr::col("tag_id").eq(id))
      .and_where(Expr::col(owner).not_in_subquery(already))
      .to_owned();
    let insert = SqlQuery::insert()
      .into_table(join)
      .columns([owner, "tag_id"])
      .select_from(moved)
      .map_err(|e| AppError::Internal(e.into()))?
      .to_owned();
    tx.execute(&insert).await?;
  }
  // Its own links go with it (foreign keys `ON DELETE CASCADE`).
  tags::Entity::delete_by_id(id).exec(&tx).await?;
  let mut am = target.into_active_model();
  am.modified_at = Set(now());
  let target = am.update(&tx).await?;
  let usage = usage(&tx, &TAG_JOINS, &[target.id]).await?;
  tx.commit().await?;
  let mut dto = TagDto::from(target);
  dto.usage = usage.get(&dto.id).copied();
  Ok(Json(dto))
}

// ---------------------------------------------------------------------------
// Categories
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct CategoryFilter {
  pub slug: Option<String>,
  /// Search in the title.
  pub q: Option<String>,
  /// `title` (default) or `slug`; `-` prefix for descending.
  pub sort: Option<String>,
}

/// List of categories (for an anonymous visitor: those used by visible content). A logged-in user also gets
/// what each one holds (`usage`).
#[utoipa::path(
    get, path = "/categories", tag = "categories", params(PageParams, CategoryFilter),
    responses((status = 200, body = Page<CategoryDto>), (status = 400, body = ErrorBody)),
    security((), ("session" = []), ("bearer" = []))
)]
async fn list_categories(
  State(state): State<AppState>,
  viewer: Viewer,
  Query(page): Query<PageParams>,
  Query(f): Query<CategoryFilter>,
) -> AppResult<Json<Page<CategoryDto>>> {
  let mut sel = categories::Entity::find();
  if !viewer.is_authenticated() {
    sel = sel.filter(used_by_visible_content(
      categories::Column::Id,
      ("photo_categories", "photo_id"),
      ("album_categories", "album_id"),
      ("text_categories", "text_id"),
      "category_id",
    ));
  }
  if let Some(s) = &f.slug {
    sel = sel.filter(categories::Column::Slug.eq(s.as_str()));
  }
  if let Some(q) = f.q.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
    sel = sel.filter(contains_ci(categories::Column::Title, q));
  }
  let order = parse_sort(
    f.sort.as_deref(),
    &[
      ("title", categories::Column::Title),
      ("slug", categories::Column::Slug),
    ],
    (categories::Column::Title, Order::Asc),
  )?;
  let sel = apply_sort(sel, order, categories::Column::Id);
  let mut page = fetch_page(sel, &state.db, &page, CategoryDto::from).await?;
  if viewer.is_authenticated() {
    let ids: Vec<i32> = page.data.iter().map(|c| c.id).collect();
    let usage = usage(&state.db, &CATEGORY_JOINS, &ids).await?;
    for c in &mut page.data {
      c.usage = usage.get(&c.id).copied();
    }
  }
  Ok(Json(page))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateCategory {
  pub title: String,
  /// Derived from the title if missing.
  pub slug: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PatchCategory {
  pub title: Option<String>,
  pub slug: Option<String>,
}

fn clean_title(title: &str) -> AppResult<String> {
  let t = title.trim();
  if t.is_empty() {
    return Err(AppError::BadRequest("title: required".into()));
  }
  check_len("title", Some(t), 255)?;
  Ok(t.to_owned())
}

/// Creates a category.
#[utoipa::path(
    post, path = "/categories", tag = "categories", request_body = CreateCategory,
    responses((status = 201, body = CategoryDto), (status = 400, body = ErrorBody), (status = 409, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn create_category(
  State(state): State<AppState>,
  auth: Auth,
  AppJson(body): AppJson<CreateCategory>,
) -> AppResult<(StatusCode, Json<CategoryDto>)> {
  auth.require_write()?;
  let title = clean_title(&body.title)?;
  let slug = slug::resolve::<categories::Entity, _>(
    &state.db,
    categories::Column::Slug,
    categories::Column::Id,
    body.slug.as_deref(),
    Some(&title),
    None,
  )
  .await?
  .ok_or_else(|| AppError::BadRequest("cannot derive a slug from the title: provide one".into()))?;
  let created = categories::ActiveModel {
    title: Set(title),
    slug: Set(slug),
    ..Default::default()
  }
  .insert(&state.db)
  .await?;
  Ok((StatusCode::CREATED, Json(created.into())))
}

/// Updates a category.
#[utoipa::path(
    patch, path = "/categories/{id}", tag = "categories", request_body = PatchCategory,
    params(("id" = i32, Path, description = "Category id")),
    responses((status = 200, body = CategoryDto), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn patch_category(
  State(state): State<AppState>,
  auth: Auth,
  Path(id): Path<i32>,
  AppJson(body): AppJson<PatchCategory>,
) -> AppResult<Json<CategoryDto>> {
  auth.require_write()?;
  let cat = categories::Entity::find_by_id(id)
    .one(&state.db)
    .await?
    .ok_or(AppError::NotFound)?;
  let mut am = cat.into_active_model();
  if let Some(t) = &body.title {
    am.title = Set(clean_title(t)?);
  }
  if let Some(s) = body.slug.as_deref() {
    let resolved = slug::resolve::<categories::Entity, _>(
      &state.db,
      categories::Column::Slug,
      categories::Column::Id,
      Some(s),
      None,
      Some(id),
    )
    .await?;
    am.slug = Set(resolved.unwrap_or_default());
  }
  Ok(Json(am.update(&state.db).await?.into()))
}

/// Deletes a category (it is removed from every content item).
#[utoipa::path(
    delete, path = "/categories/{id}", tag = "categories",
    params(("id" = i32, Path, description = "Category id")),
    responses((status = 204), (status = 404, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn delete_category(
  State(state): State<AppState>,
  auth: Auth,
  Path(id): Path<i32>,
) -> AppResult<StatusCode> {
  auth.require_write()?;
  let res = categories::Entity::delete_by_id(id).exec(&state.db).await?;
  if res.rows_affected == 0 {
    return Err(AppError::NotFound);
  }
  Ok(StatusCode::NO_CONTENT)
}

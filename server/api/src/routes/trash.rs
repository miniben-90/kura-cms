//! Trash: soft-deleted photos and collections (`deleted_at`).
//!
//! - list its content;
//! - restore (the photo gets its albums back; a collection whose parent is still in the
//!   trash goes back to the root);
//! - delete **permanently** (database rows and files on disk);
//! - empty it.
//!
//! Slugs stay unique even for deleted content: a restore can therefore
//! never cause a conflict. Texts have no soft delete.

use axum::{Json, extract::State};
use entity::{albums, photos};
use sea_orm::{
  ColumnTrait, EntityTrait, QueryFilter, QueryOrder, QuerySelect, TransactionTrait, sea_query::Expr,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{
  auth::{Auth, service::now},
  dto::{AlbumDto, PhotoDto},
  error::{AppResult, ErrorBody},
  extract::AppJson,
  state::AppState,
  visibility::Viewer,
};

pub fn routes() -> OpenApiRouter<AppState> {
  OpenApiRouter::new()
    .routes(routes!(list_trash, empty_trash))
    .routes(routes!(restore))
    .routes(routes!(purge))
}

/// Content of the trash, most recently deleted first.
#[derive(Debug, Serialize, ToSchema)]
pub struct TrashContent {
  pub photos: Vec<PhotoDto>,
  pub albums: Vec<AlbumDto>,
}

/// Targeted items. Ids that are not in the trash are ignored.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct TrashItems {
  #[serde(default)]
  pub photo_ids: Vec<i32>,
  #[serde(default)]
  pub album_ids: Vec<i32>,
}

/// Number of items actually affected.
#[derive(Debug, Serialize, ToSchema)]
pub struct TrashAffected {
  pub photos: u64,
  pub albums: u64,
}

/// Content of the trash.
#[utoipa::path(
    get, path = "/trash", tag = "trash",
    responses((status = 200, body = TrashContent), (status = 401, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn list_trash(State(state): State<AppState>, _auth: Auth) -> AppResult<Json<TrashContent>> {
  let photos = photos::Entity::find()
    .filter(photos::Column::DeletedAt.is_not_null())
    .order_by_desc(photos::Column::DeletedAt)
    .order_by_desc(photos::Column::Id)
    .all(&state.db)
    .await?;
  let albums = albums::Entity::find()
    .filter(albums::Column::DeletedAt.is_not_null())
    .order_by_desc(albums::Column::DeletedAt)
    .order_by_desc(albums::Column::Id)
    .all(&state.db)
    .await?;
  Ok(Json(TrashContent {
    photos: photos
      .into_iter()
      .map(|p| PhotoDto::new(p, Viewer::Authenticated))
      .collect(),
    albums: albums
      .into_iter()
      .map(|a| AlbumDto::new(a, Viewer::Authenticated))
      .collect(),
  }))
}

/// Restores photos and collections.
#[utoipa::path(
    post, path = "/trash/restore", tag = "trash", request_body = TrashItems,
    responses((status = 200, body = TrashAffected), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn restore(
  State(state): State<AppState>,
  auth: Auth,
  AppJson(body): AppJson<TrashItems>,
) -> AppResult<Json<TrashAffected>> {
  auth.require_write()?;
  let tx = state.db.begin().await?;
  let stamp = now();
  let photos = photos::Entity::update_many()
    .col_expr(
      photos::Column::DeletedAt,
      Expr::value(None::<chrono::DateTime<chrono::FixedOffset>>),
    )
    .col_expr(photos::Column::ModifiedAt, Expr::value(stamp))
    .filter(photos::Column::Id.is_in(body.photo_ids.clone()))
    .filter(photos::Column::DeletedAt.is_not_null())
    .exec(&tx)
    .await?
    .rows_affected;
  let albums_restored = albums::Entity::update_many()
    .col_expr(
      albums::Column::DeletedAt,
      Expr::value(None::<chrono::DateTime<chrono::FixedOffset>>),
    )
    .col_expr(albums::Column::ModifiedAt, Expr::value(stamp))
    .filter(albums::Column::Id.is_in(body.album_ids.clone()))
    .filter(albums::Column::DeletedAt.is_not_null())
    .exec(&tx)
    .await?
    .rows_affected;
  // A parent still in the trash would make the collection unreachable: back to the root.
  let trashed_parents: Vec<i32> = albums::Entity::find()
    .filter(albums::Column::DeletedAt.is_not_null())
    .select_only()
    .column(albums::Column::Id)
    .into_tuple()
    .all(&tx)
    .await?;
  if !trashed_parents.is_empty() && !body.album_ids.is_empty() {
    albums::Entity::update_many()
      .col_expr(albums::Column::ParentId, Expr::value(None::<i32>))
      .filter(albums::Column::Id.is_in(body.album_ids))
      .filter(albums::Column::DeletedAt.is_null())
      .filter(albums::Column::ParentId.is_in(trashed_parents))
      .exec(&tx)
      .await?;
  }
  tx.commit().await?;
  Ok(Json(TrashAffected {
    photos,
    albums: albums_restored,
  }))
}

/// Permanently deletes items from the trash (irreversible: the files are erased).
#[utoipa::path(
    post, path = "/trash/delete", tag = "trash", request_body = TrashItems,
    responses((status = 200, body = TrashAffected), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn purge(
  State(state): State<AppState>,
  auth: Auth,
  AppJson(body): AppJson<TrashItems>,
) -> AppResult<Json<TrashAffected>> {
  auth.require_write()?;
  purge_items(&state, Some(body)).await.map(Json)
}

/// Empties the trash (permanent deletion of everything it contains).
#[utoipa::path(
    delete, path = "/trash", tag = "trash",
    responses((status = 200, body = TrashAffected), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn empty_trash(State(state): State<AppState>, auth: Auth) -> AppResult<Json<TrashAffected>> {
  auth.require_write()?;
  purge_items(&state, None).await.map(Json)
}

/// `None`: everything in the trash.
async fn purge_items(state: &AppState, items: Option<TrashItems>) -> AppResult<TrashAffected> {
  let mut photo_query = photos::Entity::find().filter(photos::Column::DeletedAt.is_not_null());
  let mut album_query = albums::Entity::find().filter(albums::Column::DeletedAt.is_not_null());
  if let Some(items) = &items {
    photo_query = photo_query.filter(photos::Column::Id.is_in(items.photo_ids.clone()));
    album_query = album_query.filter(albums::Column::Id.is_in(items.album_ids.clone()));
  }
  let photos = photo_query.all(&state.db).await?;
  let albums = album_query.all(&state.db).await?;
  let photo_ids: Vec<i32> = photos.iter().map(|p| p.id).collect();
  let album_ids: Vec<i32> = albums.iter().map(|a| a.id).collect();

  let tx = state.db.begin().await?;
  if !photo_ids.is_empty() {
    photos::Entity::delete_many()
      .filter(photos::Column::Id.is_in(photo_ids.clone()))
      .exec(&tx)
      .await?;
  }
  if !album_ids.is_empty() {
    // The parent foreign key is restrictive: the remaining children move to the root.
    albums::Entity::update_many()
      .col_expr(albums::Column::ParentId, Expr::value(None::<i32>))
      .filter(albums::Column::ParentId.is_in(album_ids.clone()))
      .exec(&tx)
      .await?;
    albums::Entity::delete_many()
      .filter(albums::Column::Id.is_in(album_ids.clone()))
      .exec(&tx)
      .await?;
  }
  tx.commit().await?;

  // Files after the database: a disk failure must not resurrect the row.
  for p in &photos {
    if let Err(e) = state.media.storage.delete_photo(&p.internal_id).await {
      tracing::warn!(photo = p.id, error = %e, "photo files not deleted");
    }
  }
  Ok(TrashAffected {
    photos: photo_ids.len() as u64,
    albums: album_ids.len() as u64,
  })
}

//! Visibility rules, defined once for the whole API.
//!
//! - **Anonymous** visitor: only `public` content, not deleted, already published
//!   (`published_at` missing or past). **Unlisted** and **private** content is
//!   always invisible to them (project decision: no access by link).
//! - **Authenticated** user (session or token, whatever the scope): all
//!   content that is not deleted.

use axum::{
  extract::FromRequestParts,
  http::{header, request::Parts},
};
use entity::{albums, enums::Visibility, photos, texts};
use sea_orm::{ColumnTrait, Condition};

use crate::{
  auth::{Auth, cookie, service::now},
  error::AppError,
  state::AppState,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Viewer {
  Anonymous,
  Authenticated,
}

impl Viewer {
  pub fn is_authenticated(self) -> bool {
    self == Self::Authenticated
  }
}

/// Without credentials: anonymous. With invalid credentials: 401 (never a silent fallback).
impl FromRequestParts<AppState> for Viewer {
  type Rejection = AppError;

  async fn from_request_parts(
    parts: &mut Parts,
    state: &AppState,
  ) -> Result<Self, Self::Rejection> {
    let has_credentials = parts.headers.contains_key(header::AUTHORIZATION)
      || cookie::read_session_cookie(&parts.headers).is_some();
    if !has_credentials {
      return Ok(Self::Anonymous);
    }
    Auth::from_request_parts(parts, state).await?;
    Ok(Self::Authenticated)
  }
}

/// [`Viewer`] for resources embedded in public pages (`/media`): invalid credentials (a session revoked by a password
/// change, a cookie left over after a database reset…) count as **anonymous** instead of 401, otherwise that browser
/// would show broken images on the public site. Only the authentication failure is forgiven (database errors stay
/// errors), and an anonymous viewer still only gets public content.
pub struct EmbedViewer(pub Viewer);

impl FromRequestParts<AppState> for EmbedViewer {
  type Rejection = AppError;

  async fn from_request_parts(
    parts: &mut Parts,
    state: &AppState,
  ) -> Result<Self, Self::Rejection> {
    match Viewer::from_request_parts(parts, state).await {
      Ok(viewer) => Ok(Self(viewer)),
      Err(AppError::Unauthorized) => Ok(Self(Viewer::Anonymous)),
      Err(e) => Err(e),
    }
  }
}

pub fn photo_condition(viewer: Viewer) -> Condition {
  let mut c = Condition::all().add(photos::Column::DeletedAt.is_null());
  if !viewer.is_authenticated() {
    c = c
      .add(photos::Column::Visibility.eq(Visibility::Public))
      .add(published(photos::Column::PublishedAt));
  }
  c
}

pub fn album_condition(viewer: Viewer) -> Condition {
  let mut c = Condition::all().add(albums::Column::DeletedAt.is_null());
  if !viewer.is_authenticated() {
    c = c
      .add(albums::Column::Visibility.eq(Visibility::Public))
      .add(published(albums::Column::PublishedAt));
  }
  c
}

pub fn text_condition(viewer: Viewer) -> Condition {
  let mut c = Condition::all();
  if !viewer.is_authenticated() {
    c = c
      .add(texts::Column::Published.eq(true))
      .add(published(texts::Column::PublishedAt));
  }
  c
}

/// [`photo_condition`] for an anonymous visitor, on an already loaded photo: `true` if everyone may see it.
/// Both must stay the same rule (test `photo_is_public_matches_the_anonymous_condition`).
pub fn photo_is_public(p: &photos::Model) -> bool {
  p.visibility == Visibility::Public
    && p.deleted_at.is_none()
    && p.published_at.is_none_or(|t| t <= now())
}

/// "Already published": no publication date, or a past date.
fn published<C: ColumnTrait>(col: C) -> Condition {
  Condition::any().add(col.is_null()).add(col.lte(now()))
}

/// Albums reachable by an anonymous visitor: visible **and** all their ancestors too.
/// (A public album inside a private album stays hidden.) `None` for an authenticated
/// user: no additional restriction.
pub async fn visible_album_ids<C: sea_orm::ConnectionTrait>(
  db: &C,
  viewer: Viewer,
) -> crate::error::AppResult<Option<std::collections::HashSet<i32>>> {
  use sea_orm::{EntityTrait, QueryFilter, QuerySelect};
  use std::collections::HashMap;

  if viewer.is_authenticated() {
    return Ok(None);
  }
  let rows: Vec<(i32, Option<i32>)> = albums::Entity::find()
    .filter(album_condition(viewer))
    .select_only()
    .column(albums::Column::Id)
    .column(albums::Column::ParentId)
    .into_tuple()
    .all(db)
    .await?;
  let mut children: HashMap<Option<i32>, Vec<i32>> = HashMap::new();
  for (id, parent) in rows {
    children.entry(parent).or_default().push(id);
  }
  let mut reachable = std::collections::HashSet::new();
  let mut stack = children.remove(&None).unwrap_or_default();
  while let Some(id) = stack.pop() {
    if reachable.insert(id) {
      stack.extend(children.remove(&Some(id)).unwrap_or_default());
    }
  }
  Ok(Some(reachable))
}

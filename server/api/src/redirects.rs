//! 301 redirects: `redirects` table (manual rows and automatic recording when a slug changes).

use axum::http::StatusCode;
use entity::redirects;
use sea_orm::{
  ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait, QueryFilter,
  Set,
  sea_query::{Expr, ExprTrait},
};

use crate::{
  auth::service::now,
  error::{AppError, AppResult},
  urls,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
  pub location: String,
  pub status: StatusCode,
}

/// Appends the original query string to a destination that does not already have one.
pub fn with_query(location: String, query: Option<&str>) -> String {
  match query.filter(|q| !q.is_empty()) {
    Some(q) if location.contains('?') => format!("{location}&{q}"),
    Some(q) => format!("{location}?{q}"),
    None => location,
  }
}

/// Looks up a redirect for `path` in the table. `path` must be normalized.
pub async fn resolve(
  db: &DatabaseConnection,
  path: &str,
  query: Option<&str>,
) -> AppResult<Option<Target>> {
  // `path` is the routed path: in another language than the default one, its prefix was removed before routing
  // (`site::locale`). The table holds full public paths: the prefixed path first, then the bare one (photo and album
  // slugs are shared by every language), whose local destination then gets the prefix back.
  let full = urls::localize(path);
  if let Some(t) = from_table(db, &full, query).await? {
    return Ok(Some(t));
  }
  if full != path
    && let Some(mut t) = from_table(db, path, query).await?
  {
    if t.location.starts_with('/') {
      t.location = urls::localize(&t.location);
    }
    return Ok(Some(t));
  }
  Ok(None)
}

async fn from_table(
  db: &DatabaseConnection,
  path: &str,
  query: Option<&str>,
) -> AppResult<Option<Target>> {
  let Some(row) = redirects::Entity::find()
    .filter(redirects::Column::FromPath.eq(path))
    .one(db)
    .await?
  else {
    return Ok(None);
  };
  // Hit counter: useful to decide which old URLs can disappear one day.
  let _ = redirects::Entity::update_many()
    .col_expr(
      redirects::Column::Hits,
      Expr::col(redirects::Column::Hits).add(1),
    )
    .col_expr(redirects::Column::LastHitAt, Expr::value(now()))
    .filter(redirects::Column::Id.eq(row.id))
    .exec(db)
    .await;
  let status = StatusCode::from_u16(u16::try_from(row.status).unwrap_or(301))
    .unwrap_or(StatusCode::MOVED_PERMANENTLY);
  Ok(Some(Target {
    location: with_query(row.to_path, query),
    status,
  }))
}

// ---------------------------------------------------------------------------
// Recording
// ---------------------------------------------------------------------------

/// Checks both ends of an entered redirect. Returns the normalized paths.
pub fn validate(from: &str, to: &str) -> AppResult<(String, String)> {
  let (from, to) = (from.trim(), to.trim());
  if [from, to]
    .iter()
    .any(|s| !s.is_ascii() || s.chars().any(|c| c.is_control() || c == ' '))
  {
    return Err(AppError::BadRequest(
      "paths: ASCII characters without spaces only (percent-encode the rest, e.g. %C3%A9)".into(),
    ));
  }
  if !from.starts_with('/')
    || from.starts_with("//")
    || from.contains(['?', '#'])
    || from.len() > 500
  {
    return Err(AppError::BadRequest(
      "from_path: path starting with \"/\", without \"?\" or \"#\" (500 characters maximum)".into(),
    ));
  }
  let from = urls::normalize(from);
  if ["/api", "/media"]
    .iter()
    .any(|p| from == *p || from.starts_with(&format!("{p}/")))
  {
    return Err(AppError::BadRequest(
      "from_path: the /api and /media paths cannot be redirected".into(),
    ));
  }
  let external = to.starts_with("https://") || to.starts_with("http://");
  if to.len() > 500 || !(external || (to.starts_with('/') && !to.starts_with("//"))) {
    return Err(AppError::BadRequest(
      "to_path: path starting with \"/\" or http(s) URL (500 characters maximum)".into(),
    ));
  }
  let to = if external {
    to.to_owned()
  } else {
    with_normalized_path(to)
  };
  if from == to {
    return Err(AppError::BadRequest(
      "a redirect cannot point to itself".into(),
    ));
  }
  Ok((from, to))
}

/// Normalizes the path part of a destination while keeping its query (`/photos/x?album=y`).
fn with_normalized_path(to: &str) -> String {
  match to.split_once('?') {
    Some((path, query)) => format!("{}?{query}", urls::normalize(path)),
    None => urls::normalize(to),
  }
}

/// Records that a content item moved from `old_path` to `new_path` (301), never creating a loop
/// nor a redirect chain:
/// - a redirect starting from `new_path` is deleted (the content lives there again);
/// - those arriving at `old_path` now point directly to `new_path`.
pub async fn record_move<C: ConnectionTrait>(
  db: &C,
  old_path: &str,
  new_path: &str,
) -> AppResult<()> {
  let (old, new) = (urls::normalize(old_path), urls::normalize(new_path));
  if old == new {
    return Ok(());
  }
  redirects::Entity::delete_many()
    .filter(redirects::Column::FromPath.eq(new.as_str()))
    .exec(db)
    .await?;
  redirects::Entity::update_many()
    .col_expr(redirects::Column::ToPath, Expr::value(new.clone()))
    .filter(redirects::Column::ToPath.eq(old.as_str()))
    .exec(db)
    .await?;
  match redirects::Entity::find()
    .filter(redirects::Column::FromPath.eq(old.as_str()))
    .one(db)
    .await?
  {
    Some(existing) => {
      let mut am: redirects::ActiveModel = existing.into();
      am.to_path = Set(new);
      am.status = Set(301);
      am.source = Set("slug_change".into());
      am.update(db).await?;
    }
    None => {
      redirects::ActiveModel {
        from_path: Set(old),
        to_path: Set(new),
        status: Set(301),
        source: Set("slug_change".into()),
        ..Default::default()
      }
      .insert(db)
      .await?;
    }
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn query_is_preserved() {
    assert_eq!(
      with_query("/photos/x".into(), Some("page=2")),
      "/photos/x?page=2"
    );
    assert_eq!(
      with_query("/photos/x?album=y".into(), Some("page=2")),
      "/photos/x?album=y&page=2"
    );
    assert_eq!(with_query("/photos/x".into(), None), "/photos/x");
    assert_eq!(with_query("/photos/x".into(), Some("")), "/photos/x");
  }

  #[test]
  fn validation_normalizes_and_rejects() {
    assert_eq!(
      validate("/ancienne/", "/nouvelle/").unwrap(),
      ("/ancienne".into(), "/nouvelle".into())
    );
    assert_eq!(
      validate("/a", "https://exemple.fr/b").unwrap().1,
      "https://exemple.fr/b"
    );
    assert_eq!(
      validate("/a", "/photos/x/?album=y").unwrap().1,
      "/photos/x?album=y"
    );
    for (from, to) in [
      ("a", "/b"),
      ("/a?x=1", "/b"),
      ("/a#f", "/b"),
      ("//evil.example", "/b"),
      ("/api/health", "/b"),
      ("/media/x/y.jpg", "/b"),
      ("/a", "b"),
      ("/a", "//evil.example"),
      ("/a", "javascript:alert(1)"),
      ("/a", "/a"),
      ("/é", "/b"),
      ("/a b", "/b"),
      ("/a", "/é"),
      ("/a/", "/a"),
      ("", "/b"),
    ] {
      assert!(validate(from, to).is_err(), "{from:?} -> {to:?}");
    }
  }
}

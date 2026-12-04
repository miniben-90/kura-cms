//! Join tables: replacing links, tags and categories.

use std::collections::HashSet;

use entity::{categories, tags};
use sea_orm::{
  ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait, QueryFilter, Set,
  sea_query::{Expr, ExprTrait, Func, Query},
};

use crate::{
  auth::service::now,
  error::{AppError, AppResult},
};

/// Replaces all `owner_col = owner_id` links of a join table with `others`
/// (values of `other_col`, in order, duplicates ignored).
pub async fn replace_links<C: ConnectionTrait>(
  db: &C,
  table: &'static str,
  owner_col: &'static str,
  owner_id: i32,
  other_col: &'static str,
  others: &[i32],
) -> AppResult<()> {
  let delete = Query::delete()
    .from_table(table)
    .and_where(Expr::col(owner_col).eq(owner_id))
    .to_owned();
  db.execute(&delete).await?;

  let mut seen = HashSet::new();
  let mut insert = Query::insert();
  insert.into_table(table).columns([owner_col, other_col]);
  let mut any = false;
  for other in others.iter().filter(|o| seen.insert(**o)) {
    insert.values_panic([owner_id.into(), (*other).into()]);
    any = true;
  }
  if any {
    db.execute(&insert).await?;
  }
  Ok(())
}

/// Same with a `position` column (order = order of the given list).
pub async fn replace_ordered_links<C: ConnectionTrait>(
  db: &C,
  table: &'static str,
  owner_col: &'static str,
  owner_id: i32,
  other_col: &'static str,
  others: &[i32],
) -> AppResult<()> {
  let delete = Query::delete()
    .from_table(table)
    .and_where(Expr::col(owner_col).eq(owner_id))
    .to_owned();
  db.execute(&delete).await?;

  let mut seen = HashSet::new();
  let mut insert = Query::insert();
  insert
    .into_table(table)
    .columns([owner_col, other_col, "position"]);
  let mut any = false;
  for (pos, other) in others.iter().filter(|o| seen.insert(**o)).enumerate() {
    insert.values_panic([owner_id.into(), (*other).into(), (pos as i32).into()]);
    any = true;
  }
  if any {
    db.execute(&insert).await?;
  }
  Ok(())
}

/// Checks that every key exists in `E` (400 otherwise): avoids an opaque foreign key error.
pub async fn ensure_exist<E, C>(db: &C, id_col: E::Column, ids: &[i32], what: &str) -> AppResult<()>
where
  E: EntityTrait,
  C: ConnectionTrait,
  E::Column: ColumnTrait,
  E::Model: Send + Sync,
{
  let unique: HashSet<_> = ids.iter().copied().collect();
  if unique.is_empty() {
    return Ok(());
  }
  let found = E::find()
    .filter(id_col.is_in(unique.iter().copied().collect::<Vec<_>>()))
    .count(db)
    .await?;
  if found as usize != unique.len() {
    return Err(AppError::BadRequest(format!(
      "{what}: one or more ids do not exist"
    )));
  }
  Ok(())
}

/// Normalizes a tag name: collapsed spaces, 1 to 60 characters.
fn clean_tag(raw: &str) -> AppResult<String> {
  let name = raw.split_whitespace().collect::<Vec<_>>().join(" ");
  if name.is_empty() || name.chars().count() > 60 {
    return Err(AppError::BadRequest(
      "a tag must be between 1 and 60 characters long".into(),
    ));
  }
  Ok(name)
}

/// Assigns tags (by name, created if needed, case ignored) to a content item.
pub async fn set_tags<C: ConnectionTrait>(
  db: &C,
  join_table: &'static str,
  owner_col: &'static str,
  owner_id: i32,
  names: &[String],
) -> AppResult<()> {
  let mut ids = Vec::new();
  let mut seen = HashSet::new();
  for raw in names {
    let name = clean_tag(raw)?;
    if !seen.insert(name.to_lowercase()) {
      continue;
    }
    let existing = tags::Entity::find()
      .filter(Expr::expr(Func::lower(Expr::col(tags::Column::Name))).eq(name.to_lowercase()))
      .one(db)
      .await?;
    let id = match existing {
      Some(t) => t.id,
      None => {
        tags::ActiveModel {
          name: Set(name),
          created_at: Set(now()),
          modified_at: Set(now()),
          ..Default::default()
        }
        .insert(db)
        .await?
        .id
      }
    };
    ids.push(id);
  }
  replace_links(db, join_table, owner_col, owner_id, "tag_id", &ids).await
}

/// Assigns categories (by id) to a content item.
pub async fn set_categories<C: ConnectionTrait>(
  db: &C,
  join_table: &'static str,
  owner_col: &'static str,
  owner_id: i32,
  category_ids: &[i32],
) -> AppResult<()> {
  ensure_exist::<categories::Entity, _>(db, categories::Column::Id, category_ids, "categories")
    .await?;
  replace_links(
    db,
    join_table,
    owner_col,
    owner_id,
    "category_id",
    category_ids,
  )
  .await
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn tag_names_are_normalised() {
    assert_eq!(clean_tag("  ciel   profond ").unwrap(), "ciel profond");
    assert!(clean_tag("   ").is_err());
    assert!(clean_tag(&"x".repeat(61)).is_err());
  }
}

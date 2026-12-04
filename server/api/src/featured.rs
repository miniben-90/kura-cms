//! Manual order of featured photos and albums (`featured_order`).
//!
//! Moving items renumbers the **whole** featured list (1, 2, 3…) in one transaction, starting from the order shown
//! (`queries::featured_order`): the client never needs the complete list (administration lists are paginated).
//! A newly featured item has no number (`featured_order` cleared by the `PATCH`es), so it shows first until moved.

use entity::{albums, photos};
use sea_orm::{
  ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait, QueryFilter, QuerySelect,
  TransactionTrait, sea_query::Expr,
};

use crate::error::{AppError, AppResult};

/// Most items accepted in one move (a selection, not the whole library).
pub const MAX_MOVED: usize = 500;

/// `current` with `moved` placed just before `before` (`None`: at the end), in their order in `current`.
///
/// Errors (messages for a 400): empty or too long `moved`, duplicates, an id that is not featured, `before` not
/// featured or moved itself.
pub fn move_ids(current: &[i32], moved: &[i32], before: Option<i32>) -> Result<Vec<i32>, String> {
  if moved.is_empty() {
    return Err("ids: at least one id".into());
  }
  if moved.len() > MAX_MOVED {
    return Err(format!("ids: at most {MAX_MOVED} ids"));
  }
  let mut seen = std::collections::HashSet::new();
  for id in moved {
    if !seen.insert(*id) {
      return Err(format!("ids: {id} given twice"));
    }
    if !current.contains(id) {
      return Err(format!("ids: {id} is not featured"));
    }
  }
  if let Some(b) = before {
    if seen.contains(&b) {
      return Err("before_id: cannot be one of the moved ids".into());
    }
    if !current.contains(&b) {
      return Err(format!("before_id: {b} is not featured"));
    }
  }
  // The moved items keep their relative order (that of the list shown), whatever the order of `moved`.
  let picked: Vec<i32> = current
    .iter()
    .copied()
    .filter(|id| seen.contains(id))
    .collect();
  let mut out: Vec<i32> = current
    .iter()
    .copied()
    .filter(|id| !seen.contains(id))
    .collect();
  let at = before
    .and_then(|b| out.iter().position(|id| *id == b))
    .unwrap_or(out.len());
  out.splice(at..at, picked);
  Ok(out)
}

/// Featured photos not in the trash (every visibility: the administration orders them all), in the current order.
async fn featured_photo_ids<C: ConnectionTrait>(db: &C) -> AppResult<Vec<i32>> {
  Ok(
    crate::queries::featured_photos_order(
      photos::Entity::find()
        .filter(photos::Column::Featured.eq(true))
        .filter(photos::Column::DeletedAt.is_null()),
    )
    .select_only()
    .column(photos::Column::Id)
    .into_tuple()
    .all(db)
    .await?,
  )
}

async fn featured_album_ids<C: ConnectionTrait>(db: &C) -> AppResult<Vec<i32>> {
  Ok(
    crate::queries::featured_albums_order(
      albums::Entity::find()
        .filter(albums::Column::Featured.eq(true))
        .filter(albums::Column::DeletedAt.is_null()),
    )
    .select_only()
    .column(albums::Column::Id)
    .into_tuple()
    .all(db)
    .await?,
  )
}

/// Moves featured photos before `before` (`None`: at the end) and renumbers them all.
pub async fn move_photos(
  db: &DatabaseConnection,
  moved: &[i32],
  before: Option<i32>,
) -> AppResult<()> {
  let txn = db.begin().await?;
  let current = featured_photo_ids(&txn).await?;
  let order = move_ids(&current, moved, before).map_err(AppError::BadRequest)?;
  for (n, id) in order.iter().enumerate() {
    photos::Entity::update_many()
      .col_expr(photos::Column::FeaturedOrder, Expr::value(n as i32 + 1))
      .filter(photos::Column::Id.eq(*id))
      .exec(&txn)
      .await?;
  }
  txn.commit().await?;
  Ok(())
}

/// Moves featured albums before `before` (`None`: at the end) and renumbers them all.
pub async fn move_albums(
  db: &DatabaseConnection,
  moved: &[i32],
  before: Option<i32>,
) -> AppResult<()> {
  let txn = db.begin().await?;
  let current = featured_album_ids(&txn).await?;
  let order = move_ids(&current, moved, before).map_err(AppError::BadRequest)?;
  for (n, id) in order.iter().enumerate() {
    albums::Entity::update_many()
      .col_expr(albums::Column::FeaturedOrder, Expr::value(n as i32 + 1))
      .filter(albums::Column::Id.eq(*id))
      .exec(&txn)
      .await?;
  }
  txn.commit().await?;
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn moves_before_an_item_or_to_the_end() {
    let list = [1, 2, 3, 4, 5];
    assert_eq!(move_ids(&list, &[4], Some(2)).unwrap(), [1, 4, 2, 3, 5]);
    assert_eq!(move_ids(&list, &[1], None).unwrap(), [2, 3, 4, 5, 1]);
    assert_eq!(move_ids(&list, &[5], Some(1)).unwrap(), [5, 1, 2, 3, 4]);
    // Several: they keep the order of the list, whatever the order given.
    assert_eq!(move_ids(&list, &[5, 2], Some(4)).unwrap(), [1, 3, 2, 5, 4]);
  }

  #[test]
  fn refuses_what_is_not_featured_or_inconsistent() {
    let list = [1, 2, 3];
    assert!(move_ids(&list, &[], None).is_err());
    assert!(move_ids(&list, &[9], None).is_err(), "not featured");
    assert!(move_ids(&list, &[1, 1], None).is_err(), "twice");
    assert!(
      move_ids(&list, &[1], Some(9)).is_err(),
      "before: not featured"
    );
    assert!(
      move_ids(&list, &[1], Some(1)).is_err(),
      "before: moved itself"
    );
    let many: Vec<i32> = (0..=MAX_MOVED as i32).collect();
    assert!(move_ids(&many, &many, None).is_err(), "too many");
  }
}

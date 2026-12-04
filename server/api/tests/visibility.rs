//! The visibility rule in its two forms (`visibility.rs`): the SQL condition and the check on a loaded photo must agree.

use api::visibility::{Viewer, photo_condition, photo_is_public};
use chrono::{Duration, Utc};
use entity::{enums::Visibility, photos};
use sea_orm::{ActiveModelTrait, EntityTrait, QueryFilter, Set};

#[tokio::test]
async fn photo_is_public_matches_the_anonymous_condition() {
  let db = crate::db::migrated().await;
  let now = Utc::now().fixed_offset();
  let mut n = 0;
  for visibility in [
    Visibility::Public,
    Visibility::Unlisted,
    Visibility::Private,
  ] {
    for deleted_at in [None, Some(now - Duration::days(1))] {
      for published_at in [
        None,
        Some(now - Duration::days(1)),
        Some(now + Duration::days(1)),
      ] {
        n += 1;
        photos::ActiveModel {
          internal_id: Set(format!("{n:032x}")),
          filename: Set(format!("p{n}.jpg")),
          visibility: Set(visibility),
          deleted_at: Set(deleted_at),
          published_at: Set(published_at),
          ..Default::default()
        }
        .insert(&db)
        .await
        .unwrap();
      }
    }
  }

  let all = photos::Entity::find().all(&db).await.unwrap();
  assert_eq!(all.len(), 18);
  let mut by_check: Vec<i32> = all
    .iter()
    .filter(|p| photo_is_public(p))
    .map(|p| p.id)
    .collect();
  let mut by_query: Vec<i32> = photos::Entity::find()
    .filter(photo_condition(Viewer::Anonymous))
    .all(&db)
    .await
    .unwrap()
    .into_iter()
    .map(|p| p.id)
    .collect();
  by_check.sort_unstable();
  by_query.sort_unstable();
  assert_eq!(by_check, by_query);
  assert_eq!(
    by_query.len(),
    2,
    "public, not deleted, published (no date or past)"
  );
}

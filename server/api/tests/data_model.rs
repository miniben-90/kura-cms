//! Tests the data model end to end (migrations + sample data + relations).

use api::seed;
use entity::{album_photos, albums, enums::Visibility, photos, tags, users};
use sea_orm::{
  ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, ModelTrait, PaginatorTrait,
  QueryFilter, QueryOrder, Set,
};

async fn seeded_db() -> DatabaseConnection {
  let db = crate::db::migrated().await;
  assert!(seed::run(&db).await.unwrap());
  db
}

#[tokio::test]
async fn seed_is_idempotent() {
  let db = seeded_db().await;
  assert!(
    !seed::run(&db).await.unwrap(),
    "second seed must be ignored"
  );
  assert_eq!(users::Entity::find().count(&db).await.unwrap(), 1);
}

#[tokio::test]
async fn album_tree_and_manual_order() {
  let db = seeded_db().await;

  let root = albums::Entity::find()
    .filter(albums::Column::Slug.eq("astrophotographie"))
    .one(&db)
    .await
    .unwrap()
    .unwrap();
  let children = albums::Entity::find()
    .filter(albums::Column::ParentId.eq(root.id))
    .order_by_asc(albums::Column::Position)
    .all(&db)
    .await
    .unwrap();
  let slugs: Vec<_> = children.iter().filter_map(|a| a.slug.as_deref()).collect();
  assert_eq!(slugs, ["nebuleuses", "galaxies"]);

  // The manual order wins over the insertion order: Rosette (0) before Orion (1).
  let nebulae = &children[0];
  let links = album_photos::Entity::find()
    .filter(album_photos::Column::AlbumId.eq(nebulae.id))
    .order_by_asc(album_photos::Column::Position)
    .all(&db)
    .await
    .unwrap();
  let mut titles = Vec::new();
  for link in links {
    let photo = photos::Entity::find_by_id(link.photo_id)
      .one(&db)
      .await
      .unwrap()
      .unwrap();
    titles.push(photo.slug.unwrap());
  }
  assert_eq!(titles, ["rosette", "nebuleuse-orion"]);
}

#[tokio::test]
async fn public_listing_excludes_private_and_deleted() {
  let db = seeded_db().await;
  let public = photos::Entity::find()
    .filter(photos::Column::Visibility.eq(Visibility::Public))
    .filter(photos::Column::DeletedAt.is_null())
    .count(&db)
    .await
    .unwrap();
  assert_eq!(public, 3);
  assert_eq!(photos::Entity::find().count(&db).await.unwrap(), 6);
}

#[tokio::test]
async fn many_to_many_tags() {
  let db = seeded_db().await;
  let orion = photos::Entity::find()
    .filter(photos::Column::Slug.eq("nebuleuse-orion"))
    .one(&db)
    .await
    .unwrap()
    .unwrap();
  let mut names: Vec<_> = orion
    .find_related(tags::Entity)
    .all(&db)
    .await
    .unwrap()
    .into_iter()
    .map(|t| t.name)
    .collect();
  names.sort();
  assert_eq!(names, ["ciel profond", "hiver"]);
}

#[tokio::test]
async fn deleting_a_photo_cascades_to_joins() {
  let db = seeded_db().await;
  let before = album_photos::Entity::find().count(&db).await.unwrap();
  let orion = photos::Entity::find()
    .filter(photos::Column::Slug.eq("nebuleuse-orion"))
    .one(&db)
    .await
    .unwrap()
    .unwrap();
  orion.delete(&db).await.unwrap();
  assert_eq!(
    album_photos::Entity::find().count(&db).await.unwrap(),
    before - 1
  );
}

#[tokio::test]
async fn slugs_are_unique() {
  let db = seeded_db().await;
  let dup = photos::ActiveModel {
    internal_id: Set("x".repeat(32)),
    slug: Set(Some("pleiades".into())),
    filename: Set("dup.jpg".into()),
    ..Default::default()
  }
  .insert(&db)
  .await;
  assert!(dup.is_err(), "a duplicate slug must be rejected");
}

#[tokio::test]
async fn password_hash_is_never_serialized() {
  let db = seeded_db().await;
  let user = users::Entity::find().one(&db).await.unwrap().unwrap();
  let json = serde_json::to_string(&user).unwrap();
  assert!(!json.contains("password"), "hash leak: {json}");
}

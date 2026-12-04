use migration::{Migrator, MigratorTrait};
use sea_orm_migration::{
  SchemaManager,
  sea_orm::{ConnectionTrait, Database, DatabaseConnection},
};

const TABLES: [&str; 20] = [
  "users",
  "photos",
  "albums",
  "album_photos",
  "album_covers",
  "tags",
  "categories",
  "photo_tags",
  "album_tags",
  "photo_categories",
  "album_categories",
  "texts",
  "text_tags",
  "text_categories",
  "album_texts",
  "settings",
  "theme_settings",
  "sessions",
  "api_tokens",
  "redirects",
];

/// In-memory SQLite, or a fresh PostgreSQL database when `TEST_DATABASE_URL` is set (same rule as
/// `api/tests/db.rs`; CI runs both).
async fn empty_db() -> DatabaseConnection {
  let Some(server_url) = std::env::var("TEST_DATABASE_URL")
    .ok()
    .filter(|u| !u.trim().is_empty())
  else {
    return Database::connect("sqlite::memory:").await.unwrap();
  };
  let name = format!("kura_test_migrate_{}", std::process::id());
  let admin = Database::connect(server_url.trim()).await.unwrap();
  admin
    .execute_unprepared(&format!("CREATE DATABASE {name}"))
    .await
    .unwrap();
  admin.close().await.unwrap();
  let (server, _) = server_url.trim().rsplit_once('/').unwrap();
  Database::connect(format!("{server}/{name}")).await.unwrap()
}

#[tokio::test]
async fn up_then_down_then_up() {
  let db = empty_db().await;

  Migrator::up(&db, None).await.unwrap();
  let manager = SchemaManager::new(&db);
  for t in TABLES {
    assert!(manager.has_table(t).await.unwrap(), "missing table: {t}");
  }

  // Migrations are reversible and replayable.
  Migrator::down(&db, None).await.unwrap();
  for t in TABLES {
    assert!(
      !manager.has_table(t).await.unwrap(),
      "table left behind: {t}"
    );
  }
  Migrator::up(&db, None).await.unwrap();
}

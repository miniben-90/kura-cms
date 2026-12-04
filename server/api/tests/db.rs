//! Test database: in-memory SQLite by default (fast), or a **fresh PostgreSQL database per test** when
//! `TEST_DATABASE_URL` is set (production target: catches what SQLite hides: time zones, `LIKE`, sequences,
//! constraint and type differences). CI runs the suite both ways.
//!
//! `TEST_DATABASE_URL` must designate a server where the user may `CREATE DATABASE`, e.g.
//! `postgres://kura:kura@127.0.0.1:5432/postgres`. Each test gets its own `kura_test_*` database (tests run in
//! parallel); they are not dropped (a pool cannot be closed from `Drop`): use a throwaway server, as CI does, or
//! drop them afterwards (`psql -Atc "select 'drop database ' || datname || ';' from pg_database where datname like 'kura_test_%'" | psql`).

use std::sync::atomic::{AtomicU32, Ordering};

use migration::{Migrator, MigratorTrait};
use sea_orm::{ConnectOptions, ConnectionTrait, Database, DatabaseConnection};

/// `TEST_DATABASE_URL` when the tests run on PostgreSQL.
pub fn postgres_url() -> Option<String> {
  std::env::var("TEST_DATABASE_URL")
    .ok()
    .map(|u| u.trim().to_owned())
    .filter(|u| !u.is_empty())
}

/// Empty database (no schema).
pub async fn empty() -> DatabaseConnection {
  match postgres_url() {
    Some(url) => postgres(&url).await,
    None => Database::connect("sqlite::memory:").await.unwrap(),
  }
}

/// Database with every migration applied.
pub async fn migrated() -> DatabaseConnection {
  let db = empty().await;
  Migrator::up(&db, None).await.unwrap();
  db
}

async fn postgres(server_url: &str) -> DatabaseConnection {
  static NEXT: AtomicU32 = AtomicU32::new(0);
  let nanos = std::time::SystemTime::now()
    .duration_since(std::time::UNIX_EPOCH)
    .map_or(0, |d| d.subsec_nanos());
  let name = format!(
    "kura_test_{}_{}_{nanos}",
    std::process::id(),
    NEXT.fetch_add(1, Ordering::Relaxed)
  );
  let admin = Database::connect(server_url).await.unwrap();
  admin
    .execute_unprepared(&format!("CREATE DATABASE {name}"))
    .await
    .unwrap();
  admin.close().await.unwrap();

  // Same server and credentials, other database (any `?query` is kept).
  let (base, query) = server_url
    .split_once('?')
    .map_or((server_url, None), |(b, q)| (b, Some(q)));
  let (server, _) = base
    .rsplit_once('/')
    .expect("TEST_DATABASE_URL: postgres://user:password@host:port/database");
  let url = match query {
    Some(q) => format!("{server}/{name}?{q}"),
    None => format!("{server}/{name}"),
  };
  // Small pools: tests run in parallel and the server accepts ~100 connections by default.
  let mut options = ConnectOptions::new(url);
  options
    .max_connections(4)
    .min_connections(0)
    .sqlx_logging(false);
  Database::connect(options).await.unwrap()
}

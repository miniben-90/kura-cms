//! Database connections of the server and of the command line.
//!
//! - **Migrations** run first, on a connection of their own **without** `statement_timeout` (a schema change on a
//!   large table may legitimately take long), which is then closed.
//! - The **pool** of the server is bounded (`DB_MAX_CONNECTIONS`); a request waits at most `DB_ACQUIRE_TIMEOUT_SECS`
//!   for a connection (shorter than `REQUEST_TIMEOUT_SECS`: a clear error instead of a 408 when the pool is exhausted);
//!   on PostgreSQL every statement is cut after `DB_STATEMENT_TIMEOUT_SECS`.
//! - SQL statements are logged at `debug` (SeaORM's default is `info`: every query in production logs), and slow
//!   ones (over 1 s) at `warn`. See them with `RUST_LOG=info,sqlx=debug`.

use std::time::Duration;

use migration::{Migrator, MigratorTrait};
use sea_orm::{ConnectOptions, Database, DatabaseConnection};

use crate::config::Config;

/// A statement slower than this is logged as a warning.
const SLOW_STATEMENT: Duration = Duration::from_secs(1);

fn logging(options: &mut ConnectOptions) {
  options
    .sqlx_logging(true)
    .sqlx_logging_level(log::LevelFilter::Debug)
    .sqlx_slow_statements_logging_settings(log::LevelFilter::Warn, SLOW_STATEMENT);
}

/// Options of the server's pool (see the module documentation).
pub fn pool_options(config: &Config) -> ConnectOptions {
  let mut options = ConnectOptions::new(&config.database_url);
  options
    .max_connections(config.db_max_connections)
    .acquire_timeout(config.db_acquire_timeout);
  if let Some(timeout) = config.db_statement_timeout {
    options.statement_timeout(timeout);
  }
  logging(&mut options);
  options
}

/// Applies the pending migrations on a dedicated connection, without statement timeout.
pub async fn migrate(config: &Config) -> anyhow::Result<()> {
  let mut options = ConnectOptions::new(&config.database_url);
  options.max_connections(1);
  logging(&mut options);
  let db = Database::connect(options).await?;
  Migrator::up(&db, None).await?;
  db.close().await?;
  Ok(())
}

/// In-memory SQLite: every connection is a database of its own.
fn in_memory(url: &str) -> bool {
  url.starts_with("sqlite:") && (url.contains(":memory:") || url.contains("mode=memory"))
}

/// Migrations, then the pool. An in-memory SQLite database (tests, experiments) is migrated through its single
/// pooled connection instead: a separate connection would migrate another, throwaway database.
pub async fn connect(config: &Config) -> anyhow::Result<DatabaseConnection> {
  if in_memory(&config.database_url) {
    let mut options = pool_options(config);
    options.max_connections(1).min_connections(1);
    let db = Database::connect(options).await?;
    Migrator::up(&db, None).await?;
    return Ok(db);
  }
  migrate(config).await?;
  Ok(Database::connect(pool_options(config)).await?)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn pool_options_follow_the_configuration() {
    let mut config = Config::for_tests(std::env::temp_dir());
    config.db_max_connections = 7;
    config.db_acquire_timeout = Duration::from_secs(3);
    config.db_statement_timeout = Some(Duration::from_secs(12));
    let options = pool_options(&config);
    assert_eq!(options.get_max_connections(), Some(7));
    assert_eq!(options.get_acquire_timeout(), Some(Duration::from_secs(3)));
    assert_eq!(
      options.get_statement_timeout(),
      Some(Duration::from_secs(12))
    );
    assert_eq!(options.get_sqlx_logging_level(), log::LevelFilter::Debug);

    config.db_statement_timeout = None;
    assert_eq!(pool_options(&config).get_statement_timeout(), None);
  }

  #[tokio::test]
  async fn an_in_memory_database_is_migrated_on_the_connection_that_is_kept() {
    use sea_orm::{EntityTrait, PaginatorTrait};
    assert!(in_memory("sqlite::memory:") && in_memory("sqlite://x.db?mode=memory"));
    assert!(!in_memory("sqlite://kura.db?mode=rwc") && !in_memory("postgres://h/db"));
    let config = Config::for_tests(std::env::temp_dir());
    let db = connect(&config).await.unwrap();
    // The schema is there (a separate migration connection would have left this one empty).
    assert_eq!(entity::users::Entity::find().count(&db).await.unwrap(), 0);
  }
}

//! Connection settings of the server (`api::database`) that only PostgreSQL applies: skipped on SQLite
//! (CI runs them in the `server-postgres` job).

use std::time::Duration;

use api::{config::Config, database};
use sea_orm::{ConnectionTrait, Database};

/// A stuck query must not hold a connection of the pool forever (`DB_STATEMENT_TIMEOUT_SECS`).
#[tokio::test]
async fn postgres_statements_are_cut_after_the_statement_timeout() {
  let Some(url) = crate::db::postgres_url() else {
    return;
  };
  let mut config = Config::for_tests(std::env::temp_dir());
  config.database_url = url;
  config.db_max_connections = 1;
  config.db_statement_timeout = Some(Duration::from_millis(300));
  let db = Database::connect(database::pool_options(&config))
    .await
    .unwrap();

  let err = db
    .execute_unprepared("SELECT pg_sleep(2)")
    .await
    .unwrap_err();
  assert!(err.to_string().contains("statement timeout"), "{err}");
  // The connection is still usable afterwards.
  db.execute_unprepared("SELECT 1").await.unwrap();
  db.close().await.unwrap();
}

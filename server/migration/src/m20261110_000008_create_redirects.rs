use sea_orm_migration::{prelude::*, schema::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
  async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
    // Redirects from the old path to the new one: changed slugs, manual rules. Paths are stored without a trailing slash (except the root).
    manager
      .create_table(
        Table::create()
          .table("redirects")
          .if_not_exists()
          .col(pk_auto("id"))
          .col(string_len("from_path", 500))
          .col(string_len("to_path", 500))
          // 301, 302, 307 or 308
          .col(small_integer("status").default(301))
          // 'slug_change', 'import' or 'manual'
          .col(string_len("source", 20).default("manual"))
          .col(integer("hits").default(0))
          .col(timestamp_with_time_zone_default_now("created_at"))
          .col(timestamp_with_time_zone_null("last_hit_at"))
          .to_owned(),
      )
      .await?;
    manager
      .create_index(
        Index::create()
          .name("idx_redirects_from_path")
          .table("redirects")
          .col("from_path")
          .unique()
          .to_owned(),
      )
      .await?;
    manager
      .create_index(
        Index::create()
          .name("idx_redirects_to_path")
          .table("redirects")
          .col("to_path")
          .to_owned(),
      )
      .await
  }

  async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
    manager
      .drop_table(Table::drop().table("redirects").to_owned())
      .await
  }
}

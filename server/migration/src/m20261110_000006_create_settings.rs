use sea_orm_migration::{prelude::*, schema::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
  async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
    // Site settings: key/value, JSON value (e.g. "site.theme", "site.title").
    manager
      .create_table(
        Table::create()
          .table("settings")
          .if_not_exists()
          .col(string("key").primary_key())
          .col(json_binary("value"))
          .col(timestamp_with_time_zone_default_now("modified_at"))
          .to_owned(),
      )
      .await?;
    // Settings specific to each theme (see "Theme principles").
    manager
      .create_table(
        Table::create()
          .table("theme_settings")
          .if_not_exists()
          .col(string("theme").primary_key())
          .col(json_binary("values"))
          .col(timestamp_with_time_zone_default_now("modified_at"))
          .to_owned(),
      )
      .await
  }

  async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
    manager
      .drop_table(Table::drop().table("theme_settings").to_owned())
      .await?;
    manager
      .drop_table(Table::drop().table("settings").to_owned())
      .await
  }
}

use sea_orm_migration::{prelude::*, schema::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
  async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
    manager
      .create_table(
        Table::create()
          .table("users")
          .if_not_exists()
          .col(pk_auto("id"))
          .col(string_len_uniq("internal_id", 32))
          .col(string_uniq("email"))
          // argon2id (`auth::password`).
          .col(string("password_hash"))
          .col(string_null("first_name"))
          .col(string_null("last_name"))
          .col(string_null("public_first_name"))
          .col(string_null("public_last_name"))
          // 'both', 'first', 'last' (Koken values)
          .col(string("public_display").default("both"))
          .col(string_null("public_email"))
          .col(timestamp_with_time_zone_default_now("created_at"))
          .col(timestamp_with_time_zone_default_now("modified_at"))
          .to_owned(),
      )
      .await
  }

  async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
    manager
      .drop_table(Table::drop().table("users").to_owned())
      .await
  }
}

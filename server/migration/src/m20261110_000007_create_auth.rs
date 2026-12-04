use sea_orm_migration::{prelude::*, schema::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
  async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
    // Administration console sessions (HttpOnly cookie).
    // Only the SHA-256 hash of the token is stored: a database leak
    // does not allow logging in.
    manager
      .create_table(
        Table::create()
          .table("sessions")
          .if_not_exists()
          .col(string_len("token_hash", 64).primary_key())
          .col(integer("user_id"))
          .col(timestamp_with_time_zone_default_now("created_at"))
          .col(timestamp_with_time_zone("expires_at"))
          .col(timestamp_with_time_zone_null("last_used_at"))
          .col(string_null("user_agent"))
          .foreign_key(
            ForeignKey::create()
              .name("fk_sessions_user")
              .from("sessions", "user_id")
              .to("users", "id")
              .on_delete(ForeignKeyAction::Cascade),
          )
          .to_owned(),
      )
      .await?;
    manager
      .create_index(
        Index::create()
          .name("idx_sessions_user")
          .table("sessions")
          .col("user_id")
          .to_owned(),
      )
      .await?;
    manager
      .create_index(
        Index::create()
          .name("idx_sessions_expires_at")
          .table("sessions")
          .col("expires_at")
          .to_owned(),
      )
      .await?;

    // API tokens for external clients (`Authorization: Bearer` header).
    manager
      .create_table(
        Table::create()
          .table("api_tokens")
          .if_not_exists()
          .col(pk_auto("id"))
          .col(integer("user_id"))
          .col(string("name"))
          .col(string_len_uniq("token_hash", 64))
          // 0 read only, 1 read and write
          .col(small_integer("scope").default(0))
          .col(timestamp_with_time_zone_default_now("created_at"))
          .col(timestamp_with_time_zone_null("last_used_at"))
          .col(timestamp_with_time_zone_null("expires_at"))
          .foreign_key(
            ForeignKey::create()
              .name("fk_api_tokens_user")
              .from("api_tokens", "user_id")
              .to("users", "id")
              .on_delete(ForeignKeyAction::Cascade),
          )
          .to_owned(),
      )
      .await?;
    manager
      .create_index(
        Index::create()
          .name("idx_api_tokens_user")
          .table("api_tokens")
          .col("user_id")
          .to_owned(),
      )
      .await
  }

  async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
    manager
      .drop_table(Table::drop().table("api_tokens").to_owned())
      .await?;
    manager
      .drop_table(Table::drop().table("sessions").to_owned())
      .await
  }
}

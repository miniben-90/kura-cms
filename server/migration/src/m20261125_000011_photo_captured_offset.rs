use sea_orm_migration::{prelude::*, schema::*};

/// Camera time zone of `photos.captured_at`, in minutes east of UTC (`+02:00` = 120).
///
/// PostgreSQL's `timestamptz` keeps the instant but not the offset it was written with: a photo taken on
/// 14 January at 00:30 (+02:00) came back as 13 January 22:30 UTC, and the site showed the wrong day.
/// `NULL`: unknown (rows written before this column, or a capture date without a time zone): shown in UTC.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
  async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
    manager
      .alter_table(
        Table::alter()
          .table("photos")
          .add_column(small_integer_null("captured_offset"))
          .to_owned(),
      )
      .await
  }

  async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
    manager
      .alter_table(
        Table::alter()
          .table("photos")
          .drop_column("captured_offset")
          .to_owned(),
      )
      .await
  }
}

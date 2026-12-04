use sea_orm_migration::{prelude::*, schema::*};

/// Block text editor: the draft (`draft`) holds a JSON block document; at publication
/// the server derives `content_html` (safe HTML) and a fallback Markdown `content` for old themes.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
  async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
    // One statement per column: SQLite does not accept several `ADD COLUMN` in a single `ALTER TABLE`.
    for column in [
      text_null("content_html"),
      timestamp_with_time_zone_null("draft_saved_at"),
      timestamp_with_time_zone_null("html_published_at"),
    ] {
      manager
        .alter_table(Table::alter().table("texts").add_column(column).to_owned())
        .await?;
    }
    Ok(())
  }

  async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
    for name in ["html_published_at", "draft_saved_at", "content_html"] {
      manager
        .alter_table(Table::alter().table("texts").drop_column(name).to_owned())
        .await?;
    }
    Ok(())
  }
}

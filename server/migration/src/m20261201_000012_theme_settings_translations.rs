use sea_orm_migration::{prelude::*, schema::*};

/// Translations of the theme's text settings (`translatable` fields of `settings.schema.json`):
/// `{"en": {"tagline": "…"}}`. `values` keeps the text of the default language; `NULL`: nothing translated.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
  async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
    manager
      .alter_table(
        Table::alter()
          .table("theme_settings")
          .add_column(json_binary_null("translations"))
          .to_owned(),
      )
      .await
  }

  async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
    manager
      .alter_table(
        Table::alter()
          .table("theme_settings")
          .drop_column("translations")
          .to_owned(),
      )
      .await
  }
}

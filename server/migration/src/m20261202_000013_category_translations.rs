use sea_orm_migration::{prelude::*, schema::*};

/// Translations of the categories (`docs/I18N.md`): the title in a language other than the default one, which stays in
/// `categories.title`. Same model as `photo_translations` / `album_translations`; the slug is shared by every language.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
  async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
    manager
      .create_table(
        Table::create()
          .table("category_translations")
          .if_not_exists()
          .col(integer("category_id"))
          .col(string_len("locale", 35))
          .col(string_null("title"))
          .col(timestamp_with_time_zone_default_now("modified_at"))
          .primary_key(Index::create().col("category_id").col("locale"))
          .foreign_key(
            ForeignKey::create()
              .name("fk_category_translations_category_id")
              .from("category_translations", "category_id")
              .to("categories", "id")
              .on_delete(ForeignKeyAction::Cascade),
          )
          .to_owned(),
      )
      .await
  }

  async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
    manager
      .drop_table(Table::drop().table("category_translations").to_owned())
      .await
  }
}

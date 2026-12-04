use sea_orm_migration::{prelude::*, schema::*};

use crate::helpers::{JoinSpec, join_reverse_index, join_table};

#[derive(DeriveMigrationName)]
pub struct Migration;

const JOINS: [JoinSpec; 3] = [
  ("text_tags", ("text_id", "texts"), ("tag_id", "tags")),
  (
    "text_categories",
    ("text_id", "texts"),
    ("category_id", "categories"),
  ),
  ("album_texts", ("album_id", "albums"), ("text_id", "texts")),
];

#[async_trait::async_trait]
impl MigrationTrait for Migration {
  async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
    manager
      .create_table(
        Table::create()
          .table("texts")
          .if_not_exists()
          .col(pk_auto("id"))
          .col(string_len_uniq("internal_id", 32))
          // 0 essay, 1 page (old `page_type`)
          .col(small_integer("kind").default(0))
          .col(string_null("title"))
          .col(string_null("slug"))
          .col(text_null("content"))
          .col(string_null("excerpt"))
          // draft being edited (distinct from the published version)
          .col(string_null("draft_title"))
          .col(text_null("draft"))
          .col(boolean("published").default(false))
          .col(integer_null("featured_image_id"))
          .col(string_null("custom_featured_image"))
          .col(boolean("featured").default(false))
          .col(timestamp_with_time_zone_null("featured_at"))
          .col(integer_null("featured_order"))
          .col(timestamp_with_time_zone_null("published_at"))
          .col(timestamp_with_time_zone_default_now("created_at"))
          .col(timestamp_with_time_zone_default_now("modified_at"))
          .foreign_key(
            ForeignKey::create()
              .name("fk_texts_featured_image")
              .from("texts", "featured_image_id")
              .to("photos", "id")
              .on_delete(ForeignKeyAction::SetNull),
          )
          .to_owned(),
      )
      .await?;
    manager
      .create_index(
        Index::create()
          .name("idx_texts_slug")
          .table("texts")
          .col("slug")
          .unique()
          .to_owned(),
      )
      .await?;
    manager
      .create_index(
        Index::create()
          .name("idx_texts_listing")
          .table("texts")
          .col("kind")
          .col("published")
          .col("published_at")
          .to_owned(),
      )
      .await?;
    for (table, left, right) in JOINS {
      manager.create_table(join_table(table, left, right)).await?;
      manager
        .create_index(join_reverse_index(table, right.0))
        .await?;
    }
    Ok(())
  }

  async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
    for (table, _, _) in JOINS {
      manager
        .drop_table(Table::drop().table(table).to_owned())
        .await?;
    }
    manager
      .drop_table(Table::drop().table("texts").to_owned())
      .await
  }
}

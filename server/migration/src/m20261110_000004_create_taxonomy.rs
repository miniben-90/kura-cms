use sea_orm_migration::{prelude::*, schema::*};

use crate::helpers::{JoinSpec, join_reverse_index, join_table};

#[derive(DeriveMigrationName)]
pub struct Migration;

const JOINS: [JoinSpec; 4] = [
  ("photo_tags", ("photo_id", "photos"), ("tag_id", "tags")),
  ("album_tags", ("album_id", "albums"), ("tag_id", "tags")),
  (
    "photo_categories",
    ("photo_id", "photos"),
    ("category_id", "categories"),
  ),
  (
    "album_categories",
    ("album_id", "albums"),
    ("category_id", "categories"),
  ),
];

#[async_trait::async_trait]
impl MigrationTrait for Migration {
  async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
    manager
      .create_table(
        Table::create()
          .table("tags")
          .if_not_exists()
          .col(pk_auto("id"))
          .col(string_uniq("name"))
          .col(timestamp_with_time_zone_default_now("created_at"))
          .col(timestamp_with_time_zone_default_now("modified_at"))
          .to_owned(),
      )
      .await?;
    manager
      .create_table(
        Table::create()
          .table("categories")
          .if_not_exists()
          .col(pk_auto("id"))
          .col(string("title"))
          .col(string_uniq("slug"))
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
      .drop_table(Table::drop().table("categories").to_owned())
      .await?;
    manager
      .drop_table(Table::drop().table("tags").to_owned())
      .await
  }
}

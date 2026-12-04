use sea_orm_migration::{prelude::*, schema::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
  async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
    manager
      .create_table(
        Table::create()
          .table("albums")
          .if_not_exists()
          .col(pk_auto("id"))
          .col(string_len_uniq("internal_id", 32))
          // adjacency list tree (replaces left_id/right_id/level)
          .col(integer_null("parent_id"))
          .col(integer("position").default(0))
          .col(string_null("title"))
          .col(string_null("slug"))
          .col(string_null("summary"))
          .col(text_null("description"))
          // photo sort criterion ('manual', 'captured_on DESC'…)
          .col(string("sort").default("manual"))
          // 0 public, 1 unlisted, 2 private
          .col(small_integer("visibility").default(0))
          // 0 standard, 1 smart (postponed after the MVP), 2 set
          .col(small_integer("album_type").default(0))
          .col(boolean("featured").default(false))
          .col(timestamp_with_time_zone_null("featured_at"))
          .col(integer_null("featured_order"))
          .col(timestamp_with_time_zone_null("published_at"))
          .col(timestamp_with_time_zone_default_now("created_at"))
          .col(timestamp_with_time_zone_default_now("modified_at"))
          .col(timestamp_with_time_zone_null("deleted_at"))
          .foreign_key(
            ForeignKey::create()
              .name("fk_albums_parent")
              .from("albums", "parent_id")
              .to("albums", "id")
              .on_delete(ForeignKeyAction::Restrict),
          )
          .to_owned(),
      )
      .await?;
    manager
      .create_index(
        Index::create()
          .name("idx_albums_slug")
          .table("albums")
          .col("slug")
          .unique()
          .to_owned(),
      )
      .await?;
    manager
      .create_index(
        Index::create()
          .name("idx_albums_parent")
          .table("albums")
          .col("parent_id")
          .col("position")
          .to_owned(),
      )
      .await?;

    // Photos of an album, with their manual order.
    manager
      .create_table(
        Table::create()
          .table("album_photos")
          .if_not_exists()
          .col(integer("album_id"))
          .col(integer("photo_id"))
          .col(integer("position").default(0))
          .primary_key(Index::create().col("album_id").col("photo_id"))
          .foreign_key(
            ForeignKey::create()
              .name("fk_album_photos_album")
              .from("album_photos", "album_id")
              .to("albums", "id")
              .on_delete(ForeignKeyAction::Cascade),
          )
          .foreign_key(
            ForeignKey::create()
              .name("fk_album_photos_photo")
              .from("album_photos", "photo_id")
              .to("photos", "id")
              .on_delete(ForeignKeyAction::Cascade),
          )
          .to_owned(),
      )
      .await?;
    manager
      .create_index(
        Index::create()
          .name("idx_album_photos_photo")
          .table("album_photos")
          .col("photo_id")
          .to_owned(),
      )
      .await?;

    // Covers of an album (several possible).
    manager
      .create_table(
        Table::create()
          .table("album_covers")
          .if_not_exists()
          .col(integer("album_id"))
          .col(integer("photo_id"))
          .primary_key(Index::create().col("album_id").col("photo_id"))
          .foreign_key(
            ForeignKey::create()
              .name("fk_album_covers_album")
              .from("album_covers", "album_id")
              .to("albums", "id")
              .on_delete(ForeignKeyAction::Cascade),
          )
          .foreign_key(
            ForeignKey::create()
              .name("fk_album_covers_photo")
              .from("album_covers", "photo_id")
              .to("photos", "id")
              .on_delete(ForeignKeyAction::Cascade),
          )
          .to_owned(),
      )
      .await
  }

  async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
    for t in ["album_covers", "album_photos", "albums"] {
      manager
        .drop_table(Table::drop().table(t).to_owned())
        .await?;
    }
    Ok(())
  }
}

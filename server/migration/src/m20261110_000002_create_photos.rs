use sea_orm_migration::{prelude::*, schema::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
  async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
    manager
      .create_table(
        Table::create()
          .table("photos")
          .if_not_exists()
          .col(pk_auto("id"))
          .col(string_len_uniq("internal_id", 32))
          .col(string_null("title"))
          .col(string_null("slug"))
          .col(string("filename"))
          .col(text_null("caption"))
          // 0 public, 1 unlisted, 2 private
          .col(small_integer("visibility").default(0))
          // index into none, original, huge, xlarge, large, medium_large, medium
          .col(small_integer("max_download").default(0))
          // 'all' (all rights reserved) or 'x,y' Creative Commons style
          .col(string_len("license", 3).default("all"))
          // 0 image, 1 video/other, 2 audio (only images are handled in the MVP)
          .col(small_integer("file_type").default(0))
          .col(boolean("featured").default(false))
          .col(timestamp_with_time_zone_null("featured_at"))
          .col(integer_null("featured_order"))
          .col(boolean("favorite").default(false))
          .col(timestamp_with_time_zone_null("favorited_at"))
          .col(integer_null("favorite_order"))
          .col(timestamp_with_time_zone_default_now("uploaded_at"))
          .col(timestamp_with_time_zone_null("captured_at"))
          .col(timestamp_with_time_zone_null("published_at"))
          .col(timestamp_with_time_zone_default_now("modified_at"))
          .col(timestamp_with_time_zone_null("file_modified_at"))
          // soft delete (old `deleted` flag)
          .col(timestamp_with_time_zone_null("deleted_at"))
          // JSON {"x":50,"y":50} (percentages), as stored by Koken
          .col(string_null("focal_point"))
          .col(big_integer("filesize").default(0))
          .col(integer_null("width"))
          .col(integer_null("height"))
          .col(boolean("has_exif").default(false))
          .col(boolean("has_iptc").default(false))
          .to_owned(),
      )
      .await?;
    manager
      .create_index(
        Index::create()
          .name("idx_photos_slug")
          .table("photos")
          .col("slug")
          .unique()
          .to_owned(),
      )
      .await?;
    manager
      .create_index(
        Index::create()
          .name("idx_photos_listing")
          .table("photos")
          .col("visibility")
          .col("deleted_at")
          .col("captured_at")
          .to_owned(),
      )
      .await?;
    manager
      .create_index(
        Index::create()
          .name("idx_photos_published_at")
          .table("photos")
          .col("published_at")
          .to_owned(),
      )
      .await
  }

  async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
    manager
      .drop_table(Table::drop().table("photos").to_owned())
      .await
  }
}

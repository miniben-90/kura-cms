pub use sea_orm_migration::prelude::*;

mod helpers;
mod m20261110_000001_create_users;
mod m20261110_000002_create_photos;
mod m20261110_000003_create_albums;
mod m20261110_000004_create_taxonomy;
mod m20261110_000005_create_texts;
mod m20261110_000006_create_settings;
mod m20261110_000007_create_auth;
mod m20261110_000008_create_redirects;
mod m20261114_000009_texts_blocks;
mod m20261120_000010_i18n;
mod m20261125_000011_photo_captured_offset;
mod m20261201_000012_theme_settings_translations;
mod m20261202_000013_category_translations;

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
  fn migrations() -> Vec<Box<dyn MigrationTrait>> {
    vec![
      Box::new(m20261110_000001_create_users::Migration),
      Box::new(m20261110_000002_create_photos::Migration),
      Box::new(m20261110_000003_create_albums::Migration),
      Box::new(m20261110_000004_create_taxonomy::Migration),
      Box::new(m20261110_000005_create_texts::Migration),
      Box::new(m20261110_000006_create_settings::Migration),
      Box::new(m20261110_000007_create_auth::Migration),
      Box::new(m20261110_000008_create_redirects::Migration),
      Box::new(m20261114_000009_texts_blocks::Migration),
      Box::new(m20261120_000010_i18n::Migration),
      Box::new(m20261125_000011_photo_captured_offset::Migration),
      Box::new(m20261201_000012_theme_settings_translations::Migration),
      Box::new(m20261202_000013_category_translations::Migration),
    ]
  }
}

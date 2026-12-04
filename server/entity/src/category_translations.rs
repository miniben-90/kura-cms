//! SeaORM entity, written by hand from the migration `m20261202_000013_category_translations`.
//! Per-language title of a category (see `docs/I18N.md`); `categories.title` holds the default language.

use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "category_translations")]
pub struct Model {
  #[sea_orm(primary_key, auto_increment = false)]
  pub category_id: i32,
  #[sea_orm(primary_key, auto_increment = false)]
  pub locale: String,
  pub title: Option<String>,
  pub modified_at: DateTimeWithTimeZone,
  #[sea_orm(
    belongs_to,
    from = "category_id",
    to = "id",
    on_update = "NoAction",
    on_delete = "Cascade"
  )]
  pub categories: BelongsTo<super::categories::Entity>,
}

impl ActiveModelBehavior for ActiveModel {}

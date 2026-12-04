//! SeaORM entity, written by hand from the migration `m20261120_000010_i18n`.
//! Per-language override of the base columns of `photos` (see `docs/I18N.md`).

use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "photo_translations")]
pub struct Model {
  #[sea_orm(primary_key, auto_increment = false)]
  pub photo_id: i32,
  #[sea_orm(primary_key, auto_increment = false)]
  pub locale: String,
  pub title: Option<String>,
  #[sea_orm(column_type = "Text", nullable)]
  pub caption: Option<String>,
  pub modified_at: DateTimeWithTimeZone,
  #[sea_orm(
    belongs_to,
    from = "photo_id",
    to = "id",
    on_update = "NoAction",
    on_delete = "Cascade"
  )]
  pub photos: BelongsTo<super::photos::Entity>,
}

impl ActiveModelBehavior for ActiveModel {}

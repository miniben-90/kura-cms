//! SeaORM entity, written by hand from the migration `m20261120_000010_i18n`.
//! Per-language override of the base columns of `albums` (see `docs/I18N.md`).

use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "album_translations")]
pub struct Model {
  #[sea_orm(primary_key, auto_increment = false)]
  pub album_id: i32,
  #[sea_orm(primary_key, auto_increment = false)]
  pub locale: String,
  pub title: Option<String>,
  pub summary: Option<String>,
  #[sea_orm(column_type = "Text", nullable)]
  pub description: Option<String>,
  pub modified_at: DateTimeWithTimeZone,
  #[sea_orm(
    belongs_to,
    from = "album_id",
    to = "id",
    on_update = "NoAction",
    on_delete = "Cascade"
  )]
  pub albums: BelongsTo<super::albums::Entity>,
}

impl ActiveModelBehavior for ActiveModel {}

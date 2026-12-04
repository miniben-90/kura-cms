//! SeaORM entity, written by hand (see the `create_redirects` migration).

use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "redirects")]
pub struct Model {
  #[sea_orm(primary_key)]
  #[serde(skip_deserializing)]
  pub id: i32,
  /// Old path, without a trailing slash (except the root).
  #[sea_orm(unique)]
  pub from_path: String,
  /// New path, or absolute URL.
  pub to_path: String,
  pub status: i16,
  /// `slug_change`, `import` or `manual`.
  pub source: String,
  pub hits: i32,
  pub created_at: DateTimeWithTimeZone,
  pub last_hit_at: Option<DateTimeWithTimeZone>,
}

impl ActiveModelBehavior for ActiveModel {}

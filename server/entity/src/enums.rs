//! Enumerations stored as `smallint`, with Koken's numeric values (see `docs/DATA_MODEL.md`).

use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Visibility of a photo or an album.
#[derive(
  Clone,
  Copy,
  Debug,
  PartialEq,
  Eq,
  EnumIter,
  DeriveActiveEnum,
  Serialize,
  Deserialize,
  Default,
  utoipa::ToSchema,
)]
#[sea_orm(rs_type = "i16", db_type = "SmallInteger")]
#[serde(rename_all = "snake_case")]
pub enum Visibility {
  #[default]
  #[sea_orm(num_value = 0)]
  Public,
  /// Reachable through its link, absent from lists.
  #[sea_orm(num_value = 1)]
  Unlisted,
  #[sea_orm(num_value = 2)]
  Private,
}

/// File type of a photo (only images are handled in the MVP).
#[derive(
  Clone,
  Copy,
  Debug,
  PartialEq,
  Eq,
  EnumIter,
  DeriveActiveEnum,
  Serialize,
  Deserialize,
  Default,
  utoipa::ToSchema,
)]
#[sea_orm(rs_type = "i16", db_type = "SmallInteger")]
#[serde(rename_all = "snake_case")]
pub enum FileType {
  #[default]
  #[sea_orm(num_value = 0)]
  Image,
  #[sea_orm(num_value = 1)]
  Video,
  #[sea_orm(num_value = 2)]
  Audio,
}

/// Largest size visitors may download.
#[derive(
  Clone,
  Copy,
  Debug,
  PartialEq,
  Eq,
  EnumIter,
  DeriveActiveEnum,
  Serialize,
  Deserialize,
  Default,
  utoipa::ToSchema,
)]
#[sea_orm(rs_type = "i16", db_type = "SmallInteger")]
#[serde(rename_all = "snake_case")]
pub enum MaxDownload {
  /// Download forbidden.
  #[default]
  #[sea_orm(num_value = 0)]
  None,
  #[sea_orm(num_value = 1)]
  Original,
  #[sea_orm(num_value = 2)]
  Huge,
  #[sea_orm(num_value = 3)]
  Xlarge,
  #[sea_orm(num_value = 4)]
  Large,
  #[sea_orm(num_value = 5)]
  MediumLarge,
  #[sea_orm(num_value = 6)]
  Medium,
}

/// Album type.
#[derive(
  Clone,
  Copy,
  Debug,
  PartialEq,
  Eq,
  EnumIter,
  DeriveActiveEnum,
  Serialize,
  Deserialize,
  Default,
  utoipa::ToSchema,
)]
#[sea_orm(rs_type = "i16", db_type = "SmallInteger")]
#[serde(rename_all = "snake_case")]
pub enum AlbumType {
  #[default]
  #[sea_orm(num_value = 0)]
  Standard,
  /// Smart album filtered by criteria (postponed after the MVP).
  #[sea_orm(num_value = 1)]
  Smart,
  /// Groups other albums.
  #[sea_orm(num_value = 2)]
  Set,
}

/// Kind of a text.
#[derive(
  Clone,
  Copy,
  Debug,
  PartialEq,
  Eq,
  EnumIter,
  DeriveActiveEnum,
  Serialize,
  Deserialize,
  Default,
  utoipa::ToSchema,
)]
#[sea_orm(rs_type = "i16", db_type = "SmallInteger")]
#[serde(rename_all = "snake_case")]
pub enum TextKind {
  #[default]
  #[sea_orm(num_value = 0)]
  Essay,
  #[sea_orm(num_value = 1)]
  Page,
}

/// Scope of an API token.
#[derive(
  Clone,
  Copy,
  Debug,
  PartialEq,
  Eq,
  EnumIter,
  DeriveActiveEnum,
  Serialize,
  Deserialize,
  Default,
  utoipa::ToSchema,
)]
#[sea_orm(rs_type = "i16", db_type = "SmallInteger")]
#[serde(rename_all = "snake_case")]
pub enum TokenScope {
  /// Read only (including non-public content).
  #[default]
  #[sea_orm(num_value = 0)]
  Read,
  /// Read and write.
  #[sea_orm(num_value = 1)]
  Write,
}

//! Default values of new content, editable in the settings (`import.*`).
//!
//! Everything is **private by default**: nothing becomes public unless the user chose it.

use entity::{
  enums::{MaxDownload, Visibility},
  settings,
};
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter};

/// Allowed licenses: `all` (all rights reserved) or `x,y` (Creative Commons).
pub fn is_valid_license(value: &str) -> bool {
  matches!(value, "all" | "y,y" | "y,s" | "y,n" | "n,y" | "n,s" | "n,n")
}

/// Creative Commons 4.0 license of a license code (`x,y`: commercial use y/n, modifications y/s/n), with its official
/// page. `None` for `all` (all rights reserved) and unknown values.
pub fn creative_commons(value: &str) -> Option<(&'static str, &'static str)> {
  Some(match value {
    "y,y" => ("CC BY 4.0", "https://creativecommons.org/licenses/by/4.0/"),
    "y,s" => (
      "CC BY-SA 4.0",
      "https://creativecommons.org/licenses/by-sa/4.0/",
    ),
    "y,n" => (
      "CC BY-ND 4.0",
      "https://creativecommons.org/licenses/by-nd/4.0/",
    ),
    "n,y" => (
      "CC BY-NC 4.0",
      "https://creativecommons.org/licenses/by-nc/4.0/",
    ),
    "n,s" => (
      "CC BY-NC-SA 4.0",
      "https://creativecommons.org/licenses/by-nc-sa/4.0/",
    ),
    "n,n" => (
      "CC BY-NC-ND 4.0",
      "https://creativecommons.org/licenses/by-nc-nd/4.0/",
    ),
    _ => return None,
  })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportDefaults {
  /// Visibility of imported photos (if the request does not specify one).
  pub visibility: Visibility,
  /// Visibility of created albums and sets (if the request does not specify one).
  pub collection_visibility: Visibility,
  pub license: String,
  pub max_download: MaxDownload,
  /// The publication date uses the capture date (when there is one) instead of the upload date.
  pub published_from_capture: bool,
}

impl Default for ImportDefaults {
  fn default() -> Self {
    Self {
      visibility: Visibility::Private,
      collection_visibility: Visibility::Private,
      license: "all".into(),
      max_download: MaxDownload::None,
      published_from_capture: false,
    }
  }
}

impl ImportDefaults {
  /// Reads the settings; a missing or invalid value falls back to the default (never an error on import).
  pub async fn load<C: ConnectionTrait>(db: &C) -> Self {
    let rows = settings::Entity::find()
      .filter(settings::Column::Key.starts_with("import."))
      .all(db)
      .await
      .unwrap_or_default();
    let get = |key: &str| rows.iter().find(|r| r.key == key).map(|r| r.value.clone());
    fn parse<T: serde::de::DeserializeOwned>(v: Option<serde_json::Value>) -> Option<T> {
      v.and_then(|v| serde_json::from_value(v).ok())
    }
    let fallback = Self::default();
    Self {
      visibility: parse(get("import.visibility")).unwrap_or(fallback.visibility),
      collection_visibility: parse(get("import.collection_visibility"))
        .unwrap_or(fallback.collection_visibility),
      license: get("import.license")
        .and_then(|v| v.as_str().map(str::to_owned))
        .filter(|l| is_valid_license(l))
        .unwrap_or(fallback.license),
      max_download: parse(get("import.max_download")).unwrap_or(fallback.max_download),
      published_from_capture: get("import.published_from_capture")
        .and_then(|v| v.as_bool())
        .unwrap_or(false),
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn licenses() {
    for ok in ["all", "y,y", "y,s", "y,n", "n,y", "n,s", "n,n"] {
      assert!(is_valid_license(ok), "{ok}");
    }
    for bad in ["", "ALL", "y", "y,x", "n,n,n", "cc-by"] {
      assert!(!is_valid_license(bad), "{bad}");
    }
  }

  #[test]
  fn the_default_is_private_and_closed() {
    let d = ImportDefaults::default();
    assert_eq!(
      (
        d.visibility,
        d.collection_visibility,
        d.max_download,
        d.published_from_capture
      ),
      (
        Visibility::Private,
        Visibility::Private,
        MaxDownload::None,
        false
      )
    );
    assert_eq!(d.license, "all");
  }
}

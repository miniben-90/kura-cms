//! Request bodies shared by several resources.

use chrono::{DateTime, FixedOffset};
use serde::Deserialize;
use utoipa::ToSchema;

use crate::auth::service::now;

/// Replaces the tags of a content item (created if needed, case ignored).
#[derive(Debug, Deserialize, ToSchema)]
pub struct SetTags {
  pub tags: Vec<String>,
}

/// Replaces the categories of a content item.
#[derive(Debug, Deserialize, ToSchema)]
pub struct SetCategories {
  pub category_ids: Vec<i32>,
}

/// Ordered list of photos (the given order is the stored order).
#[derive(Debug, Deserialize, ToSchema)]
pub struct PhotoIds {
  pub photo_ids: Vec<i32>,
}

/// Moves featured photos or albums in the manual featured order (`featured.rs`).
#[derive(Debug, Deserialize, ToSchema)]
pub struct MoveFeatured {
  /// Featured items to move (at most 500); they keep their relative order.
  pub ids: Vec<i32>,
  /// They are placed just before this featured item; missing or `null`: at the end.
  pub before_id: Option<i32>,
}

/// `featured_at` after a change of `featured`: set to now when the item **becomes** featured, kept while it stays
/// featured (saving it again does not move it), cleared when it is no longer featured. The public order of featured
/// content (home, `/featured`, `?sort=featured`) is `queries::featured_order`. The manual position
/// (`featured_order`) is cleared at the same time by the callers: a newly featured item shows first until moved.
pub fn featured_since(
  was_featured: bool,
  since: Option<DateTime<FixedOffset>>,
  featured: bool,
) -> Option<DateTime<FixedOffset>> {
  match (was_featured, featured) {
    (_, false) => None,
    (true, true) => since.or_else(|| Some(now())),
    (false, true) => Some(now()),
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn featured_since_is_set_kept_and_cleared() {
    let then = DateTime::parse_from_rfc3339("2024-01-01T00:00:00Z").unwrap();
    assert!(featured_since(false, None, true).is_some_and(|t| t > then));
    assert_eq!(featured_since(true, Some(then), true), Some(then), "kept");
    assert!(
      featured_since(true, None, true).is_some(),
      "featured before the column was written: dated now"
    );
    assert_eq!(featured_since(true, Some(then), false), None);
    assert_eq!(featured_since(false, None, false), None);
  }
}

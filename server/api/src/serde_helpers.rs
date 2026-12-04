//! Deserialization helpers for `PATCH` requests.

use serde::{Deserialize, Deserializer};

/// Tells a **missing** field (`None`, left untouched) from a **`null`** field
/// (`Some(None)`, the value is cleared).
pub fn double_option<'de, T, D>(d: D) -> Result<Option<Option<T>>, D::Error>
where
  T: Deserialize<'de>,
  D: Deserializer<'de>,
{
  Option::<T>::deserialize(d).map(Some)
}

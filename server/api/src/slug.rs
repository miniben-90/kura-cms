//! URL slugs: generation, validation, uniqueness.

use sea_orm::{ColumnTrait, Condition, ConnectionTrait, EntityTrait, PaginatorTrait, QueryFilter};

use crate::error::{AppError, AppResult};

const MAX_LEN: usize = 120;

/// "Nébuleuse d'Orion" → `nebuleuse-d-orion`.
pub fn slugify(input: &str) -> String {
  let mut out = String::new();
  let mut last_dash = true;
  for c in input.chars() {
    let folded = fold(c);
    let piece = folded.map_or_else(|| c.to_string(), str::to_owned);
    for ch in piece.chars() {
      if ch.is_ascii_alphanumeric() {
        out.push(ch.to_ascii_lowercase());
        last_dash = false;
      } else if !last_dash {
        out.push('-');
        last_dash = true;
      }
    }
  }
  let trimmed: String = out.trim_end_matches('-').chars().take(MAX_LEN).collect();
  trimmed.trim_end_matches('-').to_string()
}

/// Strips common accents (French and European); `None` if the character goes through unchanged.
fn fold(c: char) -> Option<&'static str> {
  Some(match c {
    'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' => "a",
    'ç' | 'Ç' => "c",
    'è' | 'é' | 'ê' | 'ë' | 'È' | 'É' | 'Ê' | 'Ë' => "e",
    'ì' | 'í' | 'î' | 'ï' | 'Ì' | 'Í' | 'Î' | 'Ï' => "i",
    'ñ' | 'Ñ' => "n",
    'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' => "o",
    'ù' | 'ú' | 'û' | 'ü' | 'Ù' | 'Ú' | 'Û' | 'Ü' => "u",
    'ý' | 'ÿ' | 'Ý' => "y",
    'œ' | 'Œ' => "oe",
    'æ' | 'Æ' => "ae",
    'ß' => "ss",
    _ => return None,
  })
}

/// A slug supplied by the client must already be clean (lowercase letters, digits, hyphens).
pub fn validate(slug: &str) -> AppResult<()> {
  let ok = !slug.is_empty()
    && slug.len() <= MAX_LEN
    && !slug.starts_with('-')
    && !slug.ends_with('-')
    && !slug.contains("--")
    && slug
      .chars()
      .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
  if ok {
    Ok(())
  } else {
    Err(AppError::BadRequest(
      "invalid slug: lowercase letters, digits and hyphens only (e.g. orion-nebula)".into(),
    ))
  }
}

/// Slug of a resource: the given one (validated, 409 if taken) or derived from the title
/// (`-2`, `-3`… suffix on duplicates). `None` if nothing usable.
pub async fn resolve<E, C>(
  db: &C,
  slug_col: E::Column,
  id_col: E::Column,
  explicit: Option<&str>,
  title: Option<&str>,
  own_id: Option<i32>,
) -> AppResult<Option<String>>
where
  E: EntityTrait,
  C: ConnectionTrait,
  E::Column: ColumnTrait,
  E::Model: Send + Sync,
{
  resolve_in::<E, C>(
    db,
    slug_col,
    id_col,
    Condition::all(),
    explicit,
    title,
    own_id,
  )
  .await
}

/// Same as [`resolve`], uniqueness being checked only among the rows matching `scope`
/// (texts: slugs are unique per language).
pub async fn resolve_in<E, C>(
  db: &C,
  slug_col: E::Column,
  id_col: E::Column,
  scope: Condition,
  explicit: Option<&str>,
  title: Option<&str>,
  own_id: Option<i32>,
) -> AppResult<Option<String>>
where
  E: EntityTrait,
  C: ConnectionTrait,
  E::Column: ColumnTrait,
  E::Model: Send + Sync,
{
  let taken = |candidate: String| {
    let scope = scope.clone();
    async move {
      let mut q = E::find().filter(scope).filter(slug_col.eq(candidate));
      if let Some(id) = own_id {
        q = q.filter(id_col.ne(id));
      }
      q.count(db).await.map(|n| n > 0)
    }
  };
  if let Some(slug) = explicit {
    validate(slug)?;
    if taken(slug.to_owned()).await? {
      return Err(AppError::Conflict(format!(
        "the slug \"{slug}\" is already in use"
      )));
    }
    return Ok(Some(slug.to_owned()));
  }
  let base = slugify(title.unwrap_or_default());
  if base.is_empty() {
    return Ok(None);
  }
  let mut candidate = base.clone();
  let mut n = 2;
  while taken(candidate.clone()).await? {
    candidate = format!("{base}-{n}");
    n += 1;
  }
  Ok(Some(candidate))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn slugify_handles_accents_and_punctuation() {
    assert_eq!(slugify("Nébuleuse d'Orion"), "nebuleuse-d-orion");
    assert_eq!(slugify("  Cœur & Âme !! "), "coeur-ame");
    assert_eq!(slugify("2024 — Été"), "2024-ete");
    assert_eq!(slugify("???"), "");
  }

  #[test]
  fn validate_rejects_bad_slugs() {
    for ok in ["a", "nebuleuse-orion", "m31", "2024"] {
      assert!(validate(ok).is_ok(), "{ok}");
    }
    for bad in ["", "-a", "a-", "a--b", "A", "é", "a b", "a/b"] {
      assert!(validate(bad).is_err(), "{bad}");
    }
  }
}

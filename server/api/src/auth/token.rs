//! Opaque tokens (sessions and API): 256 random bits, stored as a SHA-256 hash.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};

/// Generates `(plain token, hash to store)`. The plain token is shown only once.
pub fn generate(prefix: &str) -> anyhow::Result<(String, String)> {
  let mut bytes = [0u8; 32];
  getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("randomness unavailable: {e}"))?;
  let token = format!("{prefix}{}", URL_SAFE_NO_PAD.encode(bytes));
  let hash = hash(&token);
  Ok((token, hash))
}

/// Hexadecimal hash (64 characters) of a token.
pub fn hash(token: &str) -> String {
  Sha256::digest(token.as_bytes())
    .iter()
    .map(|b| format!("{b:02x}"))
    .collect()
}

/// Internal identifier of 32 hexadecimal characters (same shape as Koken's).
pub fn internal_id() -> anyhow::Result<String> {
  let mut bytes = [0u8; 16];
  getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("randomness unavailable: {e}"))?;
  Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn tokens_are_unique_and_hash_matches() {
    let (a, ha) = generate("pcs_").unwrap();
    let (b, _) = generate("pcs_").unwrap();
    assert_ne!(a, b);
    assert!(a.starts_with("pcs_"));
    assert_eq!(hash(&a), ha);
    assert_eq!(ha.len(), 64);
    assert_eq!(internal_id().unwrap().len(), 32);
  }
}

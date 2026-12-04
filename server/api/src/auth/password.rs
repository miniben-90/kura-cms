//! Password hashing and verification: argon2id only. Any other stored format is refused
//! (`cargo run -- set-password --email <email>` gives the account a new password).

use std::sync::{LazyLock, OnceLock};

use argon2::{
  Argon2,
  password_hash::{
    PasswordHasher, PasswordVerifier,
    phc::{PasswordHash, SaltString},
  },
};
use tokio::sync::Semaphore;

/// Minimum length of a new password.
pub const MIN_PASSWORD_LEN: usize = 10;

/// Result of a password check.
#[derive(Debug, PartialEq, Eq)]
pub enum Verification {
  Invalid,
  Valid,
}

/// Hashes a password with argon2id (library default parameters).
pub fn hash_password(password: &str) -> anyhow::Result<String> {
  let salt = SaltString::generate();
  let salt = salt.as_bytes();
  let hash = Argon2::default()
    .hash_password_with_salt(password.as_bytes(), salt)
    .map_err(|e| anyhow::anyhow!("argon2 hashing failed: {e}"))?;
  Ok(hash.to_string())
}

/// Checks `password` against a stored argon2 hash.
pub fn verify_password(password: &str, stored: &str) -> Verification {
  if !stored.starts_with("$argon2") {
    return Verification::Invalid;
  }
  let Ok(parsed) = PasswordHash::new(stored) else {
    return Verification::Invalid;
  };
  match Argon2::default().verify_password(password.as_bytes(), &parsed) {
    Ok(()) => Verification::Valid,
    Err(_) => Verification::Invalid,
  }
}

/// Performs a useless argon2 computation so that an unknown e-mail takes as long
/// as a known one (avoids revealing which accounts exist).
pub fn verify_dummy(password: &str) {
  static DUMMY: OnceLock<String> = OnceLock::new();
  let hash = DUMMY.get_or_init(|| hash_password("dummy-password").unwrap_or_default());
  let _ = verify_password(password, hash);
}

/// Concurrent argon2 computations. Each one takes ~19 MiB and a core: without a bound, a burst of parallel
/// login requests (each holding a throttle reservation until settled) would fill the blocking pool (512 threads)
/// and the memory. Extra requests wait their turn.
static HASHING: LazyLock<Semaphore> = LazyLock::new(|| {
  Semaphore::new(std::thread::available_parallelism().map_or(2, |n| n.get().clamp(2, 16)))
});

/// Runs a password computation outside the async runtime, under the [`HASHING`] bound.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> anyhow::Result<T> {
  let _permit = HASHING.acquire().await?;
  Ok(tokio::task::spawn_blocking(f).await?)
}

/// Async variant of [`hash_password`] (run outside the async runtime).
pub async fn hash_password_async(password: String) -> anyhow::Result<String> {
  blocking(move || hash_password(&password)).await?
}

/// Async variant of [`verify_password`].
pub async fn verify_password_async(password: String, stored: String) -> Verification {
  blocking(move || verify_password(&password, &stored))
    .await
    .unwrap_or(Verification::Invalid)
}

/// Async variant of [`verify_dummy`].
pub async fn verify_dummy_async(password: String) {
  let _ = blocking(move || verify_dummy(&password)).await;
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn argon2_round_trip() {
    let h = hash_password("a strong password").unwrap();
    assert!(h.starts_with("$argon2id$"));
    assert_eq!(
      verify_password("a strong password", &h),
      Verification::Valid
    );
    assert_eq!(verify_password("something else", &h), Verification::Invalid);
  }

  #[test]
  fn hashes_are_salted() {
    assert_ne!(
      hash_password("x-x-x-x-x-x").unwrap(),
      hash_password("x-x-x-x-x-x").unwrap()
    );
  }

  #[test]
  fn unsupported_or_garbage_hashes_are_rejected() {
    for hash in [
      "",
      "!seed",
      // Formats of other software (bcrypt, phpass): refused, even with the right password below.
      "$2a$08$VAJG/2kyNejJ7foWqODwvO7szgvG9jNXkNT4v53FdW0xHBj7W1IBu",
      "$P$6lX86oKn8uf6a64SRcGOYktFLc.dj5.",
      "$_J9..abcdefghijklmnop",
      "$P$short",
      "$argon2id$broken",
      "plain",
    ] {
      assert_eq!(verify_password("x", hash), Verification::Invalid, "{hash}");
      assert_eq!(
        verify_password("correct horse", hash),
        Verification::Invalid,
        "{hash}"
      );
    }
  }
}

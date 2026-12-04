//! File storage: originals and derivatives.
//!
//! The [`Storage`] trait will allow adding object storage (S3…) later; only the local disk
//! is implemented. Layout on disk:
//!
//! ```text
//! STORAGE_DIR/originals/aa/bb/<internal_id>/<file-name>
//! STORAGE_DIR/cache/images/aa/bb/<internal_id>/<variant>.jpg
//! STORAGE_DIR/tmp/                              uploads in progress
//! ```

use std::{
  io,
  path::{Path, PathBuf},
};

use async_trait::async_trait;

#[async_trait]
pub trait Storage: Send + Sync {
  /// Moves `source` (temporary file) to the final location of the original.
  async fn save_original(&self, internal_id: &str, filename: &str, source: &Path)
  -> io::Result<()>;
  /// **Local** path of the original (a remote storage would download it first). `NotFound` if missing.
  async fn original_path(&self, internal_id: &str, filename: &str) -> io::Result<PathBuf>;
  /// Path of a derivative already in the cache, if it exists.
  async fn derivative_path(&self, internal_id: &str, name: &str) -> io::Result<Option<PathBuf>>;
  /// Stores a derivative atomically (a half-written file is never served).
  async fn save_derivative(
    &self,
    internal_id: &str,
    name: &str,
    bytes: &[u8],
  ) -> io::Result<PathBuf>;
  /// Deletes all derivatives of a photo (e.g. after a focal point change).
  async fn purge_derivatives(&self, internal_id: &str) -> io::Result<()>;
  /// Deletes the original and the derivatives.
  async fn delete_photo(&self, internal_id: &str) -> io::Result<()>;
  /// Size of the derivative cache: `(files, bytes)`.
  async fn derivatives_stats(&self) -> io::Result<(u64, u64)>;
  /// Empties the **whole** derivative cache (originals are not touched); returns what was deleted.
  /// Images are regenerated on demand.
  async fn purge_all_derivatives(&self) -> io::Result<(u64, u64)>;
  /// Folder of uploads in progress.
  fn temp_dir(&self) -> PathBuf;
}

pub struct LocalStorage {
  root: PathBuf,
}

fn invalid(msg: &str) -> io::Error {
  io::Error::new(io::ErrorKind::InvalidInput, msg.to_owned())
}

/// Id: lowercase letters and digits, at least 4 characters (no directory traversal possible).
fn check_id(id: &str) -> io::Result<(&str, &str)> {
  if id.len() < 4
    || id.len() > 64
    || !id
      .bytes()
      .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
  {
    return Err(invalid("invalid internal id"));
  }
  Ok((&id[0..2], &id[2..4]))
}

/// Plain file name: no separator, no leading dot, no control character.
fn check_name(name: &str) -> io::Result<&str> {
  if name.is_empty()
    || name.len() > 255
    || name.starts_with('.')
    || name
      .chars()
      .any(|c| c == '/' || c == '\\' || c.is_control())
  {
    return Err(invalid("invalid file name"));
  }
  Ok(name)
}

impl LocalStorage {
  pub fn new(root: impl Into<PathBuf>) -> Self {
    Self { root: root.into() }
  }

  fn original_dir(&self, id: &str) -> io::Result<PathBuf> {
    let (a, b) = check_id(id)?;
    Ok(self.root.join("originals").join(a).join(b).join(id))
  }

  fn cache_dir(&self, id: &str) -> io::Result<PathBuf> {
    let (a, b) = check_id(id)?;
    Ok(
      self
        .root
        .join("cache")
        .join("images")
        .join(a)
        .join(b)
        .join(id),
    )
  }
}

async fn remove_dir(path: &Path) -> io::Result<()> {
  match tokio::fs::remove_dir_all(path).await {
    Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
    _ => Ok(()),
  }
}

#[async_trait]
impl Storage for LocalStorage {
  async fn save_original(
    &self,
    internal_id: &str,
    filename: &str,
    source: &Path,
  ) -> io::Result<()> {
    let dir = self.original_dir(internal_id)?;
    let dest = dir.join(check_name(filename)?);
    tokio::fs::create_dir_all(&dir).await?;
    if tokio::fs::rename(source, &dest).await.is_err() {
      // Other file system: copy then delete.
      tokio::fs::copy(source, &dest).await?;
      tokio::fs::remove_file(source).await?;
    }
    Ok(())
  }

  async fn original_path(&self, internal_id: &str, filename: &str) -> io::Result<PathBuf> {
    let path = self.original_dir(internal_id)?.join(check_name(filename)?);
    tokio::fs::metadata(&path).await?;
    Ok(path)
  }

  async fn derivative_path(&self, internal_id: &str, name: &str) -> io::Result<Option<PathBuf>> {
    let path = self.cache_dir(internal_id)?.join(check_name(name)?);
    match tokio::fs::metadata(&path).await {
      Ok(m) if m.is_file() => Ok(Some(path)),
      Ok(_) => Ok(None),
      Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
      Err(e) => Err(e),
    }
  }

  async fn save_derivative(
    &self,
    internal_id: &str,
    name: &str,
    bytes: &[u8],
  ) -> io::Result<PathBuf> {
    let dir = self.cache_dir(internal_id)?;
    let dest = dir.join(check_name(name)?);
    tokio::fs::create_dir_all(&dir).await?;
    let mut suffix = [0u8; 6];
    getrandom::fill(&mut suffix).map_err(|e| io::Error::other(e.to_string()))?;
    let tmp = dir.join(format!(
      ".tmp-{}",
      suffix
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>()
    ));
    tokio::fs::write(&tmp, bytes).await?;
    tokio::fs::rename(&tmp, &dest).await?;
    Ok(dest)
  }

  async fn purge_derivatives(&self, internal_id: &str) -> io::Result<()> {
    remove_dir(&self.cache_dir(internal_id)?).await
  }

  async fn delete_photo(&self, internal_id: &str) -> io::Result<()> {
    remove_dir(&self.original_dir(internal_id)?).await?;
    remove_dir(&self.cache_dir(internal_id)?).await
  }

  async fn derivatives_stats(&self) -> io::Result<(u64, u64)> {
    let dir = self.root.join("cache").join("images");
    tokio::task::spawn_blocking(move || {
      fn walk(dir: &Path) -> (u64, u64) {
        let Ok(entries) = std::fs::read_dir(dir) else {
          return (0, 0);
        };
        entries.flatten().fold((0, 0), |(files, bytes), e| {
          let path = e.path();
          if path.is_dir() {
            let (f, b) = walk(&path);
            (files + f, bytes + b)
          } else {
            (files + 1, bytes + e.metadata().map_or(0, |m| m.len()))
          }
        })
      }
      walk(&dir)
    })
    .await
    .map_err(io::Error::other)
  }

  async fn purge_all_derivatives(&self) -> io::Result<(u64, u64)> {
    let stats = self.derivatives_stats().await?;
    remove_dir(&self.root.join("cache").join("images")).await?;
    Ok(stats)
  }

  fn temp_dir(&self) -> PathBuf {
    self.root.join("tmp")
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[tokio::test]
  async fn stores_originals_and_derivatives_in_sharded_folders() {
    let dir = tempfile::tempdir().unwrap();
    let s = LocalStorage::new(dir.path());
    let id = "ab12cd34ef56";

    std::fs::create_dir_all(s.temp_dir()).unwrap();
    let tmp = s.temp_dir().join("upload-1");
    std::fs::write(&tmp, b"original").unwrap();
    s.save_original(id, "orion.jpg", &tmp).await.unwrap();
    assert!(!tmp.exists(), "the temporary file is moved");
    let path = s.original_path(id, "orion.jpg").await.unwrap();
    assert!(
      path.ends_with("originals/ab/12/ab12cd34ef56/orion.jpg"),
      "{path:?}"
    );
    assert_eq!(std::fs::read(path).unwrap(), b"original");

    assert!(s.derivative_path(id, "medium.jpg").await.unwrap().is_none());
    let d = s.save_derivative(id, "medium.jpg", b"jpeg").await.unwrap();
    assert!(d.ends_with("cache/images/ab/12/ab12cd34ef56/medium.jpg"));
    assert_eq!(s.derivative_path(id, "medium.jpg").await.unwrap(), Some(d));
    // No temporary file is left behind.
    let leftovers: Vec<_> = std::fs::read_dir(s.cache_dir(id).unwrap())
      .unwrap()
      .filter_map(|e| e.ok())
      .filter(|e| e.file_name().to_string_lossy().starts_with(".tmp"))
      .collect();
    assert!(leftovers.is_empty());

    s.purge_derivatives(id).await.unwrap();
    assert!(s.derivative_path(id, "medium.jpg").await.unwrap().is_none());
    assert!(
      s.original_path(id, "orion.jpg").await.is_ok(),
      "the original stays"
    );
    s.delete_photo(id).await.unwrap();
    assert_eq!(
      s.original_path(id, "orion.jpg").await.unwrap_err().kind(),
      io::ErrorKind::NotFound
    );
    s.delete_photo(id).await.unwrap(); // idempotent
  }

  #[tokio::test]
  async fn rejects_path_traversal() {
    let dir = tempfile::tempdir().unwrap();
    let s = LocalStorage::new(dir.path());
    for bad_id in ["../../etc", "AB12", "ab", "a/b/cdef", ""] {
      assert!(s.original_path(bad_id, "x.jpg").await.is_err(), "{bad_id}");
    }
    for bad_name in ["../x.jpg", "a/b.jpg", ".hidden", "", "a\\b", "x\0y"] {
      assert!(
        s.original_path("ab12cd34", bad_name).await.is_err(),
        "{bad_name:?}"
      );
      assert!(
        s.save_derivative("ab12cd34", bad_name, b"x").await.is_err(),
        "{bad_name:?}"
      );
    }
  }
}

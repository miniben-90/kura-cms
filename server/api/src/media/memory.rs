//! Gives the memory freed by image jobs back to the system.
//!
//! An image job decodes a whole photo (100 to 200 MB for 24 to 45 MP) and its resizing buffers. glibc's allocator keeps
//! most of that memory once freed, in the arena of each thread that ran a job, so an idle server stayed at several
//! hundred MB after an import (measured in `docs/HISTORY.md`, "Memory after image jobs"). When the last running job
//! ends, [`ImageJob`] asks glibc to return the free memory of every arena (`malloc_trim`). Not between jobs of a batch:
//! the next job reuses that memory. [`limit_arenas`] keeps that freed memory in two arenas instead of up to eight per
//! core: alone, the trim left an idle server at 257 MB (memory scattered among arenas still holding live data); both
//! together, 12 MB. Nothing to do elsewhere than glibc (Windows, macOS, musl).

use std::sync::atomic::{AtomicUsize, Ordering};

/// Image jobs running now.
static RUNNING: AtomicUsize = AtomicUsize::new(0);

/// Held for the duration of an image job; the last one to end trims the allocator.
pub struct ImageJob(());

impl ImageJob {
  pub fn start() -> Self {
    RUNNING.fetch_add(1, Ordering::SeqCst);
    Self(())
  }
}

impl Drop for ImageJob {
  fn drop(&mut self) {
    if RUNNING.fetch_sub(1, Ordering::SeqCst) == 1 {
      trim();
    }
  }
}

/// Arenas glibc may create (`M_ARENA_MAX`), unless `MALLOC_ARENA_MAX` says otherwise. Call before starting threads.
pub fn limit_arenas() {
  #[cfg(all(target_os = "linux", target_env = "gnu"))]
  if std::env::var_os("MALLOC_ARENA_MAX").is_none() {
    unsafe extern "C" {
      fn mallopt(param: std::ffi::c_int, value: std::ffi::c_int) -> std::ffi::c_int;
    }
    /// `M_ARENA_MAX` of glibc's `malloc.h`.
    const M_ARENA_MAX: std::ffi::c_int = -8;
    // SAFETY: `mallopt` (glibc) has no precondition; M_ARENA_MAX only bounds the number of arenas created later.
    unsafe {
      mallopt(M_ARENA_MAX, 2);
    }
  }
}

/// Returns the free memory of the allocator to the system now (glibc; nothing elsewhere). For memory freed outside
/// image jobs, e.g. the page cache's expired entries (`site::cache::PageCache::sweep`).
pub fn release_free_memory() {
  trim();
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn trim() {
  unsafe extern "C" {
    fn malloc_trim(pad: usize) -> std::ffi::c_int;
  }
  // SAFETY: `malloc_trim` (glibc 2.0+) has no precondition: it only releases free memory of the allocator's arenas
  // (under their locks) and returns whether any was released.
  unsafe {
    malloc_trim(0);
  }
}

#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
fn trim() {}

#[cfg(test)]
mod tests {
  use super::*;

  /// Nested jobs, then the trim of a large freed buffer: no crash, and the memory stays usable afterwards.
  #[test]
  fn trimming_after_the_last_job_is_harmless() {
    let outer = ImageJob::start();
    let inner = ImageJob::start();
    let big = vec![1u8; 64 << 20];
    assert_eq!(big.iter().map(|&b| usize::from(b)).sum::<usize>(), 64 << 20);
    drop(big);
    drop(inner);
    drop(outer);
    trim();
    let again = vec![2u8; 1 << 20];
    assert_eq!(again[again.len() - 1], 2);
  }
}

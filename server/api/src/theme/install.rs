//! Installing a theme from a zip archive (docs/THEMES.md, "Installing a theme").
//!
//! Two steps, so that nothing is installed blind:
//! 1. [`stage`]: the archive is unpacked into `<THEMES_DIR>/.staging/<token>/<name>/`, with limits (size, number
//!    of files, unpacked size measured while writing), safe paths only (no `..`, no absolute path, no symbolic link) and
//!    an allow list of files (`theme.toml`, `settings.schema.json`, `templates/`, `locales/*.ftl`, `assets/` of known
//!    types, README / LICENSE…). The theme is then **fully checked** as it would be once installed (manifest, contract
//!    version, parent, settings, catalogs, compilation of every template), and so are the themes that inherit from it
//!    (an update must not break a child that worked). The answer is a [`InstallReport`]: what the theme contains, its scripts
//!    (they run on the site, with the administration's origin: the administration shows a warning), what it replaces.
//! 2. [`install`] moves the staged folder into place, `<THEMES_DIR>/<name>/` (a rename: an update never leaves a
//!    half-written theme), or
//!    [`discard`] drops it. A staged upload expires after an hour.
//!
//! An update keeps the replaced version in `<THEMES_DIR>/.previous/<name>/` (one version per theme);
//! [`rollback`] checks it and swaps it with the installed one (so a rollback can itself be undone).
//!
//! [`uninstall`] removes an installed theme that is neither active nor inherited from. The themes shipped with the
//! server (`default`, those of `BUNDLED_THEMES_DIR`) are never replaced nor removed from the administration, and their
//! names cannot be installed. Every operation holds one lock: two uploads never interleave.
//!
//! [`export`] packs a theme back into a zip that [`stage`] accepts (download from the administration: a backup, or the
//! starting point of a theme of one's own).
//!
//! [`sync_bundled`] copies the themes shipped with the server into `THEMES_DIR` at startup (Docker image: a new image
//! brings a new `default` into the themes volume).

use std::{
  collections::HashSet,
  io::{Cursor, Read},
  path::{Path, PathBuf},
  sync::Mutex,
  time::{Duration, SystemTime},
};

use serde::Serialize;
use utoipa::ToSchema;

use super::{DEFAULT_THEME, Manifest, ThemeOrigin, Themes, safe_relative, valid_theme_name};

/// Largest archive accepted.
pub const MAX_ARCHIVE_BYTES: usize = 20 * 1024 * 1024;
/// Most entries in an archive (files and folders).
pub const MAX_ENTRIES: usize = 2_000;
/// Largest unpacked theme, counted while writing (the sizes announced by the archive are not trusted).
pub const MAX_UNPACKED_BYTES: u64 = 100 * 1024 * 1024;
/// Largest single file once unpacked.
pub const MAX_FILE_BYTES: u64 = 20 * 1024 * 1024;
/// Folder of `THEMES_DIR` holding the uploads being checked (never a theme: a theme name has no dot).
const STAGING: &str = ".staging";
/// Folder of `THEMES_DIR` keeping the version an update replaced, one per theme (`.previous/<name>/`).
const PREVIOUS: &str = ".previous";
/// A staged upload not installed within this delay is removed.
const STAGING_TTL: Duration = Duration::from_secs(3600);
/// Types of files accepted under `assets/`.
pub const ASSET_EXTENSIONS: [&str; 18] = [
  "css", "js", "mjs", "map", "json", "svg", "png", "jpg", "jpeg", "webp", "gif", "avif", "ico",
  "woff2", "woff", "ttf", "otf", "txt",
];
/// Types of files accepted under `templates/`.
const TEMPLATE_EXTENSIONS: [&str; 4] = ["html", "htm", "xml", "txt"];

static LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, thiserror::Error)]
pub enum InstallError {
  #[error("installing themes is disabled on this server (THEME_INSTALL=false)")]
  Disabled,
  #[error("the themes folder ({0}) cannot be written: {1} (see THEMES_DIR)")]
  Unwritable(String, std::io::Error),
  /// The archive or the theme is refused; the message says why.
  #[error("{0}")]
  Refused(String),
  /// Not possible in the current state of the site; the message says why.
  #[error("{0}")]
  Conflict(String),
  #[error("this upload is unknown or has expired: send the archive again")]
  UnknownUpload,
  #[error("theme \"{0}\" not found")]
  Missing(String),
  #[error(transparent)]
  Io(#[from] std::io::Error),
}

/// What an uploaded theme contains, shown before it is installed.
#[derive(Debug, Serialize, ToSchema)]
pub struct InstallReport {
  /// Identifies the staged upload: `POST /api/themes/uploads/{token}/install`.
  pub token: String,
  pub manifest: Manifest,
  /// Files and their total size once unpacked.
  pub files: usize,
  pub bytes: u64,
  /// Its own templates (`templates/…`), the others come from its parent and `default`.
  pub templates: Vec<String>,
  /// Its JavaScript files (`assets/…`): they run in the visitors' browsers **and in yours**, on the site's address.
  pub scripts: Vec<String>,
  /// Languages of its catalogs (`locales/*.ftl`).
  pub languages: Vec<String>,
  /// Number of settings (its own schema, otherwise its parent's).
  pub settings: usize,
  /// Version of the installed theme of the same name that it replaces (an update).
  pub replaces: Option<String>,
  /// Installed themes that inherit from it (checked with it).
  pub inheriting: Vec<String>,
}

fn lock() -> std::sync::MutexGuard<'static, ()> {
  LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

fn refused(message: impl Into<String>) -> InstallError {
  InstallError::Refused(message.into())
}

fn installed_dir(themes: &Themes) -> Result<PathBuf, InstallError> {
  themes
    .installed_dir()
    .map(Path::to_path_buf)
    .ok_or(InstallError::Disabled)
}

fn new_token() -> std::io::Result<String> {
  let mut bytes = [0u8; 16];
  getrandom::fill(&mut bytes).map_err(|e| std::io::Error::other(e.to_string()))?;
  Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn valid_token(token: &str) -> bool {
  token.len() == 32
    && token
      .bytes()
      .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

/// Removes the staged uploads older than `older_than` (`Duration::ZERO`: all of them, at startup).
pub fn sweep_staging(installed: &Path, older_than: Duration) {
  let Ok(entries) = std::fs::read_dir(installed.join(STAGING)) else {
    return;
  };
  for entry in entries.flatten() {
    let old = entry
      .metadata()
      .and_then(|m| m.modified())
      .ok()
      .and_then(|t| SystemTime::now().duration_since(t).ok())
      .is_none_or(|age| age >= older_than);
    if old && let Err(e) = std::fs::remove_dir_all(entry.path()) {
      tracing::warn!(error = %e, path = %entry.path().display(), "staged theme upload not removed");
    }
  }
}

// ---------------------------------------------------------------------------
// Unpacking
// ---------------------------------------------------------------------------

/// Files nobody means to install (macOS and Windows leftovers, hidden files and folders): skipped, not refused.
fn skipped(path: &str) -> bool {
  path
    .split('/')
    .any(|seg| seg == "__MACOSX" || seg.starts_with('.') || seg.eq_ignore_ascii_case("thumbs.db"))
}

fn extension(path: &str) -> String {
  path
    .rsplit('/')
    .next()
    .and_then(|file| file.rsplit_once('.'))
    .map(|(_, e)| e.to_ascii_lowercase())
    .unwrap_or_default()
}

/// README, LICENSE, CHANGELOG… at the root (no extension, `.md` or `.txt`).
fn is_doc(file: &str) -> bool {
  let lower = file.to_ascii_lowercase();
  let (stem, ext) = lower.split_once('.').unwrap_or((&lower, ""));
  matches!(
    stem,
    "readme" | "license" | "licence" | "copying" | "notice" | "changelog" | "authors"
  ) && matches!(ext, "" | "md" | "txt")
}

/// Whether a file (path relative to the theme root) may be part of a theme.
pub fn allowed(rel: &str) -> bool {
  let ext = extension(rel);
  match rel.split_once('/') {
    None => matches!(rel, "theme.toml" | "settings.schema.json") || is_doc(rel),
    Some(("templates", _)) => TEMPLATE_EXTENSIONS.contains(&ext.as_str()),
    Some(("locales", file)) => !file.contains('/') && ext == "ftl",
    Some(("assets", _)) => ASSET_EXTENSIONS.contains(&ext.as_str()),
    _ => false,
  }
}

/// A path of the archive: `/` separators, relative, no `..` nor `.` segment, no drive letter.
fn safe_entry_name(name: &str) -> bool {
  let trimmed = name.strip_suffix('/').unwrap_or(name);
  !trimmed.is_empty()
    && !trimmed.contains(['\\', '\0', ':'])
    && !trimmed.starts_with('/')
    && trimmed
      .split('/')
      .all(|seg| !seg.is_empty() && seg != ".." && seg != ".")
}

/// Unpacked files: count and total size.
#[derive(Debug, Default)]
struct Unpacked {
  files: usize,
  bytes: u64,
}

/// Unpacks `archive` into `dest` (created), keeping only the theme: its files at the root of the archive, or in a single
/// folder at its root (the zip of a GitHub repository). Every check that can be done on paths is done before writing.
fn unpack(archive: &[u8], dest: &Path) -> Result<Unpacked, InstallError> {
  let mut zip = zip::ZipArchive::new(Cursor::new(archive))
    .map_err(|e| refused(format!("not a zip archive: {e}")))?;
  if zip.len() > MAX_ENTRIES {
    return Err(refused(format!(
      "{} entries in the archive: at most {MAX_ENTRIES}",
      zip.len()
    )));
  }

  // 1. Names: safe, no link, no duplicate.
  let mut files: Vec<(usize, String)> = Vec::new();
  let mut seen = HashSet::new();
  for i in 0..zip.len() {
    let entry = zip
      .by_index_raw(i)
      .map_err(|e| refused(format!("damaged archive: {e}")))?;
    let name = entry
      .name()
      .map_err(|e| refused(format!("damaged archive (file name): {e}")))?
      .into_owned();
    if !safe_entry_name(&name) || entry.enclosed_name().is_none() {
      return Err(refused(format!("unsafe path in the archive: \"{name}\"")));
    }
    if entry.is_symlink() {
      return Err(refused(format!(
        "symbolic link in the archive: \"{name}\" (not accepted)"
      )));
    }
    if entry.is_dir() || skipped(&name) {
      continue;
    }
    if entry.encrypted() {
      return Err(refused(format!(
        "encrypted file in the archive: \"{name}\" (not accepted)"
      )));
    }
    // Case-insensitive: two names differing by case are one file on Windows and macOS.
    if !seen.insert(name.to_lowercase()) {
      return Err(refused(format!("\"{name}\" appears twice in the archive")));
    }
    files.push((i, name));
  }

  // 2. Where the theme starts: `theme.toml` at the root, or in the only folder of the root.
  let prefix = if files.iter().any(|(_, n)| n == "theme.toml") {
    String::new()
  } else {
    let tops: HashSet<&str> = files
      .iter()
      .filter_map(|(_, n)| n.split_once('/').map(|(t, _)| t))
      .collect();
    let roots_files = files.iter().any(|(_, n)| !n.contains('/'));
    match (tops.len(), roots_files) {
      (1, false) => {
        let top = format!("{}/", tops.into_iter().next().unwrap_or_default());
        if !files.iter().any(|(_, n)| *n == format!("{top}theme.toml")) {
          return Err(refused(
            "no theme.toml at the root of the archive nor of its only folder",
          ));
        }
        top
      }
      _ => {
        return Err(refused(
          "no theme.toml at the root of the archive nor of its only folder",
        ));
      }
    }
  };

  // 3. Allow list, on the paths inside the theme.
  let mut plan: Vec<(usize, String)> = Vec::new();
  let mut refused_files: Vec<String> = Vec::new();
  for (i, name) in files {
    let Some(rel) = name.strip_prefix(&prefix) else {
      refused_files.push(name);
      continue;
    };
    if safe_relative(rel) && allowed(rel) {
      plan.push((i, rel.to_owned()));
    } else {
      refused_files.push(rel.to_owned());
    }
  }
  if !refused_files.is_empty() {
    refused_files.sort();
    let shown: Vec<&str> = refused_files.iter().take(5).map(String::as_str).collect();
    let more = refused_files.len().saturating_sub(shown.len());
    return Err(refused(format!(
      "file{} not accepted in a theme: {}{} (a theme holds theme.toml, settings.schema.json, templates/ (html, xml, txt), \
       locales/*.ftl, assets/ ({}) and README or LICENSE files)",
      if refused_files.len() > 1 { "s" } else { "" },
      shown.join(", "),
      if more > 0 {
        format!(" and {more} more")
      } else {
        String::new()
      },
      ASSET_EXTENSIONS.join(", ")
    )));
  }

  // 4. Writing, sizes counted on what is actually read (a compressed bomb stops at the limit).
  std::fs::create_dir_all(dest)?;
  let mut total = Unpacked::default();
  for (i, rel) in plan {
    let mut entry = zip
      .by_index(i)
      .map_err(|e| refused(format!("\"{rel}\" cannot be read: {e}")))?;
    let path = dest.join(&rel);
    if let Some(parent) = path.parent() {
      std::fs::create_dir_all(parent)?;
    }
    let mut out = std::fs::File::create(&path)?;
    let written = std::io::copy(&mut (&mut entry).take(MAX_FILE_BYTES + 1), &mut out)
      .map_err(|e| refused(format!("\"{rel}\" cannot be read: {e}")))?;
    if written > MAX_FILE_BYTES {
      return Err(refused(format!(
        "\"{rel}\" is larger than {} MB once unpacked",
        MAX_FILE_BYTES / (1024 * 1024)
      )));
    }
    total.files += 1;
    total.bytes += written;
    if total.bytes > MAX_UNPACKED_BYTES {
      return Err(refused(format!(
        "the theme is larger than {} MB once unpacked",
        MAX_UNPACKED_BYTES / (1024 * 1024)
      )));
    }
  }
  Ok(total)
}

// ---------------------------------------------------------------------------
// Checking
// ---------------------------------------------------------------------------

/// Relative paths of the files under `root/sub` (sorted).
fn files_under(root: &Path, sub: &str) -> Vec<String> {
  fn walk(dir: &Path, prefix: &str, out: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
      let name = entry.file_name().to_string_lossy().into_owned();
      let rel = if prefix.is_empty() {
        name
      } else {
        format!("{prefix}/{name}")
      };
      match entry.file_type() {
        Ok(t) if t.is_dir() => walk(&entry.path(), &rel, out),
        Ok(t) if t.is_file() => out.push(rel),
        _ => {}
      }
    }
  }
  let mut out = Vec::new();
  walk(&root.join(sub), "", &mut out);
  out.sort();
  out
}

/// The staged theme `name` (in `staging`, a folder holding `<name>/`) checked as if installed, with the themes that
/// inherit from it: one that worked before must still work.
fn verify(
  themes: &Themes,
  staging: &Path,
  name: &str,
) -> Result<(Themes, Vec<String>), InstallError> {
  let staged = themes.with_staging(staging.to_path_buf());
  staged.check(name).map_err(|e| refused(e.to_string()))?;
  let inheriting = staged.inheriting_from(name);
  for other in &inheriting {
    if themes.check(other).is_ok()
      && let Err(e) = staged.check(other)
    {
      return Err(refused(format!(
        "the theme \"{other}\" inherits from this one and would stop working with it: {e}"
      )));
    }
  }
  Ok((staged, inheriting))
}

/// The staged theme of an upload folder (its only sub-folder without a dot).
fn staged_name(token_dir: &Path) -> Option<String> {
  let mut names = std::fs::read_dir(token_dir)
    .ok()?
    .flatten()
    .filter_map(|e| e.file_name().to_str().map(str::to_owned))
    .filter(|n| !n.starts_with('.'));
  let name = names.next()?;
  names.next().is_none().then_some(name)
}

// ---------------------------------------------------------------------------
// Operations
// ---------------------------------------------------------------------------

/// Step 1: unpacks and checks an uploaded archive; the theme is not installed yet. Blocking (unpacking, compiling the
/// templates): run it on a blocking thread.
pub fn stage(themes: &Themes, archive: &[u8]) -> Result<InstallReport, InstallError> {
  let installed = installed_dir(themes)?;
  let _guard = lock();
  let staging_root = installed.join(STAGING);
  std::fs::create_dir_all(&staging_root)
    .map_err(|e| InstallError::Unwritable(installed.display().to_string(), e))?;
  sweep_staging(&installed, STAGING_TTL);
  let token = new_token()?;
  let token_dir = staging_root.join(&token);
  let result = stage_in(themes, archive, &token, &token_dir);
  if result.is_err() {
    let _ = std::fs::remove_dir_all(&token_dir);
  }
  result
}

fn stage_in(
  themes: &Themes,
  archive: &[u8],
  token: &str,
  token_dir: &Path,
) -> Result<InstallReport, InstallError> {
  let unpacked_dir = token_dir.join(".unpacked");
  let unpacked = unpack(archive, &unpacked_dir)?;
  let text = std::fs::read_to_string(unpacked_dir.join("theme.toml"))
    .map_err(|e| refused(format!("theme.toml cannot be read: {e}")))?;
  let manifest: Manifest =
    toml::from_str(&text).map_err(|e| refused(format!("theme.toml: {e}")))?;
  let name = manifest.name.clone();
  if !valid_theme_name(&name) {
    return Err(refused(format!(
      "invalid theme name \"{name}\" in theme.toml: lowercase letters, digits, - and _ only (50 at most)"
    )));
  }
  if name == DEFAULT_THEME {
    return Err(refused(
      "\"default\" is the bundled theme and cannot be replaced: give this theme another name (it can inherit from \
       default with parent = \"default\")",
    ));
  }
  let replaces = match themes.locate(&name) {
    Some((_, ThemeOrigin::System)) => {
      return Err(refused(format!(
        "\"{name}\" is a theme shipped with kura-cms: it cannot be replaced from the administration (give yours another name)"
      )));
    }
    Some((_, ThemeOrigin::Installed)) => Some(
      themes
        .load_dir(&name)
        .map(|d| d.manifest.version)
        .unwrap_or_else(|_| "?".into()),
    ),
    None => None,
  };
  let root = token_dir.join(&name);
  std::fs::rename(&unpacked_dir, &root)?;
  let (staged, mut inheriting) = verify(themes, token_dir, &name)?;
  inheriting.sort();
  let settings = staged
    .get(&name)
    .map(|t| t.schema.fields.len())
    .unwrap_or(0);
  let assets = files_under(&root, "assets");
  Ok(InstallReport {
    token: token.to_owned(),
    manifest,
    files: unpacked.files,
    bytes: unpacked.bytes,
    templates: files_under(&root, "templates"),
    scripts: assets
      .into_iter()
      .filter(|f| matches!(extension(f).as_str(), "js" | "mjs"))
      .collect(),
    languages: files_under(&root, "locales")
      .into_iter()
      .filter_map(|f| f.strip_suffix(".ftl").map(str::to_owned))
      .collect(),
    settings,
    replaces,
    inheriting,
  })
}

/// Step 2: installs a staged upload (or updates the installed theme of the same name). Checked again first: the
/// parent may have changed since the upload. Returns the installed theme's name.
pub fn install(themes: &Themes, token: &str) -> Result<String, InstallError> {
  let installed = installed_dir(themes)?;
  if !valid_token(token) {
    return Err(InstallError::UnknownUpload);
  }
  let _guard = lock();
  let token_dir = installed.join(STAGING).join(token);
  let fresh = std::fs::metadata(&token_dir)
    .and_then(|m| m.modified())
    .ok()
    .and_then(|t| SystemTime::now().duration_since(t).ok())
    .is_some_and(|age| age < STAGING_TTL);
  let Some(name) = staged_name(&token_dir).filter(|_| fresh) else {
    let _ = std::fs::remove_dir_all(&token_dir);
    return Err(InstallError::UnknownUpload);
  };
  if matches!(themes.locate(&name), Some((_, ThemeOrigin::System))) {
    let _ = std::fs::remove_dir_all(&token_dir);
    return Err(refused(format!(
      "\"{name}\" is a theme shipped with kura-cms: it cannot be replaced from the administration (give yours another name)"
    )));
  }
  verify(themes, &token_dir, &name)?;
  let target = installed.join(&name);
  let had_previous = target.exists();
  swap_in(&installed, &token_dir, &name, &target)?;
  themes.forget();
  if let Err(e) = std::fs::remove_dir_all(&token_dir) {
    tracing::warn!(error = %e, path = %token_dir.display(), "staged theme upload not removed");
  }
  tracing::info!(theme = %name, updated = had_previous, "theme installed");
  Ok(name)
}

/// Moves `<token_dir>/<name>` into place at `target`; the theme it replaces (if any) becomes the kept previous version
/// (`.previous/<name>`), and an older kept version is dropped with `token_dir`. Put back as it was on failure.
fn swap_in(installed: &Path, token_dir: &Path, name: &str, target: &Path) -> std::io::Result<()> {
  let kept_root = installed.join(PREVIOUS);
  std::fs::create_dir_all(&kept_root)?;
  let kept = kept_root.join(name);
  let dropped = token_dir.join(".dropped");
  let replacing = target.exists();
  // A kept version is only meaningful for the theme now installed (a stale one, of a removed theme, goes too).
  if kept.exists() {
    std::fs::rename(&kept, &dropped)?;
  }
  if replacing && let Err(e) = std::fs::rename(target, &kept) {
    let _ = std::fs::rename(&dropped, &kept);
    return Err(e);
  }
  if let Err(e) = std::fs::rename(token_dir.join(name), target) {
    if replacing {
      let _ = std::fs::rename(&kept, target);
    }
    let _ = std::fs::rename(&dropped, &kept);
    return Err(e);
  }
  Ok(())
}

/// Version of the kept previous version of an installed theme (what [`rollback`] would restore), if any.
pub fn previous_version(themes: &Themes, name: &str) -> Option<String> {
  if !super::valid_theme_name(name) {
    return None;
  }
  let text = std::fs::read_to_string(
    themes
      .installed_dir()?
      .join(PREVIOUS)
      .join(name)
      .join("theme.toml"),
  )
  .ok()?;
  toml::from_str::<Manifest>(&text).ok().map(|m| m.version)
}

/// Restores the version an update replaced, after checking it as an upload (its parent or its children may have
/// changed since). The replaced version is kept in turn: rolling back twice returns to where it started. Returns the
/// restored version.
pub fn rollback(themes: &Themes, name: &str) -> Result<String, InstallError> {
  let installed = installed_dir(themes)?;
  let _guard = lock();
  let target = match themes.locate(name) {
    None => return Err(InstallError::Missing(name.into())),
    Some((_, ThemeOrigin::System)) => {
      return Err(InstallError::Conflict(format!(
        "\"{name}\" is in the server's themes folder (THEMES_DIR): it is not managed here"
      )));
    }
    Some((root, ThemeOrigin::Installed)) => root,
  };
  let kept = installed.join(PREVIOUS).join(name);
  if !kept.join("theme.toml").is_file() {
    return Err(InstallError::Conflict(format!(
      "\"{name}\" has no previous version to restore"
    )));
  }
  // Checked from a staging folder of its own: alone there, it is the only theme it can shadow.
  let token_dir = installed.join(STAGING).join(new_token()?);
  std::fs::create_dir_all(&token_dir)?;
  std::fs::rename(&kept, token_dir.join(name))?;
  if let Err(e) = verify(themes, &token_dir, name) {
    let _ = std::fs::rename(token_dir.join(name), &kept);
    let _ = std::fs::remove_dir_all(&token_dir);
    return Err(match e {
      InstallError::Refused(m) => refused(format!("the previous version no longer works: {m}")),
      other => other,
    });
  }
  let version = previous_manifest_version(&token_dir.join(name));
  let result = swap_in(&installed, &token_dir, name, &target);
  themes.forget();
  let _ = std::fs::remove_dir_all(&token_dir);
  result?;
  tracing::info!(theme = %name, version = %version, "previous theme version restored");
  Ok(version)
}

fn previous_manifest_version(root: &Path) -> String {
  std::fs::read_to_string(root.join("theme.toml"))
    .ok()
    .and_then(|t| toml::from_str::<Manifest>(&t).ok())
    .map(|m| m.version)
    .unwrap_or_default()
}

/// Drops a staged upload without installing it.
pub fn discard(themes: &Themes, token: &str) -> Result<(), InstallError> {
  let installed = installed_dir(themes)?;
  if !valid_token(token) {
    return Err(InstallError::UnknownUpload);
  }
  let _guard = lock();
  let token_dir = installed.join(STAGING).join(token);
  if !token_dir.is_dir() {
    return Err(InstallError::UnknownUpload);
  }
  std::fs::remove_dir_all(token_dir)?;
  Ok(())
}

/// Removes an installed theme. Refused for a theme shipped with the server, the active theme (`active`) and a theme that
/// others inherit from.
pub fn uninstall(themes: &Themes, name: &str, active: &str) -> Result<(), InstallError> {
  let installed = installed_dir(themes)?;
  let _guard = lock();
  let root = match themes.locate(name) {
    None => return Err(InstallError::Missing(name.into())),
    Some((_, ThemeOrigin::System)) => {
      return Err(InstallError::Conflict(format!(
        "\"{name}\" is a theme shipped with kura-cms: it cannot be removed"
      )));
    }
    Some((root, ThemeOrigin::Installed)) => root,
  };
  if name == active {
    return Err(InstallError::Conflict(format!(
      "\"{name}\" is the active theme: activate another one first"
    )));
  }
  let mut children = themes.inheriting_from(name);
  if !children.is_empty() {
    children.sort();
    return Err(InstallError::Conflict(format!(
      "other themes inherit from \"{name}\": {} (remove them first)",
      children.join(", ")
    )));
  }
  // Moved aside first: the theme disappears at once, even if removing its files takes a while or fails.
  let staging_root = installed.join(STAGING);
  std::fs::create_dir_all(&staging_root)?;
  let aside = staging_root.join(format!(".removed-{}", new_token()?));
  std::fs::rename(&root, &aside)?;
  themes.forget();
  if let Err(e) = std::fs::remove_dir_all(&aside) {
    tracing::warn!(error = %e, path = %aside.display(), "removed theme's files not deleted");
  }
  // Its kept previous version goes with it.
  let kept = installed.join(PREVIOUS).join(name);
  if kept.exists()
    && let Err(e) = std::fs::remove_dir_all(&kept)
  {
    tracing::warn!(error = %e, path = %kept.display(), "previous version of a removed theme not deleted");
  }
  tracing::info!(theme = %name, "theme removed");
  Ok(())
}

/// A theme packed as a zip: `<name>/…` with the files an upload accepts (hidden files and anything else left out).
#[derive(Debug)]
pub struct ThemeArchive {
  /// `<name>-<version>.zip` (characters other than letters, digits, `.`, `-` and `_` of the version dropped).
  pub file_name: String,
  pub bytes: Vec<u8>,
}

/// Packs theme `name` (an installed or a system one) into a zip that installs as is (system themes under another
/// name: their `theme.toml` must be renamed first). Its own files only, not those inherited from its parent.
pub fn export(themes: &Themes, name: &str) -> Result<ThemeArchive, InstallError> {
  use std::io::Write;
  use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

  let Some((root, _)) = themes.locate(name) else {
    return Err(InstallError::Missing(name.into()));
  };
  let version = themes
    .load_dir(name)
    .map(|d| d.manifest.version)
    .unwrap_or_default();
  let version: String = version
    .chars()
    .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    .collect();
  let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
  let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
  for rel in files_under(&root, "") {
    if skipped(&rel) || !allowed(&rel) {
      continue;
    }
    let body = std::fs::read(root.join(&rel))?;
    zip
      .start_file(format!("{name}/{rel}"), options)
      .map_err(std::io::Error::other)?;
    zip.write_all(&body)?;
  }
  let bytes = zip.finish().map_err(std::io::Error::other)?.into_inner();
  let file_name = if version.is_empty() {
    format!("{name}.zip")
  } else {
    format!("{name}-{version}.zip")
  };
  Ok(ThemeArchive { file_name, bytes })
}

/// Copies the themes shipped with the server (every folder of `bundled`: `default`, `admin`…) into `themes_dir`,
/// replacing the copies there; returns their names. Each one is copied aside first, then swapped in by renames: a
/// failure leaves the previous copy. Nothing to do when both folders are the same (running from source).
pub fn sync_bundled(bundled: &Path, themes_dir: &Path) -> std::io::Result<Vec<String>> {
  std::fs::create_dir_all(themes_dir)?;
  if std::fs::canonicalize(bundled)? == std::fs::canonicalize(themes_dir)? {
    return Ok(Vec::new());
  }
  let _guard = lock();
  let work = themes_dir
    .join(STAGING)
    .join(format!(".bundled-{}", new_token()?));
  std::fs::create_dir_all(&work)?;
  let result = (|| {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(bundled)? {
      let entry = entry?;
      let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
        continue;
      };
      if name.starts_with('.') || !entry.file_type()?.is_dir() {
        continue;
      }
      let fresh = work.join(&name);
      copy_tree(&entry.path(), &fresh)?;
      let target = themes_dir.join(&name);
      let old = work.join(format!(".old-{name}"));
      if target.exists() {
        std::fs::rename(&target, &old)?;
      }
      if let Err(e) = std::fs::rename(&fresh, &target) {
        let _ = std::fs::rename(&old, &target);
        return Err(e);
      }
      names.push(name);
    }
    names.sort();
    Ok(names)
  })();
  if let Err(e) = std::fs::remove_dir_all(&work) {
    tracing::warn!(error = %e, path = %work.display(), "copy of the bundled themes not cleaned");
  }
  result
}

/// Copies a folder recursively (regular files and folders only: a symbolic link is skipped).
fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
  std::fs::create_dir_all(to)?;
  for entry in std::fs::read_dir(from)? {
    let entry = entry?;
    let kind = entry.file_type()?;
    if kind.is_dir() {
      copy_tree(&entry.path(), &to.join(entry.file_name()))?;
    } else if kind.is_file() {
      std::fs::copy(entry.path(), to.join(entry.file_name()))?;
    }
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use std::io::Write;

  use zip::{ZipWriter, write::SimpleFileOptions};

  use super::*;

  /// A zip of `(path, content)` entries.
  fn archive(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, body) in entries {
      if name.ends_with('/') {
        zip
          .add_directory(*name, SimpleFileOptions::default())
          .unwrap();
      } else {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(body).unwrap();
      }
    }
    zip.finish().unwrap().into_inner()
  }

  fn manifest(name: &str) -> Vec<u8> {
    format!("name = \"{name}\"\nversion = \"1.0.0\"\napi_version = 1\nparent = \"default\"\n")
      .into_bytes()
  }

  /// A themes folder with a copy of the bundled default theme (tests must not write into the repository).
  fn themes() -> (tempfile::TempDir, Themes) {
    let dir = tempfile::tempdir().unwrap();
    copy(
      &Path::new(env!("CARGO_MANIFEST_DIR")).join("../themes/default"),
      &dir.path().join("default"),
    );
    let themes = Themes::new(dir.path().to_path_buf(), false).with_install(true);
    (dir, themes)
  }

  fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
      if entry.path().is_dir() {
        copy(&entry.path(), &to.join(entry.file_name()));
      } else {
        std::fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
      }
    }
  }

  fn message(r: Result<InstallReport, InstallError>) -> String {
    r.unwrap_err().to_string()
  }

  #[test]
  fn paths_and_files_are_checked() {
    for bad in [
      "../x",
      "/etc/passwd",
      "a/../../x",
      "C:/x",
      "a\\b",
      "./x",
      "a//b",
      "",
    ] {
      assert!(!safe_entry_name(bad), "{bad}");
    }
    assert!(safe_entry_name("templates/base.html"));
    assert!(safe_entry_name("assets/"));
    for ok in [
      "theme.toml",
      "settings.schema.json",
      "README.md",
      "LICENSE",
      "templates/partials/x.html",
      "locales/fr.ftl",
      "assets/img/logo.svg",
      "assets/fonts/a.woff2",
      "assets/app.js",
    ] {
      assert!(allowed(ok), "{ok}");
    }
    for bad in [
      "index.php",
      "templates/x.php",
      "locales/fr/x.ftl",
      "assets/page.html",
      "assets/run.sh",
      "assets/x.exe",
      "other/file.css",
      "notes.md",
    ] {
      assert!(!allowed(bad), "{bad}");
    }
    assert!(skipped("__MACOSX/theme/._x") && skipped("theme/.DS_Store") && skipped(".git/config"));
    assert!(!skipped("theme/templates/base.html"));
  }

  #[test]
  fn stages_a_theme_at_the_root_or_in_one_folder() {
    let (installed, themes) = themes();
    for (prefix, name) in [("", "sepia"), ("sepia-main/", "sepia")] {
      let zip = archive(&[
        (&format!("{prefix}theme.toml"), &manifest(name)),
        (
          &format!("{prefix}templates/404.html"),
          b"{% extends 'base.html' %}{% block content %}lost{% endblock %}",
        ),
        (&format!("{prefix}assets/app.js"), b"console.log(1)"),
        (
          &format!("{prefix}assets/mark.svg"),
          b"<svg xmlns='http://www.w3.org/2000/svg'/>",
        ),
        (
          &format!("{prefix}locales/fr.ftl"),
          "photos = Clichés\n".as_bytes(),
        ),
        (&format!("{prefix}README.md"), b"# Sepia"),
        ("__MACOSX/._theme.toml", b"junk"),
      ]);
      let report = stage(&themes, &zip).unwrap();
      assert_eq!(report.manifest.name, name);
      assert_eq!(report.files, 6);
      assert_eq!(report.templates, ["404.html"]);
      assert_eq!(report.scripts, ["app.js"]);
      assert_eq!(report.languages, ["fr"]);
      assert!(report.settings > 0, "inherited from default");
      assert_eq!(report.replaces, None);
      assert!(themes.locate(name).is_none(), "not installed yet");
      discard(&themes, &report.token).unwrap();
    }
    assert_eq!(
      std::fs::read_dir(installed.path().join(STAGING))
        .unwrap()
        .count(),
      0,
      "discarded"
    );
  }

  #[test]
  fn refuses_unsafe_or_foreign_archives() {
    let (installed, themes) = themes();
    let ok = manifest("sepia");
    let cases: Vec<(Vec<u8>, &str)> = vec![
      (b"not a zip".to_vec(), "not a zip archive"),
      (archive(&[("templates/base.html", b"x")]), "no theme.toml"),
      (
        archive(&[("a/theme.toml", &ok), ("b/x.html", b"x")]),
        "no theme.toml",
      ),
      (
        archive(&[("theme.toml", &ok), ("../evil.html", b"x")]),
        "unsafe path",
      ),
      (
        archive(&[("theme.toml", &ok), ("index.php", b"<?php")]),
        "not accepted in a theme: index.php",
      ),
      (
        archive(&[("theme.toml", &ok), ("assets/x.html", b"x")]),
        "assets/x.html",
      ),
      (
        archive(&[("theme.toml", &manifest("default"))]),
        "bundled theme",
      ),
      (
        archive(&[("theme.toml", &manifest("Bad Name"))]),
        "invalid theme name",
      ),
      (archive(&[("theme.toml", b"name = ")]), "theme.toml"),
      (
        archive(&[("theme.toml", &ok), ("templates/x.html", b"{% if %}")]),
        "x.html",
      ),
      (
        archive(&[(
          "theme.toml",
          b"name = \"sepia\"\nversion = \"1\"\napi_version = 1\nparent = \"absent\"\n",
        )]),
        "absent",
      ),
      (
        archive(&[(
          "theme.toml",
          b"name = \"sepia\"\nversion = \"1\"\napi_version = 9\n",
        )]),
        "api_version 9",
      ),
    ];
    for (zip, expected) in cases {
      let m = message(stage(&themes, &zip));
      assert!(m.contains(expected), "{expected}: {m}");
    }
    // The name of a theme shipped with the server cannot be installed.
    copy(
      &Path::new(env!("CARGO_MANIFEST_DIR")).join("../themes/default"),
      &themes.dir().join("classic"),
    );
    std::fs::write(themes.dir().join("classic/theme.toml"), manifest("classic")).unwrap();
    let themes = themes.with_system(["classic".to_owned()]);
    assert!(
      message(stage(
        &themes,
        &archive(&[("theme.toml", &manifest("classic"))])
      ))
      .contains("shipped with kura-cms")
    );
    assert!(matches!(
      uninstall(&themes, "classic", "default"),
      Err(InstallError::Conflict(_))
    ));
    assert_eq!(
      std::fs::read_dir(installed.path().join(STAGING))
        .unwrap()
        .count(),
      0,
      "nothing left behind"
    );
  }

  #[test]
  fn refuses_bombs_and_too_many_files() {
    let (_dir, themes) = themes();
    // 21 MB of zeros: a few KB compressed, stopped while unpacking.
    let big = vec![0u8; (MAX_FILE_BYTES + 1024 * 1024) as usize];
    let zip = archive(&[
      ("theme.toml", &manifest("sepia")),
      ("assets/zeros.txt", &big),
    ]);
    assert!(zip.len() < 200_000, "compressed: {}", zip.len());
    assert!(message(stage(&themes, &zip)).contains("larger than 20 MB"));
    let names: Vec<String> = (0..=MAX_ENTRIES)
      .map(|i| format!("assets/{i}.txt"))
      .collect();
    let mut entries: Vec<(&str, &[u8])> = names.iter().map(|n| (n.as_str(), &b"x"[..])).collect();
    let m = manifest("sepia");
    entries.push(("theme.toml", &m));
    assert!(message(stage(&themes, &archive(&entries))).contains("at most 2000"));
    let twice = archive(&[("theme.toml", &m), ("README.md", b"a"), ("readme.md", b"b")]);
    assert!(message(stage(&themes, &twice)).contains("twice"));
  }

  #[test]
  fn refuses_symbolic_links() {
    let (_dir, themes) = themes();
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip
      .start_file("theme.toml", SimpleFileOptions::default())
      .unwrap();
    zip.write_all(&manifest("sepia")).unwrap();
    zip
      .add_symlink(
        "assets/secret.txt",
        "/etc/passwd",
        SimpleFileOptions::default(),
      )
      .unwrap();
    let bytes = zip.finish().unwrap().into_inner();
    assert!(message(stage(&themes, &bytes)).contains("symbolic link"));
  }

  #[test]
  fn installs_updates_and_uninstalls() {
    let (installed, themes) = themes();
    let v1 = archive(&[
      ("theme.toml", &manifest("sepia")),
      ("templates/404.html", b"v1"),
    ]);
    let report = stage(&themes, &v1).unwrap();
    assert_eq!(install(&themes, &report.token).unwrap(), "sepia");
    assert!(matches!(
      themes.locate("sepia"),
      Some((_, ThemeOrigin::Installed))
    ));
    assert!(
      matches!(
        install(&themes, &report.token),
        Err(InstallError::UnknownUpload)
      ),
      "used once"
    );

    // A child of sepia, then an update of sepia that would break it: refused, the child keeps working.
    let child = archive(&[(
      "theme.toml",
      b"name = \"child\"\nversion = \"1.0.0\"\napi_version = 1\nparent = \"sepia\"\n",
    )]);
    install(&themes, &stage(&themes, &child).unwrap().token).unwrap();
    let breaking = archive(&[
      ("theme.toml", &manifest("sepia")),
      (
        "templates/base.html",
        b"{% block content %}{% endblock %}{% if %}",
      ),
    ]);
    assert!(message(stage(&themes, &breaking)).contains("base.html"));

    let v2 = archive(&[
      ("theme.toml", &manifest("sepia").replace_version("2.0.0")),
      ("templates/404.html", b"v2"),
    ]);
    let report = stage(&themes, &v2).unwrap();
    assert_eq!(report.replaces.as_deref(), Some("1.0.0"));
    assert_eq!(report.inheriting, ["child"]);
    install(&themes, &report.token).unwrap();
    assert_eq!(
      std::fs::read_to_string(installed.path().join("sepia/templates/404.html")).unwrap(),
      "v2"
    );

    // Removal: not the active theme, not a parent.
    assert!(matches!(
      uninstall(&themes, "child", "child"),
      Err(InstallError::Conflict(_))
    ));
    let m = uninstall(&themes, "sepia", "default")
      .unwrap_err()
      .to_string();
    assert!(m.contains("child"), "{m}");
    assert!(matches!(
      uninstall(&themes, "default", "x"),
      Err(InstallError::Conflict(_))
    ));
    assert!(matches!(
      uninstall(&themes, "absent", "x"),
      Err(InstallError::Missing(_))
    ));
    uninstall(&themes, "child", "default").unwrap();
    uninstall(&themes, "sepia", "default").unwrap();
    assert!(themes.locate("sepia").is_none());
    assert!(!installed.path().join("sepia").exists());
  }

  #[test]
  fn an_exported_theme_installs_again() {
    let (dir, themes) = themes();
    let sepia = archive(&[
      ("sepia/theme.toml", &manifest("sepia")),
      ("sepia/templates/404.html", b"{% extends 'base.html' %}"),
      ("sepia/assets/style.css", b"body{}"),
      ("sepia/README.md", b"Sepia"),
    ]);
    let report = stage(&themes, &sepia).unwrap();
    install(&themes, &report.token).unwrap();
    // Not part of the theme: hidden files, files an upload would refuse.
    std::fs::write(dir.path().join("sepia/.DS_Store"), "x").unwrap();
    std::fs::write(dir.path().join("sepia/notes.exe"), "x").unwrap();

    let exported = export(&themes, "sepia").unwrap();
    assert_eq!(exported.file_name, "sepia-1.0.0.zip");
    let names: Vec<String> = zip::ZipArchive::new(Cursor::new(exported.bytes.clone()))
      .unwrap()
      .file_names()
      .map(|n| n.unwrap().into_owned())
      .collect::<std::collections::BTreeSet<_>>()
      .into_iter()
      .collect();
    assert_eq!(
      names,
      [
        "sepia/README.md",
        "sepia/assets/style.css",
        "sepia/templates/404.html",
        "sepia/theme.toml"
      ]
    );
    // Installs again (an update of itself), and the system theme exports too.
    let again = stage(&themes, &exported.bytes).unwrap();
    assert_eq!(again.replaces.as_deref(), Some("1.0.0"));
    let default = export(&themes, "default").unwrap();
    assert!(default.file_name.starts_with("default"));
    assert!(matches!(
      export(&themes, "absent"),
      Err(InstallError::Missing(_))
    ));
  }

  #[test]
  fn bundled_themes_are_copied_into_the_themes_folder() {
    let bundled = tempfile::tempdir().unwrap();
    copy(
      &Path::new(env!("CARGO_MANIFEST_DIR")).join("../themes/default"),
      &bundled.path().join("default"),
    );
    std::fs::create_dir_all(bundled.path().join("admin/templates")).unwrap();
    std::fs::write(bundled.path().join("admin/templates/base.html"), "new").unwrap();
    // The themes folder: an older default (with a file the new one no longer has), an installed theme.
    let (dir, _) = themes();
    std::fs::write(dir.path().join("default/gone.txt"), "old").unwrap();
    std::fs::create_dir_all(dir.path().join("sepia")).unwrap();
    std::fs::write(dir.path().join("sepia/theme.toml"), manifest("sepia")).unwrap();

    let names = sync_bundled(bundled.path(), dir.path()).unwrap();
    assert_eq!(names, ["admin", "default"]);
    assert!(
      !dir.path().join("default/gone.txt").exists(),
      "replaced, not merged"
    );
    assert!(dir.path().join("default/theme.toml").is_file());
    assert_eq!(
      std::fs::read_to_string(dir.path().join("admin/templates/base.html")).unwrap(),
      "new"
    );
    assert!(
      dir.path().join("sepia/theme.toml").is_file(),
      "installed themes untouched"
    );
    assert_eq!(
      std::fs::read_dir(dir.path().join(STAGING)).unwrap().count(),
      0,
      "nothing left behind"
    );
    // Same folder (running from source): nothing to do.
    assert!(sync_bundled(dir.path(), dir.path()).unwrap().is_empty());
  }

  #[test]
  fn disabled_by_the_setting() {
    let themes = Themes::new(
      Path::new(env!("CARGO_MANIFEST_DIR")).join("../themes"),
      false,
    );
    assert!(matches!(stage(&themes, b"x"), Err(InstallError::Disabled)));
    assert!(matches!(
      uninstall(&themes, "x", "default"),
      Err(InstallError::Disabled)
    ));
  }

  trait Version {
    fn replace_version(&self, v: &str) -> Vec<u8>;
  }
  impl Version for Vec<u8> {
    fn replace_version(&self, v: &str) -> Vec<u8> {
      String::from_utf8_lossy(self)
        .replace("version = \"1.0.0\"", &format!("version = \"{v}\""))
        .into_bytes()
    }
  }
}

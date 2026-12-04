//! Theme engine (MiniJinja).
//!
//! A theme is a folder **on disk** (nothing is embedded in the binary):
//!
//! ```text
//! themes/<nom>/
//! ├── theme.toml              manifest (name, version, api_version, optional parent)
//! ├── settings.schema.json    settings editable from the administration
//! ├── templates/              MiniJinja templates (base.html, photo.html, partials/…)
//! └── assets/                 CSS, JS, fonts, images of the theme
//! ```
//!
//! Layered resolution: a file is looked up in the active theme, then in its parent theme,
//! then in `default`. A child theme therefore only overrides what it changes. The data contract
//! given to templates is versioned ([`API_VERSION`]); see `docs/THEMES.md`.

pub(crate) mod functions;
pub mod install;
pub mod messages;
mod settings;

use std::{
  collections::HashMap,
  path::{Path, PathBuf},
  sync::{Arc, RwLock},
};

use minijinja::{Environment, Error as TemplateError, ErrorKind, UndefinedBehavior, Value};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

pub use functions::{excerpt, plain, render_markdown};
pub use settings::{Field, FieldKind, SettingsSchema};

/// Version of the data contract between the core and the themes.
pub const API_VERSION: u32 = 1;
pub const DEFAULT_THEME: &str = "default";
const MAX_CHAIN: usize = 5;

/// Fuel of one page rendering (`THEME_FUEL`, docs/THEMES.md "Security"). MiniJinja charges one unit per instruction
/// and about one per 64 bytes allocated: the budget bounds both the time and the memory (~64 MB) of a template that
/// loops without end. The default theme uses ~1,600 on its heaviest page with the sample data (22/11/2026), and must
/// stay under a tenth of the budget (test `the_default_theme_renders_within_a_tenth_of_the_budget`).
pub const DEFAULT_FUEL: u64 = 1_000_000;
/// Largest page a theme may produce: the rendering stops beyond it (same bound as a page cache entry).
pub const MAX_PAGE_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum ThemeError {
  #[error("theme \"{0}\" not found")]
  Missing(String),
  #[error("invalid theme \"{theme}\": {reason}")]
  Invalid { theme: String, reason: String },
  #[error(
    "incompatible theme \"{theme}\": api_version {found} (this server supports version {API_VERSION})"
  )]
  Incompatible { theme: String, found: u32 },
  #[error("template: {0}")]
  Template(String),
  #[error(transparent)]
  Io(#[from] std::io::Error),
}

impl From<ThemeError> for crate::error::AppError {
  fn from(e: ThemeError) -> Self {
    Self::Internal(anyhow::anyhow!(e))
  }
}

/// Content of `theme.toml`.
#[derive(Debug, Clone, Deserialize, Serialize, ToSchema)]
pub struct Manifest {
  pub name: String,
  pub version: String,
  #[serde(default)]
  pub author: Option<String>,
  #[serde(default)]
  pub description: Option<String>,
  /// Targeted data contract version.
  pub api_version: u32,
  /// Theme whose non-overridden files are inherited.
  #[serde(default)]
  pub parent: Option<String>,
}

/// Where a theme comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum ThemeOrigin {
  /// Shipped with kura-cms (`default`, the themes of `BUNDLED_THEMES_DIR`). Read only for the administration (neither
  /// updated nor removed from it).
  System,
  /// Any other theme of `THEMES_DIR` (installed from the administration, or copied there by hand): can be updated and
  /// removed there.
  Installed,
}

#[derive(Debug, Clone)]
pub struct ThemeDir {
  pub name: String,
  pub root: PathBuf,
  pub manifest: Manifest,
}

/// Folder of `THEMES_DIR` reserved to the server-rendered administration pages (`admin::pages`):
/// it is not a site theme (neither activatable, nor a parent, nor served under `/themes/…`).
pub const ADMIN_PAGES_DIR: &str = "admin";

/// Names that are not themes: the administration pages, and two paths of the theme API (`/api/themes/installation`,
/// `/api/themes/uploads/…`) that a theme of that name would be hidden by.
const RESERVED_NAMES: [&str; 3] = [ADMIN_PAGES_DIR, "installation", "uploads"];

/// Theme name: lowercase letters, digits, `-` and `_` (never a path separator), except the reserved names.
pub fn valid_theme_name(name: &str) -> bool {
  !name.is_empty()
    && !RESERVED_NAMES.contains(&name)
    && name.len() <= 50
    && name
      .bytes()
      .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

/// Safe relative path: non-empty segments, no `..`, no leading dot, no Windows separator.
pub(crate) fn safe_relative(rel: &str) -> bool {
  !rel.is_empty()
    && !rel.contains(['\\', '\0'])
    && rel
      .split('/')
      .all(|seg| !seg.is_empty() && !seg.starts_with('.'))
}

/// A theme ready to produce pages: inheritance chain, MiniJinja environment and settings.
pub struct Theme {
  pub name: String,
  pub chain: Vec<ThemeDir>,
  env: Environment<'static>,
  pub schema: SettingsSchema,
  /// Message catalogs (`locales/*.ftl`) of the chain.
  pub messages: Arc<messages::Messages>,
}

impl Theme {
  pub fn manifest(&self) -> &Manifest {
    &self.chain[0].manifest
  }

  /// Renders a page, within the fuel budget and [`MAX_PAGE_BYTES`].
  pub fn render(&self, template: &str, ctx: Value) -> Result<String, ThemeError> {
    let tpl = self
      .env
      .get_template(template)
      .map_err(|e| ThemeError::Template(describe(&e)))?;
    let mut out = CappedWriter::new(MAX_PAGE_BYTES);
    let captured = tpl.render_captured_to(ctx, &mut out).map_err(|e| {
      ThemeError::Template(if out.overflowed {
        format!(
          "{template}: page larger than {} MB",
          MAX_PAGE_BYTES / (1024 * 1024)
        )
      } else if e.kind() == ErrorKind::OutOfFuel {
        format!(
          "{template}: rendering budget exceeded (THEME_FUEL): {}",
          describe(&e)
        )
      } else {
        describe(&e)
      })
    })?;
    if let Some((used, _)) = captured.state().fuel_levels() {
      tracing::debug!(theme = %self.name, template, fuel = used, "page rendered");
    }
    drop(captured);
    String::from_utf8(out.buf)
      .map_err(|_| ThemeError::Template(format!("{template}: invalid UTF-8")))
  }

  /// Effective settings: validated stored values, otherwise the schema defaults.
  pub fn settings(
    &self,
    stored: Option<&serde_json::Value>,
  ) -> serde_json::Map<String, serde_json::Value> {
    self.schema.resolve(stored)
  }

  /// Effective settings in a language: translatable texts in `locale` when they are translated (see
  /// [`SettingsSchema::resolve_in`]).
  pub fn settings_in(
    &self,
    stored: Option<&serde_json::Value>,
    translations: Option<&serde_json::Value>,
    locale: &str,
  ) -> serde_json::Map<String, serde_json::Value> {
    self.schema.resolve_in(stored, translations, locale)
  }

  /// Checks that every template of the chain compiles (fails fast at startup).
  fn check_templates(&self) -> Result<(), ThemeError> {
    fn walk(dir: &Path, base: &Path, out: &mut Vec<String>) -> std::io::Result<()> {
      for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
          walk(&path, base, out)?;
        } else if let Ok(rel) = path.strip_prefix(base) {
          out.push(rel.to_string_lossy().replace('\\', "/"));
        }
      }
      Ok(())
    }
    for dir in &self.chain {
      let base = dir.root.join("templates");
      if !base.is_dir() {
        continue;
      }
      let mut names = Vec::new();
      walk(&base, &base, &mut names)?;
      for name in names.into_iter().filter(|n| n.ends_with(".html")) {
        self
          .env
          .get_template(&name)
          .map_err(|e| ThemeError::Template(format!("{}/{name} : {}", dir.name, describe(&e))))?;
      }
    }
    Ok(())
  }
}

/// Output of a rendering, refused beyond `max` bytes (the rendering stops at once).
struct CappedWriter {
  buf: Vec<u8>,
  max: usize,
  overflowed: bool,
}

impl CappedWriter {
  fn new(max: usize) -> Self {
    Self {
      buf: Vec::with_capacity(16 * 1024),
      max,
      overflowed: false,
    }
  }
}

impl std::io::Write for CappedWriter {
  fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
    if self.buf.len() + data.len() > self.max {
      self.overflowed = true;
      return Err(std::io::Error::other("page too large"));
    }
    self.buf.extend_from_slice(data);
    Ok(data.len())
  }

  fn flush(&mut self) -> std::io::Result<()> {
    Ok(())
  }
}

/// Readable message, with the cause and the line when MiniJinja knows them.
pub(crate) fn describe(e: &TemplateError) -> String {
  let mut msg = e.to_string();
  let mut source = std::error::Error::source(e);
  while let Some(s) = source {
    msg.push_str(&format!(" ({s})"));
    source = s.source();
  }
  msg
}

pub(crate) fn load_template(
  roots: &[PathBuf],
  name: &str,
) -> Result<Option<String>, TemplateError> {
  if !safe_relative(name) {
    return Err(TemplateError::new(
      ErrorKind::InvalidOperation,
      format!("invalid template name: {name}"),
    ));
  }
  for root in roots {
    match std::fs::read_to_string(root.join(name)) {
      Ok(text) => return Ok(Some(text)),
      Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
      Err(e) => {
        return Err(TemplateError::new(
          ErrorKind::InvalidOperation,
          format!("reading {name}: {e}"),
        ));
      }
    }
  }
  Ok(None)
}

pub struct Themes {
  /// `THEMES_DIR`: `default`, the administration pages, the installed themes.
  dir: PathBuf,
  /// Folders looked up before `dir` for every theme but the system ones: the staging folder of an upload being
  /// checked (`install.rs`), so that it is seen as it would be once installed.
  staging: Vec<PathBuf>,
  /// Names of the themes shipped with the server (`default` and the bundled ones): never replaced nor removed.
  system: Vec<String>,
  /// Themes can be installed from the administration (`THEME_INSTALL`).
  installable: bool,
  reload: bool,
  fuel: u64,
  cache: RwLock<HashMap<String, Arc<Theme>>>,
}

impl Themes {
  pub fn new(dir: PathBuf, reload: bool) -> Self {
    Self {
      dir,
      staging: Vec::new(),
      system: vec![DEFAULT_THEME.to_owned()],
      installable: false,
      reload,
      fuel: DEFAULT_FUEL,
      cache: RwLock::new(HashMap::new()),
    }
  }

  /// Allows installing themes from the administration (into `THEMES_DIR`).
  pub fn with_install(mut self, installable: bool) -> Self {
    self.installable = installable;
    self
  }

  /// Marks these names as shipped with the server (`BUNDLED_THEMES_DIR`, see [`install::sync_bundled`]).
  pub fn with_system(mut self, names: impl IntoIterator<Item = String>) -> Self {
    for name in names {
      if !self.system.contains(&name) {
        self.system.push(name);
      }
    }
    self
  }

  /// The folder themes are installed into (`THEMES_DIR`), if installation is enabled.
  pub fn installed_dir(&self) -> Option<&Path> {
    self.installable.then_some(self.dir.as_path())
  }

  /// Same folder, with `staging` looked up first and no cache: checks an uploaded theme (and the themes inheriting
  /// from it) as it would be once installed (`install.rs`).
  pub(crate) fn with_staging(&self, staging: PathBuf) -> Themes {
    Themes {
      dir: self.dir.clone(),
      staging: vec![staging],
      system: self.system.clone(),
      installable: self.installable,
      reload: true,
      fuel: self.fuel,
      cache: RwLock::new(HashMap::new()),
    }
  }

  /// Forgets every compiled theme (after an installation, an update or a removal).
  pub fn forget(&self) {
    if let Ok(mut cache) = self.cache.write() {
      cache.clear();
    }
  }

  /// The folder holding theme `name` and where it comes from. A system theme is only ever read from `THEMES_DIR`
  /// (an upload never stands in for it); another one from the staging folder first, if any.
  pub fn locate(&self, name: &str) -> Option<(PathBuf, ThemeOrigin)> {
    if !valid_theme_name(name) {
      return None;
    }
    let system = self.system.iter().any(|s| s == name);
    let origin = if system {
      ThemeOrigin::System
    } else {
      ThemeOrigin::Installed
    };
    let staging: &[PathBuf] = if system { &[] } else { &self.staging };
    staging
      .iter()
      .chain(std::iter::once(&self.dir))
      .map(|d| d.join(name))
      .find(|root| root.join("theme.toml").is_file())
      .map(|root| (root, origin))
  }

  /// Every theme name of every folder (a hidden duplicate only once).
  fn names(&self) -> Vec<String> {
    let mut out: Vec<String> = std::iter::once(&self.dir)
      .chain(&self.staging)
      .flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten())
      .filter_map(|e| {
        let name = e.file_name().to_str()?.to_owned();
        (valid_theme_name(&name) && e.path().join("theme.toml").is_file()).then_some(name)
      })
      .collect();
    out.sort();
    out.dedup();
    out
  }

  /// Fuel of one rendering (see [`DEFAULT_FUEL`]).
  pub fn with_fuel(mut self, fuel: u64) -> Self {
    self.fuel = fuel.max(1);
    self
  }

  pub fn dir(&self) -> &Path {
    &self.dir
  }

  /// Reads a theme's manifest and checks its compatibility.
  fn load_dir(&self, name: &str) -> Result<ThemeDir, ThemeError> {
    if !valid_theme_name(name) {
      return Err(ThemeError::Invalid {
        theme: name.into(),
        reason: "invalid name".into(),
      });
    }
    let Some((root, _)) = self.locate(name) else {
      return Err(ThemeError::Missing(name.into()));
    };
    let text = match std::fs::read_to_string(root.join("theme.toml")) {
      Ok(t) => t,
      Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
        return Err(ThemeError::Missing(name.into()));
      }
      Err(e) => return Err(e.into()),
    };
    let manifest: Manifest = toml::from_str(&text).map_err(|e| ThemeError::Invalid {
      theme: name.into(),
      reason: format!("theme.toml : {e}"),
    })?;
    if manifest.name != name {
      return Err(ThemeError::Invalid {
        theme: name.into(),
        reason: format!(
          "the manifest name (\"{}\") must be the folder name",
          manifest.name
        ),
      });
    }
    if manifest.api_version != API_VERSION {
      return Err(ThemeError::Incompatible {
        theme: name.into(),
        found: manifest.api_version,
      });
    }
    Ok(ThemeDir {
      name: name.into(),
      root,
      manifest,
    })
  }

  /// Theme, its parents, then `default` (without duplicates or cycles).
  fn chain(&self, name: &str) -> Result<Vec<ThemeDir>, ThemeError> {
    let mut chain: Vec<ThemeDir> = Vec::new();
    let mut next = Some(name.to_owned());
    while let Some(current) = next.take() {
      if chain.len() >= MAX_CHAIN || chain.iter().any(|d| d.name == current) {
        return Err(ThemeError::Invalid {
          theme: name.into(),
          reason: "inheritance too deep or circular".into(),
        });
      }
      let dir = self.load_dir(&current)?;
      next = dir.manifest.parent.clone();
      chain.push(dir);
    }
    if !chain.iter().any(|d| d.name == DEFAULT_THEME) {
      chain.push(self.load_dir(DEFAULT_THEME)?);
    }
    Ok(chain)
  }

  fn build(&self, name: &str) -> Result<Theme, ThemeError> {
    let chain = self.chain(name)?;
    let roots: Vec<PathBuf> = chain.iter().map(|d| d.root.join("templates")).collect();
    let mut env = Environment::new();
    env.set_undefined_behavior(UndefinedBehavior::Chainable);
    env.set_fuel(Some(self.fuel));
    env.set_loader(move |template| load_template(&roots, template));
    let assets: Vec<(String, PathBuf)> = chain
      .iter()
      .map(|d| (d.name.clone(), d.root.join("assets")))
      .collect();
    functions::register(&mut env, Arc::new(assets));
    let messages = messages::Messages::load(&chain).map_err(|reason| ThemeError::Invalid {
      theme: name.into(),
      reason,
    })?;
    let messages = Arc::new(messages);
    functions::register_messages(&mut env, messages.clone());
    let schema = chain
      .iter()
      .find_map(|d| SettingsSchema::load(&d.root.join("settings.schema.json")).transpose())
      .transpose()
      .map_err(|reason| ThemeError::Invalid {
        theme: name.into(),
        reason,
      })?
      .unwrap_or_default();
    Ok(Theme {
      name: name.into(),
      chain,
      env,
      schema,
      messages,
    })
  }

  /// Ready-to-use theme (cached, except in reload mode).
  pub fn get(&self, name: &str) -> Result<Arc<Theme>, ThemeError> {
    if !self.reload
      && let Some(t) = self.cache.read().map_err(|_| poisoned())?.get(name)
    {
      return Ok(t.clone());
    }
    let theme = Arc::new(self.build(name)?);
    if !self.reload {
      self
        .cache
        .write()
        .map_err(|_| poisoned())?
        .insert(name.into(), theme.clone());
    }
    Ok(theme)
  }

  /// Requested theme, or `default` if it is missing, broken or incompatible (safety net).
  pub fn active(&self, requested: Option<&str>) -> Result<Arc<Theme>, ThemeError> {
    let name = requested
      .filter(|n| valid_theme_name(n))
      .unwrap_or(DEFAULT_THEME);
    match self.get(name) {
      Ok(theme) => Ok(theme),
      Err(e) if name != DEFAULT_THEME => {
        tracing::error!(theme = name, error = %e, "unusable theme: falling back to the default theme");
        self.get(DEFAULT_THEME)
      }
      Err(e) => Err(e),
    }
  }

  /// Call at startup: the `default` theme must exist and all its templates must compile.
  pub fn validate(&self) -> Result<(), ThemeError> {
    self.build(DEFAULT_THEME)?.check_templates()
  }

  /// Path of a theme's `assets` file, provided it stays inside the `assets` folder.
  pub fn asset(&self, theme: &str, rel: &str) -> Option<PathBuf> {
    if !valid_theme_name(theme) || !safe_relative(rel) {
      return None;
    }
    let (root, _) = self.locate(theme)?;
    let base = root.join("assets").canonicalize().ok()?;
    let file = base.join(rel).canonicalize().ok()?;
    (file.starts_with(&base) && file.is_file()).then_some(file)
  }

  /// Every folder containing a `theme.toml`, valid or not (with the rejection reason), in alphabetical order.
  pub fn list_all(&self) -> Vec<(String, Result<Manifest, String>)> {
    self
      .names()
      .into_iter()
      .map(|name| {
        let result = self
          .load_dir(&name)
          .map(|d| d.manifest)
          .map_err(|e| e.to_string());
        (name, result)
      })
      .collect()
  }

  /// Names of the themes whose inheritance chain includes `name` (`name` excluded), valid or not.
  pub fn inheriting_from(&self, name: &str) -> Vec<String> {
    self
      .names()
      .into_iter()
      .filter(|other| other != name)
      .filter(|other| {
        // Walks the parents by manifest only (a broken theme further up still counts).
        let mut current = other.clone();
        for _ in 0..MAX_CHAIN {
          match self.load_dir(&current).ok().and_then(|d| d.manifest.parent) {
            Some(parent) if parent == name => return true,
            Some(parent) => current = parent,
            None => return false,
          }
        }
        false
      })
      .collect()
  }

  /// Full check of a theme (manifest, inheritance, settings **and compilation of every template**):
  /// to do before activating it, so that a theme that does not render is never put online.
  pub fn check(&self, name: &str) -> Result<(), ThemeError> {
    self.build(name)?.check_templates()
  }

  /// Manifests of the installed and valid themes, in alphabetical order.
  pub fn list(&self) -> Vec<Manifest> {
    self
      .names()
      .into_iter()
      .filter_map(|name| self.load_dir(&name).ok())
      .map(|d| d.manifest)
      .collect()
  }
}

fn poisoned() -> ThemeError {
  ThemeError::Invalid {
    theme: "cache".into(),
    reason: "poisoned cache lock".into(),
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use minijinja::context;

  fn write(root: &Path, rel: &str, body: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, body).unwrap();
  }

  fn manifest(name: &str, extra: &str) -> String {
    format!("name = \"{name}\"\nversion = \"1.0.0\"\napi_version = 1\n{extra}\n")
  }

  /// A themes folder with a minimal `default`.
  fn themes_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "default/theme.toml", &manifest("default", ""));
    write(
      dir.path(),
      "default/templates/base.html",
      "<base>{% block c %}default{% endblock %}</base>",
    );
    write(
      dir.path(),
      "default/templates/home.html",
      "{% extends 'base.html' %}{% block c %}home-default{% endblock %}",
    );
    write(dir.path(), "default/templates/404.html", "404-default");
    write(dir.path(), "default/assets/style.css", "body{}");
    dir
  }

  fn render(t: &Theme, name: &str) -> String {
    t.render(name, context! {}).unwrap()
  }

  #[test]
  fn default_theme_is_validated_and_required() {
    let dir = themes_dir();
    let themes = Themes::new(dir.path().to_path_buf(), false);
    themes.validate().unwrap();
    assert_eq!(
      render(&themes.get("default").unwrap(), "home.html"),
      "<base>home-default</base>"
    );

    let empty = tempfile::tempdir().unwrap();
    let err = Themes::new(empty.path().to_path_buf(), false)
      .validate()
      .unwrap_err();
    assert!(
      matches!(err, ThemeError::Missing(ref n) if n == "default"),
      "{err}"
    );
  }

  #[test]
  fn a_syntax_error_in_the_default_theme_fails_fast() {
    let dir = themes_dir();
    write(
      dir.path(),
      "default/templates/photo.html",
      "{% if %}broken{% endif %",
    );
    let err = Themes::new(dir.path().to_path_buf(), false)
      .validate()
      .unwrap_err();
    assert!(
      matches!(err, ThemeError::Template(ref m) if m.contains("photo.html")),
      "{err}"
    );
  }

  #[test]
  fn child_theme_overrides_only_what_it_changes() {
    let dir = themes_dir();
    write(
      dir.path(),
      "sombre/theme.toml",
      &manifest("sombre", "parent = \"default\""),
    );
    write(dir.path(), "sombre/templates/404.html", "404-sombre");
    write(dir.path(), "sombre/assets/extra.css", "x{}");
    let themes = Themes::new(dir.path().to_path_buf(), false);
    let t = themes.get("sombre").unwrap();
    assert_eq!(
      render(&t, "404.html"),
      "404-sombre",
      "overridden by the child"
    );
    assert_eq!(
      render(&t, "home.html"),
      "<base>home-default</base>",
      "inherited from the parent"
    );
    assert_eq!(
      t.chain.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(),
      ["sombre", "default"]
    );

    // A parent template that extends base.html uses the child's base.html if it exists.
    write(
      dir.path(),
      "sombre/templates/base.html",
      "<sombre>{% block c %}{% endblock %}</sombre>",
    );
    let t = Themes::new(dir.path().to_path_buf(), false)
      .get("sombre")
      .unwrap();
    assert_eq!(render(&t, "home.html"), "<sombre>home-default</sombre>");

    // Assets: the child first, otherwise the parent.
    let asset = |theme: &str, rel: &str| {
      themes
        .asset(theme, rel)
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
    };
    assert_eq!(asset("sombre", "extra.css").as_deref(), Some("extra.css"));
    assert_eq!(asset("default", "style.css").as_deref(), Some("style.css"));
    assert_eq!(
      asset("sombre", "style.css"),
      None,
      "each asset URL designates a precise theme"
    );
  }

  #[test]
  fn invalid_themes_are_refused_with_a_clear_reason() {
    let dir = themes_dir();
    write(
      dir.path(),
      "futur/theme.toml",
      &manifest("futur", "").replace("api_version = 1", "api_version = 2"),
    );
    write(
      dir.path(),
      "autre/theme.toml",
      &manifest("pas-le-meme-nom", ""),
    );
    write(dir.path(), "a/theme.toml", &manifest("a", "parent = \"b\""));
    write(dir.path(), "b/theme.toml", &manifest("b", "parent = \"a\""));
    write(
      dir.path(),
      "cassé/theme.toml",
      "ceci n'est pas du toml = = =",
    );
    let themes = Themes::new(dir.path().to_path_buf(), false);
    assert!(matches!(
      themes.get("futur"),
      Err(ThemeError::Incompatible { found: 2, .. })
    ));
    assert!(matches!(
      themes.get("autre"),
      Err(ThemeError::Invalid { .. })
    ));
    assert!(
      matches!(themes.get("a"), Err(ThemeError::Invalid { ref reason, .. }) if reason.contains("circular"))
    );
    assert!(matches!(
      themes.get("inexistant"),
      Err(ThemeError::Missing(_))
    ));
    assert!(
      matches!(themes.get("../default"), Err(ThemeError::Invalid { .. })),
      "no path in a theme name"
    );
    assert!(themes.get("cassé").is_err());
  }

  #[test]
  fn a_broken_active_theme_falls_back_to_default() {
    let dir = themes_dir();
    write(
      dir.path(),
      "futur/theme.toml",
      &manifest("futur", "").replace("api_version = 1", "api_version = 9"),
    );
    let themes = Themes::new(dir.path().to_path_buf(), false);
    assert_eq!(themes.active(Some("futur")).unwrap().name, "default");
    assert_eq!(themes.active(Some("inexistant")).unwrap().name, "default");
    assert_eq!(themes.active(Some("../../etc")).unwrap().name, "default");
    assert_eq!(themes.active(None).unwrap().name, "default");
    // If `default` itself is broken, it is not hidden.
    std::fs::remove_file(dir.path().join("default/theme.toml")).unwrap();
    assert!(
      Themes::new(dir.path().to_path_buf(), false)
        .active(Some("futur"))
        .is_err()
    );
  }

  #[test]
  fn templates_cannot_escape_their_folder() {
    let dir = themes_dir();
    write(dir.path(), "secret.html", "SECRET");
    let t = Themes::new(dir.path().to_path_buf(), false)
      .get("default")
      .unwrap();
    for name in [
      "../secret.html",
      "../../secret.html",
      "/etc/passwd",
      "a\\b.html",
      ".cache/x.html",
    ] {
      assert!(t.render(name, context! {}).is_err(), "{name}");
    }
    let t2 = t.render("{% include '../secret.html' %}", context! {});
    assert!(t2.is_err(), "{t2:?}");
  }

  #[test]
  fn assets_cannot_escape_through_paths_or_symlinks() {
    let dir = themes_dir();
    write(dir.path(), "default/theme-secret.txt", "SECRET");
    #[cfg(unix)]
    std::os::unix::fs::symlink(
      dir.path().join("default/theme.toml"),
      dir.path().join("default/assets/lien.css"),
    )
    .unwrap();
    let themes = Themes::new(dir.path().to_path_buf(), false);
    assert!(themes.asset("default", "style.css").is_some());
    for rel in [
      "../theme.toml",
      "../theme-secret.txt",
      "/etc/passwd",
      ".hidden",
      "a//b",
      "",
      "sous/../../theme.toml",
    ] {
      assert!(themes.asset("default", rel).is_none(), "{rel:?}");
    }
    #[cfg(unix)]
    assert!(
      themes.asset("default", "lien.css").is_none(),
      "a symbolic link must not leave the assets folder"
    );
    assert!(themes.asset("../default", "style.css").is_none());
    assert!(themes.asset("inexistant", "style.css").is_none());
  }

  #[test]
  fn reload_mode_sees_changes_and_cache_mode_does_not() {
    let dir = themes_dir();
    let cached = Themes::new(dir.path().to_path_buf(), false);
    let live = Themes::new(dir.path().to_path_buf(), true);
    assert_eq!(
      render(&cached.get("default").unwrap(), "404.html"),
      "404-default"
    );
    assert_eq!(
      render(&live.get("default").unwrap(), "404.html"),
      "404-default"
    );
    write(dir.path(), "default/templates/404.html", "404-changed");
    assert_eq!(
      render(&live.get("default").unwrap(), "404.html"),
      "404-changed",
      "hot reload"
    );
    assert_eq!(
      render(&cached.get("default").unwrap(), "404.html"),
      "404-default",
      "cached"
    );
  }

  #[test]
  fn lists_installed_themes() {
    let dir = themes_dir();
    write(
      dir.path(),
      "sombre/theme.toml",
      &manifest("sombre", "parent = \"default\""),
    );
    write(
      dir.path(),
      "futur/theme.toml",
      &manifest("futur", "").replace("api_version = 1", "api_version = 3"),
    );
    write(dir.path(), "dossier-sans-manifeste/readme.txt", "x");
    let names: Vec<String> = Themes::new(dir.path().to_path_buf(), false)
      .list()
      .into_iter()
      .map(|m| m.name)
      .collect();
    assert_eq!(
      names,
      ["default", "sombre"],
      "invalid or incompatible themes are not listed"
    );
  }
}

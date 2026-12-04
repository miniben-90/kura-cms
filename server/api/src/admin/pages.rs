//! MiniJinja templates of the server-rendered administration pages (login, console, messages).
//!
//! They live on disk in `{THEMES_DIR}/admin/templates` (stylesheet: `{THEMES_DIR}/admin/assets`), like
//! themes, but with an environment **separate** from the theme engine: no inheritance, no site functions
//! (`url_for`, `site`…), and the login page stays usable even if the active theme is broken.
//! The name `admin` is reserved (`theme::ADMIN_PAGES_DIR`): no site theme can use it.
//!
//! - Automatic escaping (`.html`): every value from outside is escaped by MiniJinja.
//! - `THEME_RELOAD=true`: templates are re-read on every request; otherwise compiled once.
//! - At startup, [`AdminPages::validate`] rejects a missing folder or a template that does not compile.
//! - Texts: Fluent catalogs `{THEMES_DIR}/admin/locales/<code>.ftl` (`t("key")`, same engine as themes); the language
//!   is chosen per request (`admin::language`, see `docs/I18N.md`).

use std::{
  path::{Path, PathBuf},
  sync::{Arc, RwLock},
};

use minijinja::{Environment, UndefinedBehavior, Value, context};

use crate::{
  error::AppError,
  i18n,
  theme::{
    ADMIN_PAGES_DIR,
    functions::{html_formatter, register_messages},
    load_template,
    messages::{Arg, Messages},
    safe_relative,
  },
};

/// Language of the interface when nothing else matches.
pub const FALLBACK_LANGUAGE: &str = "en";

/// Environment and catalogs, built together.
struct Built {
  env: Environment<'static>,
  messages: Arc<Messages>,
}

/// Required templates (checked at startup, in addition to compiling every file of the folder).
const REQUIRED: [&str; 4] = ["base.html", "login.html", "console.html", "message.html"];

/// Stylesheet served under `/admin/assets/style.css`.
pub const STYLESHEET: &str = "style.css";

pub struct AdminPages {
  root: PathBuf,
  reload: bool,
  cache: RwLock<Option<Arc<Built>>>,
}

impl AdminPages {
  pub fn new(themes_dir: &Path, reload: bool) -> Self {
    Self {
      root: themes_dir.join(ADMIN_PAGES_DIR),
      reload,
      cache: RwLock::new(None),
    }
  }

  pub fn dir(&self) -> &Path {
    &self.root
  }

  fn build(&self) -> Result<Built, String> {
    let messages = Arc::new(Messages::load_dirs(&[(ADMIN_PAGES_DIR, &self.root)])?);
    let mut env = Environment::new();
    // A missing variable is still an error (typo), but `{% if error %}` is allowed.
    env.set_undefined_behavior(UndefinedBehavior::SemiStrict);
    let roots = vec![self.root.join("templates")];
    env.set_loader(move |name| load_template(&roots, name));
    // Same escaping as themes (`& < > " '`, without `/` → `&#x2f;`): echoed URLs (`next`) stay readable.
    env.set_formatter(html_formatter);
    register_messages(&mut env, messages.clone());
    Ok(Built { env, messages })
  }

  fn built(&self) -> Result<Arc<Built>, AppError> {
    let build = || {
      self
        .build()
        .map(Arc::new)
        .map_err(|e| AppError::Internal(anyhow::anyhow!("administration pages: {e}")))
    };
    if self.reload {
      return build();
    }
    let poisoned = || AppError::Internal(anyhow::anyhow!("administration pages lock"));
    if let Some(b) = self.cache.read().map_err(|_| poisoned())?.as_ref() {
      return Ok(b.clone());
    }
    let b = build()?;
    *self.cache.write().map_err(|_| poisoned())? = Some(b.clone());
    Ok(b)
  }

  /// Languages that have a catalog (at least the fallback language).
  pub fn languages(&self) -> Vec<String> {
    let mut out: Vec<String> = self
      .built()
      .map(|b| {
        b.messages
          .locales()
          .into_iter()
          .map(str::to_owned)
          .collect()
      })
      .unwrap_or_default();
    if !out.iter().any(|l| l == FALLBACK_LANGUAGE) {
      out.push(FALLBACK_LANGUAGE.to_owned());
    }
    out
  }

  /// Text `key` of the catalogs in `locale` (then `en`); otherwise the key.
  pub fn t(&self, locale: &str, key: &str, args: &[(String, Arg)]) -> String {
    self
      .built()
      .ok()
      .and_then(|b| b.messages.format(&[locale], key, args))
      .unwrap_or_else(|| key.to_owned())
  }

  /// Call at startup: the required templates exist and **all** `.html` files of the folder compile.
  pub fn validate(&self) -> Result<(), String> {
    let dir = self.root.join("templates");
    let env = self.build()?.env;
    let mut names: Vec<String> = std::fs::read_dir(&dir)
      .map_err(|e| format!("{} : {e}", dir.display()))?
      .flatten()
      .filter_map(|e| e.file_name().into_string().ok())
      .filter(|n| n.ends_with(".html"))
      .collect();
    names.sort();
    for required in REQUIRED {
      if !names.iter().any(|n| n == required) {
        return Err(format!(
          "missing template: {}",
          dir.join(required).display()
        ));
      }
    }
    for name in &names {
      env
        .get_template(name)
        .map_err(|e| format!("{name} : {}", crate::theme::describe(&e)))?;
    }
    if self.asset(STYLESHEET).is_none() {
      return Err(format!(
        "missing stylesheet: {}",
        self.root.join("assets").join(STYLESHEET).display()
      ));
    }
    Ok(())
  }

  /// Renders `name` in `locale` with `ctx`, plus the common variables `title`, `css` (versioned stylesheet URL)
  /// and `locale`.
  pub fn render(
    &self,
    name: &str,
    locale: &str,
    title: &str,
    ctx: Value,
  ) -> Result<String, AppError> {
    let built = self.built()?;
    // URL built here (fixed path + number): marked safe to avoid `&#x2f;` in the attribute.
    let css = Value::from_safe_string(format!(
      "/admin/assets/{STYLESHEET}?v={}",
      self.version(STYLESHEET)
    ));
    let languages = i18n::RenderLanguages {
      locale: locale.to_owned(),
      default: FALLBACK_LANGUAGE.to_owned(),
    };
    i18n::with_render_languages(languages, || {
      built
        .env
        .get_template(name)
        .and_then(|t| t.render(context! { title, css, locale, ..ctx }))
    })
    .map_err(|e| {
      AppError::Internal(anyhow::anyhow!(
        "administration page {name}: {}",
        crate::theme::describe(&e)
      ))
    })
  }

  /// File of `assets/`, provided it stays inside (no `..`, no link pointing outside).
  pub fn asset(&self, rel: &str) -> Option<PathBuf> {
    if !safe_relative(rel) {
      return None;
    }
    let base = self.root.join("assets").canonicalize().ok()?;
    let file = base.join(rel).canonicalize().ok()?;
    (file.starts_with(&base) && file.is_file()).then_some(file)
  }

  /// Version of an `assets/` file for the URL (`?v=`): modification time in seconds.
  fn version(&self, rel: &str) -> u64 {
    self
      .asset(rel)
      .and_then(|p| std::fs::metadata(p).ok())
      .and_then(|m| m.modified().ok())
      .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
      .map_or(0, |d| d.as_secs())
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn pages(dir: &Path) -> AdminPages {
    AdminPages::new(dir, false)
  }

  fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(ADMIN_PAGES_DIR).join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
  }

  fn complete(root: &Path) {
    write(
      root,
      "templates/base.html",
      "<title>{{ title }}</title><link href=\"{{ css }}\">{% block content %}{% endblock %}",
    );
    for page in ["login.html", "console.html", "message.html"] {
      write(
        root,
        &format!("templates/{page}"),
        "{% extends 'base.html' %}{% block content %}<input value=\"{{ email }}\">{% endblock %}",
      );
    }
    write(root, "assets/style.css", "body{}");
  }

  #[test]
  fn shipped_pages_are_valid() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../themes");
    pages(&dir).validate().unwrap();
  }

  #[test]
  fn validation_rejects_missing_or_broken_templates() {
    let tmp = tempfile::tempdir().unwrap();
    assert!(pages(tmp.path()).validate().is_err(), "missing folder");

    complete(tmp.path());
    pages(tmp.path()).validate().unwrap();

    write(tmp.path(), "templates/extra.html", "{% block content %}");
    let err = pages(tmp.path()).validate().unwrap_err();
    assert!(err.contains("extra.html"), "{err}");

    std::fs::remove_file(tmp.path().join("admin/templates/extra.html")).unwrap();
    std::fs::remove_file(tmp.path().join("admin/templates/console.html")).unwrap();
    assert!(
      pages(tmp.path())
        .validate()
        .unwrap_err()
        .contains("console.html")
    );
  }

  #[test]
  fn a_broken_catalog_is_rejected_at_startup() {
    let tmp = tempfile::tempdir().unwrap();
    complete(tmp.path());
    write(
      tmp.path(),
      "locales/fr.ftl",
      "login = {
",
    );
    let err = pages(tmp.path()).validate().unwrap_err();
    assert!(err.contains("admin/locales/fr.ftl"), "{err}");
  }

  #[test]
  fn values_are_escaped_and_the_stylesheet_is_versioned() {
    let tmp = tempfile::tempdir().unwrap();
    complete(tmp.path());
    let html = pages(tmp.path())
      .render(
        "login.html",
        "en",
        "Login",
        context! { email => "\"><script>alert('x')</script>" },
      )
      .unwrap();
    assert!(
      !html.contains("<script>")
        && html.contains("value=\"&quot;&gt;&lt;script&gt;alert(&#x27;x&#x27;)&lt;/script&gt;\""),
      "{html}"
    );
    assert!(
      html.contains("<link href=\"/admin/assets/style.css?v="),
      "{html}"
    );
  }

  #[test]
  fn assets_cannot_escape_their_folder() {
    let tmp = tempfile::tempdir().unwrap();
    complete(tmp.path());
    write(tmp.path(), "templates/secret.html", "x");
    let p = pages(tmp.path());
    assert!(p.asset("style.css").is_some());
    for bad in ["../templates/secret.html", "..", "", ".hidden", "a\\b"] {
      assert!(p.asset(bad).is_none(), "{bad:?}");
    }
  }
}

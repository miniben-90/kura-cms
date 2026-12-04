//! Message catalogs of themes (Fluent, `docs/I18N.md`): `themes/<name>/locales/<code>.ftl`.
//!
//! Lookup of `t("key")`: for each language of the chain (page language, its base language `pt-BR` → `pt`, default
//! language of the site, `en`), the active theme first, then its parents, then `default`. Missing everywhere: the key itself.
//! A catalog that does not parse makes the theme invalid (same rule as a broken template).

use std::{collections::HashMap, fmt, path::Path};

use fluent_bundle::{FluentArgs, FluentResource, FluentValue, concurrent::FluentBundle};

use super::ThemeDir;
use crate::i18n::is_valid_locale;

type Bundle = FluentBundle<FluentResource>;

/// Language used when nothing else has the message.
const LAST_RESORT: &str = "en";

/// Catalogs of a theme chain, by language.
#[derive(Default)]
pub struct Messages {
  /// Language → one bundle per theme of the chain that has a catalog for it, in chain order.
  by_locale: HashMap<String, Vec<Bundle>>,
}

impl fmt::Debug for Messages {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let mut locales: Vec<&String> = self.by_locale.keys().collect();
    locales.sort();
    f.debug_struct("Messages")
      .field("locales", &locales)
      .finish()
  }
}

/// Value of a `t()` argument.
pub enum Arg {
  Number(f64),
  Text(String),
}

impl Messages {
  /// Reads `locales/*.ftl` of each theme of the chain. Error: the faulty file and the reason.
  pub fn load(chain: &[ThemeDir]) -> Result<Self, String> {
    let dirs: Vec<(&str, &Path)> = chain
      .iter()
      .map(|d| (d.name.as_str(), d.root.as_path()))
      .collect();
    Self::load_dirs(&dirs)
  }

  /// Same as [`load`](Self::load) for folders given as (name, root): `<root>/locales/*.ftl`, in priority order.
  pub fn load_dirs(dirs: &[(&str, &Path)]) -> Result<Self, String> {
    let mut by_locale: HashMap<String, Vec<Bundle>> = HashMap::new();
    for (name, root) in dirs {
      let folder = root.join("locales");
      let Ok(entries) = std::fs::read_dir(&folder) else {
        continue;
      };
      let mut files: Vec<_> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
      files.sort();
      for path in files {
        let Some(code) = locale_of(&path) else {
          continue;
        };
        let bundle = load_bundle(&path, &code)
          .map_err(|reason| format!("{name}/locales/{}: {reason}", file_name(&path)))?;
        by_locale.entry(code).or_default().push(bundle);
      }
    }
    Ok(Self { by_locale })
  }

  /// Formatted message `key` in the first language of `locales` (then `en`) that has it; `None` if none has it.
  pub fn format(&self, locales: &[&str], key: &str, args: &[(String, Arg)]) -> Option<String> {
    self.lookup(locales, key, None, args)
  }

  /// Attribute `attr` of the message `key` (`key = …` then `    .attr = …` in Fluent), same fallbacks as
  /// [`format`](Self::format): the labels of the options of a `select` setting (`setting-layout.masonry`).
  pub fn format_attribute(&self, locales: &[&str], key: &str, attr: &str) -> Option<String> {
    self.lookup(locales, key, Some(attr), &[])
  }

  fn lookup(
    &self,
    locales: &[&str],
    key: &str,
    attr: Option<&str>,
    args: &[(String, Arg)],
  ) -> Option<String> {
    let mut fluent_args = FluentArgs::new();
    for (name, value) in args {
      match value {
        Arg::Number(n) => fluent_args.set(name.clone(), FluentValue::from(*n)),
        Arg::Text(t) => fluent_args.set(name.clone(), FluentValue::from(t.clone())),
      }
    }
    for code in fallback_chain(locales) {
      for bundle in self.by_locale.get(&code).into_iter().flatten() {
        let Some(message) = bundle.get_message(key) else {
          continue;
        };
        let pattern = match attr {
          None => message.value(),
          Some(a) => message.get_attribute(a).map(|at| at.value()),
        };
        let Some(pattern) = pattern else {
          continue;
        };
        let mut errors = Vec::new();
        let text = bundle.format_pattern(pattern, Some(&fluent_args), &mut errors);
        if !errors.is_empty() {
          tracing::warn!("message \"{key}\" ({code}): {errors:?}");
        }
        return Some(text.into_owned());
      }
    }
    None
  }

  /// Languages that have at least one catalog.
  pub fn locales(&self) -> Vec<&str> {
    let mut out: Vec<&str> = self.by_locale.keys().map(String::as_str).collect();
    out.sort_unstable();
    out
  }
}

/// `pt-BR`, `fr` → [`pt-BR`, `pt`, `fr`, `en`] (without duplicates).
fn fallback_chain(locales: &[&str]) -> Vec<String> {
  let mut out: Vec<String> = Vec::new();
  let mut push = |c: &str| {
    if !c.is_empty() && !out.iter().any(|o| o == c) {
      out.push(c.to_owned());
    }
  };
  for code in locales.iter().chain(std::iter::once(&LAST_RESORT)) {
    push(code);
    if let Some((base, _)) = code.split_once('-') {
      push(base);
    }
  }
  out
}

fn file_name(path: &Path) -> String {
  path
    .file_name()
    .map(|n| n.to_string_lossy().into_owned())
    .unwrap_or_default()
}

/// `fr.ftl` → `fr`; anything else (other extension, invalid code, symbolic link) is ignored.
fn locale_of(path: &Path) -> Option<String> {
  if path.extension()? != "ftl" || path.symlink_metadata().ok()?.file_type().is_symlink() {
    return None;
  }
  let code = path.file_stem()?.to_str()?;
  is_valid_locale(code).then(|| code.to_owned())
}

/// Maximum size of a catalog.
const MAX_CATALOG_BYTES: u64 = 512 * 1024;

fn load_bundle(path: &Path, code: &str) -> Result<Bundle, String> {
  let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
  if size > MAX_CATALOG_BYTES {
    return Err(format!("larger than {} KB", MAX_CATALOG_BYTES / 1024));
  }
  let source = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
  let resource = FluentResource::try_new(source).map_err(|(_, errors)| {
    let first = errors.first().map(|e| e.to_string()).unwrap_or_default();
    format!("syntax error ({first})")
  })?;
  let lang: unic_langid::LanguageIdentifier = code
    .parse()
    .map_err(|_| "invalid language code".to_owned())?;
  let mut bundle = Bundle::new_concurrent(vec![lang]);
  // HTML output: no Unicode isolation marks around arguments.
  bundle.set_use_isolating(false);
  bundle
    .add_resource(resource)
    .map_err(|errors| format!("{errors:?}"))?;
  Ok(bundle)
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::theme::Manifest;

  fn dir(root: &Path, name: &str, files: &[(&str, &str)]) -> ThemeDir {
    let r = root.join(name);
    std::fs::create_dir_all(r.join("locales")).unwrap();
    for (f, body) in files {
      std::fs::write(r.join("locales").join(f), body).unwrap();
    }
    ThemeDir {
      name: name.into(),
      root: r,
      manifest: Manifest {
        name: name.into(),
        version: "1".into(),
        author: None,
        description: None,
        api_version: 1,
        parent: None,
      },
    }
  }

  #[test]
  fn chain_languages_and_plurals() {
    let tmp = tempfile::tempdir().unwrap();
    let child = dir(tmp.path(), "child", &[("fr.ftl", "photos = Clichés\n")]);
    let default = dir(
      tmp.path(),
      "default",
      &[
        (
          "en.ftl",
          "photos = Photos\nphoto-count = { $count ->\n  [one] { $count } photo\n *[other] { $count } photos\n}\nonly-en = English\n",
        ),
        (
          "fr.ftl",
          "photos = Photos FR\nphoto-count = { $count ->\n  [one] { $count } photo\n *[other] { $count } photos\n}\nhello = Bonjour { $name }\n",
        ),
        ("notes.txt", "ignored"),
        // Not `FR.ftl`: same file as `fr.ftl` on case-insensitive file systems.
        ("fr_FR.ftl", "ignored = invalid code\n"),
      ],
    );
    let m = Messages::load(&[child, default]).unwrap();
    assert_eq!(m.locales(), ["en", "fr"]);
    let t = |locales: &[&str], key: &str, args: &[(String, Arg)]| m.format(locales, key, args);
    assert_eq!(
      t(&["fr"], "photos", &[]).as_deref(),
      Some("Clichés"),
      "child first"
    );
    assert_eq!(t(&["en"], "photos", &[]).as_deref(), Some("Photos"));
    assert_eq!(
      t(&["fr-CA"], "photos", &[]).as_deref(),
      Some("Clichés"),
      "base language"
    );
    assert_eq!(
      t(&["de", "fr"], "photos", &[]).as_deref(),
      Some("Clichés"),
      "site default"
    );
    assert_eq!(
      t(&["fr"], "only-en", &[]).as_deref(),
      Some("English"),
      "last resort: en"
    );
    assert_eq!(t(&["fr"], "missing", &[]), None);
    let n = |v: f64| vec![("count".to_owned(), Arg::Number(v))];
    assert_eq!(
      t(&["en"], "photo-count", &n(1.0)).as_deref(),
      Some("1 photo")
    );
    assert_eq!(
      t(&["en"], "photo-count", &n(3.0)).as_deref(),
      Some("3 photos")
    );
    assert_eq!(
      t(
        &["fr"],
        "hello",
        &[("name".to_owned(), Arg::Text("<b>".into()))]
      )
      .as_deref(),
      Some("Bonjour <b>"),
      "no isolation marks (escaping is the template's job)"
    );
  }

  #[test]
  fn a_broken_catalog_is_reported_with_its_file() {
    let tmp = tempfile::tempdir().unwrap();
    let broken = dir(tmp.path(), "broken", &[("en.ftl", "photos = {\n")]);
    let err = Messages::load(&[broken]).unwrap_err();
    assert!(
      err.starts_with("broken/locales/en.ftl: syntax error"),
      "{err}"
    );
  }

  /// Keys of a catalog: the lines `key = …` at the start of a line.
  fn keys_of(source: &str) -> Vec<String> {
    source
      .lines()
      .filter(|l| l.starts_with(|c: char| c.is_ascii_lowercase()))
      .filter_map(|l| l.split_once(" =").map(|(k, _)| k.to_owned()))
      .collect()
  }

  /// Every catalog of the bundled `default` theme parses, has only English keys, keeps the variables and the attributes of each message, and
  /// is complete, unless it refines a base catalog (`pt-PT.ftl` over `pt.ftl`). A broken catalog stops the server at startup.
  #[test]
  fn bundled_default_catalogs_match_english() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../themes/default/locales");
    let en_keys = keys_of(&std::fs::read_to_string(folder.join("en.ftl")).unwrap());
    let codes: Vec<String> = std::fs::read_dir(&folder)
      .unwrap()
      .filter_map(|e| locale_of(&e.unwrap().path()))
      .collect();
    assert!(codes.len() > 20, "{codes:?}");

    let mut args = FluentArgs::new();
    for (name, value) in [("title", "TITLE"), ("site", "SITE"), ("number", "02")] {
      args.set(name, FluentValue::from(value));
    }
    for (name, value) in [
      ("count", 5.0),
      ("page", 7.0),
      ("width", 4321.0),
      ("height", 1234.0),
    ] {
      args.set(name, FluentValue::from(value));
    }
    let render = |bundle: &Bundle, key: &str| -> Option<String> {
      let pattern = bundle.get_message(key)?.value()?;
      let mut errors = vec![];
      let out = bundle
        .format_pattern(pattern, Some(&args), &mut errors)
        .into_owned();
      assert!(errors.is_empty(), "{key}: {errors:?}");
      Some(out)
    };
    let en = load_bundle(&folder.join("en.ftl"), "en").unwrap();

    for code in &codes {
      let path = folder.join(format!("{code}.ftl"));
      let bundle = load_bundle(&path, code).unwrap_or_else(|e| panic!("{code}: {e}"));
      let keys = keys_of(&std::fs::read_to_string(&path).unwrap());
      for key in &keys {
        assert!(en_keys.contains(key), "{code}: unknown key {key}");
      }
      let refines_base = code
        .split_once('-')
        .is_some_and(|(base, _)| codes.iter().any(|c| c == base));
      if !refines_base {
        for key in &en_keys {
          assert!(keys.contains(key), "{code}: missing key {key}");
        }
      }
      for key in &keys {
        let (english, text) = (render(&en, key).unwrap(), render(&bundle, key).unwrap());
        assert!(!text.trim().is_empty(), "{code}: {key} is empty");
        for value in ["TITLE", "SITE", "02", "7", "4321", "1234", "5"] {
          if english.contains(value) {
            assert!(text.contains(value), "{code}: {key} lost {value:?}: {text}");
          }
        }
        if key == "not-found-title" {
          assert_eq!(text.matches('|').count(), 1, "{code}: {key}");
        }
        // Attributes (the options of a select setting: `setting-layout.masonry`): the same ones as in English, none empty.
        let attributes = |b: &Bundle| -> Vec<String> {
          let message = b.get_message(key).unwrap();
          message.attributes().map(|a| a.id().to_owned()).collect()
        };
        assert_eq!(
          attributes(&bundle),
          attributes(&en),
          "{code}: attributes of {key}"
        );
        for attribute in bundle.get_message(key).unwrap().attributes() {
          let mut errors = vec![];
          let out = bundle.format_pattern(attribute.value(), Some(&args), &mut errors);
          assert!(
            errors.is_empty() && !out.trim().is_empty(),
            "{code}: {key}.{}",
            attribute.id()
          );
        }
      }
    }
  }
}

//! Theme settings: schema (`settings.schema.json`) and validation of stored values.
//!
//! ```json
//! { "fields": [
//!   { "key": "accent_color", "type": "color", "label": "Accent color", "default": "#2f4fd8" },
//!   { "key": "photos_per_page", "type": "number", "default": 24, "min": 6, "max": 100 },
//!   { "key": "show_exif", "type": "boolean", "default": true },
//!   { "key": "layout", "type": "select", "options": ["masonry", "grid"], "default": "masonry" },
//!   { "key": "tagline", "type": "text", "translatable": true, "default": "" }
//! ] }
//! ```
//!
//! A `translatable` text field has one value per language: the stored value is the text of the **default** language,
//! the translations (`theme_settings.translations`, `{"en": {"tagline": "…"}}`) override it in the other ones, the same
//! model as photos and albums (`docs/I18N.md`, "Theme settings").
//!
//! Labels in several languages ([`SettingsSchema::labelled`]): the message `setting-<key>` of the theme catalogs
//! (`locales/*.ftl`) is the label of a field, its attributes the labels of a `select`'s options (`.masonry = Masonry`);
//! the schema's `label` is the fallback (`docs/THEMES.md`, "Settings").

use std::{collections::BTreeMap, path::Path};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use utoipa::ToSchema;

use super::messages::Messages;
use crate::i18n::{Languages, is_valid_locale};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum FieldKind {
  Text,
  Color,
  Number,
  Boolean,
  Select,
}

#[derive(Debug, Clone, Deserialize, Serialize, ToSchema)]
pub struct Field {
  pub key: String,
  #[serde(rename = "type")]
  pub kind: FieldKind,
  #[serde(default)]
  pub label: Option<String>,
  #[schema(value_type = Object)]
  pub default: Value,
  #[serde(default)]
  pub options: Vec<String>,
  #[serde(default)]
  pub min: Option<f64>,
  #[serde(default)]
  pub max: Option<f64>,
  /// `text` only: one value per site language (translations stored beside the value of the default language).
  #[serde(default)]
  pub translatable: bool,
  /// `select` only, in the API answer: the label of each option in the language asked for (the option itself when
  /// no catalog names it). Set by [`SettingsSchema::labelled`]; never taken from `settings.schema.json` (cleared by
  /// [`SettingsSchema::load`]).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub option_labels: Option<BTreeMap<String, String>>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, ToSchema)]
pub struct SettingsSchema {
  #[serde(default)]
  pub fields: Vec<Field>,
}

fn is_hex_color(s: &str) -> bool {
  s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

impl Field {
  /// What the field expects, for error messages.
  pub fn describe(&self) -> String {
    match self.kind {
      FieldKind::Text => "text of at most 500 characters".into(),
      FieldKind::Color => "color in #rrggbb format".into(),
      FieldKind::Boolean => "true or false".into(),
      FieldKind::Select => format!("one of: {}", self.options.join(", ")),
      FieldKind::Number => match (self.min, self.max) {
        (Some(a), Some(b)) => format!("number between {a} and {b}"),
        (Some(a), None) => format!("number of at least {a}"),
        (None, Some(b)) => format!("number of at most {b}"),
        (None, None) => "number".into(),
      },
    }
  }

  /// Is the value acceptable for this field?
  pub fn accepts(&self, v: &Value) -> bool {
    match (self.kind, v) {
      (FieldKind::Text, Value::String(s)) => s.chars().count() <= 500,
      (FieldKind::Color, Value::String(s)) => is_hex_color(s),
      (FieldKind::Number, Value::Number(n)) => n.as_f64().is_some_and(|x| {
        x.is_finite() && self.min.is_none_or(|m| x >= m) && self.max.is_none_or(|m| x <= m)
      }),
      (FieldKind::Boolean, Value::Bool(_)) => true,
      (FieldKind::Select, Value::String(s)) => self.options.contains(s),
      _ => false,
    }
  }
}

impl SettingsSchema {
  /// Reads the schema; `None` if the file does not exist. An invalid schema is an error.
  pub fn load(path: &Path) -> Result<Option<Self>, String> {
    let text = match std::fs::read_to_string(path) {
      Ok(t) => t,
      Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
      Err(e) => return Err(format!("{} : {e}", path.display())),
    };
    let mut schema: Self =
      serde_json::from_str(&text).map_err(|e| format!("{} : {e}", path.display()))?;
    for f in &mut schema.fields {
      f.option_labels = None;
      if f.key.is_empty()
        || !f
          .key
          .bytes()
          .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
      {
        return Err(format!(
          "{}: invalid setting key \"{}\"",
          path.display(),
          f.key
        ));
      }
      if f.translatable && f.kind != FieldKind::Text {
        return Err(format!(
          "{}: \"{}\" cannot be translatable (only text fields are)",
          path.display(),
          f.key
        ));
      }
      if !f.accepts(&f.default) {
        return Err(format!(
          "{}: the default value of \"{}\" is not valid",
          path.display(),
          f.key
        ));
      }
    }
    Ok(Some(schema))
  }

  /// Validates **entered** values (administration API): unlike [`resolve`](Self::resolve), which
  /// silently tolerates old data, an unknown key or an invalid value is an error,
  /// all reported at once.
  pub fn validate(&self, values: &Map<String, Value>) -> Result<Map<String, Value>, Vec<String>> {
    let mut errors = Vec::new();
    let mut clean = Map::new();
    for (key, value) in values {
      match self.fields.iter().find(|f| f.key == *key) {
        None => errors.push(format!("\"{key}\": unknown setting")),
        Some(f) if f.accepts(value) => {
          clean.insert(key.clone(), value.clone());
        }
        Some(f) => errors.push(format!("\"{key}\": invalid value ({})", f.describe())),
      }
    }
    if errors.is_empty() {
      Ok(clean)
    } else {
      Err(errors)
    }
  }

  /// Validates **entered** translations: `{"<language>": {"<key>": "text"}}`. Every language must be enabled and
  /// not the default one (its text is the value itself), every key a translatable field, every text valid. Empty
  /// texts and languages left empty are dropped (the field then shows the default language's value).
  pub fn validate_translations(
    &self,
    translations: &Map<String, Value>,
    languages: &Languages,
  ) -> Result<Map<String, Value>, Vec<String>> {
    let mut errors = Vec::new();
    let mut clean = Map::new();
    for (code, fields) in translations {
      if !is_valid_locale(code) || !languages.is_enabled(code) {
        errors.push(format!("\"{code}\": not an enabled language of the site"));
        continue;
      }
      if *code == languages.default {
        errors.push(format!(
          "\"{code}\": the default language is the value itself, not a translation"
        ));
        continue;
      }
      let Some(fields) = fields.as_object() else {
        errors.push(format!("\"{code}\": object of texts expected"));
        continue;
      };
      let mut texts = Map::new();
      for (key, value) in fields {
        match self.fields.iter().find(|f| f.key == *key) {
          None => errors.push(format!("\"{code}.{key}\": unknown setting")),
          Some(f) if !f.translatable => errors.push(format!(
            "\"{code}.{key}\": this setting is not translatable"
          )),
          Some(f) if !f.accepts(value) => errors.push(format!(
            "\"{code}.{key}\": invalid value ({})",
            f.describe()
          )),
          Some(_) if value.as_str().is_some_and(|t| t.trim().is_empty()) => {}
          Some(_) => {
            texts.insert(key.clone(), value.clone());
          }
        }
      }
      if !texts.is_empty() {
        clean.insert(code.clone(), Value::Object(texts));
      }
    }
    if errors.is_empty() {
      Ok(clean)
    } else {
      Err(errors)
    }
  }

  /// [`resolve`](Self::resolve) in a language: a translatable field takes its text in `locale` when there is a
  /// valid, non-empty one, otherwise the value of the default language, otherwise the schema default.
  pub fn resolve_in(
    &self,
    stored: Option<&Value>,
    translations: Option<&Value>,
    locale: &str,
  ) -> Map<String, Value> {
    let mut values = self.resolve(stored);
    let Some(texts) = translations
      .and_then(|t| t.get(locale))
      .and_then(Value::as_object)
    else {
      return values;
    };
    for f in self.fields.iter().filter(|f| f.translatable) {
      if let Some(v) = texts
        .get(&f.key)
        .filter(|v| f.accepts(v) && v.as_str().is_some_and(|t| !t.trim().is_empty()))
      {
        values.insert(f.key.clone(), v.clone());
      }
    }
    values
  }

  /// The schema with its labels in `locale`, for the administration: `label` = message `setting-<key>` of the theme
  /// catalogs (`locale`, its base language, then `en`; the theme first, then its parents), otherwise the schema's own
  /// `label`; `option_labels` of a `select` = the attributes of that message, otherwise the option itself.
  pub fn labelled(&self, messages: &Messages, locale: &str) -> SettingsSchema {
    let locales = [locale];
    let fields = self
      .fields
      .iter()
      .map(|f| {
        let id = format!("setting-{}", f.key);
        let mut field = f.clone();
        field.label = messages
          .format(&locales, &id, &[])
          .or_else(|| f.label.clone());
        if f.kind == FieldKind::Select {
          field.option_labels = Some(
            f.options
              .iter()
              .map(|o| {
                (
                  o.clone(),
                  messages
                    .format_attribute(&locales, &id, o)
                    .unwrap_or_else(|| o.clone()),
                )
              })
              .collect(),
          );
        }
        field
      })
      .collect();
    SettingsSchema { fields }
  }

  /// Default values, replaced by the stored values that are valid.
  /// Unknown keys and invalid values are ignored.
  pub fn resolve(&self, stored: Option<&Value>) -> Map<String, Value> {
    let stored = stored.and_then(Value::as_object);
    self
      .fields
      .iter()
      .map(|f| {
        let value = stored
          .and_then(|m| m.get(&f.key))
          .filter(|v| f.accepts(v))
          .unwrap_or(&f.default);
        (f.key.clone(), value.clone())
      })
      .collect()
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;

  fn schema() -> SettingsSchema {
    serde_json::from_value(json!({"fields": [
        {"key": "accent_color", "type": "color", "default": "#2f4fd8"},
        {"key": "per_page", "type": "number", "default": 24, "min": 6, "max": 100},
        {"key": "show_exif", "type": "boolean", "default": true},
        {"key": "layout", "type": "select", "options": ["masonry", "grid"], "default": "masonry"},
        {"key": "tagline", "type": "text", "translatable": true, "default": ""},
        {"key": "handle", "type": "text", "default": ""}
    ]}))
    .unwrap()
  }

  fn languages() -> Languages {
    Languages::from_settings(Some(&json!("fr")), Some(&json!(["fr", "en", "de"])))
  }

  #[test]
  fn a_translatable_field_takes_the_page_language_then_the_default_one() {
    let schema = schema();
    let stored = json!({"tagline": "Ciel profond", "handle": "@ciel"});
    let translations =
      json!({"en": {"tagline": "Deep sky", "handle": "@sky"}, "de": {"tagline": ""}});
    let fr = schema.resolve_in(Some(&stored), Some(&translations), "fr");
    assert_eq!(
      fr["tagline"], "Ciel profond",
      "default language: the value itself"
    );
    let en = schema.resolve_in(Some(&stored), Some(&translations), "en");
    assert_eq!(en["tagline"], "Deep sky");
    assert_eq!(
      en["handle"], "@ciel",
      "a field that is not translatable ignores translations"
    );
    let de = schema.resolve_in(Some(&stored), Some(&translations), "de");
    assert_eq!(
      de["tagline"], "Ciel profond",
      "an empty translation falls back"
    );
    let it = schema.resolve_in(None, Some(&translations), "it");
    assert_eq!(it["tagline"], "", "nothing stored: the schema default");
    let long = json!({"en": {"tagline": "x".repeat(501)}});
    assert_eq!(
      schema.resolve_in(Some(&stored), Some(&long), "en")["tagline"],
      "Ciel profond",
      "an invalid stored translation is ignored"
    );
  }

  #[test]
  fn translations_are_validated() {
    let schema = schema();
    let ok = json!({"en": {"tagline": "Deep sky"}, "de": {"tagline": "  "}});
    let clean = schema
      .validate_translations(ok.as_object().unwrap(), &languages())
      .unwrap();
    assert_eq!(
      Value::Object(clean),
      json!({"en": {"tagline": "Deep sky"}}),
      "empty texts and languages are dropped"
    );

    let bad = json!({
      "it": {"tagline": "Cielo"}, "fr": {"tagline": "Ciel"}, "EN": {"tagline": "x"},
      "en": {"handle": "@sky", "nope": "x", "tagline": "x".repeat(501)}, "de": "text"
    });
    let errors = schema
      .validate_translations(bad.as_object().unwrap(), &languages())
      .unwrap_err();
    let all = errors.join(" | ");
    assert_eq!(errors.len(), 7, "{all}");
    assert!(all.contains("\"it\": not an enabled language"));
    assert!(all.contains("\"EN\": not an enabled language"));
    assert!(all.contains("\"fr\": the default language"));
    assert!(all.contains("\"en.handle\": this setting is not translatable"));
    assert!(all.contains("\"en.nope\": unknown setting"));
    assert!(all.contains("\"en.tagline\": invalid value"));
    assert!(all.contains("\"de\": object of texts expected"));
  }

  #[test]
  fn defaults_apply_when_nothing_is_stored() {
    let s = schema().resolve(None);
    assert_eq!(s["accent_color"], "#2f4fd8");
    assert_eq!(s["per_page"], 24);
    assert_eq!(s["show_exif"], true);
    assert_eq!(s.len(), 6);
  }

  #[test]
  fn valid_values_win_and_invalid_ones_fall_back() {
    let stored = json!({
        "accent_color": "#ff0000", "per_page": 500, "show_exif": "yes", "layout": "grid",
        "tagline": "Ciel profond", "inconnu": 1
    });
    let s = schema().resolve(Some(&stored));
    assert_eq!(s["accent_color"], "#ff0000");
    assert_eq!(s["per_page"], 24, "out of bounds");
    assert_eq!(s["show_exif"], true, "mauvais type");
    assert_eq!(s["layout"], "grid");
    assert_eq!(s["tagline"], "Ciel profond");
    assert!(!s.contains_key("inconnu"));
  }

  #[test]
  fn validation_reports_every_error_at_once() {
    let schema = schema();
    let ok = json!({"accent_color": "#00ff00", "per_page": 12, "layout": "grid"});
    let clean = schema.validate(ok.as_object().unwrap()).unwrap();
    assert_eq!(clean.len(), 3);

    let bad = json!({"accent_color": "green", "per_page": 5, "layout": "mosaic", "unknown": 1, "show_exif": "yes"});
    let errors = schema.validate(bad.as_object().unwrap()).unwrap_err();
    assert_eq!(errors.len(), 5, "{errors:?}");
    let all = errors.join(" | ");
    assert!(all.contains("accent_color") && all.contains("#rrggbb"));
    assert!(all.contains("per_page") && all.contains("between 6 and 100"));
    assert!(all.contains("layout") && all.contains("masonry, grid"));
    assert!(all.contains("unknown") && all.contains("unknown setting"));
    assert!(
      schema.validate(&Map::new()).unwrap().is_empty(),
      "an empty set is valid (back to defaults)"
    );
  }

  #[test]
  fn colors_cannot_inject_css() {
    let f = &schema().fields[0];
    for bad in [
      "red",
      "#12",
      "#gggggg",
      "#fff; background:url(x)",
      "#12345678",
      "javascript:x",
    ] {
      assert!(!f.accepts(&json!(bad)), "{bad}");
    }
    assert!(f.accepts(&json!("#AbCdEf")));
  }

  #[test]
  fn invalid_schemas_are_rejected() {
    let dir = tempfile::tempdir().unwrap();
    for (name, body) in [
      (
        "bad_default.json",
        r##"{"fields":[{"key":"c","type":"color","default":"rouge"}]}"##,
      ),
      (
        "bad_key.json",
        r#"{"fields":[{"key":"Bad Key","type":"text","default":""}]}"#,
      ),
      ("not_json.json", "{not json"),
      (
        "translatable_color.json",
        r##"{"fields":[{"key":"c","type":"color","translatable":true,"default":"#000000"}]}"##,
      ),
    ] {
      let p = dir.path().join(name);
      std::fs::write(&p, body).unwrap();
      assert!(SettingsSchema::load(&p).is_err(), "{name}");
    }
    assert!(
      SettingsSchema::load(&dir.path().join("absent.json"))
        .unwrap()
        .is_none()
    );
  }

  /// Labels for the administration: the catalog in the asked language, then its base language, then English, then the
  /// schema's own `label` (or nothing); the options of a select through the message's attributes, otherwise the option.
  #[test]
  fn labels_follow_the_language_with_fallbacks() {
    let tmp = tempfile::tempdir().unwrap();
    let locales = tmp.path().join("locales");
    std::fs::create_dir_all(&locales).unwrap();
    std::fs::write(
      locales.join("en.ftl"),
      "setting-layout = Grid layout
    .masonry = Masonry
    .grid = Grid
setting-per_page = Photos per page
",
    )
    .unwrap();
    std::fs::write(
      locales.join("fr.ftl"),
      "setting-layout = Disposition
    .masonry = Mosaïque
",
    )
    .unwrap();
    let messages = Messages::load_dirs(&[("t", tmp.path())]).unwrap();
    let mut schema = schema();
    schema.fields[5].label = Some("Handle".into());

    let label = |s: &SettingsSchema, key: &str| {
      s.fields
        .iter()
        .find(|f| f.key == key)
        .unwrap()
        .label
        .clone()
    };
    let options = |s: &SettingsSchema| {
      s.fields
        .iter()
        .find(|f| f.key == "layout")
        .unwrap()
        .option_labels
        .clone()
        .unwrap()
    };

    let fr = schema.labelled(&messages, "fr-CA");
    assert_eq!(
      label(&fr, "layout").as_deref(),
      Some("Disposition"),
      "base language"
    );
    assert_eq!(
      label(&fr, "per_page").as_deref(),
      Some("Photos per page"),
      "English"
    );
    assert_eq!(
      label(&fr, "handle").as_deref(),
      Some("Handle"),
      "schema label"
    );
    assert_eq!(
      label(&fr, "tagline"),
      None,
      "nothing: the administration shows the key"
    );
    let opts = options(&fr);
    assert_eq!(opts["masonry"], "Mosaïque");
    assert_eq!(opts["grid"], "Grid", "missing attribute: English");
    assert!(
      fr.fields
        .iter()
        .filter(|f| f.key != "layout")
        .all(|f| f.option_labels.is_none())
    );

    let en = schema.labelled(&messages, "en");
    assert_eq!(options(&en)["masonry"], "Masonry");
    let none = schema.labelled(&Messages::load_dirs(&[]).unwrap(), "fr");
    assert_eq!(
      options(&none)["grid"],
      "grid",
      "no catalog: the option itself"
    );

    // Never taken from `settings.schema.json`: the labels come from the catalogs only.
    let path = tmp.path().join("settings.schema.json");
    std::fs::write(
      &path,
      r#"{"fields":[{"key":"l","type":"select","options":["a"],"default":"a","option_labels":{"a":"x"}}]}"#,
    )
    .unwrap();
    let read = SettingsSchema::load(&path).unwrap().unwrap();
    assert!(read.fields[0].option_labels.is_none());
  }
}

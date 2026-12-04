//! Functions and filters offered to templates.
//!
//! Templates never write URLs by hand: `url_for`, `image_url`, `srcset` and `asset`
//! go through `urls.rs` and the media derivative scheme.

use std::{fmt::Write, path::PathBuf, sync::Arc};

use chrono::{DateTime, Datelike, FixedOffset};
use minijinja::{Environment, Error, ErrorKind, State, Value, value::Kwargs};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd, html};

use crate::{
  media::{OutFormat, Preset, Variant, fit_dims},
  urls,
};

fn invalid(msg: impl Into<String>) -> Error {
  Error::new(ErrorKind::InvalidOperation, msg.into())
}

/// `assets` folders of the inheritance chain: `(theme name, folder)`.
type AssetDirs = Arc<Vec<(String, PathBuf)>>;

/// Standard HTML escaping (`& < > " '`). MiniJinja's formatter also escapes `/` ("&#x2f;"), which
/// makes URLs placed in attributes unreadable and can bother tools that do not decode
/// entities; this formatter does not. Content already marked safe (`|safe`, `|markdown`) is unchanged.
pub(crate) fn html_formatter(
  out: &mut minijinja::Output,
  state: &mut minijinja::State,
  value: &Value,
) -> Result<(), Error> {
  if matches!(state.auto_escape(), minijinja::AutoEscape::Html)
    && !value.is_safe()
    && let Some(text) = value.as_str()
  {
    for ch in text.chars() {
      let written = match ch {
        '&' => out.write_str("&amp;"),
        '<' => out.write_str("&lt;"),
        '>' => out.write_str("&gt;"),
        '"' => out.write_str("&quot;"),
        '\'' => out.write_str("&#x27;"),
        c => out.write_char(c),
      };
      written.map_err(|_| Error::new(ErrorKind::WriteFailure, "write failed"))?;
    }
    return Ok(());
  }
  minijinja::escape_formatter(out, state, value)
}

pub fn register(env: &mut Environment<'static>, assets: AssetDirs) {
  env.set_formatter(html_formatter);
  env.add_function("url_for", url_for);
  env.add_function("image_url", image_url);
  env.add_function("srcset", srcset);
  env.add_function("asset", move |path: &str| asset_url(&assets, path));
  env.add_filter("markdown", markdown);
  env.add_filter("plain", |text: Option<String>| {
    plain(text.as_deref().unwrap_or(""))
  });
  env.add_filter("excerpt", |text: Option<String>, len: Option<usize>| {
    excerpt(text.as_deref().unwrap_or(""), len.unwrap_or(160))
  });
  env.add_filter("date", date);
  env.add_filter("format_date", format_date);
}

// ---------------------------------------------------------------------------
// URLs
// ---------------------------------------------------------------------------

/// `url_for("photo", slug="x", album="y")` (`/albums/y/photos/x`), `url_for("photos", page=2)`, `url_for("tag", name="ciel profond")`…
fn url_for(kind: &str, kwargs: Kwargs) -> Result<String, Error> {
  let slug: Option<String> = kwargs.get("slug")?;
  let name: Option<String> = kwargs.get("name")?;
  let album: Option<String> = kwargs.get("album")?;
  let page: Option<i64> = kwargs.get("page")?;
  kwargs.assert_all_used()?;
  let need = |v: Option<String>, what: &str| {
    v.ok_or_else(|| invalid(format!("url_for(\"{kind}\"): \"{what}\" is required")))
  };
  let mut url = match kind {
    "home" => urls::home(),
    "photos" => urls::photos(),
    "albums" => urls::albums(),
    "essays" => urls::essays(),
    "featured" => urls::featured(),
    "feed" => urls::feed(),
    "photo" => match &album {
      Some(a) => urls::album_photo(a, &need(slug, "slug")?),
      None => urls::photo(&need(slug, "slug")?),
    },
    "album" => urls::album(&need(slug, "slug")?),
    "essay" => urls::essay(&need(slug, "slug")?),
    "page" => urls::page(&need(slug, "slug")?),
    "category" => urls::category(&need(slug, "slug")?),
    "tag" => urls::tag(&need(name, "name")?),
    other => return Err(invalid(format!("url_for: unknown type \"{other}\""))),
  };
  // `album` only changes a photo URL (ignored elsewhere, as before).
  let mut query = Vec::new();
  if let Some(p) = page.filter(|p| *p > 1) {
    query.push(format!("page={p}"));
  }
  if !query.is_empty() {
    url.push('?');
    url.push_str(&query.join("&"));
  }
  Ok(url)
}

// ---------------------------------------------------------------------------
// Images
// ---------------------------------------------------------------------------

fn media_ref(photo: &Value) -> Result<(String, i64), Error> {
  let id = photo.get_attr("media_id")?;
  let id = id
    .as_str()
    .ok_or_else(|| invalid("image_url: the object is not a photo (no media_id field)"))?
    .to_owned();
  let version = photo.get_attr("media_version")?.as_i64().unwrap_or(0);
  Ok((id, version))
}

fn out_format(format: Option<&str>) -> Result<OutFormat, Error> {
  match format {
    None | Some("jpg" | "jpeg") => Ok(OutFormat::Jpeg),
    Some("webp") => Ok(OutFormat::WebP),
    Some(other) => Err(invalid(format!(
      "unknown image format \"{other}\" (jpg or webp)"
    ))),
  }
}

/// `image_url(photo, "medium", format="webp", crop=true, hires=true)`.
fn image_url(photo: Value, preset: &str, kwargs: Kwargs) -> Result<String, Error> {
  let format: Option<String> = kwargs.get("format")?;
  let crop: Option<bool> = kwargs.get("crop")?;
  let hires: Option<bool> = kwargs.get("hires")?;
  kwargs.assert_all_used()?;
  let preset = Preset::parse(preset).ok_or_else(|| {
    let names: Vec<_> = Preset::ALL.iter().map(|p| p.name()).collect();
    invalid(format!(
      "unknown preset \"{preset}\" (values: {})",
      names.join(", ")
    ))
  })?;
  let variant = Variant {
    preset,
    crop: crop.unwrap_or(false),
    hires: hires.unwrap_or(false),
    format: out_format(format.as_deref())?,
  };
  let (id, version) = media_ref(&photo)?;
  Ok(format!("/media/{id}/{}?v={version}", variant.file_name()))
}

/// `srcset(photo, format="webp")`: sizes actually available, without duplicates or upscaling.
fn srcset(photo: Value, kwargs: Kwargs) -> Result<String, Error> {
  let format: Option<String> = kwargs.get("format")?;
  kwargs.assert_all_used()?;
  let format = out_format(format.as_deref())?;
  let (id, version) = media_ref(&photo)?;
  let dims = (
    photo.get_attr("width")?.as_i64().filter(|w| *w > 0),
    photo.get_attr("height")?.as_i64().filter(|h| *h > 0),
  );
  let mut seen = Vec::new();
  let mut parts = Vec::new();
  for preset in [
    Preset::Medium,
    Preset::MediumLarge,
    Preset::Large,
    Preset::Xlarge,
    Preset::Huge,
  ] {
    let width = match dims {
      (Some(w), Some(h)) => fit_dims(preset.box_size(), w as u32, h as u32).0,
      _ => preset.box_size(),
    };
    if seen.contains(&width) {
      continue; // the source is smaller than this preset: same visual file
    }
    seen.push(width);
    let file = Variant::new(preset, format).file_name();
    parts.push(format!("/media/{id}/{file}?v={version} {width}w"));
  }
  Ok(parts.join(", "))
}

// ---------------------------------------------------------------------------
// Theme assets
// ---------------------------------------------------------------------------

/// URL of an `assets` file, looked up in the theme then its parents. `?v=` = modification time
/// ("immutable" browser cache without ever serving a stale file).
fn asset_url(dirs: &AssetDirs, path: &str) -> Result<String, Error> {
  if path.is_empty() || path.contains("..") || path.starts_with('/') || path.contains('\\') {
    return Err(invalid(format!("asset: invalid path \"{path}\"")));
  }
  for (theme, dir) in dirs.iter() {
    let file = dir.join(path);
    if let Ok(meta) = std::fs::metadata(&file)
      && meta.is_file()
    {
      let version = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs());
      return Ok(format!("/themes/{theme}/assets/{path}?v={version}"));
    }
  }
  Err(invalid(format!(
    "asset not found: \"{path}\" (neither in the theme nor in its parents)"
  )))
}

// ---------------------------------------------------------------------------
// Text: Markdown, plain text, excerpt
// ---------------------------------------------------------------------------

/// URL schemes allowed in Markdown links and images.
fn safe_url(url: &str) -> bool {
  let trimmed = url.trim();
  match trimmed.find([':', '/', '?', '#']) {
    Some(i) if trimmed.as_bytes()[i] == b':' => {
      let scheme = trimmed[..i].to_ascii_lowercase();
      matches!(scheme.as_str(), "http" | "https" | "mailto" | "tel")
    }
    _ => true,
  }
}

const MD_OPTIONS: Options = Options::ENABLE_STRIKETHROUGH
  .union(Options::ENABLE_TABLES)
  .union(Options::ENABLE_FOOTNOTES)
  .union(Options::ENABLE_SMART_PUNCTUATION);

/// Markdown → HTML. Raw HTML is **removed** and `javascript:` links are neutralized: the content
/// of a text cannot inject a script into the site.
pub fn render_markdown(src: &str) -> String {
  let events = Parser::new_ext(src, MD_OPTIONS)
    .filter(|e| !matches!(e, Event::Html(_) | Event::InlineHtml(_)))
    .map(|e| match e {
      Event::Start(Tag::Link {
        link_type,
        dest_url,
        title,
        id,
      }) if !safe_url(&dest_url) => Event::Start(Tag::Link {
        link_type,
        dest_url: "#".into(),
        title,
        id,
      }),
      Event::Start(Tag::Image {
        link_type,
        dest_url,
        title,
        id,
      }) if !safe_url(&dest_url) => Event::Start(Tag::Image {
        link_type,
        dest_url: "#".into(),
        title,
        id,
      }),
      other => other,
    });
  let mut out = String::new();
  html::push_html(&mut out, events);
  out
}

fn markdown(text: Option<String>) -> Value {
  Value::from_safe_string(render_markdown(text.as_deref().unwrap_or("")))
}

/// Markdown → plain text on one line.
pub fn plain(src: &str) -> String {
  let mut out = String::new();
  for event in Parser::new_ext(src, MD_OPTIONS) {
    match event {
      Event::Text(t) | Event::Code(t) => out.push_str(&t),
      Event::SoftBreak | Event::HardBreak => out.push(' '),
      Event::End(TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::Item | TagEnd::TableCell) => {
        out.push(' ')
      }
      _ => {}
    }
  }
  out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Plain text truncated to `max` characters, at a word boundary, with "…".
pub fn excerpt(src: &str, max: usize) -> String {
  let text = plain(src);
  if text.chars().count() <= max {
    return text;
  }
  let cut: String = text.chars().take(max).collect();
  let cut = cut
    .rsplit_once(char::is_whitespace)
    .map_or(cut.as_str(), |(head, _)| head);
  format!("{}…", cut.trim_end_matches([' ', ',', ';', ':', '.', '-']))
}

// ---------------------------------------------------------------------------
// Dates
// ---------------------------------------------------------------------------

const MONTHS_FR: [&str; 12] = [
  "janvier",
  "février",
  "mars",
  "avril",
  "mai",
  "juin",
  "juillet",
  "août",
  "septembre",
  "octobre",
  "novembre",
  "décembre",
];
const DAYS_FR: [&str; 7] = [
  "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche",
];

/// `t("key", count=n, name="…")`: message of the theme catalogs (Fluent, `theme::messages`) in the language of the
/// page (`locale` variable), then the default language of the site (`site.language`), then `en`; otherwise the key.
/// The result is plain text, escaped like any value.
pub fn register_messages(env: &mut Environment<'static>, messages: Arc<super::messages::Messages>) {
  env.add_function(
    "t",
    move |state: &State, key: &str, kwargs: Kwargs| -> Result<String, Error> {
      let mut args = Vec::new();
      for name in kwargs.args() {
        let v: Value = kwargs.get(name)?;
        let arg = match f64::try_from(v.clone()) {
          Ok(n) if v.as_str().is_none() => super::messages::Arg::Number(n),
          _ => super::messages::Arg::Text(v.to_string()),
        };
        args.push((name.to_owned(), arg));
      }
      // Page context first; inside an imported macro (no context), the languages of the rendering.
      let text = |v: Option<Value>| v.and_then(|v| v.as_str().map(str::to_owned));
      let render = crate::i18n::render_languages();
      let locale = text(state.lookup("locale"))
        .or_else(|| render.as_ref().map(|r| r.locale.clone()))
        .unwrap_or_default();
      let default = text(
        state
          .lookup("site")
          .and_then(|s| s.get_attr("language").ok()),
      )
      .or_else(|| render.as_ref().map(|r| r.default.clone()))
      .unwrap_or_default();
      Ok(
        messages
          .format(&[&locale, &default], key, &args)
          .unwrap_or_else(|| key.to_owned()),
      )
    },
  );
}

/// `{{ photo.captured_at|format_date("long") }}`: date in the language of the page (`locale` variable), with ICU
/// (any language). Lengths: `full` (with the weekday), `long` (default), `medium`, `short`. `locale="…"` forces a language.
fn format_date(
  state: &State,
  value: Option<String>,
  length: Option<String>,
  kwargs: Kwargs,
) -> Result<String, Error> {
  use icu_datetime::{DateTimeFormatter, fieldsets, input::Date};
  let forced: Option<String> = kwargs.get("locale")?;
  kwargs.assert_all_used()?;
  let Some(value) = value else {
    return Ok(String::new());
  };
  let dt = DateTime::parse_from_rfc3339(&value).map_err(|e| {
    invalid(format!(
      "format_date: \"{value}\" is not an RFC 3339 date ({e})"
    ))
  })?;
  let code = forced
    .or_else(|| {
      state
        .lookup("locale")
        .and_then(|v| v.as_str().map(str::to_owned))
    })
    .or_else(|| crate::i18n::render_languages().map(|r| r.locale))
    .unwrap_or_else(|| "en".into());
  let locale: icu_locale::Locale = code
    .parse()
    .map_err(|_| invalid(format!("format_date: invalid language \"{code}\"")))?;
  let date = Date::try_new_iso(dt.year(), dt.month() as u8, dt.day() as u8)
    .map_err(|e| invalid(format!("format_date: {e}")))?;
  let prefs = locale.into();
  let failed = |e: icu_datetime::DateTimeFormatterLoadError| invalid(format!("format_date: {e}"));
  let out = match length.as_deref().unwrap_or("long") {
    "full" => DateTimeFormatter::try_new(prefs, fieldsets::YMDE::long())
      .map_err(failed)?
      .format(&date)
      .to_string(),
    "long" => DateTimeFormatter::try_new(prefs, fieldsets::YMD::long())
      .map_err(failed)?
      .format(&date)
      .to_string(),
    "medium" => DateTimeFormatter::try_new(prefs, fieldsets::YMD::medium())
      .map_err(failed)?
      .format(&date)
      .to_string(),
    "short" => DateTimeFormatter::try_new(prefs, fieldsets::YMD::short())
      .map_err(failed)?
      .format(&date)
      .to_string(),
    other => {
      return Err(invalid(format!(
        "format_date: unknown length \"{other}\" (full, long, medium, short)"
      )));
    }
  };
  Ok(out)
}

const MONTHS_FR_SHORT: [&str; 12] = [
  "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc.",
];
const DAYS_FR_SHORT: [&str; 7] = ["lun.", "mar.", "mer.", "jeu.", "ven.", "sam.", "dim."];

/// `{{ photo.captured_at|date("%-d %B %Y", lang="fr") }}`. `strftime` format; `lang="fr"` translates
/// month and day names (`%B`, `%b`, `%A`, `%a`).
fn date(value: Option<String>, format: Option<String>, kwargs: Kwargs) -> Result<String, Error> {
  let lang: Option<String> = kwargs.get("lang")?;
  kwargs.assert_all_used()?;
  let Some(value) = value else {
    return Ok(String::new());
  };
  let dt: DateTime<FixedOffset> = DateTime::parse_from_rfc3339(&value)
    .map_err(|e| invalid(format!("date: \"{value}\" is not an RFC 3339 date ({e})")))?;
  let mut fmt = format.unwrap_or_else(|| "%d/%m/%Y".into());
  if lang.as_deref() == Some("fr") {
    let (m, d) = (
      dt.month0() as usize,
      dt.weekday().num_days_from_monday() as usize,
    );
    // `%%` is kept as is: protect it, then restore it.
    fmt = fmt
      .replace("%%", "\u{0}")
      .replace("%B", MONTHS_FR[m])
      .replace("%b", MONTHS_FR_SHORT[m])
      .replace("%A", DAYS_FR[d])
      .replace("%a", DAYS_FR_SHORT[d])
      .replace('\u{0}', "%%");
  }
  let mut out = String::new();
  write!(out, "{}", dt.format(&fmt))
    .map_err(|_| invalid(format!("date: invalid format \"{fmt}\"")))?;
  Ok(out)
}

#[cfg(test)]
mod tests {
  use super::*;
  use minijinja::context;

  fn render(template: &str, ctx: Value, dirs: Vec<(String, PathBuf)>) -> Result<String, Error> {
    let mut env = Environment::new();
    register(&mut env, Arc::new(dirs));
    env.render_str(template, ctx)
  }

  fn photo() -> Value {
    Value::from(minijinja::value::Serde(serde_json::json!({
        "media_id": "abcd1234", "media_version": 99, "width": 6000, "height": 4000
    })))
  }

  #[test]
  fn html_escaping_keeps_slashes_readable() {
    let mut env = Environment::new();
    register(&mut env, Arc::new(vec![]));
    env
      .add_template_owned(
        "t.html",
        "<a href=\"{{ url }}\">{{ label }}</a>{{ raw|safe }}".to_owned(),
      )
      .unwrap();
    let out = env
            .get_template("t.html")
            .unwrap()
            .render(context! { url => "/photos/x?album=y&page=2", label => "Tom & <Jerry> \"q\" 'a'", raw => "<b>ok</b>" })
            .unwrap();
    assert_eq!(
      out,
      "<a href=\"/photos/x?album=y&amp;page=2\">Tom &amp; &lt;Jerry&gt; &quot;q&quot; &#x27;a&#x27;</a><b>ok</b>"
    );
  }

  #[test]
  fn markdown_removes_raw_html_and_dangerous_links() {
    let html = render_markdown(
      "# Titre\n\nTexte **gras** <script>alert(1)</script>\n\n[mal](javascript:alert(1)) [bien](https://x.fr) \
             [rel](/albums/x) ![i](data:text/html;base64,AAAA)\n\n<div onclick=\"x()\">brut</div>",
    );
    assert!(html.contains("<h1>Titre</h1>") && html.contains("<strong>gras</strong>"));
    assert!(
      !html.contains("<script") && !html.contains("<div") && !html.contains("javascript:"),
      "{html}"
    );
    assert!(html.contains("href=\"https://x.fr\"") && html.contains("href=\"/albums/x\""));
    assert!(!html.contains("data:text/html"), "{html}");
  }

  #[test]
  fn plain_and_excerpt() {
    assert_eq!(
      plain("# Title\n\nA *text* with a [link](https://x.fr) and `code`."),
      "Title A text with a link and code."
    );
    assert_eq!(excerpt("A short text.", 160), "A short text.");
    let long = "mot ".repeat(100);
    let e = excerpt(&long, 30);
    assert!(e.ends_with('…') && e.chars().count() <= 31, "{e}");
    assert!(!e.contains("mo…"), "cut at a word boundary: {e}");
  }

  #[test]
  fn t_inside_an_imported_macro_uses_the_languages_of_the_rendering() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("default");
    std::fs::create_dir_all(root.join("locales")).unwrap();
    std::fs::write(
      root.join("locales/en.ftl"),
      "next = Next
",
    )
    .unwrap();
    std::fs::write(
      root.join("locales/fr.ftl"),
      "next = Suivante
",
    )
    .unwrap();
    let dir = super::super::ThemeDir {
      name: "default".into(),
      root,
      manifest: super::super::Manifest {
        name: "default".into(),
        version: "1".into(),
        author: None,
        description: None,
        api_version: 1,
        parent: None,
      },
    };
    let messages = super::super::messages::Messages::load(&[dir]).unwrap();
    let mut env = Environment::new();
    register(&mut env, Arc::new(vec![]));
    register_messages(&mut env, Arc::new(messages));
    env
      .add_template("m.html", "{% macro next() %}{{ t('next') }}{% endmacro %}")
      .unwrap();
    env
      .add_template(
        "page.html",
        "{% import 'm.html' as m %}{{ m.next() }}|{{ t('next') }}|{{ t('nope') }}",
      )
      .unwrap();
    let page = env.get_template("page.html").unwrap();
    let langs = crate::i18n::RenderLanguages {
      locale: "fr".into(),
      default: "en".into(),
    };
    let out = crate::i18n::with_render_languages(langs, || {
      page.render(context! { locale => "fr" }).unwrap()
    });
    assert_eq!(out, "Suivante|Suivante|nope");
  }

  #[test]
  fn format_date_uses_the_page_language() {
    let t = |tpl: &str, locale: &str| {
      render(
        tpl,
        context! { d => "2024-05-11T21:30:00+02:00", locale => locale },
        vec![],
      )
      .unwrap()
    };
    assert_eq!(t("{{ d|format_date }}", "fr"), "11 mai 2024");
    assert_eq!(t("{{ d|format_date }}", "en"), "May 11, 2024");
    assert_eq!(t("{{ d|format_date }}", "en-GB"), "11 May 2024");
    assert_eq!(t("{{ d|format_date('full') }}", "fr"), "samedi 11 mai 2024");
    assert_eq!(
      t("{{ d|format_date('short', locale='de') }}", "fr"),
      "11.05.24"
    );
    assert_eq!(t("{{ none|format_date }}", "fr"), "");
    assert!(
      render(
        "{{ d|format_date('huge') }}",
        context! { d => "2024-05-11T00:00:00Z" },
        vec![]
      )
      .is_err()
    );
  }

  #[test]
  fn url_for_follows_the_language_of_the_request() {
    let en = Some(crate::i18n::SiteLocale {
      code: "en".into(),
      segment: "en".into(),
    });
    let t = |tpl: &str| render(tpl, context! {}, vec![]).unwrap();
    crate::i18n::sync_scope(en, || {
      assert_eq!(t("{{ url_for('home') }}"), "/en");
      assert_eq!(t("{{ url_for('photos', page=2) }}"), "/en/photos?page=2");
      assert_eq!(t("{{ url_for('page', slug='about') }}"), "/en/about");
    });
  }

  #[test]
  fn url_for_builds_canonical_urls() {
    let t = |tpl: &str| render(tpl, context! {}, vec![]).unwrap();
    assert_eq!(t("{{ url_for('home') }}"), "/");
    assert_eq!(
      t("{{ url_for('photo', slug='andromede') }}"),
      "/photos/andromede"
    );
    assert_eq!(
      t("{{ url_for('photo', slug='andromede', album='galaxies') }}"),
      "/albums/galaxies/photos/andromede"
    );
    assert_eq!(t("{{ url_for('photos', page=3) }}"), "/photos?page=3");
    assert_eq!(t("{{ url_for('photos', page=1) }}"), "/photos");
    assert_eq!(
      t("{{ url_for('tag', name='ciel profond') }}"),
      "/tags/ciel%20profond"
    );
    assert_eq!(t("{{ url_for('page', slug='a-propos') }}"), "/a-propos");
    assert!(
      render("{{ url_for('photo') }}", context! {}, vec![]).is_err(),
      "slug required"
    );
    assert!(render("{{ url_for('nimporte') }}", context! {}, vec![]).is_err());
  }

  #[test]
  fn image_url_and_srcset() {
    let ctx = || context! { p => photo() };
    let t = |tpl: &str| render(tpl, ctx(), vec![]).unwrap();
    assert_eq!(
      t("{{ image_url(p, 'medium') }}"),
      "/media/abcd1234/medium.jpg?v=99"
    );
    assert_eq!(
      t("{{ image_url(p, 'small', format='webp', crop=true, hires=true) }}"),
      "/media/abcd1234/small-crop@2x.webp?v=99"
    );
    let s = t("{{ srcset(p) }}");
    assert_eq!(
      s,
      "/media/abcd1234/medium.jpg?v=99 480w, /media/abcd1234/medium_large.jpg?v=99 800w, \
             /media/abcd1234/large.jpg?v=99 1024w, /media/abcd1234/xlarge.jpg?v=99 1600w, /media/abcd1234/huge.jpg?v=99 2048w"
    );
    assert!(t("{{ srcset(p, format='webp') }}").contains("/medium.webp?v=99 480w"));
    // Source smaller than the presets: no duplicate, no upscaling.
    let small = Value::from(minijinja::value::Serde(
      serde_json::json!({"media_id": "x1y2z3w4", "media_version": 1, "width": 700, "height": 500}),
    ));
    assert_eq!(
      render("{{ srcset(p) }}", context! { p => small }, vec![]).unwrap(),
      "/media/x1y2z3w4/medium.jpg?v=1 480w, /media/x1y2z3w4/medium_large.jpg?v=1 700w"
    );
    assert!(render("{{ image_url(p, 'geant') }}", ctx(), vec![]).is_err());
    assert!(render("{{ image_url(p, 'medium', format='png') }}", ctx(), vec![]).is_err());
    assert!(
      render(
        "{{ image_url(x, 'medium') }}",
        context! { x => "not a photo" },
        vec![]
      )
      .is_err()
    );
  }

  #[test]
  fn dates_are_localized() {
    let t = |tpl: &str| render(tpl, context! { d => "2024-01-14T21:30:00+02:00" }, vec![]).unwrap();
    assert_eq!(t("{{ d|date('%-d %B %Y', lang='fr') }}"), "14 janvier 2024");
    assert_eq!(
      t("{{ d|date('%A %-d %b', lang='fr') }}"),
      "dimanche 14 janv."
    );
    assert_eq!(t("{{ d|date('%d %B %Y') }}"), "14 January 2024");
    assert_eq!(t("{{ d|date }}"), "14/01/2024");
    assert_eq!(
      render("{{ d|date }}", context! { d => Value::from(()) }, vec![]).unwrap(),
      ""
    );
    assert!(render("{{ d|date }}", context! { d => "not a date" }, vec![]).is_err());
  }

  #[test]
  fn asset_urls_are_versioned_and_confined() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("style.css"), "body{}").unwrap();
    let dirs = vec![("mon-theme".to_owned(), dir.path().to_path_buf())];
    let url = render("{{ asset('style.css') }}", context! {}, dirs.clone()).unwrap();
    assert!(
      url.starts_with("/themes/mon-theme/assets/style.css?v="),
      "{url}"
    );
    for bad in ["../secret", "/etc/passwd", "a\\\\b", ""] {
      assert!(
        render(
          &format!("{{{{ asset('{bad}') }}}}"),
          context! {},
          dirs.clone()
        )
        .is_err(),
        "{bad}"
      );
    }
    assert!(render("{{ asset('absent.css') }}", context! {}, dirs).is_err());
  }
}

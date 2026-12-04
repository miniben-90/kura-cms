//! `sitemap.xml`, `robots.txt` and Atom feeds.

use axum::{
  body::Body,
  extract::State,
  http::{HeaderMap, StatusCode, header},
  response::Response,
};
use chrono::{DateTime, FixedOffset};
use entity::{albums, texts};
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, QueryOrder, QuerySelect};

use super::{
  base_url,
  content::{
    featured_albums, featured_photos, newest_first, page_locale, public_essays, public_photos,
    translate_photos,
  },
  context::theme_text,
};
use crate::{
  error::AppResult,
  i18n::{self, Languages},
  media::service::Media,
  state::AppState,
  theme::{excerpt, messages::Arg, render_markdown},
  urls,
  visibility::{Viewer, album_condition, text_condition, visible_album_ids},
};

/// Limit of the sitemap protocol: beyond it, a sitemap index would be needed.
const SITEMAP_MAX_URLS: u64 = 50_000;

fn xml_escape(s: &str) -> String {
  let mut out = String::with_capacity(s.len());
  for c in s.chars() {
    match c {
      '&' => out.push_str("&amp;"),
      '<' => out.push_str("&lt;"),
      '>' => out.push_str("&gt;"),
      '"' => out.push_str("&quot;"),
      '\'' => out.push_str("&apos;"),
      // Characters forbidden in XML 1.0.
      c if (c as u32) < 0x20 && !matches!(c, '\t' | '\n' | '\r') => {}
      c => out.push(c),
    }
  }
  out
}

fn xml(body: String, content_type: &'static str, headers: &HeaderMap) -> Response {
  let etag = {
    use sha2::{Digest, Sha256};
    format!(
      "\"{}\"",
      Sha256::digest(body.as_bytes())
        .iter()
        .take(12)
        .map(|b| format!("{b:02x}"))
        .collect::<String>()
    )
  };
  let unchanged = headers
    .get(header::IF_NONE_MATCH)
    .and_then(|v| v.to_str().ok())
    .is_some_and(|v| {
      v.split(',')
        .any(|t| t.trim().trim_start_matches("W/") == etag)
    });
  let builder = Response::builder()
    .header(header::CONTENT_TYPE, content_type)
    .header(header::ETAG, &etag)
    .header(header::CACHE_CONTROL, "public, max-age=0, must-revalidate");
  if unchanged {
    return builder
      .status(StatusCode::NOT_MODIFIED)
      .body(Body::empty())
      .unwrap_or_default();
  }
  builder.body(Body::from(body)).unwrap_or_default()
}

fn date(d: DateTime<FixedOffset>) -> String {
  d.format("%Y-%m-%d").to_string()
}

pub async fn robots(State(state): State<AppState>, headers: HeaderMap) -> Response {
  let base = base_url(&state, &headers);
  let body = format!(
    "User-agent: *\nAllow: /\nDisallow: /api/\nDisallow: /admin\n\nSitemap: {base}/sitemap.xml\n"
  );
  xml(body, "text/plain; charset=utf-8", &headers)
}

/// Sitemap: home and indexes, photos (with their image), albums, essays and pages, **in every enabled language**
/// (`xhtml:link` alternates, `docs/I18N.md`); `/featured` when something is featured. Tags (low-value archives, `noindex`) are not included.
pub async fn sitemap(State(state): State<AppState>, headers: HeaderMap) -> AppResult<Response> {
  let base = base_url(&state, &headers);
  let db = &state.db;
  let languages = Languages::load(db).await?;
  // Path of `bare` (a path of the default language) in each enabled language.
  let everywhere = |bare: &str| -> Vec<(String, String)> {
    languages
      .enabled
      .iter()
      .map(|code| {
        let path = i18n::sync_scope(languages.site_locale(code), || urls::localize(bare));
        (code.clone(), path)
      })
      .collect()
  };
  let bare = |f: &dyn Fn() -> String| i18n::sync_scope(None, f);
  let mut set = Urlset::new(&base);
  for index in ["/", "/photos", "/albums", "/essays"] {
    set.add_all(&everywhere(index), None, None);
  }
  // `/featured` answers 404 when nothing is featured: listed only when it has content.
  if featured_photos().one(db).await?.is_some() || !featured_albums(db, 1).await?.is_empty() {
    set.add_all(&everywhere("/featured"), None, None);
  }
  // Loaded once: albums inside a hidden album are skipped (a fixed number of queries, whatever the number of albums).
  let visible = visible_album_ids(db, Viewer::Anonymous).await?;
  for album in albums::Entity::find()
    .filter(album_condition(Viewer::Anonymous))
    .filter(albums::Column::Slug.is_not_null())
    .order_by_asc(albums::Column::Id)
    .all(db)
    .await?
  {
    if visible.as_ref().is_some_and(|ids| !ids.contains(&album.id)) {
      continue;
    }
    if let Some(s) = &album.slug {
      let path = bare(&|| urls::album(s));
      set.add_all(&everywhere(&path), Some(album.modified_at), None);
    }
  }
  // Texts: one URL per language version; alternates = the published versions of the same group.
  let texts = texts::Entity::find()
    .filter(text_condition(Viewer::Anonymous))
    .filter(texts::Column::Slug.is_not_null())
    .filter(texts::Column::Locale.is_in(languages.enabled.iter().map(String::as_str)))
    .order_by_asc(texts::Column::Id)
    .all(db)
    .await?;
  let text_path = |t: &texts::Model| {
    t.slug.as_deref().map(|s| {
      (
        t.locale.clone(),
        i18n::sync_scope(languages.site_locale(&t.locale), || urls::text(t.kind, s)),
      )
    })
  };
  for text in &texts {
    let Some(own) = text_path(text) else { continue };
    let root = text.source_id.unwrap_or(text.id);
    let group: Vec<(String, String)> = texts
      .iter()
      .filter(|t| t.source_id.unwrap_or(t.id) == root)
      .filter_map(text_path)
      .collect();
    set.add(&own.1, &group, Some(text.modified_at), None);
  }
  for photo in newest_first(public_photos())
    .limit(SITEMAP_MAX_URLS.saturating_sub(set.count))
    .all(db)
    .await?
  {
    let large = Media::urls(&photo).0.large;
    if let Some(s) = &photo.slug {
      let path = bare(&|| urls::photo(s));
      set.add_all(
        &everywhere(&path),
        Some(photo.modified_at),
        Some((large, photo.title.clone())),
      );
    }
  }
  if set.count >= SITEMAP_MAX_URLS {
    tracing::warn!("sitemap truncated to {SITEMAP_MAX_URLS} URLs: a sitemap index is needed");
  }
  let mut out = set.out;
  out.push_str(
    "</urlset>
",
  );
  Ok(xml(out, "application/xml; charset=utf-8", &headers))
}

/// Builds the sitemap, URL by URL.
struct Urlset {
  base: String,
  out: String,
  count: u64,
}

impl Urlset {
  fn new(base: &str) -> Self {
    Self {
      base: base.to_owned(),
      count: 0,
      out: String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>
<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\"                  xmlns:image=\"http://www.google.com/schemas/sitemap-image/1.1\"                  xmlns:xhtml=\"http://www.w3.org/1999/xhtml\">
",
      ),
    }
  }

  /// One URL per language version, each listing all of them as alternates.
  fn add_all(
    &mut self,
    versions: &[(String, String)],
    lastmod: Option<DateTime<FixedOffset>>,
    image: Option<(String, Option<String>)>,
  ) {
    for (_, path) in versions {
      self.add(path, versions, lastmod, image.clone());
    }
  }

  fn add(
    &mut self,
    path: &str,
    alternates: &[(String, String)],
    lastmod: Option<DateTime<FixedOffset>>,
    image: Option<(String, Option<String>)>,
  ) {
    self.count += 1;
    self.out.push_str(&format!(
      "<url><loc>{}</loc>",
      xml_escape(&format!("{}{path}", self.base))
    ));
    // Alternates are only useful when the page exists in several languages.
    if alternates.len() > 1 {
      for (code, alt) in alternates {
        self.out.push_str(&format!(
          "<xhtml:link rel=\"alternate\" hreflang=\"{}\" href=\"{}\"/>",
          xml_escape(code),
          xml_escape(&format!("{}{alt}", self.base))
        ));
      }
    }
    if let Some(d) = lastmod {
      self
        .out
        .push_str(&format!("<lastmod>{}</lastmod>", date(d)));
    }
    if let Some((loc, title)) = image {
      self.out.push_str(&format!(
        "<image:image><image:loc>{}</image:loc>",
        xml_escape(&format!("{}{loc}", self.base))
      ));
      if let Some(t) = title {
        self
          .out
          .push_str(&format!("<image:title>{}</image:title>", xml_escape(&t)));
      }
      self.out.push_str("</image:image>");
    }
    self.out.push_str(
      "</url>
",
    );
  }
}

struct Entry {
  title: String,
  path: String,
  published: Option<DateTime<FixedOffset>>,
  updated: DateTime<FixedOffset>,
  summary: Option<String>,
  html: String,
}

fn atom(base: &str, site_title: &str, self_path: &str, entries: Vec<Entry>) -> String {
  let updated = entries
    .iter()
    .map(|e| e.updated)
    .max()
    .map_or_else(|| "1970-01-01T00:00:00Z".to_owned(), |d| d.to_rfc3339());
  // Home of the feed's language (`/` or `/en`).
  let home = xml_escape(&format!("{base}{}", urls::home()));
  let mut out = format!(
    "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<feed xmlns=\"http://www.w3.org/2005/Atom\">\n<title>{}</title>\n\
         <link rel=\"self\" href=\"{}\"/>\n<link rel=\"alternate\" href=\"{home}\"/>\n<id>{home}</id>\n<updated>{updated}</updated>\n",
    xml_escape(site_title),
    xml_escape(&format!("{base}{self_path}")),
  );
  for e in entries {
    let link = xml_escape(&format!("{base}{}", e.path));
    out.push_str(&format!("<entry>\n<title>{}</title>\n<link href=\"{link}\"/>\n<id>{link}</id>\n<updated>{}</updated>\n", xml_escape(&e.title), e.updated.to_rfc3339()));
    if let Some(p) = e.published {
      out.push_str(&format!("<published>{}</published>\n", p.to_rfc3339()));
    }
    if let Some(s) = e.summary.filter(|s| !s.is_empty()) {
      out.push_str(&format!("<summary>{}</summary>\n", xml_escape(&s)));
    }
    out.push_str(&format!(
      "<content type=\"html\">{}</content>\n</entry>\n",
      xml_escape(&e.html)
    ));
  }
  out.push_str("</feed>\n");
  out
}

/// Site title and interface texts in the language of the feed (`site.seo`, see `i18n::SiteSeo`; theme catalogs).
struct FeedTexts {
  title: String,
  theme: std::sync::Arc<crate::theme::Theme>,
  locale: String,
  default: String,
}

impl FeedTexts {
  fn t(&self, key: &str, args: Vec<(String, Arg)>) -> String {
    theme_text(&self.theme, &self.locale, &self.default, key, args)
  }
}

async fn feed_texts(state: &AppState) -> AppResult<FeedTexts> {
  use entity::settings;
  let rows = settings::Entity::find()
    .filter(settings::Column::Key.is_in([
      "site.seo",
      "site.title",
      "site.language",
      "site.languages",
      "site.theme",
    ]))
    .all(&state.db)
    .await?;
  let get = |k: &str| rows.iter().find(|r| r.key == k).map(|r| &r.value);
  let languages = Languages::from_settings(get("site.language"), get("site.languages"));
  let locale = i18n::current().map_or_else(|| languages.default.clone(), |l| l.code);
  let theme = state.themes.active(
    get("site.theme")
      .and_then(|v| v.as_str())
      .map(str::trim)
      .filter(|s| !s.is_empty()),
  )?;
  let title = i18n::SiteSeo::resolve(
    get("site.seo"),
    get("site.title"),
    None,
    &locale,
    &languages.default,
  )
  .title;
  let mut texts = FeedTexts {
    title: String::new(),
    theme,
    locale,
    default: languages.default,
  };
  texts.title = title.unwrap_or_else(|| texts.t("default-site-title", vec![]));
  Ok(texts)
}

/// Atom feed of the 30 latest public photos.
pub async fn feed_photos(State(state): State<AppState>, headers: HeaderMap) -> AppResult<Response> {
  let base = base_url(&state, &headers);
  let mut rows = newest_first(public_photos())
    .limit(30)
    .all(&state.db)
    .await?;
  translate_photos(&state.db, &mut rows).await?;
  let texts = feed_texts(&state).await?;
  let entries = rows
    .into_iter()
    .filter_map(|p| {
      let slug = p.slug.clone()?;
      let title = p
        .title
        .clone()
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| texts.t("photo", vec![]));
      let image = format!("{base}{}", Media::urls(&p).0.large);
      let caption = p
        .caption
        .as_deref()
        .map(render_markdown)
        .unwrap_or_default();
      Some(Entry {
        html: format!(
          "<p><img src=\"{}\" alt=\"{}\"/></p>{caption}",
          xml_escape(&image),
          xml_escape(&title)
        ),
        summary: p.caption.as_deref().map(|c| excerpt(c, 200)),
        title,
        path: urls::photo(&slug),
        published: p.published_at,
        updated: p.modified_at,
      })
    })
    .collect();
  Ok(xml(
    atom(&base, &texts.title, &urls::feed(), entries),
    "application/atom+xml; charset=utf-8",
    &headers,
  ))
}

/// Atom feed of the 30 latest published essays.
pub async fn feed_essays(State(state): State<AppState>, headers: HeaderMap) -> AppResult<Response> {
  let base = base_url(&state, &headers);
  let texts = feed_texts(&state).await?;
  let entries = public_essays(&page_locale(&state.db).await?)
    .limit(30)
    .all(&state.db)
    .await?
    .into_iter()
    .filter_map(|t| {
      let slug = t.slug.clone()?;
      Some(Entry {
        title: t.title.clone().unwrap_or_else(|| texts.t("essay", vec![])),
        path: urls::essay(&slug),
        published: t.published_at,
        updated: t.modified_at,
        summary: t
          .excerpt
          .clone()
          .or_else(|| t.content.as_deref().map(|c| excerpt(c, 200))),
        html: super::views::text_body_html(&t),
      })
    })
    .collect();
  let title = texts.t(
    "feed-essays",
    vec![("site".into(), Arg::Text(texts.title.clone()))],
  );
  Ok(xml(
    atom(&base, &title, &urls::essays_feed(), entries),
    "application/atom+xml; charset=utf-8",
    &headers,
  ))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn xml_is_escaped() {
    assert_eq!(
      xml_escape("a & b <c> \"d\" 'e'"),
      "a &amp; b &lt;c&gt; &quot;d&quot; &apos;e&apos;"
    );
    assert_eq!(xml_escape("ok\u{0}\u{8}fin\n"), "okfin\n");
  }
}

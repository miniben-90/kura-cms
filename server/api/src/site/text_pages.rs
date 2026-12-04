//! Pages of texts: essay index, an essay, a page.

use axum::{
  extract::{Path, Query, State},
  http::{HeaderMap, StatusCode, Uri},
  response::Response,
};
use entity::{enums::TextKind, photos, tags, texts};
use sea_orm::{
  ColumnTrait, Condition, DatabaseConnection, EntityTrait, ModelTrait, QueryFilter, QueryOrder,
};

use serde_json::{Value, json};

use crate::{
  error::AppResult,
  i18n::{self},
  state::AppState,
  theme::excerpt,
  urls,
  visibility::{Viewer, text_condition},
};

use super::content::{
  PageQuery, current_page, og_image, page_locale, paged, public_essays, public_photos,
  translate_photo,
};
use super::context::{Alternate, Common, Seo, common};
use super::render::{json_for_script, missing, render, to_value};
use super::views::{Pagination, PhotoView, TextView, page_url};

pub(super) async fn essays_index(
  State(state): State<AppState>,
  headers: HeaderMap,
  uri: Uri,
  Query(q): Query<PageQuery>,
) -> AppResult<Response> {
  let c = common(&state, &headers).await?;
  let (page, per_page) = (current_page(&q), c.number("essays_per_page", 10, 1, 50));
  let (rows, total) = paged(
    public_essays(&page_locale(&state.db).await?),
    &state.db,
    page,
    per_page,
  )
  .await?;
  if rows.is_empty() && page > 1 {
    return Ok(missing(&state, &headers, &uri).await);
  }
  let pagination = Pagination::new(&urls::essays(), page, per_page, total);
  let seo = Seo {
    title: Some(c.paged_title("essays", page)),
    description: c.site.description.clone(),
    canonical: Some(c.abs(&page_url(&urls::essays(), page))),
    og_type: "website",
    prev: pagination.prev_url.as_deref().map(|u| c.abs(u)),
    next: pagination.next_url.as_deref().map(|u| c.abs(u)),
    ..Default::default()
  };
  let essays: Vec<TextView> = rows.into_iter().map(TextView::new).collect();
  render(
    &c,
    "essays.html",
    StatusCode::OK,
    seo,
    vec![
      ("essays", to_value(&essays)),
      ("pagination", to_value(&pagination)),
    ],
    &headers,
  )
}

/// Essay or page: same reading template, with featured photo and categories.
async fn text_page(
  state: &AppState,
  headers: &HeaderMap,
  uri: &Uri,
  slug: &str,
  kind: TextKind,
) -> AppResult<Response> {
  let locale = page_locale(&state.db).await?;
  let Some(text) = texts::Entity::find()
    .filter(text_condition(Viewer::Anonymous))
    .filter(texts::Column::Locale.eq(locale))
    .filter(texts::Column::Kind.eq(kind))
    .filter(texts::Column::Slug.eq(slug))
    .one(&state.db)
    .await?
  else {
    return Ok(missing(state, headers, uri).await);
  };
  let c = common(state, headers).await?;
  let db = &state.db;
  let tag_links: Vec<Value> = text
    .find_related(tags::Entity)
    .order_by_asc(tags::Column::Name)
    .all(db)
    .await?
    .into_iter()
    .map(|t| json!({ "name": t.name, "url": urls::tag(&t.name) }))
    .collect();
  let featured = match text.featured_image_id {
    Some(id) => {
      public_photos()
        .filter(photos::Column::Id.eq(id))
        .one(db)
        .await?
    }
    None => None,
  };
  let (og, w, h) = featured
    .as_ref()
    .map_or((None, None, None), |p| og_image(&c, p));
  let canonical = c.abs(&urls::text(kind, slug));
  let description = text
    .excerpt
    .clone()
    .filter(|e| !e.trim().is_empty())
    .or_else(|| text.content.as_deref().map(|b| excerpt(b, 160)))
    .filter(|d| !d.is_empty());
  let json_ld = json!({
      "@context": "https://schema.org",
      "@type": if kind == TextKind::Essay { "Article" } else { "WebPage" },
      "headline": text.title,
      "description": description,
      "url": canonical,
      "image": og,
      "datePublished": text.published_at.map(|d| d.to_rfc3339()),
      "dateModified": text.modified_at.to_rfc3339(),
  });
  let seo = Seo {
    title: text.title.clone(),
    description,
    canonical: Some(canonical),
    og_type: if kind == TextKind::Essay {
      "article"
    } else {
      "website"
    },
    og_image: og,
    og_image_width: w,
    og_image_height: h,
    json_ld: Some(json_for_script(&json_ld)),
    alternates: Some(text_alternates(&c, db, &text).await?),
    ..Default::default()
  };
  let template = if kind == TextKind::Essay {
    "essay.html"
  } else {
    "page.html"
  };
  render(
    &c,
    template,
    StatusCode::OK,
    seo,
    vec![
      ("text", to_value(&TextView::full(text))),
      (
        "featured_photo",
        match featured {
          Some(p) => to_value(&PhotoView::new(translate_photo(db, p).await?, &c.photo_alt)),
          None => Value::Null,
        },
      ),
      ("tags", Value::Array(tag_links)),
    ],
    headers,
  )
}

/// Published versions of a text in the enabled languages (same translation group).
async fn text_alternates(
  c: &Common,
  db: &DatabaseConnection,
  text: &texts::Model,
) -> AppResult<Vec<Alternate>> {
  let root = text.source_id.unwrap_or(text.id);
  let group = texts::Entity::find()
    .filter(text_condition(Viewer::Anonymous))
    .filter(
      Condition::any()
        .add(texts::Column::Id.eq(root))
        .add(texts::Column::SourceId.eq(root)),
    )
    .filter(texts::Column::Locale.is_in(c.languages.enabled.iter().map(String::as_str)))
    .all(db)
    .await?;
  Ok(
    c.languages
      .enabled
      .iter()
      .filter_map(|code| {
        let t = group.iter().find(|t| t.locale == *code)?;
        let slug = t.slug.as_deref()?;
        Some(Alternate {
          locale: code.clone(),
          url: c.abs(&i18n::sync_scope(c.languages.site_locale(code), || {
            urls::text(t.kind, slug)
          })),
        })
      })
      .collect(),
  )
}

pub(super) async fn essay_page(
  State(state): State<AppState>,
  headers: HeaderMap,
  uri: Uri,
  Path(slug): Path<String>,
) -> AppResult<Response> {
  text_page(&state, &headers, &uri, &slug, TextKind::Essay).await
}

/// `/{slug}`: a site page (e.g. `/about`).
pub(super) async fn page(
  State(state): State<AppState>,
  headers: HeaderMap,
  uri: Uri,
  Path(slug): Path<String>,
) -> AppResult<Response> {
  if crate::slug::validate(&slug).is_err() {
    return Ok(missing(&state, &headers, &uri).await); // /favicon.ico, /wp-login.php…: no database query
  }
  text_page(&state, &headers, &uri, &slug, TextKind::Page).await
}

//! Pages of photos: home, photo index, a photo (alone or in an album), featured.

use axum::{
  extract::{Path, Query, State},
  http::{HeaderMap, StatusCode, Uri},
  response::Response,
};
use entity::{album_photos, albums, categories, photos, tags};
use sea_orm::{
  ColumnTrait, DatabaseConnection, EntityTrait, ModelTrait, QueryFilter, QueryOrder, QuerySelect,
};

use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
  dto::ExifDto,
  error::AppResult,
  queries, redirects,
  state::AppState,
  theme::excerpt,
  urls,
  visibility::{Viewer, album_condition, visible_album_ids},
};

use super::content::{
  FEATURED_ALBUMS_MAX, PageQuery, album_views, child_albums, current_page, featured_albums,
  featured_photos, newest_first, og_image, page_locale, paged, photo_views, public_essays,
  public_photos, translate_albums, translate_categories, translate_photo,
};
use super::context::{Seo, common};
use super::render::{json_for_script, missing, redirect, render, to_value};
use super::views::{Pagination, PhotoView, TextView, page_url};

pub(super) async fn home(State(state): State<AppState>, headers: HeaderMap) -> AppResult<Response> {
  let c = common(&state, &headers).await?;
  let count = c.number("home_photos", 12, 1, 60);
  let mut photos = featured_photos().limit(count).all(&state.db).await?;
  let featured = !photos.is_empty();
  if !featured {
    photos = newest_first(public_photos())
      .limit(count)
      .all(&state.db)
      .await?;
  }
  let essays = public_essays(&page_locale(&state.db).await?)
    .limit(3)
    .all(&state.db)
    .await?;
  let albums = album_views(&state.db, &c, child_albums(&state.db, None, 12).await?).await?;

  let (og, w, h) = photos
    .first()
    .map_or((None, None, None), |p| og_image(&c, p));
  let seo = Seo {
    description: c.site.description.clone(),
    canonical: Some(c.abs(&urls::home())),
    og_type: "website",
    og_image: og,
    og_image_width: w,
    og_image_height: h,
    ..Default::default()
  };
  render(
    &c,
    "home.html",
    StatusCode::OK,
    seo,
    vec![
      ("photos", photo_views(&state.db, &c, photos).await?),
      ("featured", json!(featured)),
      (
        "essays",
        to_value(&essays.into_iter().map(TextView::new).collect::<Vec<_>>()),
      ),
      ("albums", to_value(&albums)),
    ],
    &headers,
  )
}

pub(super) async fn photos_index(
  State(state): State<AppState>,
  headers: HeaderMap,
  uri: Uri,
  Query(q): Query<PageQuery>,
) -> AppResult<Response> {
  let c = common(&state, &headers).await?;
  let (page, per_page) = (current_page(&q), c.number("photos_per_page", 24, 6, 100));
  let (rows, total) = paged(newest_first(public_photos()), &state.db, page, per_page).await?;
  if rows.is_empty() && (page > 1 || total > 0) {
    return Ok(missing(&state, &headers, &uri).await);
  }
  let pagination = Pagination::new(&urls::photos(), page, per_page, total);
  let seo = Seo {
    title: Some(c.paged_title("photos", page)),
    description: c.site.description.clone(),
    canonical: Some(c.abs(&page_url(&urls::photos(), page))),
    og_type: "website",
    prev: pagination.prev_url.as_deref().map(|u| c.abs(u)),
    next: pagination.next_url.as_deref().map(|u| c.abs(u)),
    ..Default::default()
  };
  render(
    &c,
    "photos.html",
    StatusCode::OK,
    seo,
    vec![
      ("photos", photo_views(&state.db, &c, rows).await?),
      ("pagination", to_value(&pagination)),
    ],
    &headers,
  )
}

#[derive(Debug, Deserialize)]
pub(super) struct PhotoQuery {
  pub(super) album: Option<String>,
}

/// Where the album of a photo page comes from.
#[derive(Debug, Clone, Copy)]
enum AlbumContext<'a> {
  /// `/albums/{album}/photos/{photo}`: the photo seen in an album (previous / next in the album's order).
  Path(&'a str),
  /// Old form `/photos/{photo}?album={album}`: redirected to the path form.
  Query(&'a str),
}

impl<'a> AlbumContext<'a> {
  pub(super) fn slug(self) -> &'a str {
    match self {
      Self::Path(s) | Self::Query(s) => s,
    }
  }
}

pub(super) async fn photo_page(
  State(state): State<AppState>,
  headers: HeaderMap,
  uri: Uri,
  Path(slug): Path<String>,
  Query(q): Query<PhotoQuery>,
) -> AppResult<Response> {
  let context = q.album.as_deref().map(AlbumContext::Query);
  photo_view(&state, &headers, &uri, &slug, context).await
}

pub(super) async fn album_photo_page(
  State(state): State<AppState>,
  headers: HeaderMap,
  uri: Uri,
  Path((album, slug)): Path<(String, String)>,
) -> AppResult<Response> {
  photo_view(
    &state,
    &headers,
    &uri,
    &slug,
    Some(AlbumContext::Path(&album)),
  )
  .await
}

/// New slug of a photo or an album renamed since (the `redirects` rows that slug changes record); `prefix` is
/// `/photos/` or `/albums/`. Lets `/albums/{album}/photos/{photo}` follow a rename of either part in a single hop.
async fn moved_slug(
  db: &DatabaseConnection,
  prefix: &str,
  slug: &str,
) -> AppResult<Option<String>> {
  let Some(target) = redirects::resolve(db, &format!("{prefix}{slug}"), None).await? else {
    return Ok(None);
  };
  Ok(
    urls::unlocalize(&target.location)
      .strip_prefix(prefix)
      .filter(|s| !s.is_empty() && !s.contains(['/', '?', '#']))
      .map(str::to_owned),
  )
}

/// The query string without its `album` parameter (old album context, now in the path).
fn without_album(query: Option<&str>) -> Option<String> {
  let rest: Vec<&str> = query
    .unwrap_or("")
    .split('&')
    .filter(|p| !p.is_empty() && *p != "album" && !p.starts_with("album="))
    .collect();
  (!rest.is_empty()).then(|| rest.join("&"))
}

/// Photo page, alone (`/photos/{photo}`) or in an album (`/albums/{album}/photos/{photo}`). The canonical URL is always
/// `/photos/{photo}`: a photo in several albums is a single page to index.
async fn photo_view(
  state: &AppState,
  headers: &HeaderMap,
  uri: &Uri,
  slug: &str,
  album_context: Option<AlbumContext<'_>>,
) -> AppResult<Response> {
  let db = &state.db;
  let Some(photo) = public_photos()
    .filter(photos::Column::Slug.eq(slug))
    .one(db)
    .await?
  else {
    // A renamed photo seen in an album: straight to its new address in the (possibly renamed) album, in one hop.
    if let Some(ctx) = album_context
      && let Some(new_slug) = moved_slug(db, "/photos/", slug).await?
    {
      let album = moved_slug(db, "/albums/", ctx.slug())
        .await?
        .unwrap_or_else(|| ctx.slug().to_owned());
      let query = match ctx {
        AlbumContext::Path(_) => uri.query().map(str::to_owned),
        AlbumContext::Query(_) => without_album(uri.query()),
      };
      let location = redirects::with_query(urls::album_photo(&album, &new_slug), query.as_deref());
      return Ok(redirect(&location, StatusCode::MOVED_PERMANENTLY));
    }
    return Ok(missing(state, headers, uri).await);
  };

  // (Visible) albums containing the photo.
  let mut photo_albums = albums::Entity::find()
    .inner_join(album_photos::Entity)
    .filter(album_photos::Column::PhotoId.eq(photo.id))
    .filter(album_condition(Viewer::Anonymous))
    .filter(albums::Column::Slug.is_not_null())
    .order_by_asc(albums::Column::Id)
    .all(db)
    .await?;
  if !photo_albums.is_empty()
    && let Some(visible) = visible_album_ids(db, Viewer::Anonymous).await?
  {
    photo_albums.retain(|a| visible.contains(&a.id));
  }
  let holds = |s: &str| photo_albums.iter().any(|a| a.slug.as_deref() == Some(s));

  // Album context. The old query form moves to the path form; a path whose album does not (or no longer) hold the photo
  // follows a renamed album, otherwise shows the photo alone (302: it may be added back). An unknown, private or hidden
  // album answers like an album without the photo: nothing is revealed about it.
  let album_slug: Option<String> = match album_context {
    None => None,
    Some(AlbumContext::Query(a)) if holds(a) => {
      let location = redirects::with_query(
        urls::album_photo(a, slug),
        without_album(uri.query()).as_deref(),
      );
      return Ok(redirect(&location, StatusCode::MOVED_PERMANENTLY));
    }
    // Old form with an album that does not hold the photo: ignored, as before.
    Some(AlbumContext::Query(_)) => None,
    Some(AlbumContext::Path(a)) if holds(a) => Some(a.to_owned()),
    Some(AlbumContext::Path(a)) => {
      let (location, status) = match moved_slug(db, "/albums/", a).await? {
        Some(new) if holds(&new) => (urls::album_photo(&new, slug), StatusCode::MOVED_PERMANENTLY),
        _ => (urls::photo(slug), StatusCode::FOUND),
      };
      return Ok(redirect(
        &redirects::with_query(location, uri.query()),
        status,
      ));
    }
  };

  translate_albums(db, &mut photo_albums).await?;
  let photo = translate_photo(db, photo).await?;
  let c = common(state, headers).await?;

  let tag_names: Vec<String> = photo
    .find_related(tags::Entity)
    .order_by_asc(tags::Column::Name)
    .all(db)
    .await?
    .into_iter()
    .map(|t| t.name)
    .collect();
  let tag_links: Vec<Value> = tag_names
    .iter()
    .map(|n| json!({ "name": n, "url": urls::tag(n) }))
    .collect();
  let mut cat_rows = photo.find_related(categories::Entity).all(db).await?;
  translate_categories(db, &mut cat_rows).await?;
  // Sorted in the page language (the translated titles).
  cat_rows.sort_by_key(|k| k.title.to_lowercase());
  let cats: Vec<Value> = cat_rows
    .into_iter()
    .map(|k| json!({ "title": k.title, "slug": k.slug, "url": urls::category(&k.slug) }))
    .collect();

  // Previous / next photo in the album's order.
  let mut context = Value::Null;
  if let Some(album) = album_slug
    .as_deref()
    .and_then(|s| photo_albums.iter().find(|a| a.slug.as_deref() == Some(s)))
  {
    let ids: Vec<(i32, Option<String>)> = queries::album_photos(album, Viewer::Anonymous)
      .filter(photos::Column::Slug.is_not_null())
      .select_only()
      .column(photos::Column::Id)
      .column(photos::Column::Slug)
      .into_tuple()
      .all(db)
      .await?;
    if let Some(pos) = ids.iter().position(|(id, _)| *id == photo.id) {
      let album_slug = album.slug.clone().unwrap_or_default();
      let link = |i: Option<&(i32, Option<String>)>| {
        i.and_then(|(_, s)| s.as_deref())
          .map(|s| urls::album_photo(&album_slug, s))
      };
      context = json!({
          "album": { "title": album.title, "url": urls::album(&album_slug) },
          "prev_url": pos.checked_sub(1).and_then(|i| link(ids.get(i))),
          "next_url": link(ids.get(pos + 1)),
          "position": pos + 1,
          "count": ids.len(),
      });
    }
  }

  let exif = if c.flag("show_exif", true) {
    state
      .media
      .read_metadata(&photo)
      .await
      .ok()
      .map(|m| to_value(&ExifDto::new(m, Viewer::Anonymous)))
  } else {
    None
  };

  let canonical = c.abs(&urls::photo(slug));
  let (og, w, h) = og_image(&c, &photo);
  let title = photo.title.clone().filter(|t| !t.trim().is_empty());
  let description = photo
    .caption
    .as_deref()
    .map(|t| excerpt(t, 160))
    .filter(|d| !d.is_empty())
    .or_else(|| title.clone());
  let view = PhotoView::new(photo.clone(), &c.photo_alt);
  // Credit and copyright (Google Images shows them; `license` only for a Creative Commons photo).
  let author = json!({ "@type": "Person", "name": c.site.author.name });
  let json_ld = json!({
      "@context": "https://schema.org",
      "@type": "ImageObject",
      "creator": author,
      "copyrightHolder": author,
      "creditText": c.site.author.name,
      "copyrightYear": view.copyright_year,
      "copyrightNotice": format!("© {} {}", view.copyright_year, c.site.author.name),
      "license": view.creative_commons.as_ref().map(|cc| cc.url),
      "name": title,
      "description": photo.caption.as_deref().map(|t| excerpt(t, 300)),
      "contentUrl": og,
      "url": canonical,
      "width": w,
      "height": h,
      "datePublished": photo.published_at.map(|d| d.to_rfc3339()),
      "dateCreated": photo.captured_local().map(|d| d.to_rfc3339()),
  });
  let seo = Seo {
    title: title.clone().or_else(|| Some(c.t("photo"))),
    description,
    canonical: Some(canonical),
    og_type: "article",
    og_image: og,
    og_image_width: w,
    og_image_height: h,
    json_ld: Some(json_for_script(&json_ld)),
    switch_path: album_slug.as_deref().map(|a| urls::album_photo(a, slug)),
    ..Default::default()
  };
  let album_views = album_views(db, &c, photo_albums).await?;
  render(
    &c,
    "photo.html",
    StatusCode::OK,
    seo,
    vec![
      ("photo", to_value(&view)),
      ("tags", Value::Array(tag_links)),
      ("categories", Value::Array(cats)),
      ("albums", to_value(&album_views)),
      ("context", context),
      ("exif", exif.unwrap_or(Value::Null)),
    ],
    headers,
  )
}

/// `/featured`: featured albums (first page only) and featured photos (paginated). Nothing featured: a real 404.
pub(super) async fn featured_page(
  State(state): State<AppState>,
  headers: HeaderMap,
  uri: Uri,
  Query(q): Query<PageQuery>,
) -> AppResult<Response> {
  let c = common(&state, &headers).await?;
  let db = &state.db;
  let (page, per_page) = (current_page(&q), c.number("photos_per_page", 24, 6, 100));
  let (rows, total) = paged(featured_photos(), db, page, per_page).await?;
  let albums = if page == 1 {
    featured_albums(db, FEATURED_ALBUMS_MAX).await?
  } else {
    Vec::new()
  };
  if rows.is_empty() && (page > 1 || total > 0 || albums.is_empty()) {
    return Ok(missing(&state, &headers, &uri).await);
  }
  let pagination = Pagination::new(&urls::featured(), page, per_page, total);
  let (og, w, h) = rows.first().map_or((None, None, None), |p| og_image(&c, p));
  let seo = Seo {
    title: Some(c.paged_title("featured", page)),
    description: c.site.description.clone(),
    canonical: Some(c.abs(&page_url(&urls::featured(), page))),
    og_type: "website",
    og_image: og,
    og_image_width: w,
    og_image_height: h,
    prev: pagination.prev_url.as_deref().map(|u| c.abs(u)),
    next: pagination.next_url.as_deref().map(|u| c.abs(u)),
    ..Default::default()
  };
  render(
    &c,
    "featured.html",
    StatusCode::OK,
    seo,
    vec![
      ("albums", to_value(&album_views(db, &c, albums).await?)),
      ("photos", photo_views(db, &c, rows).await?),
      ("pagination", to_value(&pagination)),
    ],
    &headers,
  )
}

use axum::{
  Json,
  extract::{Path, Query, State},
  http::{HeaderMap, StatusCode},
  response::Response,
};
use chrono::{DateTime, FixedOffset};
use entity::{categories, enums::TextKind, photos, tags, texts};
use sea_orm::{
  ActiveModelTrait, ColumnTrait, Condition, ConnectionTrait, EntityTrait, IntoActiveModel,
  ModelTrait, Order, PaginatorTrait, QueryFilter, QueryOrder, Set, TransactionTrait,
  sea_query::{Expr, ExprTrait, Func},
};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

use super::shared::{SetCategories, SetTags};
use crate::{
  auth::{Auth, service::now, token},
  blocks::{self, Doc, Mode},
  dto::{CategoryDto, TextDetail, TextDto, TextTranslationDto},
  error::{AppError, AppResult, ErrorBody},
  extract::AppJson,
  i18n::{self, Languages},
  links,
  pagination::{Page, PageParams, apply_sort, check_len, contains_ci, fetch_page, parse_sort},
  redirects,
  serde_helpers::double_option,
  site, slug,
  state::AppState,
  urls,
  visibility::{Viewer, text_condition},
};

pub fn routes() -> OpenApiRouter<AppState> {
  OpenApiRouter::new()
    .routes(routes!(list_texts, create_text))
    .routes(routes!(get_text, patch_text, delete_text))
    .routes(routes!(set_text_tags))
    .routes(routes!(set_text_categories))
    .routes(routes!(get_doc, put_doc))
    .routes(routes!(render_preview))
    .routes(routes!(canvas))
    .routes(routes!(publish))
    .routes(routes!(unpublish))
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct TextFilter {
  /// `essay` or `page`.
  pub kind: Option<TextKind>,
  pub slug: Option<String>,
  /// Language of the texts (BCP 47 code, e.g. `fr`, `en-GB`).
  pub locale: Option<String>,
  /// Filter on the publication state. Ignored for an anonymous visitor (who only sees published texts).
  pub published: Option<bool>,
  /// Tag name (case ignored).
  pub tag: Option<String>,
  /// Category slug.
  pub category: Option<String>,
  /// Search in the title.
  pub q: Option<String>,
  /// `published_at` (default, descending), `title`, `created_at`, `modified_at`; `-` prefix for descending.
  pub sort: Option<String>,
}

/// List of the essays and pages visible to the caller (only published ones for an anonymous visitor).
#[utoipa::path(
    get, path = "/texts", tag = "texts",
    params(PageParams, TextFilter),
    responses((status = 200, body = Page<TextDto>), (status = 400, body = ErrorBody)),
    security((), ("session" = []), ("bearer" = []))
)]
async fn list_texts(
  State(state): State<AppState>,
  viewer: Viewer,
  Query(page): Query<PageParams>,
  Query(f): Query<TextFilter>,
) -> AppResult<Json<Page<TextDto>>> {
  let mut sel = texts::Entity::find().filter(text_condition(viewer));
  if let Some(k) = f.kind {
    sel = sel.filter(texts::Column::Kind.eq(k));
  }
  if let Some(s) = &f.slug {
    sel = sel.filter(texts::Column::Slug.eq(s.as_str()));
  }
  if let Some(l) = &f.locale {
    sel = sel.filter(texts::Column::Locale.eq(l.as_str()));
  }
  if let Some(p) = f.published {
    sel = sel.filter(texts::Column::Published.eq(p));
  }
  if let Some(tag) = &f.tag {
    sel = sel
      .inner_join(tags::Entity)
      .filter(Expr::expr(Func::lower(Expr::col(tags::Column::Name))).eq(tag.to_lowercase()));
  }
  if let Some(cat) = &f.category {
    sel = sel
      .inner_join(categories::Entity)
      .filter(categories::Column::Slug.eq(cat.as_str()));
  }
  if let Some(q) = f.q.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
    sel = sel.filter(contains_ci(texts::Column::Title, q));
  }
  let order = parse_sort(
    f.sort.as_deref(),
    &[
      ("published_at", texts::Column::PublishedAt),
      ("title", texts::Column::Title),
      ("created_at", texts::Column::CreatedAt),
      ("modified_at", texts::Column::ModifiedAt),
    ],
    (texts::Column::PublishedAt, Order::Desc),
  )?;
  let sel = apply_sort(sel, order, texts::Column::Id);
  Ok(Json(
    fetch_page(sel, &state.db, &page, |m| TextDto::new(m, viewer)).await?,
  ))
}

/// Text detail, with its tags and categories.
#[utoipa::path(
    get, path = "/texts/{id}", tag = "texts",
    params(("id" = i32, Path, description = "Text id")),
    responses((status = 200, body = TextDetail), (status = 404, body = ErrorBody)),
    security((), ("session" = []), ("bearer" = []))
)]
async fn get_text(
  State(state): State<AppState>,
  viewer: Viewer,
  Path(id): Path<i32>,
) -> AppResult<Json<TextDetail>> {
  let text = texts::Entity::find_by_id(id)
    .filter(text_condition(viewer))
    .one(&state.db)
    .await?
    .ok_or(AppError::NotFound)?;
  let tag_names = text
    .find_related(tags::Entity)
    .order_by_asc(tags::Column::Name)
    .all(&state.db)
    .await?
    .into_iter()
    .map(|t| t.name)
    .collect();
  let cats = text
    .find_related(categories::Entity)
    .order_by_asc(categories::Column::Title)
    .all(&state.db)
    .await?
    .into_iter()
    .map(CategoryDto::from)
    .collect();
  let translations = group_members(&state.db, &text, viewer)
    .await?
    .into_iter()
    .filter(|t| t.id != text.id)
    .map(TextTranslationDto::from)
    .collect();
  Ok(Json(TextDetail {
    text: TextDto::new(text, viewer),
    tags: tag_names,
    categories: cats,
    translations,
  }))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateText {
  /// Ignored for a translation (`source_id`): it takes the type of its original.
  #[serde(default)]
  pub kind: TextKind,
  /// Language of the text (an enabled language). Default: the default language of the site.
  pub locale: Option<String>,
  /// Text this one translates: the new text joins its group (at most one text per language).
  pub source_id: Option<i32>,
  pub title: Option<String>,
  /// Derived from the title if missing.
  pub slug: Option<String>,
  /// Published content (Markdown).
  pub content: Option<String>,
  pub excerpt: Option<String>,
  pub draft_title: Option<String>,
  pub draft: Option<String>,
  #[serde(default)]
  pub published: bool,
  pub featured_image_id: Option<i32>,
  pub custom_featured_image: Option<String>,
  pub featured: Option<bool>,
  /// If the text is published without a date, today's date is used.
  pub published_at: Option<DateTime<FixedOffset>>,
}

/// Partial update: a missing field is kept, a `null` field is cleared.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PatchText {
  /// Rejected (409) for a text that has translations or is one: its group would mix types.
  pub kind: Option<TextKind>,
  /// New language (an enabled language, not already used in the group).
  pub locale: Option<String>,
  #[serde(default, deserialize_with = "double_option")]
  #[schema(value_type = Option<String>)]
  pub title: Option<Option<String>>,
  pub slug: Option<String>,
  #[serde(default, deserialize_with = "double_option")]
  #[schema(value_type = Option<String>)]
  pub content: Option<Option<String>>,
  #[serde(default, deserialize_with = "double_option")]
  #[schema(value_type = Option<String>)]
  pub excerpt: Option<Option<String>>,
  #[serde(default, deserialize_with = "double_option")]
  #[schema(value_type = Option<String>)]
  pub draft_title: Option<Option<String>>,
  #[serde(default, deserialize_with = "double_option")]
  #[schema(value_type = Option<String>)]
  pub draft: Option<Option<String>>,
  pub published: Option<bool>,
  #[serde(default, deserialize_with = "double_option")]
  #[schema(value_type = Option<i32>)]
  pub featured_image_id: Option<Option<i32>>,
  #[serde(default, deserialize_with = "double_option")]
  #[schema(value_type = Option<String>)]
  pub custom_featured_image: Option<Option<String>>,
  pub featured: Option<bool>,
  #[serde(default, deserialize_with = "double_option")]
  #[schema(value_type = Option<String>, format = DateTime)]
  pub published_at: Option<Option<DateTime<FixedOffset>>>,
}

/// Slug of a text. A **page** lives at the root (`/about`): its slug must not hide a section
/// of the site (`/albums`, `/api`…) nor a language prefix (`/en`). Derived from the title, a reserved slug becomes "…-page"; if provided, it is rejected.
async fn text_slug(
  state: &AppState,
  kind: TextKind,
  locale: &str,
  explicit: Option<&str>,
  title: Option<&str>,
  own_id: Option<i32>,
) -> AppResult<Option<String>> {
  let resolve = |explicit: Option<String>, title: Option<String>| {
    let db = state.db.clone();
    let scope = Condition::all().add(texts::Column::Locale.eq(locale));
    async move {
      slug::resolve_in::<texts::Entity, _>(
        &db,
        texts::Column::Slug,
        texts::Column::Id,
        scope,
        explicit.as_deref(),
        title.as_deref(),
        own_id,
      )
      .await
    }
  };
  let slug = resolve(explicit.map(str::to_owned), title.map(str::to_owned)).await?;
  if kind != TextKind::Page {
    return Ok(slug);
  }
  // A language segment is reserved too: `/en` is the home of the English site (`docs/I18N.md`).
  let languages = Languages::load(&state.db).await?;
  let reserved = |s: &str| urls::is_reserved(s) || languages.by_segment(s).is_some();
  match slug {
    Some(s) if reserved(&s) => {
      if explicit.is_some() {
        Err(AppError::Conflict(format!(
          "the slug \"{s}\" is reserved: choose another one"
        )))
      } else {
        resolve(None, Some(format!("{} page", title.unwrap_or_default()))).await
      }
    }
    other => Ok(other),
  }
}

async fn ensure_image(state: &AppState, id: Option<i32>) -> AppResult<()> {
  if let Some(id) = id {
    let n = photos::Entity::find_by_id(id)
      .filter(photos::Column::DeletedAt.is_null())
      .count(&state.db)
      .await?;
    if n == 0 {
      return Err(AppError::BadRequest(
        "featured_image_id: photo not found".into(),
      ));
    }
  }
  Ok(())
}

/// Creates an essay or a page.
#[utoipa::path(
    post, path = "/texts", tag = "texts", request_body = CreateText,
    responses((status = 201, body = TextDto), (status = 400, body = ErrorBody), (status = 409, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn create_text(
  State(state): State<AppState>,
  auth: Auth,
  AppJson(body): AppJson<CreateText>,
) -> AppResult<(StatusCode, Json<TextDto>)> {
  auth.require_write()?;
  check_len("title", body.title.as_deref(), 255)?;
  check_len("excerpt", body.excerpt.as_deref(), 255)?;
  ensure_image(&state, body.featured_image_id).await?;
  let languages = Languages::load(&state.db).await?;
  let locale = body.locale.unwrap_or_else(|| languages.default.clone());
  languages.require_enabled(&locale)?;
  let (kind, source_id) = match body.source_id {
    Some(source) => {
      let source = texts::Entity::find_by_id(source)
        .one(&state.db)
        .await?
        .ok_or_else(|| AppError::BadRequest("source_id: text not found".into()))?;
      ensure_locale_free(&state.db, &source, &locale, None).await?;
      (source.kind, Some(source.source_id.unwrap_or(source.id)))
    }
    None => (body.kind, None),
  };
  let slug = text_slug(
    &state,
    kind,
    &locale,
    body.slug.as_deref(),
    body.title.as_deref(),
    None,
  )
  .await?;
  let published_at = body.published_at.or_else(|| body.published.then(now));
  let created = texts::ActiveModel {
    internal_id: Set(token::internal_id()?),
    kind: Set(kind),
    locale: Set(locale),
    source_id: Set(source_id),
    title: Set(body.title),
    slug: Set(slug),
    content: Set(body.content),
    excerpt: Set(body.excerpt),
    draft_title: Set(body.draft_title),
    draft: Set(body.draft),
    published: Set(body.published),
    featured_image_id: Set(body.featured_image_id),
    custom_featured_image: Set(body.custom_featured_image),
    featured: Set(body.featured.unwrap_or(false)),
    published_at: Set(published_at),
    ..Default::default()
  }
  .insert(&state.db)
  .await?;
  Ok((
    StatusCode::CREATED,
    Json(TextDto::new(created, Viewer::Authenticated)),
  ))
}

/// Updates a text (partial update).
#[utoipa::path(
    patch, path = "/texts/{id}", tag = "texts", request_body = PatchText,
    params(("id" = i32, Path, description = "Text id")),
    responses((status = 200, body = TextDto), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn patch_text(
  State(state): State<AppState>,
  auth: Auth,
  Path(id): Path<i32>,
  AppJson(body): AppJson<PatchText>,
) -> AppResult<Json<TextDto>> {
  auth.require_write()?;
  let text = texts::Entity::find_by_id(id)
    .one(&state.db)
    .await?
    .ok_or(AppError::NotFound)?;
  check_len("title", body.title.as_ref().and_then(|t| t.as_deref()), 255)?;
  check_len(
    "excerpt",
    body.excerpt.as_ref().and_then(|t| t.as_deref()),
    255,
  )?;
  if let Some(Some(img)) = body.featured_image_id {
    ensure_image(&state, Some(img)).await?;
  }
  let first_publication =
    body.published == Some(true) && !text.published && text.published_at.is_none();
  if body.kind.is_some_and(|k| k != text.kind)
    && group_members(&state.db, &text, Viewer::Authenticated)
      .await?
      .len()
      > 1
  {
    return Err(AppError::Conflict(
      "this text belongs to a translation group: its type cannot be changed alone".into(),
    ));
  }
  let final_locale = match &body.locale {
    Some(l) if *l != text.locale => {
      Languages::load(&state.db).await?.require_enabled(l)?;
      ensure_locale_free(&state.db, &text, l, Some(text.id)).await?;
      l.clone()
    }
    _ => text.locale.clone(),
  };
  let before = text.clone();
  let mut am = text.into_active_model();
  let final_kind = body.kind.unwrap_or(before.kind);
  if let Some(s) = body.slug.as_deref() {
    am.slug = Set(text_slug(&state, final_kind, &final_locale, Some(s), None, Some(id)).await?);
  } else if final_locale != before.locale
    && let Some(s) = before.slug.as_deref()
  {
    // The slug must stay unique in the new language: 409 if it is taken there.
    am.slug = Set(text_slug(&state, final_kind, &final_locale, Some(s), None, Some(id)).await?);
  } else if final_kind == TextKind::Page && before.slug.as_deref().is_some_and(urls::is_reserved) {
    return Err(AppError::Conflict(
      "the current slug is reserved for a page: change it together with the type".into(),
    ));
  }
  if let Some(v) = body.kind {
    am.kind = Set(v);
  }
  am.locale = Set(final_locale);
  if let Some(v) = body.title {
    am.title = Set(v);
  }
  if let Some(v) = body.content {
    am.content = Set(v);
    // Markdown changed through the API replaces the block rendering (which would be stale).
    am.content_html = Set(None);
    am.html_published_at = Set(None);
  }
  if let Some(v) = body.excerpt {
    am.excerpt = Set(v);
  }
  if let Some(v) = body.draft_title {
    am.draft_title = Set(v);
  }
  if let Some(v) = body.draft {
    am.draft = Set(v);
  }
  if let Some(v) = body.published {
    am.published = Set(v);
  }
  if let Some(v) = body.featured_image_id {
    am.featured_image_id = Set(v);
  }
  if let Some(v) = body.custom_featured_image {
    am.custom_featured_image = Set(v);
  }
  if let Some(v) = body.featured {
    am.featured = Set(v);
  }
  if let Some(v) = body.published_at {
    am.published_at = Set(v);
  } else if first_publication {
    am.published_at = Set(Some(now()));
  }
  am.modified_at = Set(now());
  let updated = am.update(&state.db).await?;
  if let (Some(old), Some(new)) = (&before.slug, &updated.slug) {
    // Old link (or essay/page or language change): 301 to the new one. Paths carry the language prefix.
    let languages = Languages::load(&state.db).await?;
    let path = |locale: &str, kind, slug: &str| {
      i18n::sync_scope(languages.site_locale(locale), || urls::text(kind, slug))
    };
    redirects::record_move(
      &state.db,
      &path(&before.locale, before.kind, old),
      &path(&updated.locale, updated.kind, new),
    )
    .await?;
  }
  Ok(Json(TextDto::new(updated, Viewer::Authenticated)))
}

/// Permanently deletes a text (texts have no trash).
#[utoipa::path(
    delete, path = "/texts/{id}", tag = "texts",
    params(("id" = i32, Path, description = "Text id")),
    responses((status = 204), (status = 404, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn delete_text(
  State(state): State<AppState>,
  auth: Auth,
  Path(id): Path<i32>,
) -> AppResult<StatusCode> {
  auth.require_write()?;
  let txn = state.db.begin().await?;
  let text = texts::Entity::find_by_id(id)
    .one(&txn)
    .await?
    .ok_or(AppError::NotFound)?;
  if text.source_id.is_none() {
    // Deleting an original: its oldest translation becomes the original of the group.
    let heir = texts::Entity::find()
      .filter(texts::Column::SourceId.eq(id))
      .order_by_asc(texts::Column::Id)
      .one(&txn)
      .await?;
    if let Some(heir) = heir {
      texts::Entity::update_many()
        .col_expr(texts::Column::SourceId, Expr::value(heir.id))
        .filter(texts::Column::SourceId.eq(id))
        .exec(&txn)
        .await?;
      texts::Entity::update_many()
        .col_expr(texts::Column::SourceId, Expr::value(Option::<i32>::None))
        .filter(texts::Column::Id.eq(heir.id))
        .exec(&txn)
        .await?;
    }
  }
  texts::Entity::delete_by_id(id).exec(&txn).await?;
  txn.commit().await?;
  Ok(StatusCode::NO_CONTENT)
}

/// Every text of the translation group of `text` (itself included) visible to `viewer`, by language.
async fn group_members<C: ConnectionTrait>(
  db: &C,
  text: &texts::Model,
  viewer: Viewer,
) -> AppResult<Vec<texts::Model>> {
  let root = text.source_id.unwrap_or(text.id);
  Ok(
    texts::Entity::find()
      .filter(text_condition(viewer))
      .filter(
        Condition::any()
          .add(texts::Column::Id.eq(root))
          .add(texts::Column::SourceId.eq(root)),
      )
      .order_by_asc(texts::Column::Locale)
      .all(db)
      .await?,
  )
}

/// 409 if the group of `text` already has a text in `locale` (other than `except`).
async fn ensure_locale_free<C: ConnectionTrait>(
  db: &C,
  text: &texts::Model,
  locale: &str,
  except: Option<i32>,
) -> AppResult<()> {
  let taken = group_members(db, text, Viewer::Authenticated)
    .await?
    .iter()
    .any(|t| t.locale == locale && Some(t.id) != except);
  if taken {
    return Err(AppError::Conflict(format!(
      "this text already has a translation in \"{locale}\""
    )));
  }
  Ok(())
}

/// Replaces the tags of a text.
#[utoipa::path(
    put, path = "/texts/{id}/tags", tag = "texts", request_body = SetTags,
    params(("id" = i32, Path, description = "Text id")),
    responses((status = 204), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn set_text_tags(
  State(state): State<AppState>,
  auth: Auth,
  Path(id): Path<i32>,
  AppJson(body): AppJson<SetTags>,
) -> AppResult<StatusCode> {
  auth.require_write()?;
  texts::Entity::find_by_id(id)
    .one(&state.db)
    .await?
    .ok_or(AppError::NotFound)?;
  let tx = state.db.begin().await?;
  links::set_tags(&tx, "text_tags", "text_id", id, &body.tags).await?;
  tx.commit().await?;
  Ok(StatusCode::NO_CONTENT)
}

/// Replaces the categories of a text.
#[utoipa::path(
    put, path = "/texts/{id}/categories", tag = "texts", request_body = SetCategories,
    params(("id" = i32, Path, description = "Text id")),
    responses((status = 204), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn set_text_categories(
  State(state): State<AppState>,
  auth: Auth,
  Path(id): Path<i32>,
  AppJson(body): AppJson<SetCategories>,
) -> AppResult<StatusCode> {
  auth.require_write()?;
  texts::Entity::find_by_id(id)
    .one(&state.db)
    .await?
    .ok_or(AppError::NotFound)?;
  let tx = state.db.begin().await?;
  links::set_categories(&tx, "text_categories", "text_id", id, &body.category_ids).await?;
  tx.commit().await?;
  Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Block editor: document, preview, canvas, publication
// ---------------------------------------------------------------------------

/// Block document: `{ "version": 1, "blocks": [{ "id", "type", … }] }` (see `docs/TEXTS.md`).
#[derive(Debug, Deserialize, ToSchema)]
pub struct DocBody {
  #[schema(value_type = Object)]
  pub doc: serde_json::Value,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DocResponse {
  #[schema(value_type = Object)]
  pub doc: serde_json::Value,
  /// The document comes from old Markdown content (a single "Markdown" block).
  pub from_legacy: bool,
  pub unpublished_changes: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DraftSaved {
  pub saved_at: DateTime<FixedOffset>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Rendered {
  /// HTML of the editor canvas (blocks marked with `data-block`).
  pub html: String,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct PublishBody {
  /// Publication date; in the future, the publication is **scheduled**. Missing: existing date, otherwise now.
  #[serde(default)]
  #[schema(value_type = Option<String>, format = DateTime)]
  pub published_at: Option<DateTime<FixedOffset>>,
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct CanvasQuery {
  /// `true` (default): editable canvas; `false`: read-only preview.
  pub edit: Option<bool>,
}

async fn find_text(state: &AppState, id: i32) -> AppResult<texts::Model> {
  texts::Entity::find_by_id(id)
    .one(&state.db)
    .await?
    .ok_or(AppError::NotFound)
}

/// Editing document of a text: the draft, otherwise the old Markdown content converted, otherwise an empty document.
fn load_doc(text: &texts::Model) -> (Doc, bool) {
  if let Some(raw) = text.draft.as_deref().filter(|d| !d.trim().is_empty()) {
    if let Ok(doc) = serde_json::from_str(raw)
      .map_err(|_| ())
      .and_then(|v| Doc::parse(v).map_err(|_| ()))
    {
      return (doc, false);
    }
    if !raw.trim_start().starts_with('{') {
      // Markdown draft inherited from Koken.
      return (Doc::from_markdown(raw), true);
    }
  }
  match text.content.as_deref().filter(|c| !c.trim().is_empty()) {
    Some(content) => (Doc::from_markdown(content), true),
    None => (Doc::empty(), false),
  }
}

fn doc_json(doc: &Doc) -> AppResult<String> {
  serde_json::to_string(doc).map_err(|e| AppError::Internal(e.into()))
}

fn parse_doc(value: serde_json::Value) -> AppResult<Doc> {
  Doc::parse(value).map_err(AppError::BadRequest)
}

/// Block document of a text (the draft, or the old Markdown converted).
#[utoipa::path(
    get, path = "/texts/{id}/doc", tag = "texts",
    params(("id" = i32, Path, description = "Text id")),
    responses((status = 200, body = DocResponse), (status = 401, body = ErrorBody), (status = 404, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn get_doc(
  State(state): State<AppState>,
  _auth: Auth,
  Path(id): Path<i32>,
) -> AppResult<Json<DocResponse>> {
  let text = find_text(&state, id).await?;
  let (doc, from_legacy) = load_doc(&text);
  let unpublished_changes = TextDto::new(text, Viewer::Authenticated)
    .unpublished_changes
    .unwrap_or(false);
  Ok(Json(DocResponse {
    doc: serde_json::to_value(&doc).map_err(|e| AppError::Internal(e.into()))?,
    from_legacy,
    unpublished_changes,
  }))
}

/// Saves the draft (block document). The published text does not change before `POST …/publish`.
#[utoipa::path(
    put, path = "/texts/{id}/doc", tag = "texts", request_body = DocBody,
    params(("id" = i32, Path, description = "Text id")),
    responses((status = 200, body = DraftSaved), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn put_doc(
  State(state): State<AppState>,
  auth: Auth,
  Path(id): Path<i32>,
  AppJson(body): AppJson<DocBody>,
) -> AppResult<Json<DraftSaved>> {
  auth.require_write()?;
  let text = find_text(&state, id).await?;
  let doc = parse_doc(body.doc)?;
  let saved_at = now();
  let mut am = text.into_active_model();
  am.draft = Set(Some(doc_json(&doc)?));
  am.draft_saved_at = Set(Some(saved_at));
  am.update(&state.db).await?;
  Ok(Json(DraftSaved { saved_at }))
}

/// Canvas HTML for a document (without saving it): the editor uses it after each structural change.
#[utoipa::path(
    post, path = "/texts/render", tag = "texts", request_body = DocBody,
    responses((status = 200, body = Rendered), (status = 400, body = ErrorBody), (status = 401, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn render_preview(
  State(state): State<AppState>,
  _auth: Auth,
  AppJson(body): AppJson<DocBody>,
) -> AppResult<Json<Rendered>> {
  let doc = parse_doc(body.doc)?;
  let photos = blocks::load_photos(&state.db, &doc, Viewer::Authenticated).await?;
  Ok(Json(Rendered {
    html: blocks::render_body(&doc, &photos, Mode::Edit),
  }))
}

/// Page of the text rendered by the **active theme** with the draft: editable canvas (default) or preview.
/// HTML response meant for an administration `<iframe>`.
#[utoipa::path(
    get, path = "/texts/{id}/canvas", tag = "texts",
    params(("id" = i32, Path, description = "Text id"), CanvasQuery),
    responses((status = 200, description = "Page HTML", content_type = "text/html", body = String), (status = 401, body = ErrorBody), (status = 404, body = ErrorBody)),
    security(("session" = []))
)]
async fn canvas(
  State(state): State<AppState>,
  headers: HeaderMap,
  _auth: Auth,
  Path(id): Path<i32>,
  Query(q): Query<CanvasQuery>,
) -> AppResult<Response> {
  let edit = q.edit.unwrap_or(true);
  let text = find_text(&state, id).await?;
  let (doc, _) = load_doc(&text);
  let photos = blocks::load_photos(&state.db, &doc, Viewer::Authenticated).await?;
  let mode = if edit { Mode::Edit } else { Mode::Published };
  let html = blocks::render_body(&doc, &photos, mode);
  site::canvas_page(&state, &headers, text, html, edit).await
}

/// Publishes the draft: the server derives the public HTML (public photos only) and a fallback Markdown from it.
/// A publication date in the future schedules the release.
#[utoipa::path(
    post, path = "/texts/{id}/publish", tag = "texts", request_body = PublishBody,
    params(("id" = i32, Path, description = "Text id")),
    responses((status = 200, body = TextDto), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn publish(
  State(state): State<AppState>,
  auth: Auth,
  Path(id): Path<i32>,
  AppJson(body): AppJson<PublishBody>,
) -> AppResult<Json<TextDto>> {
  auth.require_write()?;
  let text = find_text(&state, id).await?;
  let (doc, _) = load_doc(&text);
  let slug = match text.slug.clone() {
    Some(s) => Some(s),
    None => {
      text_slug(
        &state,
        text.kind,
        &text.locale,
        None,
        text.title.as_deref(),
        Some(id),
      )
      .await?
    }
  };
  if slug.is_none() {
    return Err(AppError::BadRequest(
      "give the text a title before publishing it".into(),
    ));
  }
  let photos = blocks::load_photos(&state.db, &doc, Viewer::Anonymous).await?;
  let html = blocks::render_body(&doc, &photos, Mode::Published);
  let markdown = blocks::to_markdown(&doc, &photos);
  let stamp = now();
  let published_at = body.published_at.or(text.published_at).unwrap_or(stamp);
  let mut am = text.into_active_model();
  am.slug = Set(slug);
  am.draft = Set(Some(doc_json(&doc)?));
  am.draft_saved_at = Set(Some(stamp));
  am.html_published_at = Set(Some(stamp));
  am.content_html = Set(Some(html));
  am.content = Set(Some(markdown));
  am.published = Set(true);
  am.published_at = Set(Some(published_at));
  am.modified_at = Set(stamp);
  let updated = am.update(&state.db).await?;
  Ok(Json(TextDto::new(updated, Viewer::Authenticated)))
}

/// Removes the text from the site (the draft and the date are kept).
#[utoipa::path(
    post, path = "/texts/{id}/unpublish", tag = "texts",
    params(("id" = i32, Path, description = "Text id")),
    responses((status = 200, body = TextDto), (status = 404, body = ErrorBody)),
    security(("session" = []), ("bearer" = []))
)]
async fn unpublish(
  State(state): State<AppState>,
  auth: Auth,
  Path(id): Path<i32>,
) -> AppResult<Json<TextDto>> {
  auth.require_write()?;
  let text = find_text(&state, id).await?;
  let mut am = text.into_active_model();
  am.published = Set(false);
  am.modified_at = Set(now());
  let updated = am.update(&state.db).await?;
  Ok(Json(TextDto::new(updated, Viewer::Authenticated)))
}

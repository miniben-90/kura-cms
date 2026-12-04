//! Block text editor: document, draft, publication, themed canvas, security.

use api::{config::Config, routes, seed, state::AppState};
use axum::{
  Router,
  body::Body,
  http::{HeaderMap, Method, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

#[derive(Clone)]
enum Who {
  Anon,
  Cookie(String),
}

struct Api {
  app: Router,
  admin: Who,
}

async fn api() -> Api {
  let db = crate::db::migrated().await;
  assert!(seed::run(&db).await.unwrap());
  let storage = tempfile::tempdir().unwrap();
  let config = Config::for_tests(storage.path().to_path_buf());
  let app = routes::router(AppState::new(db, config));
  let mut a = Api {
    app,
    admin: Who::Anon,
  };
  let res = a
    .raw(
      Method::POST,
      "/api/sessions",
      Some(json!({"email": seed::ADMIN_EMAIL, "password": seed::ADMIN_PASSWORD})),
      Who::Anon,
    )
    .await;
  let set = res
    .headers()
    .get(header::SET_COOKIE)
    .unwrap()
    .to_str()
    .unwrap()
    .to_owned();
  a.admin = Who::Cookie(set.split(';').next().unwrap().to_owned());
  a
}

impl Api {
  async fn raw(
    &self,
    method: Method,
    uri: &str,
    body: Option<Value>,
    who: Who,
  ) -> axum::http::Response<Body> {
    let mut req = Request::builder().method(method).uri(uri);
    if let Who::Cookie(c) = who {
      req = req.header(header::COOKIE, c);
    }
    let req = match body {
      Some(b) => req
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(b.to_string())),
      None => req.body(Body::empty()),
    }
    .unwrap();
    self.app.clone().oneshot(req).await.unwrap()
  }

  async fn json(
    &self,
    method: Method,
    uri: &str,
    body: Option<Value>,
    who: &Who,
  ) -> (StatusCode, Value) {
    let res = self.raw(method, uri, body, who.clone()).await;
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (
      status,
      serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
  }

  async fn admin(&self, method: Method, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    self.json(method, uri, body, &self.admin.clone()).await
  }

  async fn page(&self, uri: &str, who: Who) -> (StatusCode, HeaderMap, String) {
    let res = self.raw(Method::GET, uri, None, who).await;
    let (status, headers) = (res.status(), res.headers().clone());
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (
      status,
      headers,
      String::from_utf8_lossy(&bytes).into_owned(),
    )
  }

  async fn photo_id(&self, slug: &str) -> i64 {
    let (_, v) = self
      .admin(Method::GET, &format!("/api/photos?slug={slug}"), None)
      .await;
    v["data"][0]["id"]
      .as_i64()
      .unwrap_or_else(|| panic!("photo {slug} not found: {v}"))
  }

  /// Creates an essay (draft) and returns its id and slug.
  async fn new_essay(&self, title: &str) -> (i64, String) {
    let (st, t) = self
      .admin(
        Method::POST,
        "/api/texts",
        Some(json!({"kind": "essay", "title": title})),
      )
      .await;
    assert_eq!(st, StatusCode::CREATED, "{t}");
    (
      t["id"].as_i64().unwrap(),
      t["slug"].as_str().unwrap().to_owned(),
    )
  }

  async fn put_doc(&self, id: i64, blocks: Value) -> (StatusCode, Value) {
    self
      .admin(
        Method::PUT,
        &format!("/api/texts/{id}/doc"),
        Some(json!({"doc": {"version": 1, "blocks": blocks}})),
      )
      .await
  }
}

#[tokio::test]
async fn draft_roundtrip_is_normalized_and_validated() {
  let a = api().await;
  let (id, _) = a.new_essay("Mon essai").await;

  let (st, _) = a
    .put_doc(
      id,
      json!([
          { "id": "t", "type": "heading", "level": 7, "html": "Titre" },
          { "id": "p", "type": "paragraph", "html": "<b>gras</b><script>alert(1)</script>" },
      ]),
    )
    .await;
  assert_eq!(st, StatusCode::OK);

  let (st, v) = a
    .admin(Method::GET, &format!("/api/texts/{id}/doc"), None)
    .await;
  assert_eq!(st, StatusCode::OK);
  assert_eq!(v["from_legacy"], false);
  assert_eq!(v["doc"]["blocks"][0]["level"], 4, "bounded level");
  let html = v["doc"]["blocks"][1]["html"].as_str().unwrap();
  assert!(
    html.contains("<b>gras</b>") && !html.contains("script") && !html.contains("alert"),
    "{html}"
  );
  assert_eq!(v["unpublished_changes"], true);

  for bad in [
    json!([{ "id": "x", "type": "script" }]),
    json!([{ "id": "a b", "type": "separator" }]),
    json!([{ "id": "a", "type": "button", "label": "x", "url": "javascript:alert(1)" }]),
    json!([{ "id": "a", "type": "separator" }, { "id": "a", "type": "separator" }]),
  ] {
    assert_eq!(
      a.put_doc(id, bad.clone()).await.0,
      StatusCode::BAD_REQUEST,
      "{bad}"
    );
  }
  // A rejection does not change the draft.
  let (_, v) = a
    .admin(Method::GET, &format!("/api/texts/{id}/doc"), None)
    .await;
  assert_eq!(v["doc"]["blocks"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn old_markdown_texts_open_as_one_markdown_block() {
  let a = api().await;
  let (_, list) = a
    .admin(Method::GET, "/api/texts?slug=photographier-orion", None)
    .await;
  let id = list["data"][0]["id"].as_i64().unwrap();
  let (_, v) = a
    .admin(Method::GET, &format!("/api/texts/{id}/doc"), None)
    .await;
  assert_eq!(v["from_legacy"], true);
  assert_eq!(v["doc"]["blocks"][0]["type"], "markdown");
  assert_eq!(
    v["doc"]["blocks"][0]["source"],
    "Matériel, réglages et traitement."
  );
  assert_eq!(v["unpublished_changes"], false);
  // As long as nothing is published, the public page stays the previous one.
  let (st, _, body) = a.page("/essays/photographier-orion", Who::Anon).await;
  assert_eq!(st, StatusCode::OK);
  assert!(body.contains("Matériel, réglages et traitement."));
}

#[tokio::test]
async fn publishing_renders_safe_public_html_and_keeps_drafts_separate() {
  let a = api().await;
  let (id, slug) = a.new_essay("Mon essai").await;
  let public_photo = a.photo_id("andromede").await;
  let private_photo = a.photo_id("essai-flou").await;
  let uri = format!("/essays/{slug}");

  a.put_doc(id, json!([
        { "id": "t", "type": "heading", "level": 2, "html": "A clear night" },
        { "id": "p", "type": "paragraph", "html": "Hello <strong>world</strong><script>alert(1)</script>" },
        { "id": "i1", "type": "image", "photo_id": public_photo, "caption": "Andromède" },
        { "id": "i2", "type": "image", "photo_id": private_photo, "caption": "SECRETE" },
        { "id": "g", "type": "gallery", "photo_ids": [public_photo, private_photo], "columns": 2 },
        { "id": "b", "type": "button", "label": "Read more", "url": "/albums" },
    ]))
    .await;

  // Draft: nothing public.
  assert_eq!(a.page(&uri, Who::Anon).await.0, StatusCode::NOT_FOUND);

  let (st, t) = a
    .admin(
      Method::POST,
      &format!("/api/texts/{id}/publish"),
      Some(json!({})),
    )
    .await;
  assert_eq!(st, StatusCode::OK, "{t}");
  assert_eq!(t["published"], true);
  assert_eq!(t["unpublished_changes"], false);
  assert!(t["published_at"].is_string());
  assert!(
    t["content"].as_str().unwrap().contains("## A clear night"),
    "fallback Markdown: {t}"
  );

  let (st, _, body) = a.page(&uri, Who::Anon).await;
  assert_eq!(st, StatusCode::OK);
  for expected in [
    "A clear night",
    "<strong>world</strong>",
    "Andromède",
    "kura-image",
    "kura-gallery",
    "Read more",
    r#"href="/albums""#,
  ] {
    assert!(body.contains(expected), "\"{expected}\" missing: {body}");
  }
  for forbidden in [
    "alert(1)",
    "SECRETE",
    "data-block",
    "data-field",
    "data-placeholder",
  ] {
    if let Some(at) = body.find(forbidden) {
      let from = body
        .char_indices()
        .map(|(i, _)| i)
        .find(|i| *i + 300 >= at)
        .unwrap_or(0);
      let to = body
        .char_indices()
        .map(|(i, _)| i)
        .find(|i| *i >= at + 300)
        .unwrap_or(body.len());
      panic!(
        "\"{forbidden}\" must not be public. Context:\n…{}…",
        &body[from..to]
      );
    }
  }
  let photo_count = body.matches("<picture>").count();
  assert_eq!(
    photo_count, 2,
    "public image + a single public photo in the gallery: {photo_count}"
  );

  // Changing the draft does not change the published page.
  a.put_doc(
    id,
    json!([{ "id": "t", "type": "heading", "level": 2, "html": "New title" }]),
  )
  .await;
  let (_, d) = a
    .admin(Method::GET, &format!("/api/texts/{id}"), None)
    .await;
  assert_eq!(d["unpublished_changes"], true);
  let (_, _, body) = a.page(&uri, Who::Anon).await;
  assert!(body.contains("A clear night") && !body.contains("New title"));

  // Republishing updates; unpublishing removes.
  a.admin(
    Method::POST,
    &format!("/api/texts/{id}/publish"),
    Some(json!({})),
  )
  .await;
  let (_, _, body) = a.page(&uri, Who::Anon).await;
  assert!(body.contains("New title") && !body.contains("A clear night"));
  let (st, t) = a
    .admin(Method::POST, &format!("/api/texts/{id}/unpublish"), None)
    .await;
  assert_eq!(
    (st, t["published"].as_bool()),
    (StatusCode::OK, Some(false))
  );
  assert_eq!(a.page(&uri, Who::Anon).await.0, StatusCode::NOT_FOUND);
  // The draft is kept.
  let (_, v) = a
    .admin(Method::GET, &format!("/api/texts/{id}/doc"), None)
    .await;
  assert_eq!(v["doc"]["blocks"][0]["html"], "New title");
}

#[tokio::test]
async fn scheduled_publication_stays_hidden_until_its_date() {
  let a = api().await;
  let (id, slug) = a.new_essay("Later").await;
  a.put_doc(
    id,
    json!([{ "id": "p", "type": "paragraph", "html": "Soon" }]),
  )
  .await;
  let (st, t) = a
    .admin(
      Method::POST,
      &format!("/api/texts/{id}/publish"),
      Some(json!({"published_at": "2999-01-01T09:00:00Z"})),
    )
    .await;
  assert_eq!(st, StatusCode::OK, "{t}");
  assert_eq!(t["published"], true);
  assert_eq!(
    a.page(&format!("/essays/{slug}"), Who::Anon).await.0,
    StatusCode::NOT_FOUND
  );
  let (_, list) = a
    .json(Method::GET, "/api/texts?kind=essay", None, &Who::Anon)
    .await;
  assert!(
    !list["data"]
      .as_array()
      .unwrap()
      .iter()
      .any(|x| x["id"] == id),
    "{list}"
  );
}

#[tokio::test]
async fn publishing_needs_a_title_or_slug() {
  let a = api().await;
  let (st, t) = a
    .admin(Method::POST, "/api/texts", Some(json!({"kind": "essay"})))
    .await;
  assert_eq!(st, StatusCode::CREATED);
  let id = t["id"].as_i64().unwrap();
  let (st, v) = a
    .admin(
      Method::POST,
      &format!("/api/texts/{id}/publish"),
      Some(json!({})),
    )
    .await;
  assert_eq!(st, StatusCode::BAD_REQUEST, "{v}");
}

#[tokio::test]
async fn editing_markdown_through_the_api_replaces_the_blocks_rendering() {
  let a = api().await;
  let (id, slug) = a.new_essay("Mixte").await;
  a.put_doc(
    id,
    json!([{ "id": "p", "type": "paragraph", "html": "Version blocs" }]),
  )
  .await;
  a.admin(
    Method::POST,
    &format!("/api/texts/{id}/publish"),
    Some(json!({})),
  )
  .await;
  let (_, _, body) = a.page(&format!("/essays/{slug}"), Who::Anon).await;
  assert!(body.contains("Version blocs"));
  let (st, _) = a
    .admin(
      Method::PATCH,
      &format!("/api/texts/{id}"),
      Some(json!({"content": "Version **Markdown**"})),
    )
    .await;
  assert_eq!(st, StatusCode::OK);
  let (_, _, body) = a.page(&format!("/essays/{slug}"), Who::Anon).await;
  assert!(
    body.contains("<strong>Markdown</strong>") && !body.contains("Version blocs"),
    "{body}"
  );
}

#[tokio::test]
async fn html_cannot_be_injected_through_the_markdown_field() {
  let a = api().await;
  let (id, slug) = a.new_essay("Injection").await;
  a.admin(
    Method::PATCH,
    &format!("/api/texts/{id}"),
    Some(json!({"content": "<script>alert(1)</script> ok", "published": true})),
  )
  .await;
  let (_, _, body) = a.page(&format!("/essays/{slug}"), Who::Anon).await;
  assert!(!body.contains("<script>alert"), "{body}");
}

#[tokio::test]
async fn canvas_uses_the_theme_and_marks_blocks_in_edit_mode() {
  let a = api().await;
  let (id, _) = a.new_essay("Canvas").await;
  a.put_doc(
    id,
    json!([
        { "id": "t", "type": "heading", "html": "Canvas title" },
        { "id": "p", "type": "paragraph", "html": "" },
    ]),
  )
  .await;

  let (st, headers, body) = a
    .page(&format!("/api/texts/{id}/canvas"), a.admin.clone())
    .await;
  assert_eq!(st, StatusCode::OK);
  for expected in [
    r#"data-block="t""#,
    r#"data-block="p""#,
    "data-kura-body",
    "Canvas title",
    "/admin/app-assets/canvas.js",
    "/admin/app-assets/canvas.css",
    "style.css",
  ] {
    assert!(body.contains(expected), "\"{expected}\" missing: {body}");
  }
  let csp = headers
    .get("content-security-policy")
    .unwrap()
    .to_str()
    .unwrap();
  assert!(
    csp.contains("frame-ancestors 'self'")
      && csp.contains("script-src 'self'")
      && !csp.contains("unsafe-inline"),
    "{csp}"
  );
  // The default theme has no inline `<style>`: nothing to allow (a theme's inline styles are allowed by hash,
  // see `site::theme_accent_setting_is_opt_in_and_cannot_inject_css`).
  assert!(!csp.contains("'sha256-"), "{csp}");
  assert_eq!(headers.get("x-frame-options").unwrap(), "SAMEORIGIN");
  assert_eq!(headers.get(header::CACHE_CONTROL).unwrap(), "no-store");

  // Read-only preview: the published HTML, without markers or editing script, and empty blocks do not appear.
  let (st, _, preview) = a
    .page(
      &format!("/api/texts/{id}/canvas?edit=false"),
      a.admin.clone(),
    )
    .await;
  assert_eq!(st, StatusCode::OK);
  assert!(
    preview.contains("Canvas title")
      && !preview.contains("data-block")
      && !preview.contains("canvas.js"),
    "{preview}"
  );

  // Reserved to logged-in users.
  assert_eq!(
    a.page(&format!("/api/texts/{id}/canvas"), Who::Anon)
      .await
      .0,
    StatusCode::UNAUTHORIZED
  );
  assert_eq!(
    a.page("/api/texts/99999/canvas", a.admin.clone()).await.0,
    StatusCode::NOT_FOUND
  );
}

#[tokio::test]
async fn render_endpoint_returns_edit_html_and_rejects_bad_documents() {
  let a = api().await;
  let (st, v) = a
    .admin(
      Method::POST,
      "/api/texts/render",
      Some(json!({"doc": {"version": 1, "blocks": [{ "id": "s", "type": "separator" }]}})),
    )
    .await;
  assert_eq!(st, StatusCode::OK);
  assert!(v["html"].as_str().unwrap().contains(r#"data-block="s""#));
  let (st, _) = a
    .admin(
      Method::POST,
      "/api/texts/render",
      Some(json!({"doc": {"blocks": [{ "id": "s", "type": "nope" }]}})),
    )
    .await;
  assert_eq!(st, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn editor_endpoints_require_a_session() {
  let a = api().await;
  let (id, _) = a.new_essay("Private").await;
  let body = Some(json!({"doc": {"version": 1, "blocks": []}}));
  for (method, uri, b) in [
    (Method::GET, format!("/api/texts/{id}/doc"), None),
    (Method::PUT, format!("/api/texts/{id}/doc"), body.clone()),
    (Method::POST, "/api/texts/render".to_owned(), body.clone()),
    (
      Method::POST,
      format!("/api/texts/{id}/publish"),
      Some(json!({})),
    ),
    (Method::POST, format!("/api/texts/{id}/unpublish"), None),
  ] {
    let (st, _) = a.json(method, &uri, b, &Who::Anon).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED, "{uri}");
  }
  // The draft is never exposed to an anonymous visitor.
  let (_, t) = a
    .json(Method::GET, &format!("/api/texts/{id}"), None, &Who::Anon)
    .await;
  assert!(t.get("draft").is_none() && t.get("unpublished_changes").is_none());
}

#[tokio::test]
async fn site_code_reaches_public_pages_but_never_the_editor() {
  let a = api().await;
  let code = json!({
    "head": "<script>window.kuraAnalytics = 1</script>",
    "body": "<noscript>analytics</noscript>",
    "resources": [{ "kind": "script", "url": "https://plausible.io/js/script.js", "defer": true, "attributes": { "data-domain": "photos.example.fr" } }]
  });
  let (st, v) = a
    .admin(
      Method::PUT,
      "/api/settings/site.code",
      Some(json!({ "value": code })),
    )
    .await;
  assert_eq!(st, StatusCode::OK, "{v}");

  for uri in ["/", "/essays/photographier-orion", "/does-not-exist"] {
    let (_, _, body) = a.page(uri, Who::Anon).await;
    let head_end = body.find("</head>").expect("</head>");
    let body_end = body.rfind("</body>").expect("</body>");
    let snippet = body.find("window.kuraAnalytics").unwrap_or(usize::MAX);
    assert!(snippet < head_end, "{uri}: head snippet in <head>");
    assert!(
      body.contains(r#"<script src="https://plausible.io/js/script.js" defer data-domain="photos.example.fr"></script>"#),
      "{uri}: structured resource"
    );
    let noscript = body.find("<noscript>analytics").unwrap_or(0);
    assert!(
      noscript > head_end && noscript < body_end,
      "{uri}: body snippet before </body>"
    );
  }

  // Never in the editor canvas nor its preview (strict CSP, no tracking of the administrator), nor the login page.
  let (id, _) = a.new_essay("Sans traceur").await;
  for uri in [
    format!("/api/texts/{id}/canvas"),
    format!("/api/texts/{id}/canvas?edit=false"),
  ] {
    let (st, _, body) = a.page(&uri, a.admin.clone()).await;
    assert_eq!(st, StatusCode::OK, "{uri}");
    assert!(
      !body.contains("kuraAnalytics") && !body.contains("plausible.io"),
      "{uri}"
    );
  }
  let (_, _, login) = a.page("/admin/login", Who::Anon).await;
  assert!(!login.contains("plausible.io"));

  // Structured resources are validated: no event handler, https only.
  for bad in [
    json!({ "resources": [{ "kind": "script", "url": "https://x.example/a.js", "attributes": { "onload": "alert(1)" } }] }),
    json!({ "resources": [{ "kind": "script", "url": "http://x.example/a.js" }] }),
  ] {
    let (st, _) = a
      .admin(
        Method::PUT,
        "/api/settings/site.code",
        Some(json!({ "value": bad })),
      )
      .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
  }
}

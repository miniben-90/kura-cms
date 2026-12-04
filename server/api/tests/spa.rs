//! Serving of the administration application (SolidJS) under /admin.

use api::{auth::service, config::Config, routes, state::AppState};
use axum::{
  Router,
  body::Body,
  http::{HeaderMap, Method, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use tower::ServiceExt;

const EMAIL: &str = "admin@example.com";
const PASSWORD: &str = "a-strong-password";

struct Resp {
  status: StatusCode,
  headers: HeaderMap,
  body: String,
}

impl Resp {
  fn h(&self, name: &str) -> &str {
    self.headers.get(name).map_or("", |v| v.to_str().unwrap())
  }
}

struct Site {
  app: Router,
  session: String,
  _dir: tempfile::TempDir,
}

fn write(root: &std::path::Path, rel: &str, body: &str) {
  let path = root.join(rel);
  std::fs::create_dir_all(path.parent().unwrap()).unwrap();
  std::fs::write(path, body).unwrap();
}

/// `with_dist`: a built application folder (fake, but with the same shape as Vite's output).
async fn site(with_dist: bool) -> Site {
  let dir = tempfile::tempdir().unwrap();
  let dist = dir.path().join("dist");
  if with_dist {
    write(
      &dist,
      "index.html",
      "<!doctype html><title>Administration SPA</title><script type=\"module\" src=\"/admin/app-assets/index-abc123.js\"></script>",
    );
    write(&dist, "app-assets/index-abc123.js", "console.log('spa');");
    write(&dist, "app-assets/index-abc123.css", "body{margin:0}");
    write(&dist, "app-assets/font.woff2", "wOF2");
    write(&dist, "secret.txt", "SECRET OUTSIDE THE ASSETS");
    write(&dist, "app-assets/.cache", "hidden");
  }
  let db = crate::db::migrated().await;
  service::create_user(&db, EMAIL, PASSWORD).await.unwrap();
  let mut config = Config::for_tests(dir.path().join("storage"));
  config.admin_dir = dist;
  let mut s = Site {
    app: routes::router(AppState::new(db, config)),
    session: String::new(),
    _dir: dir,
  };
  let login = s.login("/admin").await;
  s.session = format!("kura_cms_session={}", cookie(&login, "kura_cms_session"));
  s
}

fn cookie(r: &Resp, name: &str) -> String {
  r.headers
    .get_all(header::SET_COOKIE)
    .iter()
    .filter_map(|v| v.to_str().ok())
    .find_map(|c| {
      c.strip_prefix(&format!("{name}="))
        .map(|v| v.split(';').next().unwrap().to_owned())
    })
    .unwrap_or_default()
}

impl Site {
  async fn send(
    &self,
    method: Method,
    uri: &str,
    headers: &[(&str, &str)],
    body: String,
    ct: Option<&str>,
  ) -> Resp {
    let mut req = Request::builder().method(method).uri(uri);
    for (k, v) in headers {
      req = req.header(*k, *v);
    }
    if let Some(ct) = ct {
      req = req.header(header::CONTENT_TYPE, ct);
    }
    let res = self
      .app
      .clone()
      .oneshot(req.body(Body::from(body)).unwrap())
      .await
      .unwrap();
    let (status, headers) = (res.status(), res.headers().clone());
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    Resp {
      status,
      headers,
      body: String::from_utf8_lossy(&bytes).into_owned(),
    }
  }

  async fn get(&self, uri: &str, authed: bool) -> Resp {
    let headers: Vec<(&str, &str)> = if authed {
      vec![("cookie", self.session.as_str())]
    } else {
      vec![]
    };
    self
      .send(Method::GET, uri, &headers, String::new(), None)
      .await
  }

  async fn login(&self, next: &str) -> Resp {
    let page = self
      .send(Method::GET, "/admin/login", &[], String::new(), None)
      .await;
    let csrf = cookie(&page, "kura_cms_csrf");
    let ck = format!("kura_cms_csrf={csrf}");
    let body = format!(
      "csrf={csrf}&email={EMAIL}&password={PASSWORD}&next={}",
      next
        .replace('/', "%2F")
        .replace('?', "%3F")
        .replace('=', "%3D")
    );
    self
      .send(
        Method::POST,
        "/admin/login",
        &[("cookie", &ck)],
        body,
        Some("application/x-www-form-urlencoded"),
      )
      .await
  }
}

#[tokio::test]
async fn the_app_requires_a_session_and_redirects_to_the_login_page() {
  let s = site(true).await;
  let r = s.get("/admin", false).await;
  assert_eq!(
    (r.status, r.h("location")),
    (StatusCode::SEE_OTHER, "/admin/login?next=%2Fadmin")
  );
  // The full path (and its query) is kept to come back to the same place after logging in.
  let deep = s.get("/admin/library/albums/3?sort=title", false).await;
  assert_eq!(deep.status, StatusCode::SEE_OTHER);
  assert_eq!(
    deep.h("location"),
    "/admin/login?next=%2Fadmin%2Flibrary%2Falbums%2F3%3Fsort%3Dtitle"
  );
  assert!(
    !deep.body.contains("Administration SPA"),
    "nothing from the application without a session"
  );
  let bad = s
    .send(
      Method::GET,
      "/admin",
      &[("cookie", "kura_cms_session=pcs_bidon")],
      String::new(),
      None,
    )
    .await;
  assert_eq!(bad.status, StatusCode::SEE_OTHER);

  // And logging in does bring back to the requested page.
  let back = s.login("/admin/library/albums/3?sort=title").await;
  assert_eq!(
    (back.status, back.h("location")),
    (StatusCode::SEE_OTHER, "/admin/library/albums/3?sort=title")
  );
}

#[tokio::test]
async fn the_index_is_served_for_every_admin_path_with_a_strict_policy() {
  let s = site(true).await;
  for path in [
    "/admin",
    "/admin/library",
    "/admin/library/albums/3",
    "/admin/settings/themes",
    "/admin/text/12/edit",
  ] {
    let r = s.get(path, true).await;
    assert_eq!(r.status, StatusCode::OK, "{path}");
    assert!(r.body.contains("Administration SPA"), "{path}");
    assert!(r.h("content-type").starts_with("text/html"));
    assert_eq!(
      r.h("cache-control"),
      "no-store",
      "{path}: the index is never cached"
    );
    assert_eq!(r.h("x-frame-options"), "DENY");
    assert_eq!(r.h("x-content-type-options"), "nosniff");
  }
  let csp = s
    .get("/admin", true)
    .await
    .h("content-security-policy")
    .to_owned();
  for directive in [
    "default-src 'none'",
    "script-src 'self'",
    "style-src 'self'",
    "connect-src 'self'",
    "frame-ancestors 'none'",
    "img-src 'self' data: blob:",
  ] {
    assert!(
      csp.contains(directive),
      "CSP without \"{directive}\": {csp}"
    );
  }
  assert!(
    !csp.contains("unsafe-inline") && !csp.contains("unsafe-eval"),
    "{csp}"
  );

  // The administration's server pages are not hidden by the application routing.
  let login = s.get("/admin/login", false).await;
  assert!(
    login
      .body
      .contains("<form method=\"post\" action=\"/admin/login\"")
      && !login.body.contains("Administration SPA")
  );
  assert_eq!(
    s.get("/admin/assets/style.css", false)
      .await
      .h("content-type"),
    "text/css; charset=utf-8"
  );
  // A write on an application path is not served as a page.
  let post = s
    .send(
      Method::POST,
      "/admin/library",
      &[("cookie", s.session.as_str())],
      String::new(),
      None,
    )
    .await;
  assert_ne!(post.status, StatusCode::OK);
}

#[tokio::test]
async fn built_assets_are_cached_forever_and_confined() {
  let s = site(true).await;
  // Public: the application is not a secret, and the login page does not depend on it.
  let js = s.get("/admin/app-assets/index-abc123.js", false).await;
  assert_eq!(
    (js.status, js.h("content-type")),
    (StatusCode::OK, "text/javascript; charset=utf-8")
  );
  assert_eq!(js.h("cache-control"), "public, max-age=31536000, immutable");
  assert_eq!(js.h("x-content-type-options"), "nosniff");
  assert_eq!(js.body, "console.log('spa');");
  assert_eq!(
    s.get("/admin/app-assets/index-abc123.css", false)
      .await
      .h("content-type"),
    "text/css; charset=utf-8"
  );
  assert_eq!(
    s.get("/admin/app-assets/font.woff2", false)
      .await
      .h("content-type"),
    "font/woff2"
  );

  for bad in [
    "/admin/app-assets/..%2Fsecret.txt",
    "/admin/app-assets/%2e%2e/secret.txt",
    "/admin/app-assets/..%2F..%2Findex.html",
    "/admin/app-assets/.cache",
    "/admin/app-assets/inexistant.js",
    "/admin/app-assets/sub/folder.js",
  ] {
    let r = s.get(bad, true).await;
    assert_ne!(r.status, StatusCode::OK, "{bad}");
    assert!(
      !r.body.contains("SECRET") && !r.body.contains("hidden"),
      "{bad}"
    );
  }
}

#[cfg(unix)]
#[tokio::test]
async fn a_symlink_cannot_escape_the_assets_folder() {
  let s = site(true).await;
  let dist = s._dir.path().join("dist");
  std::os::unix::fs::symlink(dist.join("secret.txt"), dist.join("app-assets/lien.js")).unwrap();
  let r = s.get("/admin/app-assets/lien.js", true).await;
  assert_ne!(r.status, StatusCode::OK);
  assert!(!r.body.contains("SECRET"));
}

#[tokio::test]
async fn without_a_built_app_the_provisional_console_is_shown() {
  let s = site(false).await;
  for path in ["/admin", "/admin/library"] {
    let r = s.get(path, true).await;
    assert_eq!(r.status, StatusCode::OK, "{path}");
    assert!(
      r.body.contains(EMAIL) && r.body.contains("not installed yet"),
      "{path}"
    );
  }
  // Still protected by the session.
  assert_eq!(s.get("/admin", false).await.status, StatusCode::SEE_OTHER);
}

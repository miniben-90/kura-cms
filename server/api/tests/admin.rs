//! Administration login page (server form, no JavaScript): security.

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
  fn has(&self, s: &str) -> bool {
    self.body.contains(s)
  }
  fn header(&self, name: &str) -> &str {
    self.headers.get(name).map_or("", |v| v.to_str().unwrap())
  }
  /// `name=value` of each `Set-Cookie`.
  fn cookies(&self) -> Vec<(String, String, String)> {
    self
      .headers
      .get_all(header::SET_COOKIE)
      .iter()
      .map(|v| {
        let full = v.to_str().unwrap().to_owned();
        let (pair, _) = full.split_once(';').unwrap_or((&full, ""));
        let (k, val) = pair.split_once('=').unwrap();
        (k.to_owned(), val.to_owned(), full.clone())
      })
      .collect()
  }
  fn cookie(&self, name: &str) -> Option<(String, String)> {
    self
      .cookies()
      .into_iter()
      .find(|(k, ..)| k == name)
      .map(|(_, v, full)| (v, full))
  }
}

struct Site {
  app: Router,
}

async fn site() -> Site {
  site_with(|_| {}).await
}

async fn site_with(tweak: impl FnOnce(&mut Config)) -> Site {
  let db = crate::db::migrated().await;
  service::create_user(&db, EMAIL, PASSWORD).await.unwrap();
  let storage = tempfile::tempdir().unwrap();
  let mut config = Config::for_tests(storage.path().to_path_buf());
  tweak(&mut config);
  Site {
    app: routes::router(AppState::new(db, config)),
  }
}

fn pct(s: &str) -> String {
  s.bytes()
    .map(|b| {
      if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
        (b as char).to_string()
      } else {
        format!("%{b:02X}")
      }
    })
    .collect()
}

fn form(fields: &[(&str, &str)]) -> String {
  fields
    .iter()
    .map(|(k, v)| format!("{k}={}", pct(v)))
    .collect::<Vec<_>>()
    .join("&")
}

impl Site {
  async fn send(
    &self,
    method: Method,
    uri: &str,
    headers: &[(&str, &str)],
    content_type: Option<&str>,
    body: String,
  ) -> Resp {
    let mut req = Request::builder().method(method).uri(uri);
    for (k, v) in headers {
      req = req.header(*k, *v);
    }
    if let Some(ct) = content_type {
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

  async fn get(&self, uri: &str, headers: &[(&str, &str)]) -> Resp {
    self
      .send(Method::GET, uri, headers, None, String::new())
      .await
  }

  async fn post_form(&self, uri: &str, headers: &[(&str, &str)], fields: &[(&str, &str)]) -> Resp {
    self
      .send(
        Method::POST,
        uri,
        headers,
        Some("application/x-www-form-urlencoded"),
        form(fields),
      )
      .await
  }

  /// Opens the login page and returns (CSRF token of the cookie, token of the hidden field).
  async fn csrf(&self) -> (String, String) {
    let page = self.get("/admin/login", &[]).await;
    let cookie = page.cookie("kura_cms_csrf").expect("cookie CSRF").0;
    let marker = "name=\"csrf\" value=\"";
    let start = page.body.find(marker).unwrap() + marker.len();
    let field = page.body[start..start + page.body[start..].find('"').unwrap()].to_owned();
    (cookie, field)
  }

  /// Full login form submission with a valid CSRF token.
  async fn login(&self, email: &str, password: &str, next: &str, extra: &[(&str, &str)]) -> Resp {
    let (cookie, field) = self.csrf().await;
    let cookie_header = format!("kura_cms_csrf={cookie}");
    let mut headers = vec![("cookie", cookie_header.as_str())];
    headers.extend_from_slice(extra);
    self
      .post_form(
        "/admin/login",
        &headers,
        &[
          ("csrf", &field),
          ("email", email),
          ("password", password),
          ("next", next),
        ],
      )
      .await
  }

  async fn session(&self) -> String {
    let r = self.login(EMAIL, PASSWORD, "/admin", &[]).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER);
    format!(
      "kura_cms_session={}",
      r.cookie("kura_cms_session").unwrap().0
    )
  }
}

// ---------------------------------------------------------------------------

#[tokio::test]
async fn login_page_is_script_free_and_strictly_secured() {
  let s = site().await;
  let r = s.get("/admin/login", &[]).await;
  assert_eq!(r.status, StatusCode::OK);
  assert!(r.header("content-type").starts_with("text/html"));
  assert!(
    !r.has("<script") && !r.has("onclick") && !r.has("javascript:") && !r.has("style=\""),
    "no inline script or style"
  );
  assert!(r.has("<form method=\"post\" action=\"/admin/login\""));
  assert!(
    r.has("type=\"email\"")
      && r.has("autocomplete=\"username\"")
      && r.has("type=\"password\"")
      && r.has("autocomplete=\"current-password\"")
  );
  assert!(r.has("<meta name=\"robots\" content=\"noindex, nofollow\">"));

  let csp = r.header("content-security-policy");
  for directive in [
    "default-src 'none'",
    "style-src 'self'",
    "form-action 'self'",
    "frame-ancestors 'none'",
    "base-uri 'none'",
  ] {
    assert!(
      csp.contains(directive),
      "CSP without \"{directive}\": {csp}"
    );
  }
  assert!(!csp.contains("unsafe-inline") && !csp.contains("script-src"));
  assert_eq!(r.header("x-frame-options"), "DENY");
  // Not "no-referrer": Firefox would then send `Origin: null` on the form, rejected by the CSRF check.
  assert_eq!(r.header("referrer-policy"), "same-origin");
  assert_eq!(r.header("cache-control"), "no-store");
  assert_eq!(r.header("x-content-type-options"), "nosniff");

  // CSRF token: cookie restricted to /admin, inaccessible to JavaScript, and equal to the hidden field.
  let (value, full) = r.cookie("kura_cms_csrf").unwrap();
  assert!(
    full.contains("HttpOnly") && full.contains("SameSite=Strict") && full.contains("Path=/admin"),
    "{full}"
  );
  assert!(!full.contains("Secure"), "Secure only if COOKIE_SECURE");
  assert!(r.has(&format!("name=\"csrf\" value=\"{value}\"")));
  // The same token is kept as long as the cookie exists; two visitors do not get the same one.
  let again = s
    .get(
      "/admin/login",
      &[("cookie", &format!("kura_cms_csrf={value}"))],
    )
    .await;
  assert_eq!(again.cookie("kura_cms_csrf").unwrap().0, value);
  assert_ne!(
    s.get("/admin/login", &[])
      .await
      .cookie("kura_cms_csrf")
      .unwrap()
      .0,
    value
  );

  let css = s.get("/admin/assets/style.css", &[]).await;
  assert_eq!(
    (css.status, css.header("content-type")),
    (StatusCode::OK, "text/css; charset=utf-8")
  );
  assert_eq!(css.header("x-content-type-options"), "nosniff");
}

#[tokio::test]
async fn secure_flag_follows_the_configuration() {
  let s = site_with(|c| c.cookie_secure = true).await;
  assert!(
    s.get("/admin/login", &[])
      .await
      .cookie("kura_cms_csrf")
      .unwrap()
      .1
      .contains("; Secure")
  );
  let r = s.login(EMAIL, PASSWORD, "/admin", &[]).await;
  assert!(r.cookie("kura_cms_session").unwrap().1.contains("; Secure"));
}

#[tokio::test]
async fn successful_login_opens_a_session_and_redirects() {
  let s = site().await;
  let r = s.login(EMAIL, PASSWORD, "/admin", &[]).await;
  assert_eq!(r.status, StatusCode::SEE_OTHER);
  assert_eq!(r.header("location"), "/admin");
  assert_eq!(r.header("cache-control"), "no-store");
  let (token, full) = r.cookie("kura_cms_session").expect("session cookie");
  assert!(
    full.contains("HttpOnly") && full.contains("SameSite=Lax"),
    "{full}"
  );
  assert!(token.starts_with("pcs_"));
  assert!(r.cookie("kura_cms_csrf").is_some(), "CSRF token renewed");

  // The cookie also opens the API (same session).
  let me = s
    .get(
      "/api/me",
      &[("cookie", &format!("kura_cms_session={token}"))],
    )
    .await;
  assert_eq!(me.status, StatusCode::OK);
  assert!(me.has(EMAIL));
  // And the console shows the user, with a protected logout button.
  let console = s
    .get(
      "/admin",
      &[("cookie", &format!("kura_cms_session={token}"))],
    )
    .await;
  assert_eq!(console.status, StatusCode::OK);
  assert!(
    console.has(EMAIL) && console.has("action=\"/admin/logout\"") && console.has("name=\"csrf\"")
  );
  assert!(
    console
      .header("content-security-policy")
      .contains("default-src 'none'")
  );

  // Redirect to the requested administration page.
  let deep = s.login(EMAIL, PASSWORD, "/admin/photos?page=2", &[]).await;
  assert_eq!(deep.header("location"), "/admin/photos?page=2");
  // E-mail insensitive to case and spaces.
  assert_eq!(
    s.login("  ADMIN@Example.COM ", PASSWORD, "/admin", &[])
      .await
      .status,
    StatusCode::SEE_OTHER
  );
}

/// Submits the login form with good credentials and the given CSRF cookie / field (possibly missing).
async fn post_login(s: &Site, cookie_header: Option<&str>, csrf: Option<&str>) -> Resp {
  let mut fields = vec![("email", EMAIL), ("password", PASSWORD), ("next", "/admin")];
  if let Some(c) = csrf {
    fields.push(("csrf", c));
  }
  let headers: Vec<(&str, &str)> = cookie_header.map(|c| ("cookie", c)).into_iter().collect();
  s.post_form("/admin/login", &headers, &fields).await
}

#[tokio::test]
async fn csrf_token_is_required_and_must_match() {
  let s = site().await;
  let (cookie, field) = s.csrf().await;
  let ck = format!("kura_cms_csrf={cookie}");
  // No cookie, no field, wrong field, wrong cookie: rejected, no session, page rendered again.
  let cases = [
    (None, None),                                             // neither cookie nor token
    (Some(ck.as_str()), None),                                // cookie without field
    (None, Some(field.as_str())),                             // field without cookie
    (Some(ck.as_str()), Some("csrf_other")),                  // wrong field
    (Some("kura_cms_csrf=csrf_other"), Some(field.as_str())), // wrong cookie
    (Some(ck.as_str()), Some("")),                            // empty field
  ];
  for (i, (cookie_header, csrf)) in cases.into_iter().enumerate() {
    let r = post_login(&s, cookie_header, csrf).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "cas {i}");
    assert!(r.has("The page has expired"), "case {i}");
    assert!(
      r.cookie("kura_cms_session").is_none(),
      "case {i}: no session must be opened"
    );
    assert!(
      r.cookie("kura_cms_csrf").is_some(),
      "case {i}: new token provided"
    );
  }
  // The right pair works.
  let ok = post_login(&s, Some(ck.as_str()), Some(field.as_str())).await;
  assert_eq!(ok.status, StatusCode::SEE_OTHER);
}

#[tokio::test]
async fn cross_origin_posts_are_refused() {
  let s = site().await;
  let r = s
    .login(
      EMAIL,
      PASSWORD,
      "/admin",
      &[
        ("origin", "https://evil.example"),
        ("host", "admin.example.fr"),
      ],
    )
    .await;
  assert_eq!(r.status, StatusCode::FORBIDDEN);
  assert!(r.cookie("kura_cms_session").is_none());
  let ok = s
    .login(
      EMAIL,
      PASSWORD,
      "/admin",
      &[
        ("origin", "https://admin.example.fr"),
        ("host", "admin.example.fr"),
      ],
    )
    .await;
  assert_eq!(ok.status, StatusCode::SEE_OTHER);
  // A body that is not a form (JSON): clean error, no crash.
  let (cookie, _) = s.csrf().await;
  let json = s
    .send(
      Method::POST,
      "/admin/login",
      &[("cookie", &format!("kura_cms_csrf={cookie}"))],
      Some("application/json"),
      "{}".into(),
    )
    .await;
  assert_eq!(json.status, StatusCode::BAD_REQUEST);
  assert!(json.has("Invalid form."));
}

#[tokio::test]
async fn a_null_origin_is_refused_but_the_policy_lets_browsers_send_the_real_one() {
  // `Origin: null` (sandboxed iframe, cross-site redirect, or Firefox under `no-referrer`) proves nothing: rejected.
  let s = site().await;
  let r = s
    .login(
      EMAIL,
      PASSWORD,
      "/admin",
      &[("origin", "null"), ("host", "admin.example.fr")],
    )
    .await;
  assert_eq!(r.status, StatusCode::FORBIDDEN);
  assert!(r.cookie("kura_cms_session").is_none());
  // Administration pages announce a policy that lets the browser send the real origin.
  assert_eq!(
    s.get("/admin/login", &[]).await.header("referrer-policy"),
    "same-origin"
  );
}

#[tokio::test]
async fn failures_do_not_reveal_which_accounts_exist() {
  let s = site().await;
  let wrong_password = s.login(EMAIL, "mauvais", "/admin", &[]).await;
  let unknown_account = s
    .login("inconnu@example.com", "mauvais", "/admin", &[])
    .await;
  for r in [&wrong_password, &unknown_account] {
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert!(r.has("role=\"alert\">Invalid credentials.</p>"));
    assert!(r.cookie("kura_cms_session").is_none());
    assert!(!r.has("mauvais"), "the password is never sent back");
    assert_eq!(r.header("cache-control"), "no-store");
  }
  // Except for the entered e-mail (shown again) and the CSRF token, both pages are identical.
  let normalize = |r: &Resp, email: &str| {
    let csrf_start = r.body.find("name=\"csrf\" value=\"").unwrap() + 20;
    let csrf_end = csrf_start + r.body[csrf_start..].find('"').unwrap();
    format!("{}{}", &r.body[..csrf_start], &r.body[csrf_end..]).replace(email, "EMAIL")
  };
  assert_eq!(
    normalize(&wrong_password, EMAIL),
    normalize(&unknown_account, "inconnu@example.com")
  );
}

#[tokio::test]
async fn reflected_values_are_escaped() {
  let s = site().await;
  let hostile = "\"><script>alert(1)</script>";
  let r = s.login(hostile, "x", "/admin", &[]).await;
  assert_eq!(r.status, StatusCode::UNAUTHORIZED);
  assert!(
    !r.has("<script>alert") && r.has("&quot;&gt;&lt;script&gt;alert(1)&lt;/script&gt;"),
    "{}",
    r.body
  );
  // Hostile `next`: never shown again as is (falls back to /admin).
  let r = s
    .login("a@b.c", "x", "\"><img src=x onerror=alert(1)>", &[])
    .await;
  assert!(!r.has("<img src=x") && r.has("name=\"next\" value=\"/admin\""));
}

#[tokio::test]
async fn next_cannot_cause_an_open_redirect() {
  let s = site().await;
  for next in [
    "https://evil.example",
    "//evil.example",
    "/\\evil.example",
    "/api/me",
    "/",
    "/administrator",
    "/admin//evil.example",
    "javascript:alert(1)",
  ] {
    let r = s.login(EMAIL, PASSWORD, next, &[]).await;
    assert_eq!(
      (r.status, r.header("location")),
      (StatusCode::SEE_OTHER, "/admin"),
      "{next}"
    );
  }
  // Same for the already-logged-in page (GET).
  let session = s.session().await;
  for next in ["https://evil.example", "//evil.example", "/api/me"] {
    let r = s
      .get(
        &format!("/admin/login?next={}", pct(next)),
        &[("cookie", &session)],
      )
      .await;
    assert_eq!(
      (r.status, r.header("location")),
      (StatusCode::SEE_OTHER, "/admin"),
      "{next}"
    );
  }
}

#[tokio::test]
async fn too_many_failures_lock_the_account_even_for_the_right_password() {
  let s = site().await;
  for i in 0..5 {
    let r = s.login(EMAIL, "mauvais", "/admin", &[]).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED, "attempt {i}");
  }
  // Sixth attempt: blocked, even with the right password (otherwise guessing could go on).
  let locked = s.login(EMAIL, PASSWORD, "/admin", &[]).await;
  assert_eq!(locked.status, StatusCode::TOO_MANY_REQUESTS);
  assert!(locked.has("Too many attempts") && locked.has("minute"));
  assert!(locked.header("retry-after").parse::<u64>().unwrap() > 0);
  assert!(locked.cookie("kura_cms_session").is_none());

  // The same limit applies to the API (shared counters): JSON 429 error.
  let api = s
    .send(
      Method::POST,
      "/api/sessions",
      &[],
      Some("application/json"),
      format!("{{\"email\":\"{EMAIL}\",\"password\":\"{PASSWORD}\"}}"),
    )
    .await;
  assert_eq!(api.status, StatusCode::TOO_MANY_REQUESTS);
  assert!(api.has("\"too_many_attempts\"") && api.header("retry-after").parse::<u64>().is_ok());

  // Another account is not affected (even if it does not exist: same answer as before).
  let other = s.login("other@example.com", "x", "/admin", &[]).await;
  assert_eq!(other.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn ip_limit_uses_the_forwarded_address_only_when_trusted() {
  // Behind a trusted proxy: an IP that multiplies attempts across several accounts is blocked, not the others.
  let s = site_with(|c| c.trust_proxy = true).await;
  for i in 0..20 {
    let r = s
      .login(
        &format!("c{i}@example.com"),
        "x",
        "/admin",
        &[("x-forwarded-for", "203.0.113.5")],
      )
      .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED, "essai {i}");
  }
  assert_eq!(
    s.login(
      "nouveau@example.com",
      "x",
      "/admin",
      &[("x-forwarded-for", "203.0.113.5")]
    )
    .await
    .status,
    StatusCode::TOO_MANY_REQUESTS
  );
  // The client writes the first entries itself: a fake one in front does not escape the limit,
  // only the last entry (appended by the proxy) counts.
  assert_eq!(
    s.login(
      "encore@example.com",
      "x",
      "/admin",
      &[("x-forwarded-for", "10.9.8.7, 203.0.113.5")]
    )
    .await
    .status,
    StatusCode::TOO_MANY_REQUESTS
  );
  assert_eq!(
    s.login(
      EMAIL,
      PASSWORD,
      "/admin",
      &[("x-forwarded-for", "198.51.100.9")]
    )
    .await
    .status,
    StatusCode::SEE_OTHER,
    "other IP: not affected"
  );
  // Spoofed value: ignored (falls back to the connection address), never an error.
  assert_eq!(
    s.login(
      EMAIL,
      PASSWORD,
      "/admin",
      &[("x-forwarded-for", "not-an-ip")]
    )
    .await
    .status,
    StatusCode::SEE_OTHER
  );

  // Without a trusted proxy, the header is ignored: changing the announced address does not bypass the per-account limit.
  let s = site().await;
  for i in 0..5 {
    s.login(
      EMAIL,
      "x",
      "/admin",
      &[("x-forwarded-for", &format!("10.0.0.{i}"))],
    )
    .await;
  }
  let r = s
    .login(
      EMAIL,
      PASSWORD,
      "/admin",
      &[("x-forwarded-for", "192.0.2.99")],
    )
    .await;
  assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn console_requires_a_session_and_logout_requires_csrf() {
  let s = site().await;
  let anon = s.get("/admin", &[]).await;
  assert_eq!(
    (anon.status, anon.header("location")),
    (StatusCode::SEE_OTHER, "/admin/login?next=%2Fadmin")
  );
  assert_eq!(
    s.get("/admin", &[("cookie", "kura_cms_session=pcs_bidon")])
      .await
      .status,
    StatusCode::SEE_OTHER
  );

  let session = s.session().await;
  // Already logged in: the form sends back to the console.
  let again = s.get("/admin/login", &[("cookie", &session)]).await;
  assert_eq!(
    (again.status, again.header("location")),
    (StatusCode::SEE_OTHER, "/admin")
  );

  // Logout without a CSRF token: rejected, the session stays valid.
  let refused = s
    .post_form("/admin/logout", &[("cookie", &session)], &[])
    .await;
  assert_eq!(refused.status, StatusCode::FORBIDDEN);
  assert_eq!(
    s.get("/api/me", &[("cookie", &session)]).await.status,
    StatusCode::OK
  );
  // Logout with GET: does not exist (no forced logout through an image or a link).
  assert_ne!(
    s.get("/admin/logout", &[("cookie", &session)]).await.status,
    StatusCode::SEE_OTHER
  );
  assert_eq!(
    s.get("/api/me", &[("cookie", &session)]).await.status,
    StatusCode::OK
  );

  // With the token shown by the console: session closed server-side and cookie cleared.
  let console = s.get("/admin", &[("cookie", &session)]).await;
  let csrf = console.cookie("kura_cms_csrf").unwrap().0;
  let ck = format!("{session}; kura_cms_csrf={csrf}");
  let out = s
    .post_form("/admin/logout", &[("cookie", &ck)], &[("csrf", &csrf)])
    .await;
  assert_eq!(
    (out.status, out.header("location")),
    (StatusCode::SEE_OTHER, "/admin/login")
  );
  assert!(
    out
      .cookie("kura_cms_session")
      .unwrap()
      .1
      .contains("Max-Age=0")
  );
  assert_eq!(
    s.get("/api/me", &[("cookie", &session)]).await.status,
    StatusCode::UNAUTHORIZED,
    "session destroyed server-side"
  );
}

#[tokio::test]
async fn admin_paths_stay_out_of_the_public_site() {
  let s = site().await;
  // No public "admin" page: /admin is reserved, and robots.txt discourages engines from it.
  assert!(s.get("/robots.txt", &[]).await.has("Disallow: /admin"));
  let login = s.get("/admin/login", &[]).await;
  assert!(
    !login.has("class=\"site-header\""),
    "the login page does not depend on the public theme"
  );
  assert!(login.header("x-cache").is_empty());
}

// ---------------------------------------------------------------------------
// Language of the pages (docs/I18N.md): ?lng= (cookie) → cookie → Accept-Language → English.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn login_page_language_follows_the_browser_then_the_explicit_choice() {
  let s = site().await;
  let en = s.get("/admin/login", &[]).await;
  assert!(
    en.has("<html lang=\"en\"")
      && en.has(">Log in<")
      && en.has("<title>Log in — administration</title>")
  );
  assert!(en.header("vary").contains("Accept-Language"));

  let fr = s
    .get(
      "/admin/login",
      &[("accept-language", "fr-CH, fr;q=0.9, en;q=0.8")],
    )
    .await;
  assert!(
    fr.has("<html lang=\"fr\"") && fr.has(">Se connecter<") && fr.has("Adresse e-mail"),
    "{}",
    fr.body
  );
  assert!(fr.cookie("kura_lang").is_none(), "detection stores nothing");
  let de = s.get("/admin/login", &[("accept-language", "de")]).await;
  assert!(de.has(">Log in<"), "no German catalog: English");

  // Switcher: plain links that keep `next`.
  assert!(
    fr.has("href=\"/admin/login?next=%2Fadmin&amp;lng=en\""),
    "{}",
    fr.body
  );
  assert!(fr.has(">English</a>") && fr.has(">Français</a>"));
  let picked = s
    .get(
      "/admin/login?next=/admin/settings&lng=en",
      &[("accept-language", "fr")],
    )
    .await;
  assert!(
    picked.has(">Log in<"),
    "explicit choice wins over the browser"
  );
  assert!(picked.has("name=\"next\" value=\"/admin/settings\""));
  let (value, full) = picked.cookie("kura_lang").expect("choice stored");
  assert_eq!(value, "en");
  assert!(
    full.contains("Path=/admin") && full.contains("SameSite=Lax") && !full.contains("HttpOnly"),
    "{full}"
  );

  // The cookie wins over the browser; an unknown choice is ignored.
  let again = s
    .get(
      "/admin/login",
      &[("accept-language", "fr"), ("cookie", "kura_lang=en")],
    )
    .await;
  assert!(again.has(">Log in<"));
  let bogus = s
    .get("/admin/login?lng=xx", &[("accept-language", "fr")])
    .await;
  assert!(bogus.has(">Se connecter<") && bogus.cookie("kura_lang").is_none());

  // Error messages from the server are translated too.
  let failed = s
    .login(
      EMAIL,
      "wrong-password",
      "/admin",
      &[("accept-language", "fr")],
    )
    .await;
  assert_eq!(failed.status, StatusCode::UNAUTHORIZED);
  assert!(failed.has("Identifiants invalides."), "{}", failed.body);
}

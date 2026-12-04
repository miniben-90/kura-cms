//! End-to-end authentication tests (in-memory SQLite, real migrations).

use api::{
  auth::{Auth, password, service},
  config::Config,
  error::AppError,
  routes,
  state::AppState,
};
use axum::{
  Router,
  body::Body,
  http::{Method, Request, Response, StatusCode, header},
  routing::post,
};
use chrono::Duration;
use entity::{sessions, users};
use http_body_util::BodyExt;
use sea_orm::{ActiveModelTrait, DatabaseConnection, EntityTrait, Set};
use serde_json::{Value, json};
use tower::ServiceExt;

const EMAIL: &str = "admin@example.com";
const PASSWORD: &str = "a-strong-password";

struct Harness {
  app: Router,
  db: DatabaseConnection,
  state: AppState,
}

async fn harness() -> Harness {
  let db = crate::db::migrated().await;
  service::create_user(&db, EMAIL, PASSWORD).await.unwrap();
  let storage = tempfile::tempdir().unwrap();
  let mut config = Config::for_tests(storage.path().to_path_buf());
  config.cors_origin = Some("http://localhost:5173".into());
  let state = AppState::new(db.clone(), config);
  Harness {
    app: routes::router(state.clone()),
    db,
    state,
  }
}

fn json_request(method: Method, uri: &str, body: Value) -> Request<Body> {
  Request::builder()
    .method(method)
    .uri(uri)
    .header(header::CONTENT_TYPE, "application/json")
    .body(Body::from(body.to_string()))
    .unwrap()
}

async fn body_json(res: Response<Body>) -> Value {
  let bytes = res.into_body().collect().await.unwrap().to_bytes();
  serde_json::from_slice(&bytes).unwrap_or(Value::Null)
}

/// `name=value` value of the cookie set by the server, ready for the `Cookie` header.
fn session_cookie(res: &Response<Body>) -> String {
  let set = res
    .headers()
    .get(header::SET_COOKIE)
    .expect("Set-Cookie")
    .to_str()
    .unwrap();
  set.split(';').next().unwrap().to_string()
}

async fn login(h: &Harness, email: &str, pw: &str) -> Response<Body> {
  h.app
    .clone()
    .oneshot(json_request(
      Method::POST,
      "/api/sessions",
      json!({"email": email, "password": pw}),
    ))
    .await
    .unwrap()
}

async fn get(
  h: &Harness,
  uri: &str,
  header_name: header::HeaderName,
  value: &str,
) -> Response<Body> {
  h.app
    .clone()
    .oneshot(
      Request::get(uri)
        .header(header_name, value)
        .body(Body::empty())
        .unwrap(),
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn login_sets_secure_cookie_and_me_works() {
  let h = harness().await;
  let res = login(&h, EMAIL, PASSWORD).await;
  assert_eq!(res.status(), StatusCode::OK);
  let set = res
    .headers()
    .get(header::SET_COOKIE)
    .unwrap()
    .to_str()
    .unwrap()
    .to_string();
  assert!(
    set.contains("HttpOnly") && set.contains("SameSite=Lax"),
    "{set}"
  );
  let cookie = session_cookie(&res);
  let user = body_json(res).await;
  assert_eq!(user["email"], EMAIL);
  assert!(user.get("password_hash").is_none());

  let me = get(&h, "/api/me", header::COOKIE, &cookie).await;
  assert_eq!(me.status(), StatusCode::OK);
  assert_eq!(body_json(me).await["email"], EMAIL);
}

#[tokio::test]
async fn email_is_case_insensitive_and_errors_do_not_leak_which_part_failed() {
  let h = harness().await;
  assert_eq!(
    login(&h, "ADMIN@Example.com", PASSWORD).await.status(),
    StatusCode::OK
  );

  let wrong_pw = login(&h, EMAIL, "mauvais").await;
  let unknown = login(&h, "inconnu@example.com", PASSWORD).await;
  assert_eq!(wrong_pw.status(), StatusCode::UNAUTHORIZED);
  assert_eq!(unknown.status(), StatusCode::UNAUTHORIZED);
  assert_eq!(body_json(wrong_pw).await, body_json(unknown).await);
}

#[tokio::test]
async fn me_requires_authentication() {
  let h = harness().await;
  let res = h
    .app
    .clone()
    .oneshot(Request::get("/api/me").body(Body::empty()).unwrap())
    .await
    .unwrap();
  assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
  assert_eq!(body_json(res).await["error"]["code"], "unauthorized");

  let bad = get(
    &h,
    "/api/me",
    header::COOKIE,
    "kura_cms_session=nimporte-quoi",
  )
  .await;
  assert_eq!(bad.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn logout_invalidates_the_session() {
  let h = harness().await;
  let cookie = session_cookie(&login(&h, EMAIL, PASSWORD).await);

  let res = h
    .app
    .clone()
    .oneshot(
      Request::delete("/api/sessions")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap(),
    )
    .await
    .unwrap();
  assert_eq!(res.status(), StatusCode::NO_CONTENT);
  assert!(
    res
      .headers()
      .get(header::SET_COOKIE)
      .unwrap()
      .to_str()
      .unwrap()
      .contains("Max-Age=0")
  );

  assert_eq!(
    get(&h, "/api/me", header::COOKIE, &cookie).await.status(),
    StatusCode::UNAUTHORIZED
  );
}

#[tokio::test]
async fn expired_session_is_rejected_and_removed() {
  let h = harness().await;
  let cookie = session_cookie(&login(&h, EMAIL, PASSWORD).await);
  let session = sessions::Entity::find().one(&h.db).await.unwrap().unwrap();
  let mut am: sessions::ActiveModel = session.into();
  am.expires_at = Set(service::now() - Duration::minutes(1));
  am.update(&h.db).await.unwrap();

  assert_eq!(
    get(&h, "/api/me", header::COOKIE, &cookie).await.status(),
    StatusCode::UNAUTHORIZED
  );
  assert!(sessions::Entity::find().one(&h.db).await.unwrap().is_none());
}

#[tokio::test]
async fn hashes_of_other_software_are_refused() {
  // bcrypt and phpass (Koken, WordPress…): only argon2id hashes log in, whatever the password.
  let h = harness().await;
  let cases = [
    (
      "bcrypt@example.com",
      "$2a$08$VAJG/2kyNejJ7foWqODwvO7szgvG9jNXkNT4v53FdW0xHBj7W1IBu",
    ),
    ("phpass@example.com", "$P$6lX86oKn8uf6a64SRcGOYktFLc.dj5."),
  ];
  for (n, (email, foreign_hash)) in cases.into_iter().enumerate() {
    users::ActiveModel {
      internal_id: Set(format!("{:0>32}", n + 1)),
      email: Set(email.into()),
      password_hash: Set(foreign_hash.into()),
      public_display: Set("both".into()),
      ..Default::default()
    }
    .insert(&h.db)
    .await
    .unwrap();
    assert_eq!(
      login(&h, email, "correct horse").await.status(),
      StatusCode::UNAUTHORIZED,
      "{email}"
    );
  }
}

#[tokio::test]
async fn csrf_cross_origin_login_and_mutation_are_refused() {
  let h = harness().await;

  // Unknown origin: rejected, even with the right credentials.
  let mut req = json_request(
    Method::POST,
    "/api/sessions",
    json!({"email": EMAIL, "password": PASSWORD}),
  );
  req
    .headers_mut()
    .insert(header::ORIGIN, "https://evil.example".parse().unwrap());
  req
    .headers_mut()
    .insert(header::HOST, "photos.example".parse().unwrap());
  assert_eq!(
    h.app.clone().oneshot(req).await.unwrap().status(),
    StatusCode::FORBIDDEN
  );

  // Origin = Host: accepted (single-domain deployment).
  let mut ok = json_request(
    Method::POST,
    "/api/sessions",
    json!({"email": EMAIL, "password": PASSWORD}),
  );
  ok.headers_mut()
    .insert(header::ORIGIN, "https://photos.example".parse().unwrap());
  ok.headers_mut()
    .insert(header::HOST, "photos.example".parse().unwrap());
  let res = h.app.clone().oneshot(ok).await.unwrap();
  assert_eq!(res.status(), StatusCode::OK);
  let cookie = session_cookie(&res);

  // Mutation with the cookie from another site: rejected.
  let mut evil = json_request(Method::POST, "/api/tokens", json!({"name": "x"}));
  evil
    .headers_mut()
    .insert(header::COOKIE, cookie.parse().unwrap());
  evil
    .headers_mut()
    .insert(header::ORIGIN, "https://evil.example".parse().unwrap());
  evil
    .headers_mut()
    .insert(header::HOST, "photos.example".parse().unwrap());
  assert_eq!(
    h.app.clone().oneshot(evil).await.unwrap().status(),
    StatusCode::FORBIDDEN
  );

  // Configured CORS origin (Vite server): accepted.
  let mut dev = json_request(Method::POST, "/api/tokens", json!({"name": "dev"}));
  dev
    .headers_mut()
    .insert(header::COOKIE, cookie.parse().unwrap());
  dev
    .headers_mut()
    .insert(header::ORIGIN, "http://localhost:5173".parse().unwrap());
  assert_eq!(
    h.app.clone().oneshot(dev).await.unwrap().status(),
    StatusCode::CREATED
  );
}

#[tokio::test]
async fn api_tokens_lifecycle_and_scopes() {
  let h = harness().await;
  let cookie = session_cookie(&login(&h, EMAIL, PASSWORD).await);

  let create = |name: &str, scope: &str| {
    let mut r = json_request(
      Method::POST,
      "/api/tokens",
      json!({"name": name, "scope": scope}),
    );
    r.headers_mut()
      .insert(header::COOKIE, cookie.parse().unwrap());
    r
  };
  let read = body_json(
    h.app
      .clone()
      .oneshot(create("lecture", "read"))
      .await
      .unwrap(),
  )
  .await;
  let write = body_json(
    h.app
      .clone()
      .oneshot(create("ecriture", "write"))
      .await
      .unwrap(),
  )
  .await;
  let read_token = read["token"].as_str().unwrap().to_string();
  let write_token = write["token"].as_str().unwrap().to_string();
  assert!(read_token.starts_with("pct_"));
  assert!(
    read["api_token"].get("token_hash").is_none(),
    "the hash must not leak"
  );

  // Both tokens authenticate.
  let bearer = |t: &str| format!("Bearer {t}");
  assert_eq!(
    get(&h, "/api/me", header::AUTHORIZATION, &bearer(&read_token))
      .await
      .status(),
    StatusCode::OK
  );

  // Scope: read-only rejected on a write route, write accepted.
  let guarded = Router::new()
    .route(
      "/write",
      post(|auth: Auth| async move {
        auth.require_write()?;
        Ok::<_, AppError>("ok")
      }),
    )
    .with_state(h.state.clone());
  let call = |t: &str| {
    Request::post("/write")
      .header(header::AUTHORIZATION, bearer(t))
      .body(Body::empty())
      .unwrap()
  };
  assert_eq!(
    guarded
      .clone()
      .oneshot(call(&read_token))
      .await
      .unwrap()
      .status(),
    StatusCode::FORBIDDEN
  );
  assert_eq!(
    guarded
      .clone()
      .oneshot(call(&write_token))
      .await
      .unwrap()
      .status(),
    StatusCode::OK
  );

  // A token cannot manage tokens (session required).
  let res = h
    .app
    .clone()
    .oneshot(
      Request::get("/api/tokens")
        .header(header::AUTHORIZATION, bearer(&write_token))
        .body(Body::empty())
        .unwrap(),
    )
    .await
    .unwrap();
  assert_eq!(res.status(), StatusCode::FORBIDDEN);

  // List then revocation.
  let list = body_json(get(&h, "/api/tokens", header::COOKIE, &cookie).await).await;
  assert_eq!(list.as_array().unwrap().len(), 2);
  let id = list[0]["id"].as_i64().unwrap();
  let del = h
    .app
    .clone()
    .oneshot(
      Request::delete(format!("/api/tokens/{id}"))
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap(),
    )
    .await
    .unwrap();
  assert_eq!(del.status(), StatusCode::NO_CONTENT);
  let again = h
    .app
    .clone()
    .oneshot(
      Request::delete(format!("/api/tokens/{id}"))
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap(),
    )
    .await
    .unwrap();
  assert_eq!(again.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn expired_api_token_is_rejected() {
  let h = harness().await;
  let cookie = session_cookie(&login(&h, EMAIL, PASSWORD).await);
  let mut req = json_request(
    Method::POST,
    "/api/tokens",
    json!({"name": "court", "expires_in_days": 1}),
  );
  req
    .headers_mut()
    .insert(header::COOKIE, cookie.parse().unwrap());
  let created = body_json(h.app.clone().oneshot(req).await.unwrap()).await;
  let token = created["token"].as_str().unwrap().to_string();

  let record = entity::api_tokens::Entity::find()
    .one(&h.db)
    .await
    .unwrap()
    .unwrap();
  let mut am: entity::api_tokens::ActiveModel = record.into();
  am.expires_at = Set(Some(service::now() - Duration::minutes(1)));
  am.update(&h.db).await.unwrap();

  let res = get(
    &h,
    "/api/me",
    header::AUTHORIZATION,
    &format!("Bearer {token}"),
  )
  .await;
  assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn changing_password_closes_other_sessions() {
  let h = harness().await;
  let first = session_cookie(&login(&h, EMAIL, PASSWORD).await);
  let second = session_cookie(&login(&h, EMAIL, PASSWORD).await);

  let change = |current: &str, new: &str| {
    let mut r = json_request(
      Method::PUT,
      "/api/me/password",
      json!({"current_password": current, "new_password": new}),
    );
    r.headers_mut()
      .insert(header::COOKIE, first.parse().unwrap());
    r
  };
  assert_eq!(
    h.app
      .clone()
      .oneshot(change("wrong", "new-password-123"))
      .await
      .unwrap()
      .status(),
    StatusCode::UNAUTHORIZED
  );
  assert_eq!(
    h.app
      .clone()
      .oneshot(change(PASSWORD, "court"))
      .await
      .unwrap()
      .status(),
    StatusCode::BAD_REQUEST
  );
  assert_eq!(
    h.app
      .clone()
      .oneshot(change(PASSWORD, "new-password-123"))
      .await
      .unwrap()
      .status(),
    StatusCode::NO_CONTENT
  );

  assert_eq!(
    get(&h, "/api/me", header::COOKIE, &first).await.status(),
    StatusCode::OK
  );
  assert_eq!(
    get(&h, "/api/me", header::COOKIE, &second).await.status(),
    StatusCode::UNAUTHORIZED
  );
  assert_eq!(
    login(&h, EMAIL, PASSWORD).await.status(),
    StatusCode::UNAUTHORIZED
  );
  assert_eq!(
    login(&h, EMAIL, "new-password-123").await.status(),
    StatusCode::OK
  );
}

/// The current password of a password change is checked like a login, throttle included: someone holding a stolen
/// session cannot guess it (and then lock the owner out) without limit.
#[tokio::test]
async fn guessing_the_current_password_is_throttled() {
  let h = harness().await;
  let cookie = session_cookie(&login(&h, EMAIL, PASSWORD).await);
  let change = |current: &str| {
    let mut r = json_request(
      Method::PUT,
      "/api/me/password",
      json!({"current_password": current, "new_password": "new-password-123"}),
    );
    r.headers_mut()
      .insert(header::COOKIE, cookie.parse().unwrap());
    r
  };

  for n in 0..5 {
    let res = h
      .app
      .clone()
      .oneshot(change(&format!("guess-{n}")))
      .await
      .unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED, "guess {n}");
    assert_eq!(body_json(res).await["error"]["code"], "invalid_credentials");
  }
  // Locked, even with the right password: the counter is the account's, shared with the login.
  let locked = h.app.clone().oneshot(change(PASSWORD)).await.unwrap();
  assert_eq!(locked.status(), StatusCode::TOO_MANY_REQUESTS);
  assert!(locked.headers().contains_key(header::RETRY_AFTER));
  assert_eq!(
    login(&h, EMAIL, PASSWORD).await.status(),
    StatusCode::TOO_MANY_REQUESTS
  );
  // The session itself still works, and the password did not change.
  assert_eq!(
    get(&h, "/api/me", header::COOKIE, &cookie).await.status(),
    StatusCode::OK
  );
  let user = users::Entity::find().one(&h.db).await.unwrap().unwrap();
  assert_eq!(
    password::verify_password(PASSWORD, &user.password_hash),
    password::Verification::Valid
  );
}

#[tokio::test]
async fn a_successful_password_change_resets_the_failure_count() {
  let h = harness().await;
  let cookie = session_cookie(&login(&h, EMAIL, PASSWORD).await);
  let change = |current: &str, new: &str| {
    let mut r = json_request(
      Method::PUT,
      "/api/me/password",
      json!({"current_password": current, "new_password": new}),
    );
    r.headers_mut()
      .insert(header::COOKIE, cookie.parse().unwrap());
    r
  };
  for _ in 0..4 {
    let st = h
      .app
      .clone()
      .oneshot(change("wrong", "x"))
      .await
      .unwrap()
      .status();
    assert_eq!(st, StatusCode::UNAUTHORIZED);
  }
  let st = h
    .app
    .clone()
    .oneshot(change(PASSWORD, "new-password-123"))
    .await
    .unwrap()
    .status();
  assert_eq!(st, StatusCode::NO_CONTENT);
  // Four new failures are allowed again (they would have locked the account without the reset).
  for _ in 0..4 {
    let st = h
      .app
      .clone()
      .oneshot(change("wrong", "x"))
      .await
      .unwrap()
      .status();
    assert_eq!(st, StatusCode::UNAUTHORIZED);
  }
  assert_eq!(
    login(&h, EMAIL, "new-password-123").await.status(),
    StatusCode::OK
  );
}

#[tokio::test]
async fn invalid_json_returns_our_error_format() {
  let h = harness().await;
  let req = Request::post("/api/sessions")
    .header(header::CONTENT_TYPE, "application/json")
    .body(Body::from("{not json"))
    .unwrap();
  let res = h.app.clone().oneshot(req).await.unwrap();
  assert_eq!(res.status(), StatusCode::BAD_REQUEST);
  assert_eq!(body_json(res).await["error"]["code"], "bad_request");
}

#[tokio::test]
async fn create_user_validates_input() {
  let h = harness().await;
  assert!(
    service::create_user(&h.db, "not-an-email", PASSWORD)
      .await
      .is_err()
  );
  assert!(
    service::create_user(&h.db, "x@example.com", "court")
      .await
      .is_err()
  );
  assert!(
    service::create_user(&h.db, EMAIL.to_uppercase().as_str(), PASSWORD)
      .await
      .is_err(),
    "case-insensitive duplicate"
  );
  let _ = password::MIN_PASSWORD_LEN;
}

//! Language prefix of public URLs (`docs/I18N.md`, lot 2).
//!
//! Runs **before routing**: `/en/photos/m31` is routed as `/photos/m31`, rendered in English (`i18n::scope`), and
//! every URL built during the request gets the `/en` prefix. The default language has no prefix: `/fr/…` (if `fr` is
//! the default) answers 301 to the path without prefix. Anything else (a page slug, `/api`…) goes through unchanged.

use axum::{
  body::Body,
  extract::{Request, State},
  http::{HeaderValue, Method, StatusCode, Uri, header},
  middleware::Next,
  response::Response,
};

use crate::{
  i18n::{self, Languages, SiteLocale},
  state::AppState,
  urls,
};

/// Can `segment` be the URL segment of a language (`en`, `pt-br`, `zh-hant-tw`)? Cheap check before reading the settings.
fn looks_like_language(segment: &str) -> bool {
  let mut parts = segment.split('-');
  let lang_ok = parts
    .next()
    .is_some_and(|l| (2..=3).contains(&l.len()) && l.bytes().all(|b| b.is_ascii_lowercase()));
  lang_ok
    && parts.all(|p| (2..=4).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric()))
    && !urls::is_reserved(segment)
}

/// Splits `/en/photos` into (`en`, `/photos`); `/en` gives (`en`, `/`).
fn split_first(path: &str) -> Option<(&str, &str)> {
  let rest = path.strip_prefix('/')?;
  match rest.find('/') {
    Some(i) => Some((&rest[..i], &rest[i..])),
    None => Some((rest, "/")),
  }
}

pub async fn layer(State(state): State<AppState>, mut req: Request, next: Next) -> Response {
  let Some((segment, rest)) = split_first(req.uri().path()) else {
    return next.run(req).await;
  };
  if !looks_like_language(segment) {
    return next.run(req).await;
  }
  let Ok(languages) = Languages::load(&state.db).await else {
    return next.run(req).await;
  };
  let Some(code) = languages.by_segment(segment).map(str::to_owned) else {
    return next.run(req).await;
  };
  // `/en/` → `/en` (canonical form without a trailing slash, as everywhere else).
  let trailing_root = rest == "/" && req.uri().path().ends_with('/');
  let rest = rest.to_owned();
  let query = req.uri().query().map(str::to_owned);
  let with_query = |path: &str| match &query {
    Some(q) => format!("{path}?{q}"),
    None => path.to_owned(),
  };

  let Some(locale) = languages.site_locale(&code) else {
    // Default language: a single canonical URL, without prefix.
    if matches!(*req.method(), Method::GET | Method::HEAD) {
      return moved(&with_query(&rest));
    }
    return next.run(req).await;
  };
  if trailing_root && matches!(*req.method(), Method::GET | Method::HEAD) {
    return moved(&with_query(&format!("/{}", locale.segment)));
  }
  let Ok(uri) = with_query(&rest).parse::<Uri>() else {
    return next.run(req).await;
  };
  *req.uri_mut() = uri;
  req.extensions_mut().insert(locale.clone());
  i18n::scope(locale, next.run(req)).await
}

fn moved(location: &str) -> Response {
  let mut res = Response::new(Body::empty());
  *res.status_mut() = StatusCode::MOVED_PERMANENTLY;
  if let Ok(v) = HeaderValue::from_str(location) {
    res.headers_mut().insert(header::LOCATION, v);
  }
  res.headers_mut().insert(
    header::CACHE_CONTROL,
    HeaderValue::from_static("public, max-age=3600"),
  );
  res
}

/// Language of a request whose prefix was removed (`None`: default language).
pub fn of(req: &Request) -> Option<&SiteLocale> {
  req.extensions().get::<SiteLocale>()
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn language_segments() {
    for ok in [
      "en",
      "fr",
      "pt-br",
      "zh-hant",
      "zh-hant-tw",
      "es-419",
      "ast",
    ] {
      assert!(looks_like_language(ok), "{ok}");
    }
    for bad in [
      "", "e", "english", "EN", "api", "en_gb", "photos", "en-", "a-propos",
    ] {
      assert!(!looks_like_language(bad), "{bad}");
    }
    assert_eq!(split_first("/en/photos/x"), Some(("en", "/photos/x")));
    assert_eq!(split_first("/en"), Some(("en", "/")));
    assert_eq!(split_first("/"), Some(("", "/")));
  }
}

//! Session cookie: HttpOnly, SameSite=Lax, configurable `Secure`.

use axum::http::{HeaderMap, header};

pub const COOKIE_NAME: &str = "kura_cms_session";

pub fn session_cookie(value: &str, max_age_secs: i64, secure: bool) -> String {
  format!(
    "{COOKIE_NAME}={value}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age_secs}{}",
    if secure { "; Secure" } else { "" }
  )
}

pub fn clear_cookie(secure: bool) -> String {
  session_cookie("", 0, secure)
}

/// Reads the session cookie value from the `Cookie` header.
pub fn read_session_cookie(headers: &HeaderMap) -> Option<String> {
  headers
    .get_all(header::COOKIE)
    .iter()
    .filter_map(|v| v.to_str().ok())
    .flat_map(|v| v.split(';'))
    .filter_map(|pair| pair.trim().split_once('='))
    .find(|(name, value)| *name == COOKIE_NAME && !value.is_empty())
    .map(|(_, value)| value.to_string())
}

#[cfg(test)]
mod tests {
  use super::*;
  use axum::http::HeaderValue;

  #[test]
  fn reads_cookie_among_others() {
    let mut h = HeaderMap::new();
    h.insert(
      header::COOKIE,
      HeaderValue::from_static("a=1; kura_cms_session=abc; b=2"),
    );
    assert_eq!(read_session_cookie(&h).as_deref(), Some("abc"));
    assert_eq!(read_session_cookie(&HeaderMap::new()), None);
  }

  #[test]
  fn cookie_flags() {
    let c = session_cookie("v", 60, true);
    assert!(c.contains("HttpOnly") && c.contains("SameSite=Lax") && c.contains("Secure"));
    assert!(!session_cookie("v", 60, false).contains("Secure"));
    assert!(clear_cookie(false).contains("Max-Age=0"));
  }
}

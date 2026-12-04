//! Theme preview (docs/THEMES.md, "Previewing a theme"): the public site shown with another theme, **for the
//! logged-in owner only**, before activating it.
//!
//! `POST /api/themes/{name}/preview` (console session, full check of the theme) sets the [`COOKIE`] cookie; while it is
//! present **and** the request carries a valid session, public pages are rendered with that theme ([`theme_for`]) and a
//! banner says so ([`inject_banner`]). Visibility does not change: the preview shows exactly what visitors would see,
//! with another look. Such requests never touch the page cache, neither read nor written, and are answered
//! `Cache-Control: private, no-store` (`site::cache::layer`): a previewed page can never reach a visitor. A visitor
//! sending the cookie without a session gets the normal site. The cookie lasts an hour; `DELETE …/preview` ends it.

use axum::http::{HeaderMap, header};

use crate::state::AppState;

pub const COOKIE: &str = "kura_cms_theme_preview";
/// Lifetime of a preview, in seconds.
pub const MAX_AGE_SECS: u64 = 3600;

pub fn cookie(theme: &str, secure: bool) -> String {
  format!(
    "{COOKIE}={theme}; Path=/; HttpOnly; SameSite=Lax; Max-Age={MAX_AGE_SECS}{}",
    if secure { "; Secure" } else { "" }
  )
}

pub fn clear_cookie(secure: bool) -> String {
  format!(
    "{COOKIE}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0{}",
    if secure { "; Secure" } else { "" }
  )
}

/// The theme named by the preview cookie, if any (a valid theme name; not yet checked against the session).
pub fn requested(headers: &HeaderMap) -> Option<String> {
  headers
    .get_all(header::COOKIE)
    .iter()
    .filter_map(|v| v.to_str().ok())
    .flat_map(|v| v.split(';'))
    .filter_map(|pair| pair.trim().split_once('='))
    .find(|(name, value)| *name == COOKIE && crate::theme::valid_theme_name(value))
    .map(|(_, value)| value.to_owned())
}

/// The theme to preview for this request: the cookie's, provided the request has a valid console session and the
/// theme loads. `None` for everyone else (the active theme then applies).
pub async fn theme_for(state: &AppState, headers: &HeaderMap) -> Option<String> {
  let name = requested(headers)?;
  if !crate::auth::has_session(state, headers).await {
    return None;
  }
  match state.themes.get(&name) {
    Ok(_) => Some(name),
    Err(e) => {
      tracing::debug!(theme = %name, error = %e, "previewed theme not usable: the active theme is shown");
      None
    }
  }
}

/// Adds the preview banner at the end of the page body (a fixed bar, with its own small style: the theme's own CSS
/// is left alone).
pub fn inject_banner(html: &str, theme: &str) -> String {
  let banner = format!(
    concat!(
      r#"<div class="kura-theme-preview" role="status" lang="en">Preview of the theme “{}”: only you see it. "#,
      r#"<a href="/admin/site/themes">Back to the themes</a></div>"#,
      "<style>.kura-theme-preview{{position:fixed;z-index:2147483647;inset-inline:0;bottom:0;padding:8px 16px;",
      "background:#111;color:#fff;font:13px/1.4 system-ui,sans-serif;text-align:center}}",
      ".kura-theme-preview a{{color:inherit;text-decoration:underline;margin-inline-start:8px}}</style>\n"
    ),
    // A theme name is `[a-z0-9-]` (`valid_theme_name`): nothing to escape, but no exception made either.
    theme.replace(['<', '>', '&', '"'], "")
  );
  match html.rfind("</body>") {
    Some(i) => format!("{}{banner}{}", &html[..i], &html[i..]),
    None => format!("{html}{banner}"),
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn cookie_is_read_only_with_a_valid_theme_name() {
    let mut h = HeaderMap::new();
    h.insert(
      header::COOKIE,
      "a=1; kura_cms_theme_preview=sepia; b=2".parse().unwrap(),
    );
    assert_eq!(requested(&h).as_deref(), Some("sepia"));
    h.insert(
      header::COOKIE,
      "kura_cms_theme_preview=../etc".parse().unwrap(),
    );
    assert_eq!(requested(&h), None);
    h.insert(header::COOKIE, "kura_cms_theme_preview=".parse().unwrap());
    assert_eq!(requested(&h), None);
    assert_eq!(requested(&HeaderMap::new()), None);
  }

  #[test]
  fn banner_goes_before_the_end_of_the_body() {
    let html = inject_banner("<html><body><p>x</p></body></html>", "sepia");
    assert!(html.ends_with("</style>\n</body></html>"), "{html}");
    assert!(html.contains("Preview of the theme “sepia”"));
    assert!(inject_banner("<p>no body</p>", "sepia").starts_with("<p>no body</p><div"));
  }
}

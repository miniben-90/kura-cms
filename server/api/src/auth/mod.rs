//! Authentication: passwords, sessions (cookie), API tokens.

pub mod cookie;
pub mod extractor;
pub mod password;
pub mod service;
pub mod throttle;
pub mod token;

pub use extractor::{Auth, Credential, check_origin, has_session};

use std::{
  convert::Infallible,
  net::{IpAddr, SocketAddr},
};

use axum::{
  extract::{ConnectInfo, FromRequestParts},
  http::request::Parts,
};

use crate::state::AppState;

/// Client address, for login throttling. It is the TCP connection address; `X-Forwarded-For`
/// is only read if `TRUST_PROXY=true`. Without information (tests), `unknown`.
pub struct ClientIp(pub String);

/// Address added by the trusted proxy: the **last** `X-Forwarded-For` entry. The first ones are written by the
/// client (a proxy appends, it does not replace): trusting them would let anyone pick a new address per attempt.
fn forwarded_for(headers: &axum::http::HeaderMap) -> Option<String> {
  headers
    .get_all("x-forwarded-for")
    .iter()
    .filter_map(|v| v.to_str().ok())
    .flat_map(|v| v.split(','))
    .last()
    .and_then(|v| v.trim().parse::<IpAddr>().ok())
    .map(|ip| ip.to_string())
}

impl FromRequestParts<AppState> for ClientIp {
  type Rejection = Infallible;

  async fn from_request_parts(
    parts: &mut Parts,
    state: &AppState,
  ) -> Result<Self, Self::Rejection> {
    let forwarded = state
      .config
      .trust_proxy
      .then(|| forwarded_for(&parts.headers))
      .flatten();
    let peer = parts
      .extensions
      .get::<ConnectInfo<SocketAddr>>()
      .map(|c| c.0.ip().to_string());
    Ok(Self(forwarded.or(peer).unwrap_or_else(|| "unknown".into())))
  }
}

#[cfg(test)]
mod tests {
  use axum::http::{HeaderMap, HeaderValue};

  use super::forwarded_for;

  #[test]
  fn the_proxy_entry_of_x_forwarded_for_wins_over_client_ones() {
    let mut h = HeaderMap::new();
    assert_eq!(forwarded_for(&h), None);
    // The client sent a fake address; the proxy appended the real one.
    h.insert(
      "x-forwarded-for",
      HeaderValue::from_static("1.2.3.4, 203.0.113.7"),
    );
    assert_eq!(forwarded_for(&h).as_deref(), Some("203.0.113.7"));
    // Several headers: the last one is the proxy's.
    h.append("x-forwarded-for", HeaderValue::from_static("198.51.100.2"));
    assert_eq!(forwarded_for(&h).as_deref(), Some("198.51.100.2"));
    h.insert("x-forwarded-for", HeaderValue::from_static("garbage"));
    assert_eq!(forwarded_for(&h), None);
  }
}

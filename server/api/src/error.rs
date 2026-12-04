use axum::{
  Json,
  http::StatusCode,
  response::{IntoResponse, Response},
};
use sea_orm::DbErr;
use serde_json::json;

pub type AppResult<T> = Result<T, AppError>;

/// Single error returned by handlers: converted into a JSON response
/// `{ "error": { "code": "...", "message": "..." } }`.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
  #[error("resource not found")]
  NotFound,
  #[error("authentication required")]
  Unauthorized,
  #[error("invalid credentials")]
  InvalidCredentials,
  #[error("too many attempts: try again in {0} seconds")]
  TooManyAttempts(u64),
  #[error("access denied")]
  Forbidden,
  #[error("unsupported format: {0}")]
  UnsupportedMedia(String),
  #[error("unusable file: {0}")]
  Unprocessable(String),
  #[error("file too large (limit: {0} MB)")]
  PayloadTooLarge(u64),
  #[error("conflict: {0}")]
  Conflict(String),
  /// The client was too slow (stalled upload, request not answered within `REQUEST_TIMEOUT_SECS`).
  #[error("request timeout: {0}")]
  RequestTimeout(String),
  #[error("invalid request: {0}")]
  BadRequest(String),
  /// The server is saturated (image jobs queue full): try again after this many seconds (`Retry-After`).
  #[error("server busy: try again in {0} seconds")]
  Busy(u64),
  #[error("database error")]
  Database(#[from] DbErr),
  #[error("internal error")]
  Internal(#[from] anyhow::Error),
}

impl AppError {
  fn status_and_code(&self) -> (StatusCode, &'static str) {
    match self {
      Self::NotFound => (StatusCode::NOT_FOUND, "not_found"),
      Self::Unauthorized => (StatusCode::UNAUTHORIZED, "unauthorized"),
      Self::InvalidCredentials => (StatusCode::UNAUTHORIZED, "invalid_credentials"),
      Self::TooManyAttempts(_) => (StatusCode::TOO_MANY_REQUESTS, "too_many_attempts"),
      Self::Forbidden => (StatusCode::FORBIDDEN, "forbidden"),
      Self::UnsupportedMedia(_) => (StatusCode::UNSUPPORTED_MEDIA_TYPE, "unsupported_media"),
      Self::Unprocessable(_) => (StatusCode::UNPROCESSABLE_ENTITY, "unprocessable"),
      Self::PayloadTooLarge(_) => (StatusCode::PAYLOAD_TOO_LARGE, "payload_too_large"),
      Self::Conflict(_) => (StatusCode::CONFLICT, "conflict"),
      Self::RequestTimeout(_) => (StatusCode::REQUEST_TIMEOUT, "request_timeout"),
      Self::BadRequest(_) => (StatusCode::BAD_REQUEST, "bad_request"),
      Self::Busy(_) => (StatusCode::SERVICE_UNAVAILABLE, "busy"),
      Self::Database(_) | Self::Internal(_) => (StatusCode::INTERNAL_SERVER_ERROR, "internal"),
    }
  }
}

impl IntoResponse for AppError {
  fn into_response(self) -> Response {
    let (status, code) = self.status_and_code();
    // Technical details go to the logs, never into the response. `Busy` is a load condition, not a fault: its
    // message is safe and useful, and it is logged where it happens.
    let busy = matches!(self, Self::Busy(_));
    if status.is_server_error() && !busy {
      tracing::error!(error = ?self, "server error");
    }
    let message = if status.is_server_error() && !busy {
      "An internal error occurred.".to_string()
    } else {
      self.to_string()
    };
    let retry_after = match &self {
      Self::TooManyAttempts(secs) | Self::Busy(secs) => Some(*secs),
      _ => None,
    };
    let mut res = (
      status,
      Json(json!({ "error": { "code": code, "message": message } })),
    )
      .into_response();
    if let Some(secs) = retry_after {
      res.headers_mut().insert(
        axum::http::header::RETRY_AFTER,
        axum::http::HeaderValue::from(secs),
      );
    }
    res
  }
}

/// Shape of JSON errors, for the OpenAPI documentation.
#[derive(serde::Serialize, utoipa::ToSchema)]
pub struct ErrorBody {
  pub error: ErrorDetail,
}

#[derive(serde::Serialize, utoipa::ToSchema)]
pub struct ErrorDetail {
  /// Stable code: `not_found`, `unauthorized`, `invalid_credentials`, `forbidden`, `too_many_attempts`, `conflict`, `bad_request`, `unsupported_media`, `unprocessable`, `payload_too_large`, `request_timeout`, `busy`, `internal`.
  pub code: String,
  pub message: String,
}

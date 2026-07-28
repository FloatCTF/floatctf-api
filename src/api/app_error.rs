//! Unified application error type.
//!
//! `AppError` is the single error type for all HTTP handlers.
//! It maps to appropriate HTTP status codes and can be constructed
//! from both `UniError` (existing Jeopardy handlers) and `AwdError`
//! (AWD handlers).

use actix_web::HttpResponse;
use actix_web::ResponseError;
use actix_web::http::StatusCode;
use serde_json::json;
use thiserror::Error;

use crate::api::UniError;
use crate::modules::event::awd_team::AwdError;

/// Unified application error with structured HTTP responses.
///
/// All handlers should return `Result<T, AppError>` (or via `UniResult<T>`).
/// Each variant maps to a specific HTTP status code.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("Database error: {0}")]
    Database(String),

    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Bad request: {0}")]
    BadRequest(String),

    #[error("Authentication required")]
    Unauthorized,

    #[error("Forbidden: {0}")]
    Forbidden(String),

    #[error("Conflict: {0}")]
    Conflict(String),

    #[error("Invalid state: {0}")]
    InvalidState(String),

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("Internal error: {0}")]
    Internal(String),
}

impl AppError {
    /// Returns the error code for API responses.
    pub fn code(&self) -> i32 {
        match self {
            AppError::Database(_) => 500,
            AppError::NotFound(_) => 404,
            AppError::BadRequest(_) => 400,
            AppError::Unauthorized => 401,
            AppError::Forbidden(_) => 403,
            AppError::Conflict(_) => 409,
            AppError::InvalidState(_) => 400,
            AppError::Validation(_) => 400,
            AppError::Internal(_) => 500,
        }
    }
}

impl ResponseError for AppError {
    fn error_response(&self) -> HttpResponse {
        HttpResponse::build(self.status_code()).json(json!({
            "code": self.code(),
            "message": self.to_string(),
        }))
    }

    fn status_code(&self) -> StatusCode {
        match self {
            AppError::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
            AppError::NotFound(_) => StatusCode::NOT_FOUND,
            AppError::BadRequest(_) => StatusCode::BAD_REQUEST,
            AppError::Unauthorized => StatusCode::UNAUTHORIZED,
            AppError::Forbidden(_) => StatusCode::FORBIDDEN,
            AppError::Conflict(_) => StatusCode::CONFLICT,
            AppError::InvalidState(_) => StatusCode::BAD_REQUEST,
            AppError::Validation(_) => StatusCode::BAD_REQUEST,
            AppError::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

// ── Conversions from existing error types ──

impl From<UniError> for AppError {
    fn from(e: UniError) -> Self {
        match e {
            UniError::DatabaseError(msg) => AppError::Database(msg),
            UniError::InternalError(msg) => AppError::Internal(msg),
            UniError::NotFound(msg) => AppError::NotFound(msg),
            UniError::AuthError => AppError::Unauthorized,
            UniError::CustomError(msg) => AppError::BadRequest(msg),
            UniError::SQLError(msg) => AppError::BadRequest(msg),
            UniError::BadRequest(msg) => AppError::BadRequest(msg),
            UniError::NotEnoughPermission => AppError::Forbidden("Not enough permission".into()),
        }
    }
}

impl From<AwdError> for AppError {
    fn from(e: AwdError) -> Self {
        match e {
            AwdError::Database(msg) => AppError::Database(msg),
            AwdError::NotFound(msg) => AppError::NotFound(msg),
            AwdError::InvalidState(msg) => AppError::InvalidState(msg),
            AwdError::Validation(msg) => AppError::Validation(msg),
            AwdError::Network(msg) => AppError::Internal(format!("Network: {}", msg)),
            AwdError::Docker(msg) => AppError::Internal(format!("Docker: {}", msg)),
            AwdError::Crypto(msg) => AppError::Internal(format!("Crypto: {}", msg)),
            AwdError::Forbidden(msg) => AppError::Forbidden(msg),
            AwdError::Conflict(msg) => AppError::Conflict(msg),
            AwdError::Internal(msg) => AppError::Internal(msg),
        }
    }
}

impl From<sea_orm::DbErr> for AppError {
    fn from(e: sea_orm::DbErr) -> Self {
        AppError::Database(e.to_string())
    }
}

use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    // Auth errors
    #[error("Invalid credentials")]
    InvalidCredentials,
    #[error("Token expired")]
    TokenExpired,
    #[error("Token already used")]
    TokenAlreadyUsed,
    #[error("Invalid token")]
    InvalidToken,
    #[error("Unauthorized")]
    Unauthorized,
    #[error("Forbidden: {0}")]
    Forbidden(String),
    #[error("Too many attempts. Please try again later.")]
    TooManyRequests,

    // Validation errors
    #[error("Validation error: {0}")]
    Validation(String),
    #[error("Invalid handle format. Expected 4 letters followed by 2 digits (e.g., MUMA01)")]
    InvalidHandleFormat,
    /// Well-formed request with an unacceptable value (422).
    #[error("{0}")]
    Unprocessable(String),

    // Database errors
    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("User not found")]
    UserNotFound,
    #[error("Entity not found")]
    EntityNotFound,
    #[error("Group not found")]
    GroupNotFound,
    #[error("{0}")]
    NotFound(String),
    #[error("User already exists")]
    UserAlreadyExists,
    #[error("Entity already exists")]
    EntityAlreadyExists,
    #[error("Group already exists")]
    GroupAlreadyExists,
    #[error("Role not found")]
    RoleNotFound,
    #[error("Role already exists")]
    RoleAlreadyExists,
    #[error("Permission not found")]
    PermissionNotFound,
    #[error("{0}")]
    Conflict(String),

    // Mail errors
    #[error("Failed to send email: {0}")]
    MailSend(String),
    #[error("IMAP error: {0}")]
    Imap(String),

    // Upstream services
    /// Feature depends on a service that is not configured (e.g. CALDAV_ENABLED=false).
    #[error("{0}")]
    ServiceUnavailable(String),
    /// The CalDAV server rejected or failed a request. Message is logged, not returned.
    #[error("CalDAV error: {0}")]
    CalDav(String),

    // Internal errors
    #[error("Internal server error: {0}")]
    Internal(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, error_message) = match &self {
            // Auth errors - 401/403
            AppError::InvalidCredentials => (StatusCode::UNAUTHORIZED, self.to_string()),
            AppError::TokenExpired => (StatusCode::UNAUTHORIZED, self.to_string()),
            AppError::TokenAlreadyUsed => (StatusCode::UNAUTHORIZED, self.to_string()),
            AppError::InvalidToken => (StatusCode::UNAUTHORIZED, self.to_string()),
            AppError::Unauthorized => (StatusCode::UNAUTHORIZED, self.to_string()),
            AppError::Forbidden(msg) => (StatusCode::FORBIDDEN, msg.clone()),
            AppError::TooManyRequests => (StatusCode::TOO_MANY_REQUESTS, self.to_string()),

            // Validation errors - 400
            AppError::Validation(msg) => (StatusCode::BAD_REQUEST, msg.clone()),
            AppError::InvalidHandleFormat => (StatusCode::BAD_REQUEST, self.to_string()),
            AppError::Unprocessable(msg) => (StatusCode::UNPROCESSABLE_ENTITY, msg.clone()),

            // Not found - 404
            AppError::UserNotFound => (StatusCode::NOT_FOUND, self.to_string()),
            AppError::EntityNotFound => (StatusCode::NOT_FOUND, self.to_string()),
            AppError::GroupNotFound => (StatusCode::NOT_FOUND, self.to_string()),
            AppError::RoleNotFound => (StatusCode::NOT_FOUND, self.to_string()),
            AppError::PermissionNotFound => (StatusCode::NOT_FOUND, self.to_string()),
            AppError::NotFound(msg) => (StatusCode::NOT_FOUND, msg.clone()),

            // Conflict - 409
            AppError::UserAlreadyExists => (StatusCode::CONFLICT, self.to_string()),
            AppError::EntityAlreadyExists => (StatusCode::CONFLICT, self.to_string()),
            AppError::GroupAlreadyExists => (StatusCode::CONFLICT, self.to_string()),
            AppError::RoleAlreadyExists => (StatusCode::CONFLICT, self.to_string()),
            AppError::Conflict(msg) => (StatusCode::CONFLICT, msg.clone()),

            // Upstream services - 502/503
            AppError::ServiceUnavailable(msg) => (StatusCode::SERVICE_UNAVAILABLE, msg.clone()),
            AppError::CalDav(msg) => {
                tracing::error!("CalDAV error: {}", msg);
                (StatusCode::BAD_GATEWAY, "Calendar server error".to_string())
            }

            // Internal errors - 500
            AppError::Database(e) => {
                tracing::error!("Database error: {:?}", e);
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Internal server error".to_string(),
                )
            }
            AppError::MailSend(msg) => {
                tracing::error!("Mail send error: {}", msg);
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Failed to send email".to_string(),
                )
            }
            AppError::Imap(msg) => {
                tracing::error!("IMAP error: {}", msg);
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Internal server error".to_string(),
                )
            }
            AppError::Internal(msg) => {
                tracing::error!("Internal error: {}", msg);
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Internal server error".to_string(),
                )
            }
            AppError::Io(e) => {
                tracing::error!("IO error: {:?}", e);
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Internal server error".to_string(),
                )
            }
        };

        let body = Json(json!({
            "error": error_message,
        }));

        (status, body).into_response()
    }
}

pub type AppResult<T> = Result<T, AppError>;

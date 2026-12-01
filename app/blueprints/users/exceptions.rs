use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};

use serde_json::json;

#[derive(Debug)]
pub enum UserError {
    UserNotFound,
    EmailTaken,
    Database(sqlx::Error),
    WrongPassword,
    WrongEmail,
    InvalidToken, // bad signature, expired, or wrong token type
    Internal(String), // unexpected failures (e.g. password hashing) — details logged, not sent
}

impl From<sqlx::Error> for UserError {
    fn from(e: sqlx::Error) -> Self {
        UserError::Database(e)
    }
}

impl IntoResponse for UserError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            UserError::UserNotFound => (StatusCode::NOT_FOUND, "User not found"),
            UserError::EmailTaken => (StatusCode::CONFLICT, "Email already registered"),
            UserError::Database(e) => {
                tracing::error!("database error: {e}");
                (StatusCode::INTERNAL_SERVER_ERROR, "Internal server error")
            },
            UserError::WrongPassword => (StatusCode::UNAUTHORIZED, "Invalid email or password"),
            UserError::WrongEmail => (StatusCode::UNAUTHORIZED, "Invalid email or password"),
            UserError::InvalidToken => (StatusCode::UNAUTHORIZED, "Invalid or expired token"),
            UserError::Internal(e) => {
                tracing::error!("internal error: {e}");
                (StatusCode::INTERNAL_SERVER_ERROR, "Internal server error")
            },
        };
        // 4xx = client mistake → warn (5xx are already logged with full details above)
        if status.is_client_error() {
            tracing::warn!(%status, "{message}");
        }
        (status, Json(json!({ "detail": message }))).into_response()
    }
}
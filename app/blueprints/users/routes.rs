use axum::{Json, Router, http::StatusCode, routing::post};
use utoipa::OpenApi;
use crate::configs::db::db;
use super::models::User;
use super::schema::{SignUpRequest, LoginRequest, LoginResponse, RefreshRequest, ErrorResponse};
use super::exceptions::UserError;

// Swagger docs for this router (≈ APIRouter(tags=["users"])).
// main.rs nests it under "/users", so the paths below are relative.
#[derive(OpenApi)]
#[openapi(
    paths(signup, login, refresh),
    components(schemas(SignUpRequest, LoginRequest, RefreshRequest, LoginResponse, ErrorResponse))
)]
pub struct UsersApi;

pub fn router() -> Router {
    Router::new()
        .route("/signup", post(signup))
        .route("/login", post(login))
        .route("/refresh", post(refresh))
}

/// Create an account and return a token pair
#[utoipa::path(
    post,
    path = "/signup",
    tag = "users",
    request_body = SignUpRequest,
    responses(
        (status = 201, description = "User created", body = LoginResponse),
        (status = 409, description = "Email already registered", body = ErrorResponse),
        (status = 500, description = "Internal server error", body = ErrorResponse),
    )
)]
// span → every log line inside this request is tagged with the endpoint + email
// (skip_all so the password is never written to the logs)
#[tracing::instrument(name = "signup", skip_all, fields(email = %body.email))]
async fn signup(Json(body): Json<SignUpRequest>) -> Result<(StatusCode, Json<LoginResponse>), UserError> {
    let tokens = User::sign_up(db().await, &body).await?;
    tracing::info!("user signed up");
    Ok((StatusCode::CREATED, Json(tokens)))
}

/// Log in with email + password and return a token pair
#[utoipa::path(
    post,
    path = "/login",
    tag = "users",
    request_body = LoginRequest,
    responses(
        (status = 200, description = "Logged in", body = LoginResponse),
        (status = 401, description = "Invalid email or password", body = ErrorResponse),
        (status = 500, description = "Internal server error", body = ErrorResponse),
    )
)]
#[tracing::instrument(name = "login", skip_all, fields(email = %body.email))]
async fn login(Json(body): Json<LoginRequest>) -> Result<Json<LoginResponse>, UserError> {
    let tokens = User::login(db().await, &body).await?;
    tracing::info!("user logged in");
    Ok(Json(tokens))
}

/// Exchange a refresh token for a new token pair
#[utoipa::path(
    post,
    path = "/refresh",
    tag = "users",
    request_body = RefreshRequest,
    responses(
        (status = 200, description = "New token pair", body = LoginResponse),
        (status = 401, description = "Invalid or expired token", body = ErrorResponse),
        (status = 500, description = "Internal server error", body = ErrorResponse),
    )
)]
#[tracing::instrument(name = "refresh", skip_all)]
async fn refresh(Json(body): Json<RefreshRequest>) -> Result<Json<LoginResponse>, UserError> {
    let tokens = User::refresh(db().await, &body).await?;
    tracing::info!("token refreshed");
    Ok(Json(tokens))
}

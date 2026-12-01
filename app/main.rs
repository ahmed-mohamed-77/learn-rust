#![allow(dead_code, unused_imports)]
mod blueprints;
mod configs;


use axum::{Json, Router, http::StatusCode, routing::get};
use configs::settings;
use serde::Serialize;
use tower_http::trace::TraceLayer;
use tracing::info;
use utoipa::{OpenApi, ToSchema};
use utoipa_swagger_ui::SwaggerUi;

// Collects every documented endpoint and schema into one OpenAPI spec.
// Add new handlers to `paths(...)` and new structs to `schemas(...)`.
#[derive(OpenApi)]
#[openapi(
    info(title = "ETL API", version = "0.1.0"),
    paths(health),
    components(schemas(HealthResponse)),
    nest((path = "/users", api = blueprints::users::routes::UsersApi))
)]
struct ApiDoc;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let s = settings();

    // Logging setup (like logging.basicConfig). Level comes from RUST_LOG in .env;
    // tower_http=debug turns on the per-request access log.
    tracing_subscriber::fmt()
        .with_env_filter(format!("{},tower_http=debug", s.rust_log))
        .init();

    info!("Starting on {} (log level: {})", s.addr(), s.rust_log);

    let pool = configs::db::db_builder().await?;
    let (version,): (String,) = sqlx::query_as("SELECT version()")
        .fetch_one(&pool)
        .await?;
    info!("Connected to Postgres: {version}");

    let app = Router::new()
        .route("/", get(|| async { "Welcome to my rust app" }))
        .route("/health", get(health))
        .nest("/users", blueprints::users::routes::router())
        .merge(SwaggerUi::new("/docs").url("/openapi.json", ApiDoc::openapi()))
        .layer(TraceLayer::new_for_http()); // logs every request + response

    let listener = tokio::net::TcpListener::bind(s.addr()).await?;
    info!("Listening on http://localhost:{}", s.app_port);
    info!("Swagger UI:   http://localhost:{}/docs", s.app_port);
    axum::serve(listener, app).await?;
    Ok(())
}

#[derive(Serialize, ToSchema)]
struct HealthResponse {
    status: String,
}

/// Health check
#[utoipa::path(
    get,
    path = "/health",
    tag = "system",
    responses((status = 200, description = "Service is up", body = HealthResponse))
)]
async fn health() -> (StatusCode, Json<HealthResponse>) {
    (StatusCode::OK, Json(HealthResponse { status: "ok".into() }))
}

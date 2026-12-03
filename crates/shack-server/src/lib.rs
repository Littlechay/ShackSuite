//! Shack Server library.
//!
//! The router is built here, separately from `main`, so it can be tested without binding a socket.

pub mod db;

use axum::{Json, Router, routing::get};
use shackcore::{API_PREFIX, HealthResponse};
use sqlx::SqlitePool;
use utoipa::OpenApi;

/// State shared by all request handlers.
#[derive(Clone)]
pub struct AppState {
    /// Connection pool for the server's database.
    pub db: SqlitePool,
}

/// OpenAPI description of the server's API, served at `/api/v1/openapi.json`.
#[derive(OpenApi)]
#[openapi(
    paths(health),
    components(schemas(HealthResponse)),
    info(
        title = "Shack Suite API",
        description = "API of the Shack Server, which owns the database and hardware connections."
    )
)]
pub struct ApiDoc;

/// Reports that the server is up.
#[utoipa::path(
    get,
    path = "/api/v1/health",
    responses((status = 200, description = "The server is up", body = HealthResponse))
)]
async fn health() -> Json<HealthResponse> {
    Json(HealthResponse::ok(env!("CARGO_PKG_VERSION")))
}

async fn openapi() -> Json<utoipa::openapi::OpenApi> {
    Json(ApiDoc::openapi())
}

/// Builds the server's router.
pub fn app(state: AppState) -> Router {
    let api = Router::new()
        .route("/health", get(health))
        .route("/openapi.json", get(openapi));
    Router::new().nest(API_PREFIX, api).with_state(state)
}

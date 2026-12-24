pub mod auth;
pub mod config;
pub mod db;

use axum::{routing::get, Json, Router};
use discord_core::health::HealthResponse;

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_string(),
    })
}

pub fn app() -> Router {
    Router::new().route("/health", get(health))
}

pub mod auth;
pub mod config;
pub mod db;

use axum::{routing::get, Json, Router};
use config::Config;
use discord_core::health::HealthResponse;
use sqlx::PgPool;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub config: Config,
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_string(),
    })
}

pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/auth/register", axum::routing::post(auth::api::register))
        .route("/auth/login", axum::routing::post(auth::api::login))
        .route("/auth/refresh", axum::routing::post(auth::api::refresh))
        .route("/auth/logout", axum::routing::post(auth::api::logout))
        .route("/auth/me", get(auth::api::me))
        .route("/devices", axum::routing::post(auth::api::register_device))
        .with_state(state)
}

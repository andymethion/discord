pub mod auth;
pub mod config;
pub mod db;
pub mod servers;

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
        .route(
            "/auth/recovery-vault",
            axum::routing::put(auth::api::set_recovery_vault).get(auth::api::get_recovery_vault),
        )
        .route(
            "/devices",
            axum::routing::post(auth::api::register_device).get(auth::api::list_devices),
        )
        .route(
            "/devices/{id}/revoke",
            axum::routing::post(auth::api::revoke_device),
        )
        .with_state(state)
}

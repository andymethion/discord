use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use discord_server::{config::Config, AppState};
use sqlx::postgres::PgPoolOptions;
use std::collections::HashMap;
use tower::ServiceExt;

#[tokio::test]
async fn health_endpoint_returns_ok_status() {
    let config = Config::from_vars(HashMap::new()).unwrap();
    let pool = PgPoolOptions::new()
        .connect_lazy(&config.database_url)
        .unwrap();
    let app = discord_server::app(AppState {
        pool,
        config,
        scylla: None,
        events_tx: tokio::sync::broadcast::channel(64).0,
        valkey: None,
        s3: None,
    });

    let response = app
        .oneshot(
            Request::builder()
                .uri("/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);

    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    assert_eq!(bytes.as_ref(), br#"{"status":"ok"}"#);
}

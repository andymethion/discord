use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use discord_server::auth::devices::{create_device, list_devices, revoke_device};
use discord_server::auth::users::{register_user, NewUser};
use discord_server::config::Config;
use discord_server::db::{connect_pool, run_migrations};
use discord_server::AppState;
use serde_json::{json, Value};
use std::collections::HashMap;
use tower::ServiceExt;

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL pointing at a disposable Postgres database"]
async fn device_lifecycle_create_list_revoke() {
    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("DELETE FROM sessions")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM users")
        .execute(&pool)
        .await
        .unwrap();

    let user = register_user(
        &pool,
        NewUser {
            email: "erin@example.com".to_string(),
            username: "erin".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();

    let device = create_device(
        &pool,
        user.id,
        "Desktop",
        "signing-public-key",
        "encryption-public-key",
    )
    .await
    .unwrap();

    assert_eq!(device.user_id, user.id);
    assert!(!device.revoked);

    let listed = list_devices(&pool, user.id).await.unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, device.id);

    assert!(revoke_device(&pool, user.id, device.id).await.unwrap());

    let after = list_devices(&pool, user.id).await.unwrap();
    assert!(after[0].revoked);
}

async fn call(
    state: AppState,
    method: &str,
    uri: &str,
    token: Option<&str>,
    body: Value,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(token) = token {
        builder = builder.header("Authorization", format!("Bearer {token}"));
    }
    let response = discord_server::app(state)
        .oneshot(
            builder
                .header("Content-Type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap()
    };
    (status, value)
}

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL pointing at a disposable Postgres database"]
async fn list_and_revoke_devices_over_http() {
    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("DELETE FROM sessions")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM users")
        .execute(&pool)
        .await
        .unwrap();

    let state = AppState {
        pool,
        config: Config::from_vars(HashMap::new()).unwrap(),
        scylla: None,
        events_tx: tokio::sync::broadcast::channel(64).0,
        valkey: None,
        s3: None,
    };

    let (status, body) = call(
        state.clone(),
        "POST",
        "/auth/register",
        None,
        json!({"email":"gina@example.com","username":"gina","password":"super-secret-password"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let access = body["access_token"].as_str().unwrap().to_string();

    let (status, body) = call(
        state.clone(),
        "POST",
        "/devices",
        Some(&access),
        json!({"name":"Desktop","signing_public_key":"signing-key","encryption_public_key":"encryption-key"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let device_id = body["id"].as_str().unwrap().to_string();

    let (status, body) = call(state.clone(), "GET", "/devices", Some(&access), Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_array().unwrap().len(), 1);
    assert_eq!(body[0]["id"], device_id.as_str());

    let (status, _) = call(
        state.clone(),
        "POST",
        &format!("/devices/{device_id}/revoke"),
        Some(&access),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    // The session was linked to the revoked device, so it no longer works.
    let (status, _) = call(state.clone(), "GET", "/auth/me", Some(&access), Value::Null).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use discord_server::config::Config;
use discord_server::db::{connect_pool, run_migrations};
use discord_server::AppState;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;
use tower::ServiceExt;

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

async fn register(state: AppState, email: &str, username: &str) -> String {
    let (status, body) = call(
        state,
        "POST",
        "/auth/register",
        None,
        json!({"email": email, "username": username, "password": "super-secret-password"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    body["access_token"].as_str().unwrap().to_string()
}

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL and a reachable ScyllaDB development instance"]
async fn locked_channels_reject_member_sends() {
    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("DELETE FROM users")
        .execute(&pool)
        .await
        .unwrap();

    let scylla_hosts =
        std::env::var("TEST_SCYLLA_HOSTS").unwrap_or_else(|_| "127.0.0.1:9042".to_string());
    let scylla = discord_server::db::scylla::connect_session(&scylla_hosts)
        .await
        .unwrap();
    discord_server::db::scylla::run_scylla_schema(&scylla)
        .await
        .unwrap();

    let state = AppState {
        pool: pool.clone(),
        config: Config::from_vars(HashMap::new()).unwrap(),
        scylla: Some(Arc::new(scylla)),
        events_tx: tokio::sync::broadcast::channel(64).0,
        valkey: None,
        s3: None,
    };

    let owner_token = register(state.clone(), "zoe@example.com", "zoe").await;
    let guest_token = register(state.clone(), "yann@example.com", "yann").await;

    let (status, body) = call(
        state.clone(),
        "POST",
        "/servers",
        Some(&owner_token),
        json!({"name":"Lock club","encryption_mode":"unencrypted"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let server_id = body["id"].as_str().unwrap().to_string();

    let (status, body) = call(
        state.clone(),
        "POST",
        &format!("/servers/{server_id}/channels"),
        Some(&owner_token),
        json!({"name":"general"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let channel_id = body["id"].as_str().unwrap().to_string();

    let (status, body) = call(
        state.clone(),
        "POST",
        &format!("/servers/{server_id}/invites"),
        Some(&owner_token),
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let code = body["code"].as_str().unwrap().to_string();
    let (status, _) = call(
        state.clone(),
        "POST",
        "/servers/join",
        Some(&guest_token),
        json!({"code": code}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let messages_uri = format!("/servers/{server_id}/channels/{channel_id}/messages");
    let lock_uri = format!("/servers/{server_id}/channels/{channel_id}/lock");

    let (status, _) = call(
        state.clone(),
        "POST",
        &messages_uri,
        Some(&guest_token),
        json!({"body": "before lock"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    // Members cannot lock the channel.
    let (status, _) = call(
        state.clone(),
        "PATCH",
        &lock_uri,
        Some(&guest_token),
        json!({"locked": true}),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, body) = call(
        state.clone(),
        "PATCH",
        &lock_uri,
        Some(&owner_token),
        json!({"locked": true}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["locked"], true);

    // The channel list reports the lock.
    let (status, body) = call(
        state.clone(),
        "GET",
        &format!("/servers/{server_id}/channels"),
        Some(&owner_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let channels = body.as_array().unwrap();
    let general = channels
        .iter()
        .find(|channel| channel["id"] == channel_id.as_str())
        .expect("general channel listed");
    assert_eq!(general["locked"], true);

    // Members are rejected while locked; the owner bypasses.
    let (status, _) = call(
        state.clone(),
        "POST",
        &messages_uri,
        Some(&guest_token),
        json!({"body": "during lock"}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _) = call(
        state.clone(),
        "POST",
        &messages_uri,
        Some(&owner_token),
        json!({"body": "owner during lock"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    // Unlocking lets members post again.
    let (status, body) = call(
        state.clone(),
        "PATCH",
        &lock_uri,
        Some(&owner_token),
        json!({"locked": false}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["locked"], false);

    let (status, _) = call(
        state.clone(),
        "POST",
        &messages_uri,
        Some(&guest_token),
        json!({"body": "after unlock"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
}

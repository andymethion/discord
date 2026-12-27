use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use discord_server::config::Config;
use discord_server::db::{connect_pool, run_migrations};
use discord_server::AppState;
use serde_json::{json, Value};
use std::collections::HashMap;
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
#[ignore = "requires TEST_DATABASE_URL pointing at a disposable Postgres database"]
async fn saved_messages_round_trip() {
    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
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

    let owner_token = register(state.clone(), "tara@example.com", "tara").await;
    let guest_token = register(state.clone(), "uma@example.com", "uma").await;
    let outsider_token = register(state.clone(), "vera@example.com", "vera").await;

    let (status, body) = call(
        state.clone(),
        "POST",
        "/servers",
        Some(&owner_token),
        json!({"name":"Saved club","encryption_mode":"unencrypted"}),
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

    // The message id does not need a live store row for bookmarking; use a
    // fixed UUIDv7-shaped id and check access rules around it.
    let message_id = "0189d8a0-0000-7000-8000-000000000001";
    let save_body = json!({
        "kind": "channel",
        "context_id": channel_id,
        "message_id": message_id,
    });

    let (status, _) = call(
        state.clone(),
        "POST",
        "/saved-messages",
        Some(&outsider_token),
        save_body.clone(),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, body) = call(
        state.clone(),
        "POST",
        "/saved-messages",
        Some(&guest_token),
        save_body.clone(),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["kind"], "channel");
    assert_eq!(body["context_id"], channel_id.as_str());
    assert_eq!(body["message_id"], message_id);

    // Saving twice is idempotent.
    let (status, _) = call(
        state.clone(),
        "POST",
        "/saved-messages",
        Some(&guest_token),
        save_body.clone(),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, body) = call(
        state.clone(),
        "GET",
        "/saved-messages",
        Some(&guest_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let saved = body.as_array().unwrap();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0]["message_id"], message_id);

    let (status, _) = call(
        state.clone(),
        "POST",
        "/saved-messages",
        Some(&guest_token),
        json!({"kind": "carrier-pigeon", "context_id": channel_id, "message_id": message_id}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let delete_uri = format!("/saved-messages/channel/{channel_id}/{message_id}");
    let (status, _) = call(
        state.clone(),
        "DELETE",
        &delete_uri,
        Some(&guest_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, body) = call(
        state.clone(),
        "GET",
        "/saved-messages",
        Some(&guest_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_array().unwrap().len(), 0);

    // Deleting again is harmless.
    let (status, _) = call(
        state.clone(),
        "DELETE",
        &delete_uri,
        Some(&guest_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
}

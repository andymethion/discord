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

async fn register_with_id(state: AppState, email: &str, username: &str) -> (String, String) {
    let (status, body) = call(
        state,
        "POST",
        "/auth/register",
        None,
        json!({"email": email, "username": username, "password": "super-secret-password"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    (
        body["access_token"].as_str().unwrap().to_string(),
        body["user"]["id"].as_str().unwrap().to_string(),
    )
}

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL and a reachable ScyllaDB development instance"]
async fn threads_live_inside_channels() {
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

    let (owner_token, _) = register_with_id(state.clone(), "olga@example.com", "olga").await;
    let (member_token, member_id) =
        register_with_id(state.clone(), "pavel@example.com", "pavel").await;
    let (outsider_token, _) = register_with_id(state.clone(), "quinn@example.com", "quinn").await;

    let (status, body) = call(
        state.clone(),
        "POST",
        "/servers",
        Some(&owner_token),
        json!({"name":"Olga's community","encryption_mode":"unencrypted"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let server_id = body["id"].as_str().unwrap().to_string();

    sqlx::query("INSERT INTO server_members (server_id, user_id, role) VALUES ($1, $2, 'member')")
        .bind(uuid::Uuid::parse_str(&server_id).unwrap())
        .bind(uuid::Uuid::parse_str(&member_id).unwrap())
        .execute(&pool)
        .await
        .unwrap();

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
        &format!("/servers/{server_id}/channels/{channel_id}/messages"),
        Some(&owner_token),
        json!({"body": "root message"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let root_message_id = body["id"].as_str().unwrap().to_string();

    let threads_uri = format!("/servers/{server_id}/channels/{channel_id}/threads");

    // Outsiders cannot create threads.
    let (status, _) = call(
        state.clone(),
        "POST",
        &threads_uri,
        Some(&outsider_token),
        json!({"title":"Off-topic"}),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // A member creates a thread rooted at a message.
    let (status, body) = call(
        state.clone(),
        "POST",
        &threads_uri,
        Some(&member_token),
        json!({"title":"Off-topic","root_message_id":root_message_id}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let thread_id = body["id"].as_str().unwrap().to_string();
    assert_eq!(body["kind"], "thread");
    assert_eq!(body["parent_id"], channel_id.as_str());
    assert_eq!(body["thread_root_message_id"], root_message_id.as_str());

    let (status, body) = call(
        state.clone(),
        "GET",
        &threads_uri,
        Some(&owner_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_array().unwrap().len(), 1);
    assert_eq!(body[0]["id"], thread_id.as_str());

    // Threads do not appear in the regular channel list.
    let (status, body) = call(
        state.clone(),
        "GET",
        &format!("/servers/{server_id}/channels"),
        Some(&member_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_array().unwrap().len(), 1);
    assert_eq!(body[0]["id"], channel_id.as_str());

    // Messages can be exchanged inside the thread.
    let (status, body) = call(
        state.clone(),
        "POST",
        &format!("/servers/{server_id}/channels/{thread_id}/messages"),
        Some(&member_token),
        json!({"body": "in the thread"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, body) = call(
        state.clone(),
        "GET",
        &format!("/servers/{server_id}/channels/{thread_id}/messages"),
        Some(&owner_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_array().unwrap().len(), 1);
    assert_eq!(body[0]["body"], "in the thread");

    // Threads also work on encrypted servers: the thread is its own
    // channel row and exchanges encrypted messages like any other channel.
    let (status, body) = call(
        state.clone(),
        "POST",
        "/servers",
        Some(&owner_token),
        json!({"name":"Secret community","encryption_mode":"encrypted"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let encrypted_server_id = body["id"].as_str().unwrap().to_string();
    let (status, body) = call(
        state.clone(),
        "POST",
        &format!("/servers/{encrypted_server_id}/channels"),
        Some(&owner_token),
        json!({"name":"general"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let encrypted_channel_id = body["id"].as_str().unwrap().to_string();

    let (status, body) = call(
        state.clone(),
        "POST",
        &format!("/servers/{encrypted_server_id}/channels/{encrypted_channel_id}/threads"),
        Some(&owner_token),
        json!({"title":"Secret thread"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["kind"], "thread");
    assert_eq!(body["name"], "Secret thread");
    assert_eq!(body["parent_id"], encrypted_channel_id.as_str());
    let encrypted_thread_id = body["id"].as_str().unwrap().to_string();

    let (status, body) = call(
        state.clone(),
        "GET",
        &format!("/servers/{encrypted_server_id}/channels/{encrypted_channel_id}/threads"),
        Some(&owner_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let threads = body.as_array().unwrap();
    assert_eq!(threads.len(), 1);
    assert_eq!(threads[0]["id"], encrypted_thread_id.as_str());

    let thread_uri =
        format!("/servers/{encrypted_server_id}/channels/{encrypted_thread_id}/encrypted-messages");
    let (status, body) = call(
        state.clone(),
        "POST",
        &thread_uri,
        Some(&owner_token),
        json!({"ciphertext_b64":"Y2lwaGVyLXRleHQ="}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["channel_id"], encrypted_thread_id.as_str());

    let (status, body) = call(
        state.clone(),
        "GET",
        &thread_uri,
        Some(&owner_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let messages = body.as_array().unwrap();
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0]["ciphertext_b64"], "Y2lwaGVyLXRleHQ=");
}

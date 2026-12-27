use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use discord_server::config::Config;
use discord_server::db::{connect_pool, run_migrations};
use discord_server::search_index::{remove_indexed_message, search_messages};
use discord_server::AppState;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;
use tower::ServiceExt;
use uuid::Uuid;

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
async fn sent_messages_are_indexed_and_searchable() {
    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("DELETE FROM users")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM message_index")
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

    let (owner_token, owner_id) = register_with_id(state.clone(), "olga@example.com", "olga").await;

    let (status, body) = call(
        state.clone(),
        "POST",
        "/servers",
        Some(&owner_token),
        json!({"name":"Olga's community","encryption_mode":"unencrypted"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let server_id = Uuid::parse_str(body["id"].as_str().unwrap()).unwrap();

    let (status, body) = call(
        state.clone(),
        "POST",
        &format!("/servers/{server_id}/channels"),
        Some(&owner_token),
        json!({"name":"general"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let channel_id = Uuid::parse_str(body["id"].as_str().unwrap()).unwrap();

    let (status, body) = call(
        state.clone(),
        "POST",
        &format!("/servers/{server_id}/channels/{channel_id}/messages"),
        Some(&owner_token),
        json!({"body": "deploy the rust binary tonight"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let message_id = Uuid::parse_str(body["id"].as_str().unwrap()).unwrap();

    // The send path fed the index.
    let indexed_body: Option<String> =
        sqlx::query_scalar("SELECT body FROM message_index WHERE message_id = $1")
            .bind(message_id)
            .fetch_optional(&pool)
            .await
            .unwrap();
    assert_eq!(
        indexed_body.as_deref(),
        Some("deploy the rust binary tonight")
    );

    let hits = search_messages(&pool, server_id, "rust binary", 10)
        .await
        .unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].message_id, message_id);
    assert_eq!(hits[0].channel_id, channel_id);
    assert_eq!(hits[0].author_id, Uuid::parse_str(&owner_id).unwrap());
    assert_eq!(hits[0].channel_name, "general");
    assert_eq!(hits[0].author_display_name, "olga");

    // Editing re-indexes the body.
    let (status, _) = call(
        state.clone(),
        "PUT",
        &format!("/servers/{server_id}/channels/{channel_id}/messages/{message_id}"),
        Some(&owner_token),
        json!({"body": "deploy the go binary tonight"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    assert!(search_messages(&pool, server_id, "rust", 10)
        .await
        .unwrap()
        .is_empty());
    assert_eq!(
        search_messages(&pool, server_id, "go binary", 10)
            .await
            .unwrap()
            .len(),
        1
    );

    // Deleting removes the row from the index.
    let (status, _) = call(
        state.clone(),
        "DELETE",
        &format!("/servers/{server_id}/channels/{channel_id}/messages/{message_id}"),
        Some(&owner_token),
        Value::Null,
    )
    .await;
    assert!(status == StatusCode::NO_CONTENT || status == StatusCode::OK);

    let remaining: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM message_index WHERE message_id = $1")
            .bind(message_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(remaining, 0);

    // Manual removal is idempotent.
    remove_indexed_message(&pool, message_id).await.unwrap();
}

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL and a reachable ScyllaDB development instance"]
async fn backfill_restores_missing_index_rows() {
    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("DELETE FROM users")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM message_index")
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

    let (owner_token, _) = register_with_id(state.clone(), "paul@example.com", "paul").await;
    let (guest_token, _) = register_with_id(state.clone(), "quinn@example.com", "quinn").await;

    let (status, body) = call(
        state.clone(),
        "POST",
        "/servers",
        Some(&owner_token),
        json!({"name":"Backfill club","encryption_mode":"unencrypted"}),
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

    let (status, body) = call(
        state.clone(),
        "POST",
        &format!("/servers/{server_id}/channels/{channel_id}/messages"),
        Some(&owner_token),
        json!({"body": "backfill the purple elephant"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let message_id = body["id"].as_str().unwrap().to_string();

    // Simulate a message that predates the index.
    sqlx::query("DELETE FROM message_index WHERE message_id = $1")
        .bind(Uuid::parse_str(&message_id).unwrap())
        .execute(&pool)
        .await
        .unwrap();
    assert!(
        search_messages(&pool, Uuid::parse_str(&server_id).unwrap(), "elephant", 10)
            .await
            .unwrap()
            .is_empty()
    );

    let backfill_uri = format!("/servers/{server_id}/search/backfill");
    let (status, _) = call(
        state.clone(),
        "POST",
        &backfill_uri,
        Some(&guest_token),
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, body) = call(
        state.clone(),
        "POST",
        &backfill_uri,
        Some(&owner_token),
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["indexed"], 1);

    let hits = search_messages(&pool, Uuid::parse_str(&server_id).unwrap(), "elephant", 10)
        .await
        .unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].message_id.to_string(), message_id);

    // Re-running the backfill is idempotent.
    let (status, body) = call(
        state.clone(),
        "POST",
        &backfill_uri,
        Some(&owner_token),
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["indexed"], 1);
}

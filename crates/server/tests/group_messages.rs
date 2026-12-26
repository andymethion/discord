use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use discord_server::config::Config;
use discord_server::db::scylla::{connect_session, run_scylla_schema};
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

async fn register(state: AppState, email: &str, username: &str) -> (String, String) {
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
async fn participants_exchange_encrypted_group_messages() {
    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("DELETE FROM users")
        .execute(&pool)
        .await
        .unwrap();

    let scylla_hosts =
        std::env::var("TEST_SCYLLA_HOSTS").unwrap_or_else(|_| "127.0.0.1:9042".to_string());
    let scylla = connect_session(&scylla_hosts).await.unwrap();
    run_scylla_schema(&scylla).await.unwrap();

    let state = AppState {
        pool,
        config: Config::from_vars(HashMap::new()).unwrap(),
        scylla: Some(Arc::new(scylla)),
        events_tx: tokio::sync::broadcast::channel(64).0,
        valkey: None,
        s3: None,
    };

    let (alice_token, _alice_id) = register(state.clone(), "amy@example.com", "amy").await;
    let (bob_token, bob_id) = register(state.clone(), "ben@example.com", "ben").await;
    let (carol_token, _carol_id) = register(state.clone(), "carol@example.com", "carol").await;

    let (status, body) = call(
        state.clone(),
        "POST",
        "/groups",
        Some(&alice_token),
        json!({"name":"Weekend crew","member_ids":[bob_id]}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let group_id = body["id"].as_str().unwrap().to_string();

    let messages_uri = format!("/groups/{group_id}/messages");

    let (status, body) = call(
        state.clone(),
        "POST",
        &messages_uri,
        Some(&alice_token),
        json!({"ciphertext_b64":"Y2lwaGVyLXRleHQ="}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["ciphertext_b64"], "Y2lwaGVyLXRleHQ=");
    assert_eq!(body["conversation_id"], group_id.as_str());

    let (status, _) = call(
        state.clone(),
        "POST",
        &messages_uri,
        Some(&carol_token),
        json!({"ciphertext_b64":"b3V0c2lkZXI="}),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, body) = call(
        state.clone(),
        "GET",
        &messages_uri,
        Some(&bob_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let messages = body.as_array().unwrap();
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0]["ciphertext_b64"], "Y2lwaGVyLXRleHQ=");

    let (status, _) = call(
        state.clone(),
        "GET",
        &messages_uri,
        Some(&carol_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL and a reachable ScyllaDB development instance"]
async fn author_can_edit_and_delete_group_message() {
    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("DELETE FROM users")
        .execute(&pool)
        .await
        .unwrap();

    let scylla_hosts =
        std::env::var("TEST_SCYLLA_HOSTS").unwrap_or_else(|_| "127.0.0.1:9042".to_string());
    let scylla = connect_session(&scylla_hosts).await.unwrap();
    run_scylla_schema(&scylla).await.unwrap();

    let state = AppState {
        pool,
        config: Config::from_vars(HashMap::new()).unwrap(),
        scylla: Some(Arc::new(scylla)),
        events_tx: tokio::sync::broadcast::channel(64).0,
        valkey: None,
        s3: None,
    };

    let (alice_token, _alice_id) = register(state.clone(), "gwen@example.com", "gwen").await;
    let (bob_token, bob_id) = register(state.clone(), "hugo@example.com", "hugo").await;

    let (status, body) = call(
        state.clone(),
        "POST",
        "/groups",
        Some(&alice_token),
        json!({"name":"Edit crew","member_ids":[bob_id]}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let group_id = body["id"].as_str().unwrap().to_string();
    let messages_uri = format!("/groups/{group_id}/messages");

    let (status, body) = call(
        state.clone(),
        "POST",
        &messages_uri,
        Some(&alice_token),
        json!({"ciphertext_b64":"Y2lwaGVyLXRleHQ="}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let message_id = body["id"].as_str().unwrap().to_string();
    let message_uri = format!("{messages_uri}/{message_id}");

    let (status, _) = call(
        state.clone(),
        "PATCH",
        &message_uri,
        Some(&bob_token),
        json!({"ciphertext_b64":"ZWRpdGVkLXRleHQ="}),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = call(
        state.clone(),
        "DELETE",
        &message_uri,
        Some(&bob_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, body) = call(
        state.clone(),
        "PATCH",
        &message_uri,
        Some(&alice_token),
        json!({"ciphertext_b64":"ZWRpdGVkLXRleHQ="}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["ciphertext_b64"], "ZWRpdGVkLXRleHQ=");
    assert!(body["edited_at_ms"].is_number(), "edited timestamp");

    let (status, body) = call(
        state.clone(),
        "GET",
        &messages_uri,
        Some(&bob_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let messages = body.as_array().unwrap();
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0]["ciphertext_b64"], "ZWRpdGVkLXRleHQ=");
    assert!(messages[0]["edited_at_ms"].is_number());

    let (status, _) = call(
        state.clone(),
        "DELETE",
        &message_uri,
        Some(&alice_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, body) = call(
        state.clone(),
        "GET",
        &messages_uri,
        Some(&bob_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_array().unwrap().len(), 0);

    let (status, _) = call(
        state.clone(),
        "DELETE",
        &message_uri,
        Some(&alice_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

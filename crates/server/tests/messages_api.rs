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

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL and a reachable ScyllaDB development instance"]
async fn send_and_list_messages_over_http() {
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
        scylla: Some(std::sync::Arc::new(scylla)),
        events_tx: tokio::sync::broadcast::channel(64).0,
        valkey: None,
        s3: None,
    };

    let (status, body) = call(
        state.clone(),
        "POST",
        "/auth/register",
        None,
        json!({"email":"rachel@example.com","username":"rachel","password":"super-secret-password"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let owner_token = body["access_token"].as_str().unwrap().to_string();

    let (status, body) = call(
        state.clone(),
        "POST",
        "/auth/register",
        None,
        json!({"email":"sam@example.com","username":"sam","password":"super-secret-password"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let outsider_token = body["access_token"].as_str().unwrap().to_string();

    let (status, body) = call(
        state.clone(),
        "POST",
        "/servers",
        Some(&owner_token),
        json!({"name":"Rachel's community","encryption_mode":"unencrypted"}),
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

    let messages_uri = format!("/servers/{server_id}/channels/{channel_id}/messages");

    let (status, body) = call(
        state.clone(),
        "POST",
        &messages_uri,
        Some(&owner_token),
        json!({"body":"hello from the API"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["body"], "hello from the API");
    assert_eq!(body["channel_id"], channel_id.as_str());

    let (status, _) = call(
        state.clone(),
        "POST",
        &messages_uri,
        Some(&outsider_token),
        json!({"body":"I should not be here"}),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, body) = call(
        state.clone(),
        "GET",
        &messages_uri,
        Some(&owner_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let messages = body.as_array().unwrap();
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0]["body"], "hello from the API");
}

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL and a reachable ScyllaDB development instance"]
async fn pin_unpin_and_list_channel_pins_over_http() {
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
        scylla: Some(std::sync::Arc::new(scylla)),
        events_tx: tokio::sync::broadcast::channel(64).0,
        valkey: None,
        s3: None,
    };

    let register = |email: &'static str, username: &'static str| {
        let state = state.clone();
        async move {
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
    };
    let owner_token = register("ursula@example.com", "ursula").await;
    let guest_token = register("victor@example.com", "victor").await;

    let (status, body) = call(
        state.clone(),
        "POST",
        "/servers",
        Some(&owner_token),
        json!({"name":"Pin club","encryption_mode":"unencrypted"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let server_id = body["id"].as_str().unwrap().to_string();

    let (status, body) = call(
        state.clone(),
        "POST",
        &format!("/servers/{server_id}/invites"),
        Some(&owner_token),
        json!({"max_uses": 1}),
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
        json!({"body":"pin me please"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let message_id = body["id"].as_str().unwrap().to_string();

    let pins_uri = format!("/servers/{server_id}/channels/{channel_id}/pins");

    // A plain member cannot pin.
    let (status, _) = call(
        state.clone(),
        "POST",
        &pins_uri,
        Some(&guest_token),
        json!({"message_id": message_id, "kind": "text"}),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // The owner pins.
    let (status, body) = call(
        state.clone(),
        "POST",
        &pins_uri,
        Some(&owner_token),
        json!({"message_id": message_id, "kind": "text"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["message_id"], message_id.as_str());
    assert_eq!(body["kind"], "text");
    assert_eq!(body["body"], "pin me please");

    // Pinning again is idempotent-ish: still one entry.
    let (status, _) = call(
        state.clone(),
        "POST",
        &pins_uri,
        Some(&owner_token),
        json!({"message_id": message_id, "kind": "text"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, body) = call(
        state.clone(),
        "GET",
        &pins_uri,
        Some(&guest_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let pins = body.as_array().unwrap();
    assert_eq!(pins.len(), 1);
    assert_eq!(pins[0]["body"], "pin me please");

    // Pinning a message that does not exist 404s.
    let (status, _) = call(
        state.clone(),
        "POST",
        &pins_uri,
        Some(&owner_token),
        json!({"message_id": "00000000-0000-0000-0000-000000000123", "kind": "text"}),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // A plain member cannot unpin either.
    let pin_uri = format!("{pins_uri}/{message_id}");
    let (status, _) = call(
        state.clone(),
        "DELETE",
        &pin_uri,
        Some(&guest_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = call(
        state.clone(),
        "DELETE",
        &pin_uri,
        Some(&owner_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, body) = call(
        state.clone(),
        "GET",
        &pins_uri,
        Some(&owner_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_array().unwrap().len(), 0);

    let (status, _) = call(
        state.clone(),
        "DELETE",
        &pin_uri,
        Some(&owner_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

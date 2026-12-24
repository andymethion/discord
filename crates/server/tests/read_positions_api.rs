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
async fn unread_counters_track_read_positions() {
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

    let (owner_token, owner_id) = register_with_id(state.clone(), "olga@example.com", "olga").await;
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

    sqlx::query("INSERT INTO server_members (server_id, user_id, role) VALUES ($1, $2, 'member')")
        .bind(uuid::Uuid::parse_str(&server_id).unwrap())
        .bind(uuid::Uuid::parse_str(&member_id).unwrap())
        .execute(&pool)
        .await
        .unwrap();

    // Two messages from the owner.
    let mut latest_ms = 0i64;
    for text in ["first", "second"] {
        let (status, body) = call(
            state.clone(),
            "POST",
            &format!("/servers/{server_id}/channels/{channel_id}/messages"),
            Some(&owner_token),
            json!({"body": text}),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        latest_ms = body["created_at_ms"].as_i64().unwrap();
    }

    let unread_for = |body: &Value, kind: &str, id: &str| -> Option<i64> {
        body.as_array().unwrap().iter().find_map(|entry| {
            if entry["context_kind"] == kind && entry["context_id"] == id {
                entry["unread_count"].as_i64()
            } else {
                None
            }
        })
    };

    // The member has two unread messages.
    let (status, body) = call(
        state.clone(),
        "GET",
        "/unread-counters",
        Some(&member_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(unread_for(&body, "channel", &channel_id), Some(2));

    // An outsider cannot mark the channel read.
    let (status, _) = call(
        state.clone(),
        "POST",
        "/read-positions",
        Some(&outsider_token),
        json!({"context_kind":"channel","context_id":channel_id,"last_read_at_ms":latest_ms}),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Marking read up to the latest message clears the counter.
    let (status, body) = call(
        state.clone(),
        "POST",
        "/read-positions",
        Some(&member_token),
        json!({"context_kind":"channel","context_id":channel_id,"last_read_at_ms":latest_ms}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["last_read_at_ms"], latest_ms);

    let (status, body) = call(
        state.clone(),
        "GET",
        "/unread-counters",
        Some(&member_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(unread_for(&body, "channel", &channel_id), Some(0));

    let (status, body) = call(
        state.clone(),
        "GET",
        "/read-positions",
        Some(&member_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_array().unwrap().len(), 1);
    assert_eq!(body[0]["context_id"], channel_id.as_str());

    let _ = owner_id;
}

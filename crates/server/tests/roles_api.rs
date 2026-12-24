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

// Mirrors discord_core::servers permission bits.
const VIEW_CHANNELS: i64 = 1;
const SEND_MESSAGES: i64 = 2;

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL and a reachable ScyllaDB development instance"]
async fn roles_control_sending_and_channel_visibility() {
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

    let roles_uri = format!("/servers/{server_id}/roles");

    // Default roles exist from server creation.
    let (status, body) = call(
        state.clone(),
        "GET",
        &roles_uri,
        Some(&member_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let defaults: Vec<&str> = body
        .as_array()
        .unwrap()
        .iter()
        .map(|role| role["name"].as_str().unwrap())
        .collect();
    assert!(defaults.contains(&"Member"));
    assert!(defaults.contains(&"Admin"));

    // Members without MANAGE_ROLES cannot create roles.
    let (status, _) = call(
        state.clone(),
        "POST",
        &roles_uri,
        Some(&member_token),
        json!({"name":"Muted","permissions":VIEW_CHANNELS}),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // A view-only role.
    let (status, body) = call(
        state.clone(),
        "POST",
        &roles_uri,
        Some(&owner_token),
        json!({"name":"Muted","permissions":VIEW_CHANNELS}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let muted_role_id = body["id"].as_str().unwrap().to_string();

    let (status, _) = call(
        state.clone(),
        "POST",
        &format!("/servers/{server_id}/members/{member_id}/roles"),
        Some(&owner_token),
        json!({"role_id": muted_role_id}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    // Channels: one public, one private.
    let (status, body) = call(
        state.clone(),
        "POST",
        &format!("/servers/{server_id}/channels"),
        Some(&owner_token),
        json!({"name":"general"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let public_id = body["id"].as_str().unwrap().to_string();

    let (status, body) = call(
        state.clone(),
        "POST",
        &format!("/servers/{server_id}/channels"),
        Some(&owner_token),
        json!({"name":"staff-only","is_private":true}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let private_id = body["id"].as_str().unwrap().to_string();

    let public_messages_uri = format!("/servers/{server_id}/channels/{public_id}/messages");

    // The muted member can read but not send. Their only assigned role
    // grants VIEW_CHANNELS without SEND_MESSAGES, but the default Member
    // role would add SEND back — so sending must still fail only if the
    // assigned role replaces defaults. Here the expectation is that an
    // explicitly assigned role set is authoritative.
    let (status, _) = call(
        state.clone(),
        "POST",
        &public_messages_uri,
        Some(&owner_token),
        json!({"body": "hello"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, _) = call(
        state.clone(),
        "POST",
        &public_messages_uri,
        Some(&member_token),
        json!({"body": "can I talk?"}),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = call(
        state.clone(),
        "GET",
        &public_messages_uri,
        Some(&member_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // Grant the muted role visibility on the private channel.
    let channels_uri = format!("/servers/{server_id}/channels");
    let (status, body) = call(
        state.clone(),
        "GET",
        &channels_uri,
        Some(&member_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_array().unwrap().len(), 1);

    let (status, _) = call(
        state.clone(),
        "POST",
        &format!("{channels_uri}/{private_id}/roles"),
        Some(&owner_token),
        json!({"role_id": muted_role_id}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, body) = call(
        state.clone(),
        "GET",
        &channels_uri,
        Some(&member_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_array().unwrap().len(), 2);

    let _ = SEND_MESSAGES;
}

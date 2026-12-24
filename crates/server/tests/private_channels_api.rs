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
async fn private_channels_restrict_visibility_and_access() {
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
    assert_eq!(body["is_private"], false);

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
    assert_eq!(body["is_private"], true);

    let channels_uri = format!("/servers/{server_id}/channels");
    let private_messages_uri = format!("{channels_uri}/{private_id}/messages");

    // The member cannot see the private channel.
    let (status, body) = call(
        state.clone(),
        "GET",
        &channels_uri,
        Some(&member_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let visible: Vec<&str> = body
        .as_array()
        .unwrap()
        .iter()
        .map(|channel| channel["id"].as_str().unwrap())
        .collect();
    assert_eq!(visible, vec![public_id.as_str()]);

    // Nor post to it.
    let (status, _) = call(
        state.clone(),
        "POST",
        &private_messages_uri,
        Some(&member_token),
        json!({"body": "let me in"}),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Grant access.
    let (status, _) = call(
        state.clone(),
        "POST",
        &format!("{channels_uri}/{private_id}/members"),
        Some(&owner_token),
        json!({"user_id": member_id}),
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

    let (status, _) = call(
        state.clone(),
        "POST",
        &private_messages_uri,
        Some(&member_token),
        json!({"body": "thanks"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    // Revoke access again.
    let (status, _) = call(
        state.clone(),
        "DELETE",
        &format!("{channels_uri}/{private_id}/members/{member_id}"),
        Some(&owner_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _) = call(
        state.clone(),
        "POST",
        &private_messages_uri,
        Some(&member_token),
        json!({"body": "still here?"}),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // The owner still sees everything.
    let (status, body) = call(
        state.clone(),
        "GET",
        &channels_uri,
        Some(&owner_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_array().unwrap().len(), 2);
}

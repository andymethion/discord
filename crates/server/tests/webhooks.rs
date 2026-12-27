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
async fn webhooks_post_as_themselves() {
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

    let owner_token = register(state.clone(), "olga-webhook@example.com", "olga").await;
    let guest_token = register(state.clone(), "pavel@example.com", "pavel").await;

    let (status, body) = call(
        state.clone(),
        "POST",
        "/servers",
        Some(&owner_token),
        json!({"name":"Hook club","encryption_mode":"unencrypted"}),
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
    let webhooks_uri = format!("/servers/{server_id}/channels/{channel_id}/webhooks");

    // Plain guests cannot manage webhooks.
    let (status, _) = call(
        state.clone(),
        "POST",
        &webhooks_uri,
        Some(&guest_token),
        json!({"name":"CI bot"}),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, body) = call(
        state.clone(),
        "POST",
        &webhooks_uri,
        Some(&owner_token),
        json!({"name":"CI bot"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let webhook_id = body["id"].as_str().unwrap().to_string();
    let token = body["token"].as_str().unwrap().to_string();
    assert_eq!(token.len(), 64);
    assert_eq!(body["name"], "CI bot");

    // The list never exposes tokens.
    let (status, body) = call(
        state.clone(),
        "GET",
        &webhooks_uri,
        Some(&owner_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let hooks = body.as_array().unwrap();
    assert_eq!(hooks.len(), 1);
    assert!(hooks[0].get("token").is_none());

    let execute_uri = format!("/webhooks/{webhook_id}/execute");
    let (status, _) = call(
        state.clone(),
        "POST",
        &execute_uri,
        None,
        json!({"content": "wrong token", "token": "deadbeef"}),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = call(
        state.clone(),
        "POST",
        &execute_uri,
        None,
        json!({"content": "deploy finished", "token": token}),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, body) = call(
        state.clone(),
        "GET",
        &format!("/servers/{server_id}/channels/{channel_id}/messages"),
        Some(&owner_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let messages = body.as_array().unwrap();
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0]["body"], "deploy finished");
    assert_eq!(messages[0]["webhook_name"], "CI bot");

    // Deleting the webhook disables execution.
    let (status, _) = call(
        state.clone(),
        "DELETE",
        &format!("{webhooks_uri}/{webhook_id}"),
        Some(&owner_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _) = call(
        state.clone(),
        "POST",
        &execute_uri,
        None,
        json!({"content": "after delete", "token": token}),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Webhooks are refused on encrypted servers (they would leak plaintext).
    let (status, body) = call(
        state.clone(),
        "POST",
        "/servers",
        Some(&owner_token),
        json!({"name":"Secret hooks","encryption_mode":"encrypted"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let secret_server_id = body["id"].as_str().unwrap().to_string();
    let (status, body) = call(
        state.clone(),
        "POST",
        &format!("/servers/{secret_server_id}/channels"),
        Some(&owner_token),
        json!({"name":"general"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let secret_channel_id = body["id"].as_str().unwrap().to_string();
    let (status, _) = call(
        state.clone(),
        "POST",
        &format!("/servers/{secret_server_id}/channels/{secret_channel_id}/webhooks"),
        Some(&owner_token),
        json!({"name":"CI bot"}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

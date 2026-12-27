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
#[ignore = "requires TEST_DATABASE_URL pointing at a disposable Postgres database"]
async fn direct_conversation_welcome_round_trip() {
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

    let (alice_token, alice_id) = register(state.clone(), "amy@example.com", "amy").await;
    let (bob_token, bob_id) = register(state.clone(), "ben@example.com", "ben").await;

    let (status, body) = call(
        state.clone(),
        "POST",
        "/devices",
        Some(&bob_token),
        json!({"name":"Desktop","signing_public_key":"signing","encryption_public_key":"encryption"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let bob_device_id = body["id"].as_str().unwrap().to_string();

    let (status, _) = call(
        state.clone(),
        "POST",
        &format!("/devices/{bob_device_id}/key-packages"),
        Some(&bob_token),
        json!({"key_package_b64":"a2V5LXBhY2thZ2U=","hash_ref_b64":"aGFzaC1yZWY="}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, body) = call(
        state.clone(),
        "POST",
        "/conversations/direct",
        Some(&alice_token),
        json!({"peer_user_id": bob_id, "peer_device_id": bob_device_id}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let conversation_id = body["conversation_id"].as_str().unwrap().to_string();
    assert_eq!(body["key_package_b64"], "a2V5LXBhY2thZ2U=");

    let (status, _) = call(
        state.clone(),
        "POST",
        &format!("/conversations/direct/{conversation_id}/welcome"),
        Some(&alice_token),
        json!({"recipient_user_id": bob_id, "welcome_b64":"d2VsY29tZQ==", "commit_b64":"Y29tbWl0"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, body) = call(
        state.clone(),
        "GET",
        "/conversations/direct/pending-welcomes",
        Some(&bob_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let welcomes = body.as_array().unwrap();
    assert_eq!(welcomes.len(), 1);
    assert_eq!(welcomes[0]["welcome_b64"], "d2VsY29tZQ==");
    let welcome_id = welcomes[0]["id"].as_str().unwrap().to_string();

    let (status, _) = call(
        state.clone(),
        "POST",
        &format!("/conversations/direct/welcomes/{welcome_id}/consumed"),
        Some(&bob_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, body) = call(
        state.clone(),
        "GET",
        "/conversations/direct/pending-welcomes",
        Some(&bob_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_array().unwrap().len(), 0);

    let (status, body) = call(
        state.clone(),
        "GET",
        "/users/search?q=ben",
        Some(&alice_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let found = body.as_array().unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["username"], "ben");
    let ben_id = found[0]["id"].as_str().unwrap().to_string();
    assert_eq!(ben_id, bob_id);

    let (status, body) = call(
        state.clone(),
        "GET",
        &format!("/users/{bob_id}/devices"),
        Some(&alice_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_array().unwrap().len(), 1);
    assert_eq!(body[0]["id"], bob_device_id.as_str());

    let (status, body) = call(
        state.clone(),
        "GET",
        "/conversations/direct",
        Some(&alice_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let conversations = body.as_array().unwrap();
    assert_eq!(conversations.len(), 1);
    assert_eq!(
        conversations[0]["conversation_id"],
        conversation_id.as_str()
    );
    assert_eq!(conversations[0]["peer_username"], "ben");

    let (status, body) = call(
        state.clone(),
        "POST",
        &format!("/conversations/direct/{conversation_id}/commits"),
        Some(&alice_token),
        json!({"commit_b64":"Y29tbWl0LWJ5dGVz"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["commit_b64"], "Y29tbWl0LWJ5dGVz");

    let (status, body) = call(
        state.clone(),
        "GET",
        &format!("/conversations/direct/{conversation_id}/commits"),
        Some(&bob_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_array().unwrap().len(), 1);
    assert_eq!(body[0]["commit_b64"], "Y29tbWl0LWJ5dGVz");

    // Closing a conversation hides it for that user only.
    let (mallory_token, _) = register(state.clone(), "mallory@example.com", "mallory").await;
    let close_uri = format!("/conversations/direct/{conversation_id}/close");

    let (status, _) = call(
        state.clone(),
        "POST",
        &close_uri,
        Some(&mallory_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = call(
        state.clone(),
        "POST",
        &close_uri,
        Some(&alice_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, body) = call(
        state.clone(),
        "GET",
        "/conversations/direct",
        Some(&alice_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_array().unwrap().len(), 0);

    let (status, body) = call(
        state.clone(),
        "GET",
        "/conversations/direct",
        Some(&bob_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_array().unwrap().len(), 1);

    // Closing again is harmless.
    let (status, _) = call(
        state.clone(),
        "POST",
        &close_uri,
        Some(&alice_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let _ = alice_id;
}

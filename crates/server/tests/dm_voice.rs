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
async fn dm_and_group_call_tokens_require_participation() {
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

    let alice_token = register(state.clone(), "amy@example.com", "amy").await;
    let bob_token = register(state.clone(), "ben@example.com", "ben").await;
    let carol_token = register(state.clone(), "carol@example.com", "carol").await;
    let (bob_id, bob_device_id) = {
        let (status, me) = call(
            state.clone(),
            "GET",
            "/auth/me",
            Some(&bob_token),
            Value::Null,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let bob_id = me["id"].as_str().unwrap().to_string();
        let (status, body) = call(
            state.clone(),
            "POST",
            "/devices",
            Some(&bob_token),
            json!({"name":"Desktop","signing_public_key":"signing","encryption_public_key":"encryption"}),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        (bob_id, body["id"].as_str().unwrap().to_string())
    };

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

    let dm_token_uri = format!("/conversations/direct/{conversation_id}/voice/token");
    let (status, _) = call(
        state.clone(),
        "POST",
        &dm_token_uri,
        Some(&carol_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, body) = call(
        state.clone(),
        "POST",
        &dm_token_uri,
        Some(&alice_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["room_name"], format!("dm-{conversation_id}"));
    assert_eq!(body["token"].as_str().unwrap().split('.').count(), 3);
    assert!(!body["livekit_url"].as_str().unwrap().is_empty());

    let (status, body) = call(
        state.clone(),
        "POST",
        "/groups",
        Some(&alice_token),
        json!({"name":"Call crew","member_ids":[bob_id]}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let group_id = body["id"].as_str().unwrap().to_string();

    let group_token_uri = format!("/groups/{group_id}/voice/token");
    let (status, _) = call(
        state.clone(),
        "POST",
        &group_token_uri,
        Some(&carol_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, body) = call(
        state.clone(),
        "POST",
        &group_token_uri,
        Some(&bob_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["room_name"], format!("group-{group_id}"));
}

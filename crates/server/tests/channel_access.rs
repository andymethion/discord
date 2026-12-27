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
#[ignore = "requires TEST_DATABASE_URL pointing at a disposable Postgres database"]
async fn accessible_members_reflect_private_channel_grants() {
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

    let owner_token = register(state.clone(), "nina@example.com", "nina").await;
    let guest_token = register(state.clone(), "olaf@example.com", "olaf").await;
    let member_token = register(state.clone(), "pia@example.com", "pia").await;

    let (status, body) = call(
        state.clone(),
        "POST",
        "/servers",
        Some(&owner_token),
        json!({"name":"Private club","encryption_mode":"unencrypted"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let server_id = body["id"].as_str().unwrap().to_string();

    let (status, body) = call(
        state.clone(),
        "POST",
        &format!("/servers/{server_id}/channels"),
        Some(&owner_token),
        json!({"name":"vault","is_private":true}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let channel_id = body["id"].as_str().unwrap().to_string();
    let owner_id = body["id"].clone();
    let _ = owner_id;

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
    let mut member_id = String::new();
    for (token, slot) in [
        (&guest_token, &mut String::new()),
        (&member_token, &mut member_id),
    ] {
        let (status, body) = call(
            state.clone(),
            "POST",
            "/servers/join",
            Some(token),
            json!({"code": code}),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        *slot = body["user_id"].as_str().unwrap_or_default().to_string();
        if slot.is_empty() {
            // The join response may not echo the user id; fall back to the
            // members list below.
        }
    }

    // Resolve member ids from the server member list.
    let (status, body) = call(
        state.clone(),
        "GET",
        &format!("/servers/{server_id}/members"),
        Some(&owner_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let members = body.as_array().unwrap();
    let id_of = |username: &str| {
        members.iter().find(|m| m["username"] == username).unwrap()["user_id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let owner_user_id = id_of("nina");
    let guest_user_id = id_of("olaf");
    let member_user_id = id_of("pia");
    let _ = (member_id, guest_user_id.clone());

    // Grant Pia explicit access to the private channel.
    let (status, _) = call(
        state.clone(),
        "POST",
        &format!("/servers/{server_id}/channels/{channel_id}/members"),
        Some(&owner_token),
        json!({"user_id": member_user_id}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let accessible_uri = format!("/servers/{server_id}/channels/{channel_id}/accessible-members");

    // Olaf has no access to the private channel.
    let (status, _) = call(
        state.clone(),
        "GET",
        &accessible_uri,
        Some(&guest_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // The owner sees exactly Nina + Pia.
    let (status, body) = call(
        state.clone(),
        "GET",
        &accessible_uri,
        Some(&owner_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let accessible: Vec<&str> = body
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["user_id"].as_str().unwrap())
        .collect();
    assert!(accessible.contains(&owner_user_id.as_str()));
    assert!(accessible.contains(&member_user_id.as_str()));
    assert!(!accessible.contains(&guest_user_id.as_str()));
    assert_eq!(accessible.len(), 2);

    // Pia can list too.
    let (status, _) = call(
        state.clone(),
        "GET",
        &accessible_uri,
        Some(&member_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}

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
async fn banned_members_cannot_rejoin() {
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

    let owner_token = register(state.clone(), "owner-ban@example.com", "owner").await;
    let guest_token = register(state.clone(), "gwen-ban@example.com", "gwen").await;

    let (status, body) = call(
        state.clone(),
        "POST",
        "/servers",
        Some(&owner_token),
        json!({"name":"Ban club","encryption_mode":"unencrypted"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let server_id = body["id"].as_str().unwrap().to_string();

    async fn make_invite(state: AppState, server_id: &str, owner_token: &str) -> String {
        let (status, body) = call(
            state,
            "POST",
            &format!("/servers/{server_id}/invites"),
            Some(owner_token),
            json!({}),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        body["code"].as_str().unwrap().to_string()
    }

    let code = make_invite(state.clone(), &server_id, &owner_token).await;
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
        "GET",
        &format!("/servers/{server_id}/members"),
        Some(&owner_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let guest_id = body
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["username"] == "gwen")
        .unwrap()["user_id"]
        .as_str()
        .unwrap()
        .to_string();

    let ban_uri = format!("/servers/{server_id}/members/{guest_id}/ban");

    // Plain members cannot ban.
    let (status, _) = call(
        state.clone(),
        "POST",
        &ban_uri,
        Some(&guest_token),
        json!({"reason": "spam"}),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = call(
        state.clone(),
        "POST",
        &ban_uri,
        Some(&owner_token),
        json!({"reason": "spam"}),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    // The banned user loses membership access...
    let (status, _) = call(
        state.clone(),
        "GET",
        &format!("/servers/{server_id}/members"),
        Some(&guest_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // ...and cannot rejoin with a fresh invite.
    let code = make_invite(state.clone(), &server_id, &owner_token).await;
    let (status, _) = call(
        state.clone(),
        "POST",
        "/servers/join",
        Some(&guest_token),
        json!({"code": code}),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // The ban list shows the entry with its reason.
    let (status, body) = call(
        state.clone(),
        "GET",
        &format!("/servers/{server_id}/bans"),
        Some(&owner_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let bans = body.as_array().unwrap();
    assert_eq!(bans.len(), 1);
    assert_eq!(bans[0]["user_id"], guest_id.as_str());
    assert_eq!(bans[0]["reason"], "spam");

    // Unbanning lets them back in.
    let (status, _) = call(
        state.clone(),
        "DELETE",
        &format!("/servers/{server_id}/bans/{guest_id}"),
        Some(&owner_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let code = make_invite(state.clone(), &server_id, &owner_token).await;
    let (status, _) = call(
        state.clone(),
        "POST",
        "/servers/join",
        Some(&guest_token),
        json!({"code": code}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}

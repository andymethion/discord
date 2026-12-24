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
#[ignore = "requires TEST_DATABASE_URL pointing at a disposable Postgres database"]
async fn categories_group_channels() {
    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("DELETE FROM users")
        .execute(&pool)
        .await
        .unwrap();

    let state = AppState {
        pool: pool.clone(),
        config: Config::from_vars(HashMap::new()).unwrap(),
        scylla: None,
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
    let channel_id = body["id"].as_str().unwrap().to_string();
    assert!(body["category_id"].is_null());

    let categories_uri = format!("/servers/{server_id}/categories");

    // Plain members cannot create categories.
    let (status, _) = call(
        state.clone(),
        "POST",
        &categories_uri,
        Some(&member_token),
        json!({"name":"Text channels"}),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, body) = call(
        state.clone(),
        "POST",
        &categories_uri,
        Some(&owner_token),
        json!({"name":"Text channels"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let category_id = body["id"].as_str().unwrap().to_string();
    assert_eq!(body["name"], "Text channels");

    // Assign the channel to the category.
    let (status, body) = call(
        state.clone(),
        "POST",
        &format!("/servers/{server_id}/channels/{channel_id}/category"),
        Some(&owner_token),
        json!({"category_id": category_id}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["category_id"], category_id.as_str());

    let (status, body) = call(
        state.clone(),
        "GET",
        &categories_uri,
        Some(&member_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_array().unwrap().len(), 1);
    assert_eq!(body[0]["id"], category_id.as_str());

    // Rename + reposition.
    let (status, body) = call(
        state.clone(),
        "PATCH",
        &format!("{categories_uri}/{category_id}"),
        Some(&owner_token),
        json!({"name":"Chat","position":5}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["name"], "Chat");
    assert_eq!(body["position"], 5);

    // Deleting the category unassigns its channels but keeps them.
    let (status, _) = call(
        state.clone(),
        "DELETE",
        &format!("{categories_uri}/{category_id}"),
        Some(&owner_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, body) = call(
        state.clone(),
        "GET",
        &format!("/servers/{server_id}/channels"),
        Some(&owner_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_array().unwrap().len(), 1);
    assert!(body[0]["category_id"].is_null());
}

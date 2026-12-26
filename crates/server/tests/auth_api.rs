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

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL pointing at a disposable Postgres database"]
async fn register_login_me_refresh_and_logout_over_http() {
    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("DELETE FROM sessions")
        .execute(&pool)
        .await
        .unwrap();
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

    let (status, body) = call(
        state.clone(),
        "POST",
        "/auth/register",
        None,
        json!({"email":"dave@example.com","username":"dave","password":"super-secret-password"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["user"]["username"], "dave");
    let access = body["access_token"].as_str().unwrap().to_string();
    let refresh = body["refresh_token"].as_str().unwrap().to_string();

    let (status, _) = call(
        state.clone(),
        "POST",
        "/auth/register",
        None,
        json!({"email":"dave@example.com","username":"dave2","password":"super-secret-password"}),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (status, _) = call(
        state.clone(),
        "POST",
        "/auth/login",
        None,
        json!({"email":"dave@example.com","password":"wrong-password"}),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, body) = call(state.clone(), "GET", "/auth/me", Some(&access), Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["email"], "dave@example.com");

    let (status, _) = call(state.clone(), "GET", "/auth/me", None, Value::Null).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, body) = call(
        state.clone(),
        "POST",
        "/auth/refresh",
        None,
        json!({"refresh_token": refresh}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let rotated = body["refresh_token"].as_str().unwrap().to_string();

    let (status, _) = call(
        state.clone(),
        "POST",
        "/auth/logout",
        None,
        json!({"refresh_token": rotated}),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
}

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL pointing at a disposable Postgres database"]
async fn recovery_vault_round_trips_over_http() {
    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("DELETE FROM sessions")
        .execute(&pool)
        .await
        .unwrap();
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

    let (status, body) = call(
        state.clone(),
        "POST",
        "/auth/register",
        None,
        json!({"email":"frank@example.com","username":"frank","password":"super-secret-password"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let access = body["access_token"].as_str().unwrap().to_string();

    let (status, body) = call(
        state.clone(),
        "GET",
        "/auth/recovery-vault",
        Some(&access),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["ciphertext"].is_null());

    let (status, _) = call(
        state.clone(),
        "PUT",
        "/auth/recovery-vault",
        Some(&access),
        json!({"ciphertext":"encrypted-vault-bytes"}),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, body) = call(
        state.clone(),
        "GET",
        "/auth/recovery-vault",
        Some(&access),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["ciphertext"], "encrypted-vault-bytes");
}

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL pointing at a disposable Postgres database"]
async fn update_display_name_over_http() {
    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("DELETE FROM sessions")
        .execute(&pool)
        .await
        .unwrap();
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

    let (status, body) = call(
        state.clone(),
        "POST",
        "/auth/register",
        None,
        json!({"email":"erin@example.com","username":"erin","password":"super-secret-password"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let access = body["access_token"].as_str().unwrap().to_string();

    let (status, _) = call(
        state.clone(),
        "PATCH",
        "/auth/me",
        None,
        json!({"display_name": "Nope"}),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, body) = call(
        state.clone(),
        "PATCH",
        "/auth/me",
        Some(&access),
        json!({"display_name": "  Erin M.  "}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["display_name"], "Erin M.");

    let (status, _) = call(
        state.clone(),
        "PATCH",
        "/auth/me",
        Some(&access),
        json!({"display_name": "   "}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, body) = call(state.clone(), "GET", "/auth/me", Some(&access), Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["display_name"], "Erin M.");
}

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL pointing at a disposable Postgres database"]
async fn update_status_text_over_http() {
    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("DELETE FROM sessions")
        .execute(&pool)
        .await
        .unwrap();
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

    let (status, body) = call(
        state.clone(),
        "POST",
        "/auth/register",
        None,
        json!({"email":"sofia@example.com","username":"sofia","password":"super-secret-password"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let access = body["access_token"].as_str().unwrap().to_string();

    let (status, _) = call(
        state.clone(),
        "PATCH",
        "/auth/me/status",
        None,
        json!({"status_text": "Busy"}),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, body) = call(
        state.clone(),
        "PATCH",
        "/auth/me/status",
        Some(&access),
        json!({"status_text": "  Busy atm  "}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status_text"], "Busy atm");

    let (status, _) = call(
        state.clone(),
        "PATCH",
        "/auth/me/status",
        Some(&access),
        json!({"status_text": "x".repeat(101)}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, body) = call(
        state.clone(),
        "PATCH",
        "/auth/me/status",
        Some(&access),
        json!({"status_text": ""}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status_text"], "");
}

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL pointing at a disposable Postgres database"]
async fn block_unblock_and_list_blocked_users() {
    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("DELETE FROM sessions")
        .execute(&pool)
        .await
        .unwrap();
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
            (
                body["access_token"].as_str().unwrap().to_string(),
                body["user"]["id"].as_str().unwrap().to_string(),
            )
        }
    };
    let (alice_token, alice_id) = register("nadia2@example.com", "nadia2").await;
    let (_bob_token, bob_id) = register("boris@example.com", "boris").await;

    // Blocking yourself is rejected.
    let (status, _) = call(
        state.clone(),
        "POST",
        &format!("/users/{alice_id}/block"),
        Some(&alice_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, body) = call(
        state.clone(),
        "POST",
        &format!("/users/{bob_id}/block"),
        Some(&alice_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["id"], bob_id.as_str());

    // Idempotent.
    let (status, _) = call(
        state.clone(),
        "POST",
        &format!("/users/{bob_id}/block"),
        Some(&alice_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, body) = call(
        state.clone(),
        "GET",
        "/users/blocked",
        Some(&alice_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let blocked = body.as_array().unwrap();
    assert_eq!(blocked.len(), 1);
    assert_eq!(blocked[0]["id"], bob_id.as_str());

    let (status, _) = call(
        state.clone(),
        "DELETE",
        &format!("/users/{bob_id}/block"),
        Some(&alice_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, body) = call(
        state.clone(),
        "GET",
        "/users/blocked",
        Some(&alice_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_array().unwrap().len(), 0);

    let (status, _) = call(
        state.clone(),
        "DELETE",
        &format!("/users/{bob_id}/block"),
        Some(&alice_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

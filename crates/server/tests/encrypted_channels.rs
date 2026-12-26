use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use discord_server::auth::users::{register_user, NewUser};
use discord_server::config::Config;
use discord_server::db::{connect_pool, run_migrations};
use discord_server::servers::{create_channel, create_server, EncryptionMode};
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
async fn encrypted_channel_welcome_delivery_and_unencrypted_rejection() {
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

    let owner = register_user(
        &pool,
        NewUser {
            email: "olga@example.com".to_string(),
            username: "olga".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();
    let member = register_user(
        &pool,
        NewUser {
            email: "pavel@example.com".to_string(),
            username: "pavel".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();

    let (status, body) = call(
        state.clone(),
        "POST",
        "/auth/login",
        None,
        json!({"email":"olga@example.com","password":"super-secret-password"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let owner_token = body["access_token"].as_str().unwrap().to_string();
    let (status, body) = call(
        state.clone(),
        "POST",
        "/auth/login",
        None,
        json!({"email":"pavel@example.com","password":"super-secret-password"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let member_token = body["access_token"].as_str().unwrap().to_string();

    let encrypted_server = create_server(
        &pool,
        owner.id,
        "Encrypted community",
        EncryptionMode::Encrypted,
    )
    .await
    .unwrap();
    sqlx::query("INSERT INTO server_members (server_id, user_id, role) VALUES ($1, $2, 'member')")
        .bind(encrypted_server.id)
        .bind(member.id)
        .execute(&pool)
        .await
        .unwrap();
    let channel = create_channel(&pool, encrypted_server.id, owner.id, "general")
        .await
        .unwrap();

    let welcomes_uri = format!(
        "/servers/{}/channels/{}/welcomes",
        encrypted_server.id, channel.id
    );

    let (status, body) = call(
        state.clone(),
        "POST",
        &welcomes_uri,
        Some(&owner_token),
        json!({"recipient_user_id": member.id, "welcome_b64":"d2VsY29tZQ==", "commit_b64":"Y29tbWl0"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let welcome_id = body["id"].as_str().unwrap().to_string();

    let (status, body) = call(
        state.clone(),
        "GET",
        "/channel-welcomes/pending",
        Some(&member_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let pending = body.as_array().unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0]["welcome_b64"], "d2VsY29tZQ==");

    let (status, _) = call(
        state.clone(),
        "POST",
        &format!("/channel-welcomes/{welcome_id}/consumed"),
        Some(&member_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    // The same flow is rejected for a channel of an unencrypted server.
    let plain_server = create_server(
        &pool,
        owner.id,
        "Plain community",
        EncryptionMode::Unencrypted,
    )
    .await
    .unwrap();
    sqlx::query("INSERT INTO server_members (server_id, user_id, role) VALUES ($1, $2, 'member')")
        .bind(plain_server.id)
        .bind(member.id)
        .execute(&pool)
        .await
        .unwrap();
    let plain_channel = create_channel(&pool, plain_server.id, owner.id, "general")
        .await
        .unwrap();

    let (status, _) = call(
        state.clone(),
        "POST",
        &format!(
            "/servers/{}/channels/{}/welcomes",
            plain_server.id, plain_channel.id
        ),
        Some(&owner_token),
        json!({"recipient_user_id": member.id, "welcome_b64":"d2VsY29tZQ==", "commit_b64":"Y29tbWl0"}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL pointing at a disposable Postgres database"]
async fn owner_can_remove_a_server_member_but_not_the_creator() {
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

    let owner = register_user(
        &pool,
        NewUser {
            email: "olga@example.com".to_string(),
            username: "olga".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();
    let member = register_user(
        &pool,
        NewUser {
            email: "pavel@example.com".to_string(),
            username: "pavel".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();

    let (status, body) = call(
        state.clone(),
        "POST",
        "/auth/login",
        None,
        json!({"email":"olga@example.com","password":"super-secret-password"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let owner_token = body["access_token"].as_str().unwrap().to_string();

    let server = create_server(
        &pool,
        owner.id,
        "Olga's community",
        EncryptionMode::Encrypted,
    )
    .await
    .unwrap();
    sqlx::query("INSERT INTO server_members (server_id, user_id, role) VALUES ($1, $2, 'member')")
        .bind(server.id)
        .bind(member.id)
        .execute(&pool)
        .await
        .unwrap();

    let (status, _) = call(
        state.clone(),
        "DELETE",
        &format!("/servers/{}/members/{}", server.id, owner.id),
        Some(&owner_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = call(
        state.clone(),
        "DELETE",
        &format!("/servers/{}/members/{}", server.id, member.id),
        Some(&owner_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let remaining: Vec<String> = sqlx::query_scalar(
        "SELECT username FROM server_members m JOIN users u ON u.id = m.user_id WHERE m.server_id = $1 ORDER BY username",
    )
    .bind(server.id)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(remaining, vec!["olga".to_string()]);
}

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL and a reachable ScyllaDB development instance"]
async fn encrypted_channel_messages_exchange_and_reject_outsiders() {
    use discord_server::db::scylla::{connect_session, run_scylla_schema};
    use std::sync::Arc;

    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("DELETE FROM users")
        .execute(&pool)
        .await
        .unwrap();

    let scylla_hosts =
        std::env::var("TEST_SCYLLA_HOSTS").unwrap_or_else(|_| "127.0.0.1:9042".to_string());
    let scylla = connect_session(&scylla_hosts).await.unwrap();
    run_scylla_schema(&scylla).await.unwrap();

    let state = AppState {
        pool: pool.clone(),
        config: Config::from_vars(HashMap::new()).unwrap(),
        scylla: Some(Arc::new(scylla)),
        events_tx: tokio::sync::broadcast::channel(64).0,
        valkey: None,
        s3: None,
    };

    let owner = register_user(
        &pool,
        NewUser {
            email: "quinn@example.com".to_string(),
            username: "quinn".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();
    let member = register_user(
        &pool,
        NewUser {
            email: "ruth@example.com".to_string(),
            username: "ruth".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();
    let outsider = register_user(
        &pool,
        NewUser {
            email: "sam@example.com".to_string(),
            username: "sam".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();

    let login = |state: AppState, email: &'static str| {
        let state = state.clone();
        async move {
            let (status, body) = call(
                state,
                "POST",
                "/auth/login",
                None,
                json!({"email": email, "password":"super-secret-password"}),
            )
            .await;
            assert_eq!(status, StatusCode::OK);
            body["access_token"].as_str().unwrap().to_string()
        }
    };
    let owner_token = login(state.clone(), "quinn@example.com").await;
    let member_token = login(state.clone(), "ruth@example.com").await;
    let outsider_token = login(state.clone(), "sam@example.com").await;

    let server = create_server(
        &pool,
        owner.id,
        "Quinn's community",
        EncryptionMode::Encrypted,
    )
    .await
    .unwrap();
    sqlx::query("INSERT INTO server_members (server_id, user_id, role) VALUES ($1, $2, 'member')")
        .bind(server.id)
        .bind(member.id)
        .execute(&pool)
        .await
        .unwrap();
    let channel = create_channel(&pool, server.id, owner.id, "general")
        .await
        .unwrap();

    let uri = format!(
        "/servers/{}/channels/{}/encrypted-messages",
        server.id, channel.id
    );

    let (status, body) = call(
        state.clone(),
        "POST",
        &uri,
        Some(&owner_token),
        json!({"ciphertext_b64":"Y2lwaGVyLXRleHQ="}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["ciphertext_b64"], "Y2lwaGVyLXRleHQ=");
    assert_eq!(body["channel_id"], channel.id.to_string());

    let (status, _) = call(
        state.clone(),
        "POST",
        &uri,
        Some(&outsider_token),
        json!({"ciphertext_b64":"b3V0c2lkZXI="}),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, body) = call(state.clone(), "GET", &uri, Some(&member_token), Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let messages = body.as_array().unwrap();
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0]["ciphertext_b64"], "Y2lwaGVyLXRleHQ=");

    let (status, _) = call(
        state.clone(),
        "GET",
        &uri,
        Some(&outsider_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let _ = outsider.id;
}

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL and a reachable ScyllaDB development instance"]
async fn new_member_receives_no_encrypted_history_from_before_joining() {
    use discord_server::db::scylla::{connect_session, run_scylla_schema};
    use std::sync::Arc;

    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("DELETE FROM users")
        .execute(&pool)
        .await
        .unwrap();

    let scylla_hosts =
        std::env::var("TEST_SCYLLA_HOSTS").unwrap_or_else(|_| "127.0.0.1:9042".to_string());
    let scylla = connect_session(&scylla_hosts).await.unwrap();
    run_scylla_schema(&scylla).await.unwrap();

    let state = AppState {
        pool: pool.clone(),
        config: Config::from_vars(HashMap::new()).unwrap(),
        scylla: Some(Arc::new(scylla)),
        events_tx: tokio::sync::broadcast::channel(64).0,
        valkey: None,
        s3: None,
    };

    let owner = register_user(
        &pool,
        NewUser {
            email: "tara@example.com".to_string(),
            username: "tara".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();
    let member = register_user(
        &pool,
        NewUser {
            email: "umar@example.com".to_string(),
            username: "umar".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();

    let login = |email: &'static str| {
        let state = state.clone();
        async move {
            let (status, body) = call(
                state,
                "POST",
                "/auth/login",
                None,
                json!({"email": email, "password":"super-secret-password"}),
            )
            .await;
            assert_eq!(status, StatusCode::OK);
            body["access_token"].as_str().unwrap().to_string()
        }
    };
    let owner_token = login("tara@example.com").await;
    let member_token = login("umar@example.com").await;

    let server = create_server(
        &pool,
        owner.id,
        "Tara's community",
        EncryptionMode::Encrypted,
    )
    .await
    .unwrap();
    let channel = create_channel(&pool, server.id, owner.id, "general")
        .await
        .unwrap();
    let uri = format!(
        "/servers/{}/channels/{}/encrypted-messages",
        server.id, channel.id
    );

    let (status, _) = call(
        state.clone(),
        "POST",
        &uri,
        Some(&owner_token),
        json!({"ciphertext_b64":"YmVmb3JlLWpvaW4="}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    tokio::time::sleep(std::time::Duration::from_millis(10)).await;

    // The member only joins the server after the first message was sent.
    sqlx::query("INSERT INTO server_members (server_id, user_id, role) VALUES ($1, $2, 'member')")
        .bind(server.id)
        .bind(member.id)
        .execute(&pool)
        .await
        .unwrap();

    let (status, _) = call(
        state.clone(),
        "POST",
        &uri,
        Some(&owner_token),
        json!({"ciphertext_b64":"YWZ0ZXItam9pbg=="}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    // The new member sees only the message sent after they joined.
    let (status, body) = call(state.clone(), "GET", &uri, Some(&member_token), Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let messages = body.as_array().unwrap();
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0]["ciphertext_b64"], "YWZ0ZXItam9pbg==");

    // The owner still sees the full history.
    let (status, body) = call(state.clone(), "GET", &uri, Some(&owner_token), Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_array().unwrap().len(), 2);
}

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL and a reachable ScyllaDB development instance"]
async fn author_can_edit_and_delete_encrypted_channel_message() {
    use discord_server::db::scylla::{connect_session, run_scylla_schema};
    use std::sync::Arc;

    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("DELETE FROM users")
        .execute(&pool)
        .await
        .unwrap();

    let scylla_hosts =
        std::env::var("TEST_SCYLLA_HOSTS").unwrap_or_else(|_| "127.0.0.1:9042".to_string());
    let scylla = connect_session(&scylla_hosts).await.unwrap();
    run_scylla_schema(&scylla).await.unwrap();

    let state = AppState {
        pool: pool.clone(),
        config: Config::from_vars(HashMap::new()).unwrap(),
        scylla: Some(Arc::new(scylla)),
        events_tx: tokio::sync::broadcast::channel(64).0,
        valkey: None,
        s3: None,
    };

    let owner = register_user(
        &pool,
        NewUser {
            email: "tina@example.com".to_string(),
            username: "tina".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();
    let member = register_user(
        &pool,
        NewUser {
            email: "uma@example.com".to_string(),
            username: "uma".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();

    let login = |email: &'static str| {
        let state = state.clone();
        async move {
            let (status, body) = call(
                state,
                "POST",
                "/auth/login",
                None,
                json!({"email": email, "password":"super-secret-password"}),
            )
            .await;
            assert_eq!(status, StatusCode::OK);
            body["access_token"].as_str().unwrap().to_string()
        }
    };
    let owner_token = login("tina@example.com").await;
    let member_token = login("uma@example.com").await;

    let server = create_server(
        &pool,
        owner.id,
        "Tina's community",
        EncryptionMode::Encrypted,
    )
    .await
    .unwrap();
    sqlx::query("INSERT INTO server_members (server_id, user_id, role) VALUES ($1, $2, 'member')")
        .bind(server.id)
        .bind(member.id)
        .execute(&pool)
        .await
        .unwrap();
    let channel = create_channel(&pool, server.id, owner.id, "general")
        .await
        .unwrap();

    let uri = format!(
        "/servers/{}/channels/{}/encrypted-messages",
        server.id, channel.id
    );

    let (status, body) = call(
        state.clone(),
        "POST",
        &uri,
        Some(&owner_token),
        json!({"ciphertext_b64":"Y2lwaGVyLXRleHQ="}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let message_id = body["id"].as_str().unwrap().to_string();
    let message_uri = format!("{uri}/{message_id}");

    let (status, _) = call(
        state.clone(),
        "PATCH",
        &message_uri,
        Some(&member_token),
        json!({"ciphertext_b64":"ZWRpdGVkLXRleHQ="}),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = call(
        state.clone(),
        "DELETE",
        &message_uri,
        Some(&member_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, body) = call(
        state.clone(),
        "PATCH",
        &message_uri,
        Some(&owner_token),
        json!({"ciphertext_b64":"ZWRpdGVkLXRleHQ="}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["ciphertext_b64"], "ZWRpdGVkLXRleHQ=");
    assert!(body["edited_at_ms"].is_number(), "edited timestamp");

    let (status, body) = call(state.clone(), "GET", &uri, Some(&member_token), Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let messages = body.as_array().unwrap();
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0]["ciphertext_b64"], "ZWRpdGVkLXRleHQ=");
    assert!(messages[0]["edited_at_ms"].is_number());

    let (status, _) = call(
        state.clone(),
        "DELETE",
        &message_uri,
        Some(&owner_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, body) = call(state.clone(), "GET", &uri, Some(&member_token), Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_array().unwrap().len(), 0);

    let (status, _) = call(
        state.clone(),
        "DELETE",
        &message_uri,
        Some(&owner_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL and a reachable ScyllaDB development instance"]
async fn author_can_pin_encrypted_channel_message() {
    use discord_server::db::scylla::{connect_session, run_scylla_schema};
    use std::sync::Arc;

    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("DELETE FROM users")
        .execute(&pool)
        .await
        .unwrap();

    let scylla_hosts =
        std::env::var("TEST_SCYLLA_HOSTS").unwrap_or_else(|_| "127.0.0.1:9042".to_string());
    let scylla = connect_session(&scylla_hosts).await.unwrap();
    run_scylla_schema(&scylla).await.unwrap();

    let state = AppState {
        pool: pool.clone(),
        config: Config::from_vars(HashMap::new()).unwrap(),
        scylla: Some(Arc::new(scylla)),
        events_tx: tokio::sync::broadcast::channel(64).0,
        valkey: None,
        s3: None,
    };

    let owner = register_user(
        &pool,
        NewUser {
            email: "wendy@example.com".to_string(),
            username: "wendy".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();
    let member = register_user(
        &pool,
        NewUser {
            email: "yann@example.com".to_string(),
            username: "yann".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();

    let login = |email: &'static str| {
        let state = state.clone();
        async move {
            let (status, body) = call(
                state,
                "POST",
                "/auth/login",
                None,
                json!({"email": email, "password":"super-secret-password"}),
            )
            .await;
            assert_eq!(status, StatusCode::OK);
            body["access_token"].as_str().unwrap().to_string()
        }
    };
    let owner_token = login("wendy@example.com").await;
    let member_token = login("yann@example.com").await;

    let server = create_server(
        &pool,
        owner.id,
        "Wendy's community",
        EncryptionMode::Encrypted,
    )
    .await
    .unwrap();
    sqlx::query("INSERT INTO server_members (server_id, user_id, role) VALUES ($1, $2, 'member')")
        .bind(server.id)
        .bind(member.id)
        .execute(&pool)
        .await
        .unwrap();
    let channel = create_channel(&pool, server.id, owner.id, "general")
        .await
        .unwrap();

    let uri = format!(
        "/servers/{}/channels/{}/encrypted-messages",
        server.id, channel.id
    );
    let pins_uri = format!("/servers/{}/channels/{}/pins", server.id, channel.id);

    let (status, body) = call(
        state.clone(),
        "POST",
        &uri,
        Some(&owner_token),
        json!({"ciphertext_b64":"Y2lwaGVyLXRleHQ="}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let message_id = body["id"].as_str().unwrap().to_string();

    let (status, body) = call(
        state.clone(),
        "POST",
        &pins_uri,
        Some(&owner_token),
        json!({"message_id": message_id, "kind": "encrypted"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["kind"], "encrypted");
    assert_eq!(body["ciphertext_b64"], "Y2lwaGVyLXRleHQ=");

    let (status, body) = call(
        state.clone(),
        "GET",
        &pins_uri,
        Some(&member_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let pins = body.as_array().unwrap();
    assert_eq!(pins.len(), 1);
    assert_eq!(pins[0]["ciphertext_b64"], "Y2lwaGVyLXRleHQ=");

    let (status, _) = call(
        state.clone(),
        "DELETE",
        &format!("{pins_uri}/{message_id}"),
        Some(&owner_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, body) = call(
        state.clone(),
        "GET",
        &pins_uri,
        Some(&owner_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_array().unwrap().len(), 0);
}

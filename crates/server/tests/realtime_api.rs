use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use discord_server::config::Config;
use discord_server::db::scylla::{connect_session, run_scylla_schema};
use discord_server::db::{connect_pool, run_migrations};
use discord_server::realtime::{start_valkey_forwarder, RealtimeEvent};
use discord_server::AppState;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;
use tokio_tungstenite::tungstenite::{client::IntoClientRequest as _, Message as WsMessage};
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
#[ignore = "requires TEST_DATABASE_URL, Valkey, and a reachable ScyllaDB development instance"]
async fn websocket_receives_published_message_and_typing_events() {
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

    let valkey_url =
        std::env::var("TEST_VALKEY_URL").unwrap_or_else(|_| "redis://127.0.0.1:6379/0".to_string());
    let valkey_client = redis::Client::open(valkey_url).unwrap();
    let valkey_connection = valkey_client
        .get_multiplexed_async_connection()
        .await
        .unwrap();
    let (events_tx, _) = tokio::sync::broadcast::channel(64);
    let _forwarder = start_valkey_forwarder(valkey_client.clone(), events_tx.clone())
        .await
        .unwrap();

    let state = AppState {
        pool,
        config: Config::from_vars(HashMap::new()).unwrap(),
        scylla: Some(Arc::new(scylla)),
        events_tx,
        valkey: Some(valkey_connection),
        s3: None,
    };

    let (status, body) = call(
        state.clone(),
        "POST",
        "/auth/register",
        None,
        json!({"email":"tina@example.com","username":"tina","password":"super-secret-password"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let token = body["access_token"].as_str().unwrap().to_string();
    let user_id = body["user"]["id"].as_str().unwrap().to_string();

    let (status, body) = call(
        state.clone(),
        "POST",
        "/servers",
        Some(&token),
        json!({"name":"Tina's community","encryption_mode":"unencrypted"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let server_id = body["id"].as_str().unwrap().to_string();

    let (status, body) = call(
        state.clone(),
        "POST",
        &format!("/servers/{server_id}/channels"),
        Some(&token),
        json!({"name":"general"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let channel_id = body["id"].as_str().unwrap().to_string();

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server_state = state.clone();
    tokio::spawn(async move {
        let _ = axum::serve(listener, discord_server::app(server_state)).await;
    });

    let mut ws_request = format!("ws://{addr}/ws?channels={channel_id}")
        .into_client_request()
        .unwrap();
    ws_request
        .headers_mut()
        .insert("Authorization", format!("Bearer {token}").parse().unwrap());
    let (mut ws, _) = tokio_tungstenite::connect_async(ws_request).await.unwrap();

    let (status, _) = call(
        state.clone(),
        "POST",
        &format!("/servers/{server_id}/channels/{channel_id}/messages"),
        Some(&token),
        json!({"body":"hello realtime"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let mut created_body = None;
    for _ in 0..10 {
        let received = tokio::time::timeout(std::time::Duration::from_secs(5), ws.next())
            .await
            .expect("websocket message timed out")
            .expect("websocket stream ended")
            .unwrap();
        if let WsMessage::Text(text) = received {
            let event: RealtimeEvent = serde_json::from_str(&text).unwrap();
            if event.event_type == "message.created" {
                created_body = event.message.map(|message| message.body);
                break;
            }
        }
    }
    assert_eq!(created_body.as_deref(), Some("hello realtime"));

    let typing = RealtimeEvent::typing_start(&channel_id, &user_id);
    ws.send(WsMessage::Text(
        serde_json::to_string(&typing).unwrap().into(),
    ))
    .await
    .unwrap();

    let received = tokio::time::timeout(std::time::Duration::from_secs(5), ws.next())
        .await
        .expect("typing event timed out")
        .expect("websocket stream ended")
        .unwrap();
    let WsMessage::Text(text) = received else {
        panic!("expected text frame, got {received:?}");
    };
    let event: RealtimeEvent = serde_json::from_str(&text).unwrap();
    assert_eq!(event.event_type, "typing.start");

    // A guest joins through an invite, then observes typing and departure.
    let (status, body) = call(
        state.clone(),
        "POST",
        "/auth/register",
        None,
        json!({"email":"gus@example.com","username":"gus","password":"super-secret-password"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let guest_token = body["access_token"].as_str().unwrap().to_string();

    let (status, body) = call(
        state.clone(),
        "POST",
        &format!("/servers/{server_id}/invites"),
        Some(&token),
        json!({"max_uses": 1}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let invite_code = body["code"].as_str().unwrap().to_string();

    let (status, _) = call(
        state.clone(),
        "POST",
        "/servers/join",
        Some(&guest_token),
        json!({"code": invite_code}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let mut guest_request = format!("ws://{addr}/ws?channels={channel_id}")
        .into_client_request()
        .unwrap();
    guest_request.headers_mut().insert(
        "Authorization",
        format!("Bearer {guest_token}").parse().unwrap(),
    );
    let (mut guest_ws, _) = tokio_tungstenite::connect_async(guest_request)
        .await
        .unwrap();

    ws.send(WsMessage::Text(
        serde_json::to_string(&typing).unwrap().into(),
    ))
    .await
    .unwrap();

    let mut saw_typing = false;
    for _ in 0..10 {
        let received = tokio::time::timeout(std::time::Duration::from_secs(5), guest_ws.next())
            .await
            .expect("guest typing event timed out")
            .expect("guest websocket ended")
            .unwrap();
        if let WsMessage::Text(text) = received {
            let event: RealtimeEvent = serde_json::from_str(&text).unwrap();
            if event.event_type == "typing.start" {
                saw_typing = true;
                break;
            }
        }
    }
    assert!(saw_typing, "guest should receive typing.start");

    let _ = ws.close(None).await;

    let mut saw_offline = false;
    for _ in 0..10 {
        let received = tokio::time::timeout(std::time::Duration::from_secs(5), guest_ws.next())
            .await
            .expect("presence offline event timed out")
            .expect("guest websocket ended")
            .unwrap();
        if let WsMessage::Text(text) = received {
            let event: RealtimeEvent = serde_json::from_str(&text).unwrap();
            if event.event_type == "presence.offline"
                && event.author_id.as_deref() == Some(&user_id)
            {
                saw_offline = true;
                break;
            }
        }
    }
    assert!(
        saw_offline,
        "guest should receive presence.offline for the owner"
    );
}

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL, Valkey, and a reachable ScyllaDB development instance"]
async fn late_joiner_receives_online_snapshot_on_connect() {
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

    let valkey_url =
        std::env::var("TEST_VALKEY_URL").unwrap_or_else(|_| "redis://127.0.0.1:6379/0".to_string());
    let valkey_client = redis::Client::open(valkey_url).unwrap();
    let valkey_connection = valkey_client
        .get_multiplexed_async_connection()
        .await
        .unwrap();
    let (events_tx, _) = tokio::sync::broadcast::channel(64);
    let _forwarder = start_valkey_forwarder(valkey_client.clone(), events_tx.clone())
        .await
        .unwrap();

    let state = AppState {
        pool,
        config: Config::from_vars(HashMap::new()).unwrap(),
        scylla: Some(Arc::new(scylla)),
        events_tx,
        valkey: Some(valkey_connection),
        s3: None,
    };

    let (status, body) = call(
        state.clone(),
        "POST",
        "/auth/register",
        None,
        json!({"email":"lena@example.com","username":"lena","password":"super-secret-password"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let owner_token = body["access_token"].as_str().unwrap().to_string();
    let owner_id = body["user"]["id"].as_str().unwrap().to_string();

    let (status, body) = call(
        state.clone(),
        "POST",
        "/auth/register",
        None,
        json!({"email":"milo@example.com","username":"milo","password":"super-secret-password"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let guest_token = body["access_token"].as_str().unwrap().to_string();

    let (status, body) = call(
        state.clone(),
        "POST",
        "/servers",
        Some(&owner_token),
        json!({"name":"Snapshot club","encryption_mode":"unencrypted"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let server_id = body["id"].as_str().unwrap().to_string();

    let (status, body) = call(
        state.clone(),
        "POST",
        &format!("/servers/{server_id}/invites"),
        Some(&owner_token),
        json!({"max_uses": 1}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let invite_code = body["code"].as_str().unwrap().to_string();
    let (status, _) = call(
        state.clone(),
        "POST",
        "/servers/join",
        Some(&guest_token),
        json!({"code": invite_code}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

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

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server_state = state.clone();
    tokio::spawn(async move {
        let _ = axum::serve(listener, discord_server::app(server_state)).await;
    });

    // Owner connects first (becomes online).
    let mut owner_request = format!("ws://{addr}/ws?channels={channel_id}")
        .into_client_request()
        .unwrap();
    owner_request.headers_mut().insert(
        "Authorization",
        format!("Bearer {owner_token}").parse().unwrap(),
    );
    let (_owner_ws, _) = tokio_tungstenite::connect_async(owner_request)
        .await
        .unwrap();
    // Give mark_presence_online a moment to land in Valkey.
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;

    // Guest connects afterwards and must learn the owner is online from
    // the snapshot alone (no further presence event is published).
    let mut guest_request = format!("ws://{addr}/ws?channels={channel_id}")
        .into_client_request()
        .unwrap();
    guest_request.headers_mut().insert(
        "Authorization",
        format!("Bearer {guest_token}").parse().unwrap(),
    );
    let (mut guest_ws, _) = tokio_tungstenite::connect_async(guest_request)
        .await
        .unwrap();

    let mut saw_online = false;
    for _ in 0..10 {
        let received = tokio::time::timeout(std::time::Duration::from_secs(5), guest_ws.next())
            .await
            .expect("online snapshot timed out")
            .expect("guest websocket ended")
            .unwrap();
        if let WsMessage::Text(text) = received {
            let event: RealtimeEvent = serde_json::from_str(&text).unwrap();
            if event.event_type == "presence.online"
                && event.author_id.as_deref() == Some(&owner_id)
            {
                saw_online = true;
                break;
            }
        }
    }
    assert!(saw_online, "late joiner should receive the owner snapshot");
}

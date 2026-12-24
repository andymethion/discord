use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use discord_server::config::Config;
use discord_server::db::{connect_pool, run_migrations};
use discord_server::AppState;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpStream;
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

fn put_presigned(url: &str, content_type: &str, body: &[u8]) -> u16 {
    let rest = url
        .strip_prefix("http://")
        .expect("presigned url must be http");
    let (authority, path) = rest.split_once('/').unwrap();
    let mut stream = TcpStream::connect(authority).unwrap();
    let request = format!(
        "PUT /{path} HTTP/1.1\r\nHost: {authority}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(request.as_bytes()).unwrap();
    stream.write_all(body).unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    response
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .expect("status line")
}

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL and Garage (TEST_S3_ACCESS_KEY_ID / TEST_S3_SECRET_ACCESS_KEY)"]
async fn presigned_upload_to_garage_round_trips() {
    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("DELETE FROM users")
        .execute(&pool)
        .await
        .unwrap();

    let access_key_id =
        std::env::var("TEST_S3_ACCESS_KEY_ID").expect("TEST_S3_ACCESS_KEY_ID must be set");
    let secret_access_key =
        std::env::var("TEST_S3_SECRET_ACCESS_KEY").expect("TEST_S3_SECRET_ACCESS_KEY must be set");
    let mut config = Config::from_vars(HashMap::new()).unwrap();
    config.s3_access_key_id = Some(access_key_id);
    config.s3_secret_access_key = Some(secret_access_key);
    let s3 = discord_server::db::s3::build_s3_client(&config).expect("s3 client");
    let scylla_hosts =
        std::env::var("TEST_SCYLLA_HOSTS").unwrap_or_else(|_| "127.0.0.1:9042".to_string());
    let scylla = discord_server::db::scylla::connect_session(&scylla_hosts)
        .await
        .unwrap();
    discord_server::db::scylla::run_scylla_schema(&scylla)
        .await
        .unwrap();

    let state = AppState {
        pool,
        config,
        scylla: Some(std::sync::Arc::new(scylla)),
        events_tx: tokio::sync::broadcast::channel(64).0,
        valkey: None,
        s3: Some(s3),
    };

    let owner_token = register(state.clone(), "victor@example.com", "victor").await;
    let outsider_token = register(state.clone(), "wendy@example.com", "wendy").await;

    let (status, body) = call(
        state.clone(),
        "POST",
        "/servers",
        Some(&owner_token),
        json!({"name":"Victor's community","encryption_mode":"unencrypted"}),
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

    let presign_uri = format!("/servers/{server_id}/channels/{channel_id}/attachments/presign");

    let (status, _) = call(
        state.clone(),
        "POST",
        &presign_uri,
        Some(&outsider_token),
        json!({"filename":"photo.png","content_type":"image/png","size_bytes":11}),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, body) = call(
        state.clone(),
        "POST",
        &presign_uri,
        Some(&owner_token),
        json!({"filename":"my photo.png","content_type":"image/png","size_bytes":11}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let file_id = body["file_id"].as_str().unwrap().to_string();
    let upload_url = body["upload_url"].as_str().unwrap().to_string();
    assert!(body["object_key"]
        .as_str()
        .unwrap()
        .starts_with(&format!("uploads/{file_id}/")));

    let upload_status = put_presigned(&upload_url, "image/png", b"hello world");
    assert_eq!(upload_status, 200);

    let (status, body) = call(
        state.clone(),
        "POST",
        &format!("/servers/{server_id}/channels/{channel_id}/attachments/{file_id}/complete"),
        Some(&owner_token),
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["size_bytes"], 11);
    assert_eq!(body["content_type"], "image/png");

    // The completed file can be attached to a channel message.
    let (status, body) = call(
        state.clone(),
        "POST",
        &format!("/servers/{server_id}/channels/{channel_id}/messages"),
        Some(&owner_token),
        json!({"body":"look at this","attachment_ids":[file_id]}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["attachment_ids"][0], file_id.as_str());

    let (status, body) = call(
        state.clone(),
        "GET",
        &format!("/servers/{server_id}/channels/{channel_id}/messages"),
        Some(&owner_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body[0]["attachment_ids"][0], file_id.as_str());

    // Only members can obtain a download URL for the attachment.
    let (status, _) = call(
        state.clone(),
        "GET",
        &format!("/files/{file_id}/download-url"),
        Some(&outsider_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, body) = call(
        state.clone(),
        "GET",
        &format!("/files/{file_id}/download-url"),
        Some(&owner_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let download_url = body["download_url"].as_str().unwrap().to_string();
    assert!(download_url.contains("X-Amz-Signature="));

    // Encrypted servers accept the presign flow for opaque ciphertext uploads.
    let (status, body) = call(
        state.clone(),
        "POST",
        "/servers",
        Some(&owner_token),
        json!({"name":"Secret community","encryption_mode":"encrypted"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let encrypted_server_id = body["id"].as_str().unwrap().to_string();
    let (status, body) = call(
        state.clone(),
        "POST",
        &format!("/servers/{encrypted_server_id}/channels"),
        Some(&owner_token),
        json!({"name":"general"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let encrypted_channel_id = body["id"].as_str().unwrap().to_string();

    let (status, body) = call(
        state.clone(),
        "POST",
        &format!(
            "/servers/{encrypted_server_id}/channels/{encrypted_channel_id}/attachments/presign"
        ),
        Some(&owner_token),
        json!({"filename":"secret.bin","content_type":"application/octet-stream","size_bytes":21}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let encrypted_file_id = body["file_id"].as_str().unwrap().to_string();
    let encrypted_upload_url = body["upload_url"].as_str().unwrap().to_string();

    let upload_status = put_presigned(
        &encrypted_upload_url,
        "application/octet-stream",
        b"opaque-ciphertext-bytes",
    );
    assert_eq!(upload_status, 200);

    let (status, body) = call(
        state.clone(),
        "POST",
        &format!(
            "/servers/{encrypted_server_id}/channels/{encrypted_channel_id}/attachments/{encrypted_file_id}/complete"
        ),
        Some(&owner_token),
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["size_bytes"], 23);
    assert_eq!(body["content_type"], "application/octet-stream");
}

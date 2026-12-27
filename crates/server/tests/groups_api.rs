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
async fn group_membership_welcome_and_commit_delivery_over_http() {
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

    let (alice_token, alice_id) = register(state.clone(), "alice@example.com", "alice").await;
    let (bob_token, bob_id) = register(state.clone(), "bob@example.com", "bob").await;
    let (carol_token, carol_id) = register(state.clone(), "carol@example.com", "carol").await;

    let (status, body) = call(
        state.clone(),
        "POST",
        "/groups",
        Some(&alice_token),
        json!({"name":"Weekend crew","member_ids":[bob_id]}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let group_id = body["id"].as_str().unwrap().to_string();
    assert_eq!(body["name"], "Weekend crew");

    let (status, body) = call(
        state.clone(),
        "POST",
        &format!("/groups/{group_id}/members"),
        Some(&alice_token),
        json!({"user_id": carol_id}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["user_id"], carol_id.as_str());

    let (status, body) = call(
        state.clone(),
        "GET",
        &format!("/groups/{group_id}/members"),
        Some(&carol_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_array().unwrap().len(), 3);

    let (status, body) = call(
        state.clone(),
        "POST",
        &format!("/groups/{group_id}/welcomes"),
        Some(&alice_token),
        json!({"recipient_user_id": carol_id, "welcome_b64":"d2VsY29tZQ==", "commit_b64":"Y29tbWl0"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let welcome_id = body["id"].as_str().unwrap().to_string();

    let (status, body) = call(
        state.clone(),
        "GET",
        "/groups/pending-welcomes",
        Some(&carol_token),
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
        &format!("/groups/welcomes/{welcome_id}/consumed"),
        Some(&carol_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, body) = call(
        state.clone(),
        "POST",
        &format!("/groups/{group_id}/commits"),
        Some(&alice_token),
        json!({"commit_b64":"Y29tbWl0LTI="}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["commit_b64"], "Y29tbWl0LTI=");

    let (status, body) = call(
        state.clone(),
        "GET",
        &format!("/groups/{group_id}/commits"),
        Some(&carol_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_array().unwrap().len(), 1);

    // Nobody else can remove the creator.
    let (status, _) = call(
        state.clone(),
        "DELETE",
        &format!("/groups/{group_id}/members/{alice_id}"),
        Some(&carol_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Carol removes Bob; Bob then loses access to the member list.
    let (status, _) = call(
        state.clone(),
        "DELETE",
        &format!("/groups/{group_id}/members/{bob_id}"),
        Some(&carol_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _) = call(
        state.clone(),
        "GET",
        &format!("/groups/{group_id}/members"),
        Some(&bob_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // The creator can leave the group themselves; the group survives
    // without them and Carol remains a participant.
    let (status, _) = call(
        state.clone(),
        "DELETE",
        &format!("/groups/{group_id}/members/{alice_id}"),
        Some(&alice_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _) = call(
        state.clone(),
        "GET",
        &format!("/groups/{group_id}/members"),
        Some(&alice_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, body) = call(
        state.clone(),
        "GET",
        &format!("/groups/{group_id}/members"),
        Some(&carol_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let members = body.as_array().unwrap();
    assert_eq!(members.len(), 1);
    assert_eq!(members[0]["user_id"], carol_id.as_str());

    // Any participant can rename the group.
    let (status, body) = call(
        state.clone(),
        "PATCH",
        &format!("/groups/{group_id}"),
        Some(&carol_token),
        json!({"name":"  Renamed club  "}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["id"], group_id.as_str());
    assert_eq!(body["name"], "Renamed club");

    let (status, body) = call(
        state.clone(),
        "GET",
        "/groups",
        Some(&carol_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let groups = body.as_array().unwrap();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0]["name"], "Renamed club");

    // Non-participants cannot rename, and empty names are rejected.
    let (status, _) = call(
        state.clone(),
        "PATCH",
        &format!("/groups/{group_id}"),
        Some(&bob_token),
        json!({"name":"Bob club"}),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = call(
        state.clone(),
        "PATCH",
        &format!("/groups/{group_id}"),
        Some(&carol_token),
        json!({"name":"   "}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Non-participants cannot close the group view.
    let close_uri = format!("/groups/{group_id}/close");
    let (status, _) = call(
        state.clone(),
        "POST",
        &close_uri,
        Some(&bob_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Carol closes her view of the group; it disappears from her list.
    let (status, _) = call(
        state.clone(),
        "POST",
        &close_uri,
        Some(&carol_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, body) = call(
        state.clone(),
        "GET",
        "/groups",
        Some(&carol_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_array().unwrap().len(), 0);
}

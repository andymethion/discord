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
async fn role_hierarchy_prevents_privilege_escalation() {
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

    let owner_token = register(state.clone(), "owner-hier@example.com", "owner").await;
    let member_token = register(state.clone(), "mod@example.com", "mod").await;

    let (status, body) = call(
        state.clone(),
        "POST",
        "/servers",
        Some(&owner_token),
        json!({"name":"Hierarchy club","encryption_mode":"unencrypted"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let server_id = body["id"].as_str().unwrap().to_string();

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
    let (status, _) = call(
        state.clone(),
        "POST",
        "/servers/join",
        Some(&member_token),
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
    let members = body.as_array().unwrap();
    let member_id = members.iter().find(|m| m["username"] == "mod").unwrap()["user_id"]
        .as_str()
        .unwrap()
        .to_string();
    let owner_id = members.iter().find(|m| m["username"] == "owner").unwrap()["user_id"]
        .as_str()
        .unwrap()
        .to_string();

    let roles_uri = format!("/servers/{server_id}/roles");

    // The owner creates a moderator role (MANAGE_ROLES=8, SEND=2, VIEW=1)
    // and assigns it to the member.
    let (status, body) = call(
        state.clone(),
        "POST",
        &roles_uri,
        Some(&owner_token),
        json!({"name":"Mod","permissions":268438528}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let mod_role_id = body["id"].as_str().unwrap().to_string();

    let (status, _) = call(
        state.clone(),
        "POST",
        &format!("/servers/{server_id}/members/{member_id}/roles"),
        Some(&owner_token),
        json!({"role_id": mod_role_id}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    // The moderator cannot create a role with permissions they do not hold.
    let (status, _) = call(
        state.clone(),
        "POST",
        &roles_uri,
        Some(&member_token),
        json!({"name":"Pwned","permissions":1125899906842623i64}),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // ...but can create a role within their own permissions.
    let (status, _) = call(
        state.clone(),
        "POST",
        &roles_uri,
        Some(&member_token),
        json!({"name":"Helper","permissions":3072}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    // ...and cannot place a role above their own highest role.
    let (status, _) = call(
        state.clone(),
        "POST",
        &roles_uri,
        Some(&member_token),
        json!({"name":"Above","permissions":3072,"position":999}),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Resolve the built-in Admin role.
    let (status, body) = call(
        state.clone(),
        "GET",
        &roles_uri,
        Some(&owner_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let roles = body.as_array().unwrap();
    let admin_role_id = roles.iter().find(|r| r["name"] == "Admin").unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    // The moderator cannot escalate the Admin role's permissions...
    let (status, _) = call(
        state.clone(),
        "PATCH",
        &format!("{roles_uri}/{admin_role_id}"),
        Some(&member_token),
        json!({"permissions": 1125899906842623i64}),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // ...nor assign it to themselves.
    let (status, _) = call(
        state.clone(),
        "POST",
        &format!("/servers/{server_id}/members/{member_id}/roles"),
        Some(&member_token),
        json!({"role_id": admin_role_id}),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // ...nor strip roles from the owner.
    let (status, _) = call(
        state.clone(),
        "DELETE",
        &format!("/servers/{server_id}/members/{owner_id}/roles/{mod_role_id}"),
        Some(&member_token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // The owner remains unrestricted.
    let (status, _) = call(
        state.clone(),
        "POST",
        &roles_uri,
        Some(&owner_token),
        json!({"name":"Everything","permissions":1125899906842623i64,"position":999}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
}

use discord_server::auth::users::{register_user, NewUser};
use discord_server::db::{connect_pool, run_migrations};
use discord_server::servers::{
    create_channel, create_invite, create_server, join_server_by_invite, EncryptionMode,
    ServerError,
};

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL pointing at a disposable Postgres database"]
async fn create_server_records_mode_and_owner_membership() {
    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("DELETE FROM users")
        .execute(&pool)
        .await
        .unwrap();

    let owner = register_user(
        &pool,
        NewUser {
            email: "ivan@example.com".to_string(),
            username: "ivan".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();

    let server = create_server(
        &pool,
        owner.id,
        "  Ivan's community  ",
        EncryptionMode::Encrypted,
    )
    .await
    .unwrap();

    assert_eq!(server.name, "Ivan's community");
    assert_eq!(server.encryption_mode, "encrypted");
    assert_eq!(server.owner_id, owner.id);

    let role: String =
        sqlx::query_scalar("SELECT role FROM server_members WHERE server_id = $1 AND user_id = $2")
            .bind(server.id)
            .bind(owner.id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(role, "owner");
}

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL pointing at a disposable Postgres database"]
async fn owner_creates_text_channels_with_increasing_positions() {
    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("DELETE FROM users")
        .execute(&pool)
        .await
        .unwrap();

    let owner = register_user(
        &pool,
        NewUser {
            email: "judy@example.com".to_string(),
            username: "judy".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();
    let member = register_user(
        &pool,
        NewUser {
            email: "ken@example.com".to_string(),
            username: "ken".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();

    let server = create_server(
        &pool,
        owner.id,
        "Judy's community",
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

    let general = create_channel(&pool, server.id, owner.id, "General")
        .await
        .unwrap();
    assert_eq!(general.name, "general");
    assert_eq!(general.kind, "text");
    assert_eq!(general.position, 0);

    let random = create_channel(&pool, server.id, owner.id, "random")
        .await
        .unwrap();
    assert_eq!(random.position, 1);

    let forbidden = create_channel(&pool, server.id, member.id, "members-only").await;
    assert!(matches!(forbidden, Err(ServerError::Forbidden)));
}

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL pointing at a disposable Postgres database"]
async fn invite_lets_a_user_join_once_when_single_use() {
    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("DELETE FROM users")
        .execute(&pool)
        .await
        .unwrap();

    let owner = register_user(
        &pool,
        NewUser {
            email: "laura@example.com".to_string(),
            username: "laura".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();
    let guest = register_user(
        &pool,
        NewUser {
            email: "mike@example.com".to_string(),
            username: "mike".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();
    let latecomer = register_user(
        &pool,
        NewUser {
            email: "nina@example.com".to_string(),
            username: "nina".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();

    let server = create_server(
        &pool,
        owner.id,
        "Laura's community",
        EncryptionMode::Unencrypted,
    )
    .await
    .unwrap();

    let forbidden = create_invite(&pool, server.id, guest.id, Some(1), None).await;
    assert!(matches!(forbidden, Err(ServerError::Forbidden)));

    let invite = create_invite(&pool, server.id, owner.id, Some(1), None)
        .await
        .unwrap();
    assert_eq!(invite.code.len(), 12);

    let joined = join_server_by_invite(&pool, guest.id, &invite.code)
        .await
        .unwrap();
    assert_eq!(joined.id, server.id);

    let reused = join_server_by_invite(&pool, latecomer.id, &invite.code).await;
    assert!(matches!(reused, Err(ServerError::InvalidInvite)));
}

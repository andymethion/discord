use discord_server::auth::users::{register_user, NewUser};
use discord_server::db::{connect_pool, run_migrations};
use discord_server::servers::{create_server, EncryptionMode};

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

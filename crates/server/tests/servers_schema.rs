use discord_server::db::{connect_pool, run_migrations};

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL pointing at a disposable Postgres database"]
async fn migration_creates_servers_channels_and_members() {
    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("DELETE FROM users").execute(&pool).await.unwrap();

    let user_id: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO users (email, username, display_name, password_hash) VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind("heidi@example.com")
    .bind("heidi")
    .bind("Heidi")
    .bind("test-hash")
    .fetch_one(&pool)
    .await
    .unwrap();

    let (server_id, mode): (uuid::Uuid, String) = sqlx::query_as(
        "INSERT INTO servers (name, owner_id) VALUES ($1, $2) RETURNING id, encryption_mode",
    )
    .bind("Heidi's community")
    .bind(user_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(mode, "encrypted");

    sqlx::query(
        "INSERT INTO server_members (server_id, user_id, role) VALUES ($1, $2, 'owner')",
    )
    .bind(server_id)
    .bind(user_id)
    .execute(&pool)
    .await
    .unwrap();

    let duplicate_member = sqlx::query(
        "INSERT INTO server_members (server_id, user_id, role) VALUES ($1, $2, 'member')",
    )
    .bind(server_id)
    .bind(user_id)
    .execute(&pool)
    .await;
    assert!(duplicate_member.is_err());
}

use discord_server::db::{connect_pool, run_migrations};

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL pointing at a disposable Postgres database"]
async fn migration_creates_group_conversations_and_participants() {
    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("DELETE FROM users").execute(&pool).await.unwrap();

    let creator_id: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO users (email, username, display_name, password_hash) VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind("yara@example.com")
    .bind("yara")
    .bind("Yara")
    .bind("test-hash")
    .fetch_one(&pool)
    .await
    .unwrap();

    let group_id: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO group_conversations (name, created_by) VALUES ($1, $2) RETURNING id",
    )
    .bind("Weekend crew")
    .bind(creator_id)
    .fetch_one(&pool)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO group_participants (conversation_id, user_id) VALUES ($1, $2)",
    )
    .bind(group_id)
    .bind(creator_id)
    .execute(&pool)
    .await
    .unwrap();

    let duplicate = sqlx::query(
        "INSERT INTO group_participants (conversation_id, user_id) VALUES ($1, $2)",
    )
    .bind(group_id)
    .bind(creator_id)
    .execute(&pool)
    .await;
    assert!(duplicate.is_err());

    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(creator_id)
        .execute(&pool)
        .await
        .unwrap();

    let remaining: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM group_conversations WHERE id = $1")
            .bind(group_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(remaining, 0);
}

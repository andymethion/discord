use discord_server::db::{connect_pool, run_migrations};

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL pointing at a disposable Postgres database"]
async fn migration_creates_users_table_with_unique_email_and_username() {
    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();

    sqlx::query("DELETE FROM users")
        .execute(&pool)
        .await
        .unwrap();

    sqlx::query(
        "INSERT INTO users (email, username, display_name, password_hash) VALUES ($1, $2, $3, $4)",
    )
    .bind("alice@example.com")
    .bind("alice")
    .bind("Alice")
    .bind("test-hash")
    .execute(&pool)
    .await
    .unwrap();

    let duplicate = sqlx::query(
        "INSERT INTO users (email, username, display_name, password_hash) VALUES ($1, $2, $3, $4)",
    )
    .bind("alice@example.com")
    .bind("alice2")
    .bind("Alice Two")
    .bind("test-hash")
    .execute(&pool)
    .await;

    assert!(duplicate.is_err());

    let emails: Vec<String> = sqlx::query_scalar("SELECT email FROM users ORDER BY email")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(emails, vec!["alice@example.com"]);
}

use discord_server::db::{connect_pool, run_migrations};
use discord_server::read_positions::{get_read_position, list_read_positions, mark_read};
use uuid::Uuid;

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL pointing at a disposable Postgres database"]
async fn read_positions_track_and_never_regress() {
    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("DELETE FROM users")
        .execute(&pool)
        .await
        .unwrap();

    let user_id: Uuid = sqlx::query_scalar(
        "INSERT INTO users (email, username, display_name, password_hash) VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind("vera@example.com")
    .bind("vera")
    .bind("Vera")
    .bind("test-hash")
    .fetch_one(&pool)
    .await
    .unwrap();

    let channel_id = Uuid::now_v7();
    let conversation_id = Uuid::now_v7();

    assert_eq!(
        get_read_position(&pool, user_id, "channel", channel_id)
            .await
            .unwrap(),
        None
    );

    mark_read(&pool, user_id, "channel", channel_id, 1_000)
        .await
        .unwrap();
    assert_eq!(
        get_read_position(&pool, user_id, "channel", channel_id)
            .await
            .unwrap(),
        Some(1_000)
    );

    // An older timestamp must not move the position backwards.
    mark_read(&pool, user_id, "channel", channel_id, 500)
        .await
        .unwrap();
    assert_eq!(
        get_read_position(&pool, user_id, "channel", channel_id)
            .await
            .unwrap(),
        Some(1_000)
    );

    mark_read(&pool, user_id, "channel", channel_id, 2_000)
        .await
        .unwrap();
    mark_read(&pool, user_id, "direct", conversation_id, 1_500)
        .await
        .unwrap();

    let positions = list_read_positions(&pool, user_id).await.unwrap();
    assert_eq!(positions.len(), 2);

    // Unknown context kinds are rejected by the schema constraint.
    let bad_kind = sqlx::query(
        "INSERT INTO read_positions (user_id, context_kind, context_id, last_read_at_ms) VALUES ($1, $2, $3, $4)",
    )
    .bind(user_id)
    .bind("nowhere")
    .bind(channel_id)
    .bind(1i64)
    .execute(&pool)
    .await;
    assert!(bad_kind.is_err());

    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(user_id)
        .execute(&pool)
        .await
        .unwrap();

    let remaining: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM read_positions WHERE user_id = $1")
            .bind(user_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(remaining, 0);
}

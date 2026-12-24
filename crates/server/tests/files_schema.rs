use discord_server::db::{connect_pool, run_migrations};

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL pointing at a disposable Postgres database"]
async fn migration_creates_files_table_with_unique_object_keys() {
    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("DELETE FROM users").execute(&pool).await.unwrap();

    let uploader_id: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO users (email, username, display_name, password_hash) VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind("vera@example.com")
    .bind("vera")
    .bind("Vera")
    .bind("test-hash")
    .fetch_one(&pool)
    .await
    .unwrap();

    let channel_id = uuid::Uuid::now_v7();
    let file_id: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO files (uploader_id, bucket, object_key, content_type, size_bytes, context_kind, context_id) VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
    )
    .bind(uploader_id)
    .bind("attachments")
    .bind("uploads/vera/photo.png")
    .bind("image/png")
    .bind(1234i64)
    .bind("channel")
    .bind(channel_id)
    .fetch_one(&pool)
    .await
    .unwrap();

    let duplicate_key = sqlx::query(
        "INSERT INTO files (uploader_id, bucket, object_key, context_kind, context_id) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(uploader_id)
    .bind("attachments")
    .bind("uploads/vera/photo.png")
    .bind("channel")
    .bind(channel_id)
    .execute(&pool)
    .await;
    assert!(duplicate_key.is_err());

    let bad_kind = sqlx::query(
        "INSERT INTO files (uploader_id, bucket, object_key, context_kind, context_id) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(uploader_id)
    .bind("attachments")
    .bind("uploads/vera/other.png")
    .bind("nowhere")
    .bind(channel_id)
    .execute(&pool)
    .await;
    assert!(bad_kind.is_err());

    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(uploader_id)
        .execute(&pool)
        .await
        .unwrap();

    let remaining: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM files WHERE id = $1")
        .bind(file_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(remaining, 0);
}

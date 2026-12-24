use discord_server::auth::users::{register_user, AuthError, NewUser};
use discord_server::db::{connect_pool, run_migrations};

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL pointing at a disposable Postgres database"]
async fn register_user_persists_a_hashed_password_and_rejects_duplicates() {
    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("DELETE FROM users")
        .execute(&pool)
        .await
        .unwrap();

    let user = register_user(
        &pool,
        NewUser {
            email: " Bob@Example.com ".to_string(),
            username: "Bob".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();

    assert_eq!(user.email, "bob@example.com");
    assert_eq!(user.username, "bob");
    assert_eq!(user.display_name, "bob");
    assert!(user.password_hash.starts_with("$argon2id$"));
    assert_ne!(user.password_hash, "super-secret-password");

    let duplicate = register_user(
        &pool,
        NewUser {
            email: "bob@example.com".to_string(),
            username: "bob2".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await;

    assert!(matches!(duplicate, Err(AuthError::DuplicateIdentifier)));
}

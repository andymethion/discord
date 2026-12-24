use discord_server::auth::devices::{create_device, list_devices, revoke_device};
use discord_server::auth::users::{register_user, NewUser};
use discord_server::db::{connect_pool, run_migrations};

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL pointing at a disposable Postgres database"]
async fn device_lifecycle_create_list_revoke() {
    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("DELETE FROM sessions")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM users")
        .execute(&pool)
        .await
        .unwrap();

    let user = register_user(
        &pool,
        NewUser {
            email: "erin@example.com".to_string(),
            username: "erin".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();

    let device = create_device(
        &pool,
        user.id,
        "Desktop",
        "signing-public-key",
        "encryption-public-key",
    )
    .await
    .unwrap();

    assert_eq!(device.user_id, user.id);
    assert!(!device.revoked);

    let listed = list_devices(&pool, user.id).await.unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, device.id);

    assert!(revoke_device(&pool, user.id, device.id).await.unwrap());

    let after = list_devices(&pool, user.id).await.unwrap();
    assert!(after[0].revoked);
}

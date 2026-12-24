use discord_server::auth::sessions::{logout, refresh, sign_in, verify_access_token};
use discord_server::auth::users::{register_user, AuthError, NewUser};
use discord_server::config::Config;
use discord_server::db::{connect_pool, run_migrations};
use std::collections::HashMap;

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL pointing at a disposable Postgres database"]
async fn sign_in_refresh_rotation_and_logout() {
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
            email: "carol@example.com".to_string(),
            username: "carol".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();

    let wrong = sign_in(
        &pool,
        &Config::from_vars(HashMap::new()).unwrap(),
        "carol@example.com",
        "nope-nope-nope",
    )
    .await;
    assert!(matches!(wrong, Err(AuthError::InvalidCredentials)));

    let config = Config::from_vars(HashMap::new()).unwrap();
    let pair = sign_in(&pool, &config, "carol@example.com", "super-secret-password")
        .await
        .unwrap();
    let claims = verify_access_token(&config, &pair.access_token).unwrap();
    assert_eq!(claims.sub, user.id.to_string());

    let rotated = refresh(&pool, &config, &pair.refresh_token).await.unwrap();
    assert_ne!(rotated.refresh_token, pair.refresh_token);

    let reuse_old = refresh(&pool, &config, &pair.refresh_token).await;
    assert!(matches!(reuse_old, Err(AuthError::InvalidSession)));

    logout(&pool, &rotated.refresh_token).await.unwrap();
    let after_logout = refresh(&pool, &config, &rotated.refresh_token).await;
    assert!(matches!(after_logout, Err(AuthError::InvalidSession)));
}

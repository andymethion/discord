use discord_server::auth::users::{register_user, NewUser};
use discord_server::db::{connect_pool, run_migrations};
use discord_server::groups::create_group_conversation;

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL pointing at a disposable Postgres database"]
async fn create_group_includes_creator_and_first_members() {
    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("DELETE FROM users")
        .execute(&pool)
        .await
        .unwrap();

    let creator = register_user(
        &pool,
        NewUser {
            email: "zach@example.com".to_string(),
            username: "zach".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();
    let first = register_user(
        &pool,
        NewUser {
            email: "abby@example.com".to_string(),
            username: "abby".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();
    let second = register_user(
        &pool,
        NewUser {
            email: "brian@example.com".to_string(),
            username: "brian".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();

    let group = create_group_conversation(
        &pool,
        creator.id,
        "  Weekend crew  ",
        &[first.id, second.id, first.id],
    )
    .await
    .unwrap();

    assert_eq!(group.name, "Weekend crew");
    assert_eq!(group.created_by, creator.id);

    let participant_ids: Vec<uuid::Uuid> = sqlx::query_scalar(
        "SELECT user_id FROM group_participants WHERE conversation_id = $1 ORDER BY user_id",
    )
    .bind(group.id)
    .fetch_all(&pool)
    .await
    .unwrap();

    let mut expected = vec![creator.id, first.id, second.id];
    expected.sort();
    expected.dedup();
    assert_eq!(participant_ids, expected);
}

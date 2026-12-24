use discord_server::auth::users::{register_user, NewUser};
use discord_server::db::scylla::{connect_session, run_scylla_schema};
use discord_server::db::{connect_pool, run_migrations};
use discord_server::messages::{
    delete_message_in_server, edit_message_in_server, list_messages, send_message, MessageError,
};
use discord_server::servers::{create_channel, create_server, EncryptionMode};
use uuid::Uuid;

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL and a reachable ScyllaDB development instance"]
async fn member_can_send_and_outsider_cannot() {
    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("DELETE FROM users")
        .execute(&pool)
        .await
        .unwrap();

    let scylla_hosts =
        std::env::var("TEST_SCYLLA_HOSTS").unwrap_or_else(|_| "127.0.0.1:9042".to_string());
    let session = connect_session(&scylla_hosts).await.unwrap();
    run_scylla_schema(&session).await.unwrap();

    let owner = register_user(
        &pool,
        NewUser {
            email: "olivia@example.com".to_string(),
            username: "olivia".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();
    let outsider = register_user(
        &pool,
        NewUser {
            email: "pablo@example.com".to_string(),
            username: "pablo".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();

    let server = create_server(
        &pool,
        owner.id,
        "Olivia's community",
        EncryptionMode::Unencrypted,
    )
    .await
    .unwrap();
    let channel = create_channel(&pool, server.id, owner.id, "general")
        .await
        .unwrap();

    let message = send_message(&pool, &session, channel.id, owner.id, "  hello everyone  ")
        .await
        .unwrap();
    assert_eq!(message.body, "hello everyone");
    assert_eq!(message.channel_id, channel.id);
    assert_eq!(message.author_id, owner.id);

    let forbidden = send_message(&pool, &session, channel.id, outsider.id, "hi").await;
    assert!(matches!(forbidden, Err(MessageError::Forbidden)));

    let missing = send_message(&pool, &session, Uuid::now_v7(), owner.id, "hi").await;
    assert!(matches!(missing, Err(MessageError::ChannelNotFound)));
}

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL and a reachable ScyllaDB development instance"]
async fn history_returns_newest_first_and_pages_backwards() {
    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("DELETE FROM users")
        .execute(&pool)
        .await
        .unwrap();

    let scylla_hosts =
        std::env::var("TEST_SCYLLA_HOSTS").unwrap_or_else(|_| "127.0.0.1:9042".to_string());
    let session = connect_session(&scylla_hosts).await.unwrap();
    run_scylla_schema(&session).await.unwrap();

    let owner = register_user(
        &pool,
        NewUser {
            email: "quinn@example.com".to_string(),
            username: "quinn".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();
    let server = create_server(
        &pool,
        owner.id,
        "Quinn's community",
        EncryptionMode::Unencrypted,
    )
    .await
    .unwrap();
    let channel = create_channel(&pool, server.id, owner.id, "general")
        .await
        .unwrap();

    let mut sent = Vec::new();
    for body in ["first", "second", "third"] {
        sent.push(
            send_message(&pool, &session, channel.id, owner.id, body)
                .await
                .unwrap(),
        );
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }

    let latest = list_messages(&pool, &session, channel.id, owner.id, 2, None)
        .await
        .unwrap();
    let bodies: Vec<&str> = latest.iter().map(|message| message.body.as_str()).collect();
    assert_eq!(bodies, vec!["third", "second"]);

    let older = list_messages(
        &pool,
        &session,
        channel.id,
        owner.id,
        2,
        Some(sent[1].created_at_ms),
    )
    .await
    .unwrap();
    let bodies: Vec<&str> = older.iter().map(|message| message.body.as_str()).collect();
    assert_eq!(bodies, vec!["first"]);
}

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL and a reachable ScyllaDB development instance"]
async fn author_can_edit_own_message_only() {
    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("DELETE FROM users")
        .execute(&pool)
        .await
        .unwrap();

    let scylla_hosts =
        std::env::var("TEST_SCYLLA_HOSTS").unwrap_or_else(|_| "127.0.0.1:9042".to_string());
    let session = connect_session(&scylla_hosts).await.unwrap();
    run_scylla_schema(&session).await.unwrap();

    let owner = register_user(
        &pool,
        NewUser {
            email: "uma@example.com".to_string(),
            username: "uma".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();
    let other = register_user(
        &pool,
        NewUser {
            email: "victor@example.com".to_string(),
            username: "victor".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();

    let server = create_server(
        &pool,
        owner.id,
        "Uma's community",
        EncryptionMode::Unencrypted,
    )
    .await
    .unwrap();
    sqlx::query("INSERT INTO server_members (server_id, user_id, role) VALUES ($1, $2, 'member')")
        .bind(server.id)
        .bind(other.id)
        .execute(&pool)
        .await
        .unwrap();
    let channel = create_channel(&pool, server.id, owner.id, "general")
        .await
        .unwrap();
    let message = send_message(&pool, &session, channel.id, owner.id, "original")
        .await
        .unwrap();

    let forbidden = edit_message_in_server(
        &pool, &session, server.id, channel.id, message.id, other.id, "hijacked",
    )
    .await;
    assert!(matches!(forbidden, Err(MessageError::Forbidden)));

    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    let edited = edit_message_in_server(
        &pool,
        &session,
        server.id,
        channel.id,
        message.id,
        owner.id,
        "edited body",
    )
    .await
    .unwrap();
    assert_eq!(edited.body, "edited body");
    assert!(edited.edited_at_ms.is_some());
    assert!(edited.edited_at_ms.unwrap() >= message.created_at_ms);
}

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL and a reachable ScyllaDB development instance"]
async fn author_can_delete_own_message_and_history_excludes_it() {
    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let pool = connect_pool(&database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("DELETE FROM users")
        .execute(&pool)
        .await
        .unwrap();

    let scylla_hosts =
        std::env::var("TEST_SCYLLA_HOSTS").unwrap_or_else(|_| "127.0.0.1:9042".to_string());
    let session = connect_session(&scylla_hosts).await.unwrap();
    run_scylla_schema(&session).await.unwrap();

    let owner = register_user(
        &pool,
        NewUser {
            email: "wanda@example.com".to_string(),
            username: "wanda".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();
    let other = register_user(
        &pool,
        NewUser {
            email: "xavier@example.com".to_string(),
            username: "xavier".to_string(),
            display_name: None,
            password: "super-secret-password".to_string(),
        },
    )
    .await
    .unwrap();

    let server = create_server(
        &pool,
        owner.id,
        "Wanda's community",
        EncryptionMode::Unencrypted,
    )
    .await
    .unwrap();
    sqlx::query("INSERT INTO server_members (server_id, user_id, role) VALUES ($1, $2, 'member')")
        .bind(server.id)
        .bind(other.id)
        .execute(&pool)
        .await
        .unwrap();
    let channel = create_channel(&pool, server.id, owner.id, "general")
        .await
        .unwrap();
    let message = send_message(&pool, &session, channel.id, owner.id, "delete me")
        .await
        .unwrap();

    let forbidden =
        delete_message_in_server(&pool, &session, server.id, channel.id, message.id, other.id)
            .await;
    assert!(matches!(forbidden, Err(MessageError::Forbidden)));

    let deleted =
        delete_message_in_server(&pool, &session, server.id, channel.id, message.id, owner.id)
            .await
            .unwrap();
    assert!(deleted.deleted_at_ms.is_some());

    let history = list_messages(&pool, &session, channel.id, owner.id, 50, None)
        .await
        .unwrap();
    assert!(history.iter().all(|item| item.id != message.id));
}

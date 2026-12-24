use discord_server::db::scylla::{connect_session, run_scylla_schema};
use uuid::Uuid;

#[tokio::test]
#[ignore = "requires a reachable ScyllaDB development instance"]
async fn scylla_schema_stores_messages_grouped_by_channel_newest_first() {
    let hosts = std::env::var("TEST_SCYLLA_HOSTS").unwrap_or_else(|_| "127.0.0.1:9042".to_string());
    let session = connect_session(&hosts).await.unwrap();
    run_scylla_schema(&session).await.unwrap();

    let channel_id = Uuid::now_v7();
    let author_id = Uuid::now_v7();
    for (offset_ms, body) in [(1_000i64, "first"), (2_000, "second")] {
        session
            .query_unpaged(
                "INSERT INTO discord.messages (channel_id, created_at_ms, id, author_id, body) VALUES (?, ?, ?, ?, ?)",
                (channel_id, offset_ms, Uuid::now_v7(), author_id, body),
            )
            .await
            .unwrap();
    }

    let result = session
        .query_unpaged(
            "SELECT body FROM discord.messages WHERE channel_id = ? ORDER BY created_at_ms DESC, id DESC LIMIT 10",
            (channel_id,),
        )
        .await
        .unwrap();

    let rows_result = result.into_rows_result().unwrap();
    let bodies: Vec<String> = rows_result
        .rows::<(String,)>()
        .unwrap()
        .map(|row| row.unwrap().0)
        .collect();
    assert_eq!(bodies, vec!["second".to_string(), "first".to_string()]);
}

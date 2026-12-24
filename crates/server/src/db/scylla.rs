use anyhow::Context;
use scylla::client::session::Session;
use scylla::client::session_builder::SessionBuilder;

pub async fn connect_session(hosts: &str) -> anyhow::Result<Session> {
    let host_list: Vec<String> = hosts
        .split(',')
        .map(|host| host.trim().to_string())
        .filter(|host| !host.is_empty())
        .collect();
    SessionBuilder::new()
        .known_nodes(host_list)
        .connection_timeout(std::time::Duration::from_secs(30))
        .build()
        .await
        .context("connect to ScyllaDB")
}

pub async fn run_scylla_schema(session: &Session) -> Result<(), scylla::errors::ExecutionError> {
    session
        .query_unpaged(
            "CREATE KEYSPACE IF NOT EXISTS discord WITH replication = {'class': 'NetworkTopologyStrategy', 'datacenter1': '1'}",
            (),
        )
        .await?;
    session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS discord.messages (channel_id uuid, created_at_ms bigint, id uuid, author_id uuid, body text, edited_at_ms bigint, deleted_at_ms bigint, PRIMARY KEY ((channel_id), created_at_ms, id)) WITH CLUSTERING ORDER BY (created_at_ms DESC, id DESC)",
            (),
        )
        .await?;
    session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS discord.direct_messages (conversation_id uuid, created_at_ms bigint, id uuid, sender_id uuid, ciphertext blob, PRIMARY KEY ((conversation_id), created_at_ms, id)) WITH CLUSTERING ORDER BY (created_at_ms DESC, id DESC)",
            (),
        )
        .await?;
    match session
        .query_unpaged(
            "ALTER TABLE discord.messages ADD attachment_ids list<uuid>",
            (),
        )
        .await
    {
        Ok(_) => {}
        Err(error)
            if error.to_string().contains("already exists")
                || error
                    .to_string()
                    .contains("conflicts with an existing column") => {}
        Err(error) => return Err(error),
    }
    session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS discord.group_messages (conversation_id uuid, created_at_ms bigint, id uuid, sender_id uuid, ciphertext blob, PRIMARY KEY ((conversation_id), created_at_ms, id)) WITH CLUSTERING ORDER BY (created_at_ms DESC, id DESC)",
            (),
        )
        .await?;
    Ok(())
}

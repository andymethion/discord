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

async fn add_attachment_ids_column(
    session: &Session,
    table: &str,
) -> Result<(), scylla::errors::ExecutionError> {
    add_column_if_missing(session, table, "attachment_ids list<uuid>").await
}

async fn add_edited_at_column(
    session: &Session,
    table: &str,
) -> Result<(), scylla::errors::ExecutionError> {
    add_column_if_missing(session, table, "edited_at_ms bigint").await
}

async fn add_reply_to_column(
    session: &Session,
    table: &str,
) -> Result<(), scylla::errors::ExecutionError> {
    add_column_if_missing(session, table, "reply_to_id uuid").await
}

async fn add_column_if_missing(
    session: &Session,
    table: &str,
    column_definition: &str,
) -> Result<(), scylla::errors::ExecutionError> {
    match session
        .query_unpaged(format!("ALTER TABLE {table} ADD {column_definition}"), ())
        .await
    {
        Ok(_) => Ok(()),
        Err(error)
            if error.to_string().contains("already exists")
                || error
                    .to_string()
                    .contains("conflicts with an existing column") =>
        {
            Ok(())
        }
        Err(error) => Err(error),
    }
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
    add_attachment_ids_column(session, "discord.messages").await?;
    session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS discord.group_messages (conversation_id uuid, created_at_ms bigint, id uuid, sender_id uuid, ciphertext blob, PRIMARY KEY ((conversation_id), created_at_ms, id)) WITH CLUSTERING ORDER BY (created_at_ms DESC, id DESC)",
            (),
        )
        .await?;
    add_attachment_ids_column(session, "discord.direct_messages").await?;
    add_attachment_ids_column(session, "discord.group_messages").await?;
    add_reply_to_column(session, "discord.messages").await?;
    add_reply_to_column(session, "discord.direct_messages").await?;
    add_reply_to_column(session, "discord.group_messages").await?;
    add_edited_at_column(session, "discord.direct_messages").await?;
    add_edited_at_column(session, "discord.group_messages").await?;
    add_column_if_missing(session, "discord.messages", "webhook_name text").await?;
    Ok(())
}

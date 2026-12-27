use sqlx::PgPool;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct SearchHitRecord {
    pub message_id: Uuid,
    pub channel_id: Uuid,
    pub server_id: Uuid,
    pub author_id: Uuid,
    pub body: String,
    pub created_at_ms: i64,
    pub channel_name: String,
    pub author_display_name: String,
}

/// Inserts (or refreshes) the full-text index row for a plaintext channel
/// message. Encrypted messages are never indexed.
pub async fn index_message(
    pool: &PgPool,
    message_id: Uuid,
    channel_id: Uuid,
    server_id: Uuid,
    author_id: Uuid,
    body: &str,
    created_at_ms: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO message_index (message_id, channel_id, server_id, author_id, body, created_at_ms, search_vector) VALUES ($1, $2, $3, $4, $5, $6, to_tsvector('english', $5)) ON CONFLICT (message_id) DO UPDATE SET body = EXCLUDED.body, search_vector = EXCLUDED.search_vector",
    )
    .bind(message_id)
    .bind(channel_id)
    .bind(server_id)
    .bind(author_id)
    .bind(body)
    .bind(created_at_ms)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn update_indexed_message(
    pool: &PgPool,
    message_id: Uuid,
    body: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE message_index SET body = $2, search_vector = to_tsvector('english', $2) WHERE message_id = $1",
    )
    .bind(message_id)
    .bind(body)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn remove_indexed_message(pool: &PgPool, message_id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM message_index WHERE message_id = $1")
        .bind(message_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Full-text search within one server, newest matches first by rank then date.
pub async fn search_messages(
    pool: &PgPool,
    server_id: Uuid,
    query: &str,
    limit: i64,
) -> Result<Vec<SearchHitRecord>, sqlx::Error> {
    let limit = limit.clamp(1, 100);
    let hits = sqlx::query_as::<_, SearchHitRecord>(
        "SELECT m.message_id, m.channel_id, m.server_id, m.author_id, m.body, m.created_at_ms, c.name AS channel_name, u.display_name AS author_display_name FROM message_index m JOIN channels c ON c.id = m.channel_id JOIN users u ON u.id = m.author_id WHERE m.server_id = $1 AND m.search_vector @@ plainto_tsquery('english', $2) ORDER BY ts_rank(m.search_vector, plainto_tsquery('english', $2)) DESC, m.created_at_ms DESC LIMIT $3",
    )
    .bind(server_id)
    .bind(query)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(hits)
}

/// Full-text search restricted to the given channels (filtered by caller).
pub async fn search_messages_in_channels(
    pool: &PgPool,
    server_id: Uuid,
    channel_ids: &[Uuid],
    query: &str,
    limit: i64,
) -> Result<Vec<SearchHitRecord>, sqlx::Error> {
    let limit = limit.clamp(1, 100);
    if channel_ids.is_empty() {
        return Ok(Vec::new());
    }
    let hits = sqlx::query_as::<_, SearchHitRecord>(
        "SELECT m.message_id, m.channel_id, m.server_id, m.author_id, m.body, m.created_at_ms, c.name AS channel_name, u.display_name AS author_display_name FROM message_index m JOIN channels c ON c.id = m.channel_id JOIN users u ON u.id = m.author_id WHERE m.server_id = $1 AND m.channel_id = ANY($2) AND m.search_vector @@ plainto_tsquery('english', $3) ORDER BY ts_rank(m.search_vector, plainto_tsquery('english', $3)) DESC, m.created_at_ms DESC LIMIT $4",
    )
    .bind(server_id)
    .bind(channel_ids)
    .bind(query)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(hits)
}

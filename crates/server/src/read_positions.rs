use sqlx::PgPool;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct ReadPositionRecord {
    pub context_kind: String,
    pub context_id: Uuid,
    pub last_read_at_ms: i64,
}

/// Moves the read position forward. Older timestamps are ignored so the
/// position never regresses.
pub async fn mark_read(
    pool: &PgPool,
    user_id: Uuid,
    context_kind: &str,
    context_id: Uuid,
    last_read_at_ms: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO read_positions (user_id, context_kind, context_id, last_read_at_ms) VALUES ($1, $2, $3, $4) ON CONFLICT (user_id, context_kind, context_id) DO UPDATE SET last_read_at_ms = GREATEST(read_positions.last_read_at_ms, EXCLUDED.last_read_at_ms), updated_at = now() WHERE EXCLUDED.last_read_at_ms > read_positions.last_read_at_ms",
    )
    .bind(user_id)
    .bind(context_kind)
    .bind(context_id)
    .bind(last_read_at_ms)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn get_read_position(
    pool: &PgPool,
    user_id: Uuid,
    context_kind: &str,
    context_id: Uuid,
) -> Result<Option<i64>, sqlx::Error> {
    let position: Option<i64> = sqlx::query_scalar(
        "SELECT last_read_at_ms FROM read_positions WHERE user_id = $1 AND context_kind = $2 AND context_id = $3",
    )
    .bind(user_id)
    .bind(context_kind)
    .bind(context_id)
    .fetch_optional(pool)
    .await?;
    Ok(position)
}

pub async fn list_read_positions(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Vec<ReadPositionRecord>, sqlx::Error> {
    let positions = sqlx::query_as::<_, ReadPositionRecord>(
        "SELECT context_kind, context_id, last_read_at_ms FROM read_positions WHERE user_id = $1 ORDER BY context_kind, context_id",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    Ok(positions)
}

use scylla::client::session::Session;
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct ReadPositionRecord {
    pub context_kind: String,
    pub context_id: Uuid,
    pub last_read_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UnreadCount {
    pub context_kind: String,
    pub context_id: Uuid,
    pub server_id: Option<Uuid>,
    pub unread_count: i64,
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

const UNREAD_CAP: i32 = 1001;

async fn count_after(
    scylla: &Session,
    query: &str,
    params: (Uuid, i64, i32),
) -> Result<i64, String> {
    let result = scylla
        .query_unpaged(query, params)
        .await
        .map_err(|error| error.to_string())?;
    let rows_result = result
        .into_rows_result()
        .map_err(|error| error.to_string())?;
    let rows = rows_result
        .rows::<(i64,)>()
        .map_err(|error| error.to_string())?;
    let mut count = 0i64;
    for row in rows {
        row.map_err(|error| error.to_string())?;
        count += 1;
    }
    Ok(count)
}

struct ChannelContext {
    channel_id: Uuid,
    encrypted: bool,
    joined_at_ms: i64,
}

/// Computes unread counters for every channel, direct conversation and group
/// the user belongs to. Counts are capped at 1001 stored messages.
pub async fn unread_counts(
    pool: &PgPool,
    scylla: &Session,
    user_id: Uuid,
) -> Result<Vec<UnreadCount>, String> {
    let positions = list_read_positions(pool, user_id)
        .await
        .map_err(|error| error.to_string())?;
    let position_of = |kind: &str, id: Uuid| -> i64 {
        positions
            .iter()
            .find(|record| record.context_kind == kind && record.context_id == id)
            .map(|record| record.last_read_at_ms)
            .unwrap_or(0)
    };

    let mut counts = Vec::new();

    let channels: Vec<(Uuid, String, i64, Uuid)> = sqlx::query_as(
        "SELECT c.id, s.encryption_mode, (extract(epoch from m.joined_at) * 1000)::bigint, s.id FROM channels c JOIN servers s ON s.id = c.server_id JOIN server_members m ON m.server_id = s.id WHERE m.user_id = $1 ORDER BY c.created_at, c.id",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
    .map_err(|error| error.to_string())?;

    for (channel_id, mode, joined_at_ms, server_id) in channels {
        let context = ChannelContext {
            channel_id,
            encrypted: mode == "encrypted",
            joined_at_ms,
        };
        let since = if context.encrypted {
            position_of("channel", context.channel_id).max(context.joined_at_ms)
        } else {
            position_of("channel", context.channel_id)
        };
        let count = if context.encrypted {
            count_after(
                scylla,
                "SELECT created_at_ms FROM discord.group_messages WHERE conversation_id = ? AND created_at_ms > ? ORDER BY created_at_ms DESC LIMIT ?",
                (context.channel_id, since, UNREAD_CAP),
            )
            .await?
        } else {
            count_after(
                scylla,
                "SELECT created_at_ms FROM discord.messages WHERE channel_id = ? AND created_at_ms > ? AND deleted_at_ms IS NULL ORDER BY created_at_ms DESC LIMIT ? ALLOW FILTERING",
                (context.channel_id, since, UNREAD_CAP),
            )
            .await?
        };
        counts.push(UnreadCount {
            context_kind: "channel".to_string(),
            context_id: context.channel_id,
            server_id: Some(server_id),
            unread_count: count,
        });
    }

    let direct_ids: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM direct_conversations WHERE user_a_id = $1 OR user_b_id = $1 ORDER BY id",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
    .map_err(|error| error.to_string())?;

    for conversation_id in direct_ids {
        let count = count_after(
            scylla,
            "SELECT created_at_ms FROM discord.direct_messages WHERE conversation_id = ? AND created_at_ms > ? ORDER BY created_at_ms DESC LIMIT ?",
            (
                conversation_id,
                position_of("direct", conversation_id),
                UNREAD_CAP,
            ),
        )
        .await?;
        counts.push(UnreadCount {
            context_kind: "direct".to_string(),
            context_id: conversation_id,
            server_id: None,
            unread_count: count,
        });
    }

    let group_ids: Vec<Uuid> = sqlx::query_scalar(
        "SELECT conversation_id FROM group_participants WHERE user_id = $1 ORDER BY conversation_id",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
    .map_err(|error| error.to_string())?;

    for group_id in group_ids {
        let count = count_after(
            scylla,
            "SELECT created_at_ms FROM discord.group_messages WHERE conversation_id = ? AND created_at_ms > ? ORDER BY created_at_ms DESC LIMIT ?",
            (group_id, position_of("group", group_id), UNREAD_CAP),
        )
        .await?;
        counts.push(UnreadCount {
            context_kind: "group".to_string(),
            context_id: group_id,
            server_id: None,
            unread_count: count,
        });
    }

    Ok(counts)
}

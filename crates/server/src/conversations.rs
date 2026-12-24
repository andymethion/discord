use sqlx::PgPool;
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum ConversationError {
    #[error("invalid {field}: {message}")]
    Validation {
        field: &'static str,
        message: String,
    },
    #[error("conversation not found")]
    NotFound,
    #[error("forbidden")]
    Forbidden,
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct DirectConversationRecord {
    pub id: Uuid,
    pub user_a_id: Uuid,
    pub user_b_id: Uuid,
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct PendingWelcomeRecord {
    pub id: Uuid,
    pub conversation_id: Uuid,
    pub sender_user_id: Uuid,
    pub welcome_bytes: Vec<u8>,
    pub commit_bytes: Vec<u8>,
}

fn canonical_pair(first: Uuid, second: Uuid) -> (Uuid, Uuid) {
    if first < second {
        (first, second)
    } else {
        (second, first)
    }
}

pub async fn create_or_get_direct_conversation(
    pool: &PgPool,
    current_user_id: Uuid,
    peer_user_id: Uuid,
) -> Result<DirectConversationRecord, ConversationError> {
    if current_user_id == peer_user_id {
        return Err(ConversationError::Validation {
            field: "peer_user_id",
            message: "must be a different user".to_string(),
        });
    }
    let (user_a_id, user_b_id) = canonical_pair(current_user_id, peer_user_id);

    let record = sqlx::query_as::<_, DirectConversationRecord>(
        "INSERT INTO direct_conversations (user_a_id, user_b_id) VALUES ($1, $2) ON CONFLICT (user_a_id, user_b_id) DO UPDATE SET user_a_id = EXCLUDED.user_a_id RETURNING id, user_a_id, user_b_id",
    )
    .bind(user_a_id)
    .bind(user_b_id)
    .fetch_one(pool)
    .await?;
    Ok(record)
}

pub async fn store_welcome(
    pool: &PgPool,
    conversation_id: Uuid,
    sender_user_id: Uuid,
    recipient_user_id: Uuid,
    welcome_bytes: &[u8],
    commit_bytes: &[u8],
) -> Result<Uuid, ConversationError> {
    let pair: Option<(Uuid, Uuid)> =
        sqlx::query_as("SELECT user_a_id, user_b_id FROM direct_conversations WHERE id = $1")
            .bind(conversation_id)
            .fetch_optional(pool)
            .await?;

    let Some((user_a_id, user_b_id)) = pair else {
        return Err(ConversationError::NotFound);
    };
    let participants = [user_a_id, user_b_id];
    if !participants.contains(&sender_user_id) {
        return Err(ConversationError::Forbidden);
    }
    let expected_recipient = if sender_user_id == user_a_id {
        user_b_id
    } else {
        user_a_id
    };
    if recipient_user_id != expected_recipient {
        return Err(ConversationError::Validation {
            field: "recipient_user_id",
            message: "must be the other participant".to_string(),
        });
    }

    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO direct_welcomes (conversation_id, sender_user_id, recipient_user_id, welcome_bytes, commit_bytes) VALUES ($1, $2, $3, $4, $5) RETURNING id",
    )
    .bind(conversation_id)
    .bind(sender_user_id)
    .bind(recipient_user_id)
    .bind(welcome_bytes)
    .bind(commit_bytes)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

pub async fn list_pending_welcomes(
    pool: &PgPool,
    recipient_user_id: Uuid,
) -> Result<Vec<PendingWelcomeRecord>, ConversationError> {
    let rows = sqlx::query_as::<_, PendingWelcomeRecord>(
        "SELECT id, conversation_id, sender_user_id, welcome_bytes, commit_bytes FROM direct_welcomes WHERE recipient_user_id = $1 AND consumed_at IS NULL ORDER BY created_at",
    )
    .bind(recipient_user_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn mark_welcome_consumed(
    pool: &PgPool,
    welcome_id: Uuid,
    recipient_user_id: Uuid,
) -> Result<bool, ConversationError> {
    let result =
        sqlx::query("UPDATE direct_welcomes SET consumed_at = now() WHERE id = $1 AND recipient_user_id = $2 AND consumed_at IS NULL")
            .bind(welcome_id)
            .bind(recipient_user_id)
            .execute(pool)
            .await?;
    Ok(result.rows_affected() > 0)
}

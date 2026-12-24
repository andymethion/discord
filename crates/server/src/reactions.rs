use sqlx::PgPool;
use uuid::Uuid;

#[derive(Debug, thiserror::Error)]
pub enum ReactionError {
    #[error("invalid {field}: {message}")]
    Validation {
        field: &'static str,
        message: String,
    },
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct ReactionRecord {
    pub user_id: Uuid,
    pub context_kind: String,
    pub context_id: Uuid,
    pub message_id: Uuid,
    pub emoji: String,
}

pub fn validate_emoji(emoji: &str) -> Result<String, ReactionError> {
    let trimmed = emoji.trim();
    let char_count = trimmed.chars().count();
    let valid = (1..=16).contains(&char_count)
        && trimmed
            .chars()
            .all(|ch| !ch.is_whitespace() && !ch.is_control());
    if valid {
        Ok(trimmed.to_string())
    } else {
        Err(ReactionError::Validation {
            field: "emoji",
            message: "must be 1-16 characters without whitespace".to_string(),
        })
    }
}

pub async fn add_reaction(
    pool: &PgPool,
    user_id: Uuid,
    context_kind: &str,
    context_id: Uuid,
    message_id: Uuid,
    emoji: &str,
) -> Result<ReactionRecord, ReactionError> {
    let emoji = validate_emoji(emoji)?;
    let record = sqlx::query_as::<_, ReactionRecord>(
        "INSERT INTO reactions (user_id, context_kind, context_id, message_id, emoji) VALUES ($1, $2, $3, $4, $5) ON CONFLICT (user_id, context_kind, context_id, message_id, emoji) DO NOTHING RETURNING user_id, context_kind, context_id, message_id, emoji",
    )
    .bind(user_id)
    .bind(context_kind)
    .bind(context_id)
    .bind(message_id)
    .bind(&emoji)
    .fetch_optional(pool)
    .await?;
    match record {
        Some(record) => Ok(record),
        None => Ok(ReactionRecord {
            user_id,
            context_kind: context_kind.to_string(),
            context_id,
            message_id,
            emoji,
        }),
    }
}

pub async fn remove_reaction(
    pool: &PgPool,
    user_id: Uuid,
    context_kind: &str,
    context_id: Uuid,
    message_id: Uuid,
    emoji: &str,
) -> Result<(), ReactionError> {
    let emoji = validate_emoji(emoji)?;
    sqlx::query(
        "DELETE FROM reactions WHERE user_id = $1 AND context_kind = $2 AND context_id = $3 AND message_id = $4 AND emoji = $5",
    )
    .bind(user_id)
    .bind(context_kind)
    .bind(context_id)
    .bind(message_id)
    .bind(&emoji)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn list_reactions_for_context(
    pool: &PgPool,
    context_kind: &str,
    context_id: Uuid,
) -> Result<Vec<ReactionRecord>, ReactionError> {
    let records = sqlx::query_as::<_, ReactionRecord>(
        "SELECT user_id, context_kind, context_id, message_id, emoji FROM reactions WHERE context_kind = $1 AND context_id = $2 ORDER BY created_at, user_id, emoji",
    )
    .bind(context_kind)
    .bind(context_id)
    .fetch_all(pool)
    .await?;
    Ok(records)
}

#[cfg(test)]
mod tests {
    use super::validate_emoji;

    #[test]
    fn emoji_validation_accepts_single_and_sequence_emoji() {
        assert!(validate_emoji("👍").is_ok());
        assert!(validate_emoji("❤️").is_ok());
        assert!(validate_emoji("👨‍👩‍👧").is_ok());
    }

    #[test]
    fn emoji_validation_rejects_empty_and_spaced_input() {
        assert!(validate_emoji("").is_err());
        assert!(validate_emoji("   ").is_err());
        assert!(validate_emoji("a b").is_err());
        assert!(validate_emoji(&"x".repeat(17)).is_err());
    }
}

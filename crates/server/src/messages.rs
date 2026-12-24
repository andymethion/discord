use crate::servers::{get_server_with_role, ServerError};
use scylla::client::session::Session;
use sqlx::PgPool;
use std::time::{SystemTime, UNIX_EPOCH};
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum MessageError {
    #[error("invalid {field}: {message}")]
    Validation {
        field: &'static str,
        message: String,
    },
    #[error("channel not found")]
    ChannelNotFound,
    #[error("forbidden")]
    Forbidden,
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("message store error: {0}")]
    Store(#[from] scylla::errors::ExecutionError),
}

#[derive(Debug, Clone, PartialEq)]
pub struct MessageRecord {
    pub id: Uuid,
    pub channel_id: Uuid,
    pub author_id: Uuid,
    pub body: String,
    pub created_at_ms: i64,
}

pub fn validate_message_body(body: &str) -> Result<String, MessageError> {
    let trimmed = body.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 4000 {
        return Err(MessageError::Validation {
            field: "body",
            message: "must be 1-4000 characters".to_string(),
        });
    }
    Ok(trimmed.to_string())
}

pub async fn send_message(
    pool: &PgPool,
    scylla: &Session,
    channel_id: Uuid,
    author_id: Uuid,
    body: &str,
) -> Result<MessageRecord, MessageError> {
    let body = validate_message_body(body)?;

    let server_id: Option<Uuid> =
        sqlx::query_scalar("SELECT server_id FROM channels WHERE id = $1")
            .bind(channel_id)
            .fetch_optional(pool)
            .await?;
    let Some(server_id) = server_id else {
        return Err(MessageError::ChannelNotFound);
    };

    get_server_with_role(pool, server_id, author_id)
        .await
        .map_err(|error| match error {
            ServerError::Forbidden => MessageError::Forbidden,
            ServerError::Database(db_error) => MessageError::Database(db_error),
            other => MessageError::Validation {
                field: "channel_id",
                message: other.to_string(),
            },
        })?;

    let created_at_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| MessageError::Validation {
            field: "created_at",
            message: "clock is before the Unix epoch".to_string(),
        })?
        .as_millis() as i64;
    let id = Uuid::now_v7();

    scylla
        .query_unpaged(
            "INSERT INTO discord.messages (channel_id, created_at_ms, id, author_id, body) VALUES (?, ?, ?, ?, ?)",
            (channel_id, created_at_ms, id, author_id, body.clone()),
        )
        .await?;

    Ok(MessageRecord {
        id,
        channel_id,
        author_id,
        body,
        created_at_ms,
    })
}

#[cfg(test)]
mod tests {
    use super::validate_message_body;

    #[test]
    fn body_is_trimmed_and_length_checked() {
        assert_eq!(validate_message_body("  hello  ").unwrap(), "hello");
        assert!(validate_message_body("   ").is_err());
        assert!(validate_message_body(&"x".repeat(4001)).is_err());
        assert!(validate_message_body(&"x".repeat(4000)).is_ok());
    }
}

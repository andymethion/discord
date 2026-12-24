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
    #[error("message not found")]
    MessageNotFound,
    #[error("forbidden")]
    Forbidden,
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("message store error: {0}")]
    Store(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct MessageRecord {
    pub id: Uuid,
    pub channel_id: Uuid,
    pub author_id: Uuid,
    pub body: String,
    pub created_at_ms: i64,
    pub edited_at_ms: Option<i64>,
    pub deleted_at_ms: Option<i64>,
    pub attachment_ids: Vec<Uuid>,
    pub reply_to_id: Option<Uuid>,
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
    send_message_with_attachments(pool, scylla, channel_id, author_id, body, &[], None).await
}

pub async fn send_message_with_attachments(
    pool: &PgPool,
    scylla: &Session,
    channel_id: Uuid,
    author_id: Uuid,
    body: &str,
    attachment_ids: &[Uuid],
    reply_to_id: Option<Uuid>,
) -> Result<MessageRecord, MessageError> {
    let body = validate_message_body(body)?;

    let server_id = require_channel_member(pool, channel_id, author_id).await?;
    crate::servers::require_permission(
        pool,
        server_id,
        author_id,
        discord_core::servers::PERM_SEND_MESSAGES,
    )
    .await
    .map_err(|error| match error {
        crate::servers::ServerError::Forbidden => MessageError::Forbidden,
        crate::servers::ServerError::Database(db_error) => MessageError::Database(db_error),
        other => MessageError::Store(other.to_string()),
    })?;

    for file_id in attachment_ids {
        let file = crate::files::get_file(pool, *file_id).await?;
        let valid = file.as_ref().is_some_and(|file| {
            file.uploader_id == author_id
                && file.context_kind == "channel"
                && file.context_id == channel_id
        });
        if !valid {
            return Err(MessageError::Validation {
                field: "attachment_ids",
                message: "each attachment must be a file uploaded to this channel by the author"
                    .to_string(),
            });
        }
    }

    if let Some(target_id) = reply_to_id {
        require_reply_target(scylla, channel_id, target_id).await?;
    }

    let record = insert_message_record(
        scylla,
        channel_id,
        author_id,
        body,
        attachment_ids.to_vec(),
        reply_to_id,
    )
    .await?;
    for file_id in attachment_ids {
        crate::files::link_file_to_message(pool, *file_id, record.id).await?;
    }
    crate::search_index::index_message(
        pool,
        record.id,
        channel_id,
        server_id,
        author_id,
        &record.body,
        record.created_at_ms,
    )
    .await?;
    Ok(record)
}

pub async fn send_message_in_server(
    pool: &PgPool,
    scylla: &Session,
    server_id: Uuid,
    channel_id: Uuid,
    author_id: Uuid,
    body: &str,
    attachment_ids: &[Uuid],
    reply_to_id: Option<Uuid>,
) -> Result<MessageRecord, MessageError> {
    let owner_server_id = require_channel_member(pool, channel_id, author_id).await?;
    if owner_server_id != server_id {
        return Err(MessageError::ChannelNotFound);
    }
    send_message_with_attachments(
        pool,
        scylla,
        channel_id,
        author_id,
        body,
        attachment_ids,
        reply_to_id,
    )
    .await
}

async fn require_reply_target(
    scylla: &Session,
    channel_id: Uuid,
    target_id: Uuid,
) -> Result<(), MessageError> {
    let result = scylla
        .query_unpaged(
            "SELECT deleted_at_ms FROM discord.messages WHERE channel_id = ? AND id = ? LIMIT 1 ALLOW FILTERING",
            (channel_id, target_id),
        )
        .await
        .map_err(|error| MessageError::Store(error.to_string()))?;
    let rows_result = result
        .into_rows_result()
        .map_err(|error| MessageError::Store(error.to_string()))?;
    let mut rows = rows_result
        .rows::<(Option<i64>,)>()
        .map_err(|error| MessageError::Store(error.to_string()))?;
    let found = match rows.next() {
        Some(Ok((deleted_at_ms,))) => deleted_at_ms.is_none(),
        Some(Err(error)) => return Err(MessageError::Store(error.to_string())),
        None => false,
    };
    if found {
        Ok(())
    } else {
        Err(MessageError::Validation {
            field: "reply_to_id",
            message: "must reference an existing message in this channel".to_string(),
        })
    }
}

async fn insert_message_record(
    scylla: &Session,
    channel_id: Uuid,
    author_id: Uuid,
    body: String,
    attachment_ids: Vec<Uuid>,
    reply_to_id: Option<Uuid>,
) -> Result<MessageRecord, MessageError> {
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
            "INSERT INTO discord.messages (channel_id, created_at_ms, id, author_id, body, attachment_ids, reply_to_id) VALUES (?, ?, ?, ?, ?, ?, ?)",
            (
                channel_id,
                created_at_ms,
                id,
                author_id,
                body.clone(),
                attachment_ids.clone(),
                reply_to_id,
            ),
        )
        .await
        .map_err(|error| MessageError::Store(error.to_string()))?;

    Ok(MessageRecord {
        id,
        channel_id,
        author_id,
        body,
        created_at_ms,
        edited_at_ms: None,
        deleted_at_ms: None,
        attachment_ids,
        reply_to_id,
    })
}

pub fn normalize_limit(limit: Option<u32>) -> Result<u32, MessageError> {
    Ok(limit.unwrap_or(50).clamp(1, 100))
}

async fn require_channel_member(
    pool: &PgPool,
    channel_id: Uuid,
    actor_id: Uuid,
) -> Result<Uuid, MessageError> {
    let server_id: Option<Uuid> =
        sqlx::query_scalar("SELECT server_id FROM channels WHERE id = $1")
            .bind(channel_id)
            .fetch_optional(pool)
            .await?;
    let Some(server_id) = server_id else {
        return Err(MessageError::ChannelNotFound);
    };

    let membership = get_server_with_role(pool, server_id, actor_id)
        .await
        .map_err(|error| match error {
            ServerError::Forbidden => MessageError::Forbidden,
            ServerError::Database(db_error) => MessageError::Database(db_error),
            other => MessageError::Validation {
                field: "channel_id",
                message: other.to_string(),
            },
        })?;

    let accessible =
        crate::servers::channel_accessible_by(pool, channel_id, actor_id, &membership.role)
            .await
            .map_err(|error| match error {
                ServerError::Database(db_error) => MessageError::Database(db_error),
                other => MessageError::Store(other.to_string()),
            })?;
    if !accessible {
        return Err(MessageError::Forbidden);
    }

    Ok(server_id)
}

/// Newest messages first. `before_ms` restricts to messages strictly older
/// than that Unix-millis timestamp, used as the pagination cursor.
pub async fn list_messages(
    pool: &PgPool,
    scylla: &Session,
    channel_id: Uuid,
    actor_id: Uuid,
    limit: u32,
    before_ms: Option<i64>,
) -> Result<Vec<MessageRecord>, MessageError> {
    require_channel_member(pool, channel_id, actor_id).await?;
    let limit = normalize_limit(Some(limit))? as i32;

    let result = match before_ms {
        Some(before_ms) => {
            scylla
                .query_unpaged(
                    "SELECT id, channel_id, author_id, body, created_at_ms, edited_at_ms, deleted_at_ms, attachment_ids, reply_to_id FROM discord.messages WHERE channel_id = ? AND created_at_ms < ? AND deleted_at_ms IS NULL ORDER BY created_at_ms DESC, id DESC LIMIT ? ALLOW FILTERING",
                    (channel_id, before_ms, limit),
                )
                .await
        }
        None => {
            scylla
                .query_unpaged(
                    "SELECT id, channel_id, author_id, body, created_at_ms, edited_at_ms, deleted_at_ms, attachment_ids, reply_to_id FROM discord.messages WHERE channel_id = ? AND deleted_at_ms IS NULL ORDER BY created_at_ms DESC, id DESC LIMIT ? ALLOW FILTERING",
                    (channel_id, limit),
                )
                .await
        }
    }
    .map_err(|error| MessageError::Store(error.to_string()))?;

    let rows_result = result
        .into_rows_result()
        .map_err(|error| MessageError::Store(error.to_string()))?;
    let rows = rows_result
        .rows::<(
            Uuid,
            Uuid,
            Uuid,
            String,
            i64,
            Option<i64>,
            Option<i64>,
            Option<Vec<Uuid>>,
            Option<Uuid>,
        )>()
        .map_err(|error| MessageError::Store(error.to_string()))?;

    let mut messages = Vec::new();
    for row in rows {
        let (
            id,
            channel_id,
            author_id,
            body,
            created_at_ms,
            edited_at_ms,
            deleted_at_ms,
            attachment_ids,
            reply_to_id,
        ) = row.map_err(|error| MessageError::Store(error.to_string()))?;
        messages.push(MessageRecord {
            id,
            channel_id,
            author_id,
            body,
            created_at_ms,
            edited_at_ms,
            deleted_at_ms,
            attachment_ids: attachment_ids.unwrap_or_default(),
            reply_to_id,
        });
    }
    Ok(messages)
}

pub async fn list_messages_in_server(
    pool: &PgPool,
    scylla: &Session,
    server_id: Uuid,
    channel_id: Uuid,
    actor_id: Uuid,
    limit: u32,
    before_ms: Option<i64>,
) -> Result<Vec<MessageRecord>, MessageError> {
    let owner_server_id = require_channel_member(pool, channel_id, actor_id).await?;
    if owner_server_id != server_id {
        return Err(MessageError::ChannelNotFound);
    }
    list_messages(pool, scylla, channel_id, actor_id, limit, before_ms).await
}

pub async fn user_can_read_channel(
    pool: &PgPool,
    channel_id: Uuid,
    actor_id: Uuid,
) -> Result<bool, MessageError> {
    match require_channel_member(pool, channel_id, actor_id).await {
        Ok(_) => Ok(true),
        Err(MessageError::Forbidden | MessageError::ChannelNotFound) => Ok(false),
        Err(error) => Err(error),
    }
}

pub async fn edit_message(
    pool: &PgPool,
    scylla: &Session,
    channel_id: Uuid,
    message_id: Uuid,
    actor_id: Uuid,
    new_body: &str,
) -> Result<MessageRecord, MessageError> {
    let body = validate_message_body(new_body)?;
    require_channel_member(pool, channel_id, actor_id).await?;
    edit_message_record(pool, scylla, channel_id, message_id, actor_id, body).await
}

pub async fn edit_message_in_server(
    pool: &PgPool,
    scylla: &Session,
    server_id: Uuid,
    channel_id: Uuid,
    message_id: Uuid,
    actor_id: Uuid,
    new_body: &str,
) -> Result<MessageRecord, MessageError> {
    let body = validate_message_body(new_body)?;
    let owner_server_id = require_channel_member(pool, channel_id, actor_id).await?;
    if owner_server_id != server_id {
        return Err(MessageError::ChannelNotFound);
    }
    edit_message_record(pool, scylla, channel_id, message_id, actor_id, body).await
}

async fn edit_message_record(
    pool: &PgPool,
    scylla: &Session,
    channel_id: Uuid,
    message_id: Uuid,
    actor_id: Uuid,
    body: String,
) -> Result<MessageRecord, MessageError> {
    let rows_result = scylla
        .query_unpaged(
            "SELECT id, channel_id, author_id, body, created_at_ms, edited_at_ms, deleted_at_ms, attachment_ids, reply_to_id FROM discord.messages WHERE channel_id = ? AND id = ? ALLOW FILTERING",
            (channel_id, message_id),
        )
        .await
        .map_err(|error| MessageError::Store(error.to_string()))?
        .into_rows_result()
        .map_err(|error| MessageError::Store(error.to_string()))?;
    let existing = rows_result
        .rows::<(
            Uuid,
            Uuid,
            Uuid,
            String,
            i64,
            Option<i64>,
            Option<i64>,
            Option<Vec<Uuid>>,
            Option<Uuid>,
        )>()
        .map_err(|error| MessageError::Store(error.to_string()))?
        .next()
        .transpose()
        .map_err(|error| MessageError::Store(error.to_string()))?;

    let Some((
        id,
        channel_id,
        author_id,
        _old_body,
        created_at_ms,
        _edited,
        deleted_at_ms,
        attachment_ids,
        reply_to_id,
    )) = existing
    else {
        return Err(MessageError::MessageNotFound);
    };
    if deleted_at_ms.is_some() {
        return Err(MessageError::MessageNotFound);
    }
    if author_id != actor_id {
        return Err(MessageError::Forbidden);
    }

    let edited_at_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| MessageError::Validation {
            field: "created_at",
            message: "clock is before the Unix epoch".to_string(),
        })?
        .as_millis() as i64;

    scylla
        .query_unpaged(
            "UPDATE discord.messages SET body = ?, edited_at_ms = ? WHERE channel_id = ? AND created_at_ms = ? AND id = ?",
            (body.clone(), edited_at_ms, channel_id, created_at_ms, id),
        )
        .await
        .map_err(|error| MessageError::Store(error.to_string()))?;

    crate::search_index::update_indexed_message(pool, id, &body).await?;

    Ok(MessageRecord {
        id,
        channel_id,
        author_id,
        body,
        created_at_ms,
        edited_at_ms: Some(edited_at_ms),
        deleted_at_ms: None,
        attachment_ids: attachment_ids.unwrap_or_default(),
        reply_to_id,
    })
}

pub async fn delete_message(
    pool: &PgPool,
    scylla: &Session,
    channel_id: Uuid,
    message_id: Uuid,
    actor_id: Uuid,
) -> Result<MessageRecord, MessageError> {
    require_channel_member(pool, channel_id, actor_id).await?;
    delete_message_record(pool, scylla, channel_id, message_id, actor_id).await
}

pub async fn delete_message_in_server(
    pool: &PgPool,
    scylla: &Session,
    server_id: Uuid,
    channel_id: Uuid,
    message_id: Uuid,
    actor_id: Uuid,
) -> Result<MessageRecord, MessageError> {
    let owner_server_id = require_channel_member(pool, channel_id, actor_id).await?;
    if owner_server_id != server_id {
        return Err(MessageError::ChannelNotFound);
    }
    delete_message_record(pool, scylla, channel_id, message_id, actor_id).await
}

async fn delete_message_record(
    pool: &PgPool,
    scylla: &Session,
    channel_id: Uuid,
    message_id: Uuid,
    actor_id: Uuid,
) -> Result<MessageRecord, MessageError> {
    let rows_result = scylla
        .query_unpaged(
            "SELECT id, channel_id, author_id, body, created_at_ms, edited_at_ms, deleted_at_ms, attachment_ids, reply_to_id FROM discord.messages WHERE channel_id = ? AND id = ? ALLOW FILTERING",
            (channel_id, message_id),
        )
        .await
        .map_err(|error| MessageError::Store(error.to_string()))?
        .into_rows_result()
        .map_err(|error| MessageError::Store(error.to_string()))?;
    let existing = rows_result
        .rows::<(
            Uuid,
            Uuid,
            Uuid,
            String,
            i64,
            Option<i64>,
            Option<i64>,
            Option<Vec<Uuid>>,
            Option<Uuid>,
        )>()
        .map_err(|error| MessageError::Store(error.to_string()))?
        .next()
        .transpose()
        .map_err(|error| MessageError::Store(error.to_string()))?;

    let Some((
        id,
        channel_id,
        author_id,
        body,
        created_at_ms,
        edited_at_ms,
        deleted_at_ms,
        attachment_ids,
        reply_to_id,
    )) = existing
    else {
        return Err(MessageError::MessageNotFound);
    };
    if deleted_at_ms.is_some() {
        return Err(MessageError::MessageNotFound);
    }
    if author_id != actor_id {
        return Err(MessageError::Forbidden);
    }

    let deleted_at_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| MessageError::Validation {
            field: "created_at",
            message: "clock is before the Unix epoch".to_string(),
        })?
        .as_millis() as i64;

    scylla
        .query_unpaged(
            "UPDATE discord.messages SET deleted_at_ms = ? WHERE channel_id = ? AND created_at_ms = ? AND id = ?",
            (deleted_at_ms, channel_id, created_at_ms, id),
        )
        .await
        .map_err(|error| MessageError::Store(error.to_string()))?;

    crate::search_index::remove_indexed_message(pool, id).await?;

    Ok(MessageRecord {
        id,
        channel_id,
        author_id,
        body,
        created_at_ms,
        edited_at_ms,
        deleted_at_ms: Some(deleted_at_ms),
        attachment_ids: attachment_ids.unwrap_or_default(),
        reply_to_id,
    })
}

#[cfg(test)]
mod tests {
    use super::{normalize_limit, validate_message_body};

    #[test]
    fn limit_defaults_and_clamps() {
        assert_eq!(normalize_limit(None).unwrap(), 50);
        assert_eq!(normalize_limit(Some(0)).unwrap(), 1);
        assert_eq!(normalize_limit(Some(500)).unwrap(), 100);
        assert_eq!(normalize_limit(Some(10)).unwrap(), 10);
    }

    #[test]
    fn body_is_trimmed_and_length_checked() {
        assert_eq!(validate_message_body("  hello  ").unwrap(), "hello");
        assert!(validate_message_body("   ").is_err());
        assert!(validate_message_body(&"x".repeat(4001)).is_err());
        assert!(validate_message_body(&"x".repeat(4000)).is_ok());
    }
}

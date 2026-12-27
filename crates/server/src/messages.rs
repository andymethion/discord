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
    pub webhook_name: Option<String>,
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

    crate::servers::check_slowmode(pool, server_id, channel_id, author_id)
        .await
        .map_err(|error| match error {
            crate::servers::ServerError::Validation { field, message } => {
                MessageError::Validation { field, message }
            }
            crate::servers::ServerError::Forbidden => MessageError::Forbidden,
            crate::servers::ServerError::Database(db_error) => MessageError::Database(db_error),
            other => MessageError::Store(other.to_string()),
        })?;
    crate::servers::check_channel_lock(pool, server_id, channel_id, author_id)
        .await
        .map_err(|error| match error {
            crate::servers::ServerError::Validation { field, message } => {
                MessageError::Validation { field, message }
            }
            crate::servers::ServerError::Forbidden => MessageError::Forbidden,
            crate::servers::ServerError::Database(db_error) => MessageError::Database(db_error),
            other => MessageError::Store(other.to_string()),
        })?;
    crate::servers::require_not_timed_out(pool, server_id, author_id)
        .await
        .map_err(|error| match error {
            crate::servers::ServerError::Validation { field, message } => {
                MessageError::Validation { field, message }
            }
            crate::servers::ServerError::Forbidden => MessageError::Forbidden,
            crate::servers::ServerError::Database(db_error) => MessageError::Database(db_error),
            other => MessageError::Store(other.to_string()),
        })?;
    if discord_core::messages::contains_mass_mention(&body) {
        crate::servers::require_permission(
            pool,
            server_id,
            author_id,
            discord_core::servers::PERM_MENTION_EVERYONE,
        )
        .await
        .map_err(|error| match error {
            crate::servers::ServerError::Validation { field, message } => {
                MessageError::Validation { field, message }
            }
            crate::servers::ServerError::Forbidden => MessageError::Forbidden,
            crate::servers::ServerError::Database(db_error) => MessageError::Database(db_error),
            other => MessageError::Store(other.to_string()),
        })?;
    }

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
        None,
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
    crate::servers::record_channel_send(pool, channel_id, author_id)
        .await
        .map_err(|error| match error {
            crate::servers::ServerError::Database(db_error) => MessageError::Database(db_error),
            other => MessageError::Store(other.to_string()),
        })?;
    Ok(record)
}

pub async fn send_webhook_message(
    pool: &PgPool,
    scylla: &Session,
    server_id: Uuid,
    channel_id: Uuid,
    actor_id: Uuid,
    webhook_name: &str,
    content: &str,
) -> Result<MessageRecord, MessageError> {
    let body = validate_message_body(content)?;
    let owner_server_id = require_channel_member(pool, channel_id, actor_id).await?;
    if owner_server_id != server_id {
        return Err(MessageError::ChannelNotFound);
    }
    crate::servers::check_channel_lock(pool, server_id, channel_id, actor_id)
        .await
        .map_err(|error| match error {
            crate::servers::ServerError::Validation { field, message } => {
                MessageError::Validation { field, message }
            }
            crate::servers::ServerError::Forbidden => MessageError::Forbidden,
            crate::servers::ServerError::Database(db_error) => MessageError::Database(db_error),
            other => MessageError::Store(other.to_string()),
        })?;
    let record = insert_message_record(
        scylla,
        channel_id,
        actor_id,
        body,
        Vec::new(),
        None,
        Some(webhook_name.to_string()),
    )
    .await?;
    crate::search_index::index_message(
        pool,
        record.id,
        channel_id,
        server_id,
        actor_id,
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
    webhook_name: Option<String>,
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
            "INSERT INTO discord.messages (channel_id, created_at_ms, id, author_id, body, attachment_ids, reply_to_id, webhook_name) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            (
                channel_id,
                created_at_ms,
                id,
                author_id,
                body.clone(),
                attachment_ids.clone(),
                reply_to_id,
                webhook_name.clone(),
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
        webhook_name,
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
                    "SELECT id, channel_id, author_id, body, created_at_ms, edited_at_ms, deleted_at_ms, attachment_ids, reply_to_id, webhook_name FROM discord.messages WHERE channel_id = ? AND created_at_ms < ? AND deleted_at_ms IS NULL ORDER BY created_at_ms DESC, id DESC LIMIT ? ALLOW FILTERING",
                    (channel_id, before_ms, limit),
                )
                .await
        }
        None => {
            scylla
                .query_unpaged(
                    "SELECT id, channel_id, author_id, body, created_at_ms, edited_at_ms, deleted_at_ms, attachment_ids, reply_to_id, webhook_name FROM discord.messages WHERE channel_id = ? AND deleted_at_ms IS NULL ORDER BY created_at_ms DESC, id DESC LIMIT ? ALLOW FILTERING",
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
            Option<String>,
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
            webhook_name,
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
            webhook_name,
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

pub fn validate_poll_question(question: &str) -> Result<String, MessageError> {
    let trimmed = question.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 200 {
        return Err(MessageError::Validation {
            field: "question",
            message: "must be 1-200 characters".to_string(),
        });
    }
    Ok(trimmed.to_string())
}

pub fn validate_poll_options(options: &[String]) -> Result<Vec<String>, MessageError> {
    if options.len() < 2 || options.len() > 4 {
        return Err(MessageError::Validation {
            field: "options",
            message: "must contain between 2 and 4 options".to_string(),
        });
    }
    let mut seen = std::collections::HashSet::new();
    let mut validated = Vec::new();
    for option in options {
        let trimmed = option.trim();
        if trimmed.is_empty() || trimmed.chars().count() > 80 {
            return Err(MessageError::Validation {
                field: "options",
                message: "each option must be 1-80 characters".to_string(),
            });
        }
        if !seen.insert(trimmed.to_lowercase()) {
            return Err(MessageError::Validation {
                field: "options",
                message: "options must be unique".to_string(),
            });
        }
        validated.push(trimmed.to_string());
    }
    Ok(validated)
}

#[derive(Debug, Clone, PartialEq)]
pub struct PollOptionRecord {
    pub id: Uuid,
    pub label: String,
    pub votes: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PollRecord {
    pub id: Uuid,
    pub channel_id: Uuid,
    pub message_id: Uuid,
    pub question: String,
    pub created_by: Uuid,
    pub expires_at_ms: Option<i64>,
    pub options: Vec<PollOptionRecord>,
    pub total_votes: i64,
    pub user_vote_option_id: Option<Uuid>,
}

async fn load_poll_record(
    pool: &PgPool,
    poll_id: Uuid,
    actor_id: Uuid,
) -> Result<PollRecord, MessageError> {
    #[derive(sqlx::FromRow)]
    struct PollRow {
        channel_id: Uuid,
        message_id: Uuid,
        question: String,
        created_by: Uuid,
        expires_at_ms: Option<i64>,
    }
    let row: Option<PollRow> = sqlx::query_as(
        "SELECT channel_id, message_id, question, created_by, expires_at_ms FROM polls WHERE id = $1",
    )
    .bind(poll_id)
    .fetch_optional(pool)
    .await?;
    let Some(row) = row else {
        return Err(MessageError::ChannelNotFound);
    };
    let option_rows: Vec<(Uuid, String, i64)> = sqlx::query_as(
        "SELECT o.id, o.label, COUNT(v.user_id) FROM poll_options o LEFT JOIN poll_votes v ON v.option_id = o.id WHERE o.poll_id = $1 GROUP BY o.id, o.label, o.position ORDER BY o.position",
    )
    .bind(poll_id)
    .fetch_all(pool)
    .await?;
    let user_vote: Option<Uuid> =
        sqlx::query_scalar("SELECT option_id FROM poll_votes WHERE poll_id = $1 AND user_id = $2")
            .bind(poll_id)
            .bind(actor_id)
            .fetch_optional(pool)
            .await?;
    let mut total_votes = 0i64;
    let options = option_rows
        .into_iter()
        .map(|(id, label, votes)| {
            total_votes += votes;
            PollOptionRecord { id, label, votes }
        })
        .collect();
    Ok(PollRecord {
        id: poll_id,
        channel_id: row.channel_id,
        message_id: row.message_id,
        question: row.question,
        created_by: row.created_by,
        expires_at_ms: row.expires_at_ms,
        options,
        total_votes,
        user_vote_option_id: user_vote,
    })
}

pub const MAX_POLL_DURATION_SECONDS: i64 = 604_800;

fn poll_now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

pub async fn create_poll(
    pool: &PgPool,
    scylla: &Session,
    server_id: Uuid,
    channel_id: Uuid,
    actor_id: Uuid,
    question: &str,
    options: &[String],
    duration_seconds: Option<i64>,
) -> Result<PollRecord, MessageError> {
    let question = validate_poll_question(question)?;
    let options = validate_poll_options(options)?;
    if let Some(duration) = duration_seconds {
        if !(1..=MAX_POLL_DURATION_SECONDS).contains(&duration) {
            return Err(MessageError::Validation {
                field: "duration_seconds",
                message: format!("must be between 1 and {MAX_POLL_DURATION_SECONDS}"),
            });
        }
    }
    let encryption_mode: Option<String> =
        sqlx::query_scalar("SELECT encryption_mode FROM servers WHERE id = $1")
            .bind(server_id)
            .fetch_optional(pool)
            .await?;
    if encryption_mode.as_deref() == Some("encrypted") {
        return Err(MessageError::Validation {
            field: "encryption_mode",
            message: "plaintext polls are not supported on encrypted servers".to_string(),
        });
    }
    let message = send_message_in_server(
        pool,
        scylla,
        server_id,
        channel_id,
        actor_id,
        &question,
        &[],
        None,
    )
    .await?;
    let poll_id = Uuid::now_v7();
    let expires_at_ms = duration_seconds.map(|duration| message.created_at_ms + duration * 1000);
    let mut tx = pool.begin().await?;
    sqlx::query(
        "INSERT INTO polls (id, channel_id, message_id, question, created_by, expires_at_ms) VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(poll_id)
    .bind(channel_id)
    .bind(message.id)
    .bind(&question)
    .bind(actor_id)
    .bind(expires_at_ms)
    .execute(&mut *tx)
    .await?;
    for (position, label) in options.iter().enumerate() {
        sqlx::query(
            "INSERT INTO poll_options (id, poll_id, label, position) VALUES ($1, $2, $3, $4)",
        )
        .bind(Uuid::now_v7())
        .bind(poll_id)
        .bind(label)
        .bind(position as i32)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    load_poll_record(pool, poll_id, actor_id).await
}

pub async fn get_poll(
    pool: &PgPool,
    poll_id: Uuid,
    actor_id: Uuid,
) -> Result<PollRecord, MessageError> {
    let record = load_poll_record(pool, poll_id, actor_id).await?;
    require_channel_member(pool, record.channel_id, actor_id).await?;
    Ok(record)
}

pub async fn vote_poll(
    pool: &PgPool,
    poll_id: Uuid,
    actor_id: Uuid,
    option_id: Uuid,
) -> Result<PollRecord, MessageError> {
    let record = get_poll(pool, poll_id, actor_id).await?;
    if record
        .expires_at_ms
        .is_some_and(|expires| poll_now_ms() >= expires)
    {
        return Err(MessageError::Validation {
            field: "poll",
            message: "poll has ended".to_string(),
        });
    }
    if !record.options.iter().any(|option| option.id == option_id) {
        return Err(MessageError::Validation {
            field: "option_id",
            message: "option does not belong to this poll".to_string(),
        });
    }
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM poll_votes WHERE poll_id = $1 AND user_id = $2")
        .bind(poll_id)
        .bind(actor_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO poll_votes (poll_id, option_id, user_id) VALUES ($1, $2, $3)")
        .bind(poll_id)
        .bind(option_id)
        .bind(actor_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    load_poll_record(pool, poll_id, actor_id).await
}

pub async fn delete_poll(pool: &PgPool, poll_id: Uuid, actor_id: Uuid) -> Result<(), MessageError> {
    let record = load_poll_record(pool, poll_id, actor_id).await?;
    let server_id = require_channel_member(pool, record.channel_id, actor_id).await?;
    if record.created_by != actor_id {
        let membership = crate::servers::get_server_with_role(pool, server_id, actor_id)
            .await
            .map_err(|error| match error {
                crate::servers::ServerError::Forbidden => MessageError::Forbidden,
                crate::servers::ServerError::Database(db_error) => MessageError::Database(db_error),
                other => MessageError::Store(other.to_string()),
            })?;
        if membership.role != "owner" && membership.role != "admin" {
            return Err(MessageError::Forbidden);
        }
    }
    let result = sqlx::query("DELETE FROM polls WHERE id = $1")
        .bind(poll_id)
        .execute(pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(MessageError::ChannelNotFound);
    }
    Ok(())
}

pub async fn list_polls_for_channel(
    pool: &PgPool,
    server_id: Uuid,
    channel_id: Uuid,
    actor_id: Uuid,
) -> Result<Vec<PollRecord>, MessageError> {
    let owner_server_id = require_channel_member(pool, channel_id, actor_id).await?;
    if owner_server_id != server_id {
        return Err(MessageError::ChannelNotFound);
    }
    let poll_ids: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM polls WHERE channel_id = $1 ORDER BY created_at, id")
            .bind(channel_id)
            .fetch_all(pool)
            .await?;
    let mut records = Vec::new();
    for poll_id in poll_ids {
        records.push(load_poll_record(pool, poll_id, actor_id).await?);
    }
    Ok(records)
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
            "SELECT id, channel_id, author_id, body, created_at_ms, edited_at_ms, deleted_at_ms, attachment_ids, reply_to_id, webhook_name FROM discord.messages WHERE channel_id = ? AND id = ? ALLOW FILTERING",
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
            Option<String>,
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
        webhook_name,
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
        webhook_name,
    })
}

pub async fn delete_message(
    pool: &PgPool,
    scylla: &Session,
    channel_id: Uuid,
    message_id: Uuid,
    actor_id: Uuid,
) -> Result<MessageRecord, MessageError> {
    let server_id = require_channel_member(pool, channel_id, actor_id).await?;
    delete_message_record(pool, scylla, server_id, channel_id, message_id, actor_id).await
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
    delete_message_record(pool, scylla, server_id, channel_id, message_id, actor_id).await
}

async fn delete_message_record(
    pool: &PgPool,
    scylla: &Session,
    server_id: Uuid,
    channel_id: Uuid,
    message_id: Uuid,
    actor_id: Uuid,
) -> Result<MessageRecord, MessageError> {
    let rows_result = scylla
        .query_unpaged(
            "SELECT id, channel_id, author_id, body, created_at_ms, edited_at_ms, deleted_at_ms, attachment_ids, reply_to_id, webhook_name FROM discord.messages WHERE channel_id = ? AND id = ? ALLOW FILTERING",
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
            Option<String>,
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
        webhook_name,
    )) = existing
    else {
        return Err(MessageError::MessageNotFound);
    };
    if deleted_at_ms.is_some() {
        return Err(MessageError::MessageNotFound);
    }
    if author_id != actor_id {
        // Members with MANAGE_MESSAGES may moderate other members' messages.
        crate::servers::require_permission(
            pool,
            server_id,
            actor_id,
            discord_core::servers::PERM_MANAGE_MESSAGES,
        )
        .await
        .map_err(|error| match error {
            crate::servers::ServerError::Forbidden => MessageError::Forbidden,
            crate::servers::ServerError::Database(db_error) => MessageError::Database(db_error),
            other => MessageError::Store(other.to_string()),
        })?;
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
        webhook_name,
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

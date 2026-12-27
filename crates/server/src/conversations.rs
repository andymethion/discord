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
    #[error("message store error: {0}")]
    Store(String),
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

async fn conversation_pair(
    pool: &PgPool,
    conversation_id: Uuid,
) -> Result<(Uuid, Uuid), ConversationError> {
    let pair: Option<(Uuid, Uuid)> =
        sqlx::query_as("SELECT user_a_id, user_b_id FROM direct_conversations WHERE id = $1")
            .bind(conversation_id)
            .fetch_optional(pool)
            .await?;
    pair.ok_or(ConversationError::NotFound)
}

pub async fn user_is_direct_participant(
    pool: &PgPool,
    conversation_id: Uuid,
    user_id: Uuid,
) -> Result<bool, ConversationError> {
    match conversation_pair(pool, conversation_id).await {
        Ok((user_a_id, user_b_id)) => Ok(user_a_id == user_id || user_b_id == user_id),
        Err(ConversationError::NotFound) => Ok(false),
        Err(error) => Err(error),
    }
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct DirectConversationListRecord {
    pub conversation_id: Uuid,
    pub peer_user_id: Uuid,
    pub peer_username: String,
    pub peer_display_name: String,
}

pub async fn list_direct_conversations(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Vec<DirectConversationListRecord>, ConversationError> {
    let rows = sqlx::query_as::<_, DirectConversationListRecord>(
        "SELECT c.id AS conversation_id, peer.id AS peer_user_id, peer.username AS peer_username, peer.display_name AS peer_display_name FROM direct_conversations c JOIN users peer ON peer.id = CASE WHEN c.user_a_id = $1 THEN c.user_b_id ELSE c.user_a_id END WHERE (c.user_a_id = $1 OR c.user_b_id = $1) AND NOT EXISTS (SELECT 1 FROM direct_conversation_hides h WHERE h.conversation_id = c.id AND h.user_id = $1) ORDER BY c.created_at DESC",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn hide_direct_conversation(
    pool: &PgPool,
    conversation_id: Uuid,
    actor_id: Uuid,
) -> Result<(), ConversationError> {
    if !user_is_direct_participant(pool, conversation_id, actor_id).await? {
        // Distinguish a missing conversation from a non-participant.
        conversation_pair(pool, conversation_id).await?;
        return Err(ConversationError::Forbidden);
    }
    sqlx::query(
        "INSERT INTO direct_conversation_hides (conversation_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(conversation_id)
    .bind(actor_id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn store_welcome(
    pool: &PgPool,
    conversation_id: Uuid,
    sender_user_id: Uuid,
    recipient_user_id: Uuid,
    welcome_bytes: &[u8],
    commit_bytes: &[u8],
) -> Result<Uuid, ConversationError> {
    let (user_a_id, user_b_id) = conversation_pair(pool, conversation_id).await?;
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

#[derive(Debug, Clone, PartialEq)]
pub struct DirectMessageRecord {
    pub id: Uuid,
    pub conversation_id: Uuid,
    pub sender_user_id: Uuid,
    pub ciphertext: Vec<u8>,
    pub created_at_ms: i64,
    pub attachment_ids: Vec<Uuid>,
    pub reply_to_id: Option<Uuid>,
    pub edited_at_ms: Option<i64>,
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

pub async fn send_direct_message(
    pool: &PgPool,
    scylla: &scylla::client::session::Session,
    conversation_id: Uuid,
    sender_user_id: Uuid,
    ciphertext: &[u8],
    attachment_ids: &[Uuid],
    reply_to_id: Option<Uuid>,
) -> Result<DirectMessageRecord, ConversationError> {
    if ciphertext.is_empty() || ciphertext.len() > 65_536 {
        return Err(ConversationError::Validation {
            field: "ciphertext",
            message: "must be 1-65536 bytes".to_string(),
        });
    }
    if !user_is_direct_participant(pool, conversation_id, sender_user_id).await? {
        // Distinguish a missing conversation from a non-participant.
        conversation_pair(pool, conversation_id).await?;
        return Err(ConversationError::Forbidden);
    }
    if let Err(message) = crate::files::validate_attachments(
        pool,
        attachment_ids,
        sender_user_id,
        "direct",
        conversation_id,
    )
    .await
    {
        return Err(ConversationError::Validation {
            field: "attachment_ids",
            message,
        });
    }

    if let Some(target_id) = reply_to_id {
        require_reply_target(scylla, conversation_id, target_id).await?;
    }

    let id = Uuid::now_v7();
    let created_at_ms = now_ms();
    scylla
        .query_unpaged(
            "INSERT INTO discord.direct_messages (conversation_id, created_at_ms, id, sender_id, ciphertext, attachment_ids, reply_to_id) VALUES (?, ?, ?, ?, ?, ?, ?)",
            (
                conversation_id,
                created_at_ms,
                id,
                sender_user_id,
                ciphertext.to_vec(),
                attachment_ids.to_vec(),
                reply_to_id,
            ),
        )
        .await
        .map_err(|error| ConversationError::Store(error.to_string()))?;

    for file_id in attachment_ids {
        crate::files::link_file_to_message(pool, *file_id, id).await?;
    }

    // A new message reopens the conversation for both participants.
    sqlx::query("DELETE FROM direct_conversation_hides WHERE conversation_id = $1")
        .bind(conversation_id)
        .execute(pool)
        .await?;

    Ok(DirectMessageRecord {
        id,
        conversation_id,
        sender_user_id,
        ciphertext: ciphertext.to_vec(),
        created_at_ms,
        attachment_ids: attachment_ids.to_vec(),
        reply_to_id,
        edited_at_ms: None,
    })
}

async fn require_reply_target(
    scylla: &scylla::client::session::Session,
    conversation_id: Uuid,
    target_id: Uuid,
) -> Result<(), ConversationError> {
    let result = scylla
        .query_unpaged(
            "SELECT created_at_ms FROM discord.direct_messages WHERE conversation_id = ? AND id = ? LIMIT 1 ALLOW FILTERING",
            (conversation_id, target_id),
        )
        .await
        .map_err(|error| ConversationError::Store(error.to_string()))?;
    let rows_result = result
        .into_rows_result()
        .map_err(|error| ConversationError::Store(error.to_string()))?;
    let mut rows = rows_result
        .rows::<(i64,)>()
        .map_err(|error| ConversationError::Store(error.to_string()))?;
    let found = match rows.next() {
        Some(Ok(_)) => true,
        Some(Err(error)) => return Err(ConversationError::Store(error.to_string())),
        None => false,
    };
    if found {
        Ok(())
    } else {
        Err(ConversationError::Validation {
            field: "reply_to_id",
            message: "must reference an existing message in this conversation".to_string(),
        })
    }
}

pub async fn list_direct_messages(
    pool: &PgPool,
    scylla: &scylla::client::session::Session,
    conversation_id: Uuid,
    actor_user_id: Uuid,
    limit: u32,
    before_ms: Option<i64>,
) -> Result<Vec<DirectMessageRecord>, ConversationError> {
    if !user_is_direct_participant(pool, conversation_id, actor_user_id).await? {
        conversation_pair(pool, conversation_id).await?;
        return Err(ConversationError::Forbidden);
    }
    let limit = limit.clamp(1, 100) as i32;

    let result = match before_ms {
        Some(before_ms) => {
            scylla
                .query_unpaged(
                    "SELECT id, conversation_id, sender_id, ciphertext, created_at_ms, attachment_ids, reply_to_id, edited_at_ms FROM discord.direct_messages WHERE conversation_id = ? AND created_at_ms < ? ORDER BY created_at_ms DESC, id DESC LIMIT ?",
                    (conversation_id, before_ms, limit),
                )
                .await
        }
        None => {
            scylla
                .query_unpaged(
                    "SELECT id, conversation_id, sender_id, ciphertext, created_at_ms, attachment_ids, reply_to_id, edited_at_ms FROM discord.direct_messages WHERE conversation_id = ? ORDER BY created_at_ms DESC, id DESC LIMIT ?",
                    (conversation_id, limit),
                )
                .await
        }
    }
    .map_err(|error| ConversationError::Store(error.to_string()))?;

    let rows_result = result
        .into_rows_result()
        .map_err(|error| ConversationError::Store(error.to_string()))?;
    let rows = rows_result
        .rows::<(
            Uuid,
            Uuid,
            Uuid,
            Vec<u8>,
            i64,
            Option<Vec<Uuid>>,
            Option<Uuid>,
            Option<i64>,
        )>()
        .map_err(|error| ConversationError::Store(error.to_string()))?;

    let mut messages = Vec::new();
    for row in rows {
        let (
            id,
            conversation_id,
            sender_user_id,
            ciphertext,
            created_at_ms,
            attachment_ids,
            reply_to_id,
            edited_at_ms,
        ) = row.map_err(|error| ConversationError::Store(error.to_string()))?;
        messages.push(DirectMessageRecord {
            id,
            conversation_id,
            sender_user_id,
            ciphertext,
            created_at_ms,
            attachment_ids: attachment_ids.unwrap_or_default(),
            reply_to_id,
            edited_at_ms,
        });
    }
    Ok(messages)
}

async fn find_direct_message(
    scylla: &scylla::client::session::Session,
    conversation_id: Uuid,
    message_id: Uuid,
) -> Result<Option<DirectMessageRecord>, ConversationError> {
    let result = scylla
        .query_unpaged(
            "SELECT id, conversation_id, sender_id, ciphertext, created_at_ms, attachment_ids, reply_to_id, edited_at_ms FROM discord.direct_messages WHERE conversation_id = ? AND id = ? LIMIT 1 ALLOW FILTERING",
            (conversation_id, message_id),
        )
        .await
        .map_err(|error| ConversationError::Store(error.to_string()))?;
    let rows_result = result
        .into_rows_result()
        .map_err(|error| ConversationError::Store(error.to_string()))?;
    let rows = rows_result
        .rows::<(
            Uuid,
            Uuid,
            Uuid,
            Vec<u8>,
            i64,
            Option<Vec<Uuid>>,
            Option<Uuid>,
            Option<i64>,
        )>()
        .map_err(|error| ConversationError::Store(error.to_string()))?;
    for row in rows {
        let (
            id,
            conversation_id,
            sender_user_id,
            ciphertext,
            created_at_ms,
            attachment_ids,
            reply_to_id,
            edited_at_ms,
        ) = row.map_err(|error| ConversationError::Store(error.to_string()))?;
        return Ok(Some(DirectMessageRecord {
            id,
            conversation_id,
            sender_user_id,
            ciphertext,
            created_at_ms,
            attachment_ids: attachment_ids.unwrap_or_default(),
            reply_to_id,
            edited_at_ms,
        }));
    }
    Ok(None)
}

async fn require_own_direct_message(
    pool: &PgPool,
    scylla: &scylla::client::session::Session,
    conversation_id: Uuid,
    actor_user_id: Uuid,
    message_id: Uuid,
) -> Result<DirectMessageRecord, ConversationError> {
    if !user_is_direct_participant(pool, conversation_id, actor_user_id).await? {
        conversation_pair(pool, conversation_id).await?;
        return Err(ConversationError::Forbidden);
    }
    let existing = find_direct_message(scylla, conversation_id, message_id)
        .await?
        .ok_or(ConversationError::NotFound)?;
    if existing.sender_user_id != actor_user_id {
        return Err(ConversationError::Forbidden);
    }
    Ok(existing)
}

pub async fn edit_direct_message(
    pool: &PgPool,
    scylla: &scylla::client::session::Session,
    conversation_id: Uuid,
    actor_user_id: Uuid,
    message_id: Uuid,
    ciphertext: &[u8],
) -> Result<DirectMessageRecord, ConversationError> {
    if ciphertext.is_empty() || ciphertext.len() > 65_536 {
        return Err(ConversationError::Validation {
            field: "ciphertext",
            message: "must be 1-65536 bytes".to_string(),
        });
    }
    let mut existing =
        require_own_direct_message(pool, scylla, conversation_id, actor_user_id, message_id)
            .await?;
    let edited_at_ms = now_ms();
    scylla
        .query_unpaged(
            "UPDATE discord.direct_messages SET ciphertext = ?, edited_at_ms = ? WHERE conversation_id = ? AND created_at_ms = ? AND id = ?",
            (
                ciphertext,
                edited_at_ms,
                conversation_id,
                existing.created_at_ms,
                message_id,
            ),
        )
        .await
        .map_err(|error| ConversationError::Store(error.to_string()))?;
    existing.ciphertext = ciphertext.to_vec();
    existing.edited_at_ms = Some(edited_at_ms);
    Ok(existing)
}

pub async fn delete_direct_message(
    pool: &PgPool,
    scylla: &scylla::client::session::Session,
    conversation_id: Uuid,
    actor_user_id: Uuid,
    message_id: Uuid,
) -> Result<DirectMessageRecord, ConversationError> {
    let existing =
        require_own_direct_message(pool, scylla, conversation_id, actor_user_id, message_id)
            .await?;
    scylla
        .query_unpaged(
            "DELETE FROM discord.direct_messages WHERE conversation_id = ? AND created_at_ms = ? AND id = ?",
            (conversation_id, existing.created_at_ms, message_id),
        )
        .await
        .map_err(|error| ConversationError::Store(error.to_string()))?;
    Ok(existing)
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct CommitRecord {
    pub id: Uuid,
    pub conversation_id: Uuid,
    pub sender_user_id: Uuid,
    pub commit_bytes: Vec<u8>,
}

pub async fn store_commit(
    pool: &PgPool,
    conversation_id: Uuid,
    sender_user_id: Uuid,
    commit_bytes: &[u8],
) -> Result<CommitRecord, ConversationError> {
    let (user_a_id, user_b_id) = conversation_pair(pool, conversation_id).await?;
    if sender_user_id != user_a_id && sender_user_id != user_b_id {
        return Err(ConversationError::Forbidden);
    }
    if commit_bytes.is_empty() {
        return Err(ConversationError::Validation {
            field: "commit_b64",
            message: "must not be empty".to_string(),
        });
    }

    let record = sqlx::query_as::<_, CommitRecord>(
        "INSERT INTO direct_commits (conversation_id, sender_user_id, commit_bytes) VALUES ($1, $2, $3) RETURNING id, conversation_id, sender_user_id, commit_bytes",
    )
    .bind(conversation_id)
    .bind(sender_user_id)
    .bind(commit_bytes)
    .fetch_one(pool)
    .await?;
    Ok(record)
}

pub async fn list_commits(
    pool: &PgPool,
    conversation_id: Uuid,
    actor_user_id: Uuid,
) -> Result<Vec<CommitRecord>, ConversationError> {
    let (user_a_id, user_b_id) = conversation_pair(pool, conversation_id).await?;
    if actor_user_id != user_a_id && actor_user_id != user_b_id {
        return Err(ConversationError::Forbidden);
    }

    let rows = sqlx::query_as::<_, CommitRecord>(
        "SELECT id, conversation_id, sender_user_id, commit_bytes FROM direct_commits WHERE conversation_id = $1 ORDER BY created_at, id",
    )
    .bind(conversation_id)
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

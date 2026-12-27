use sqlx::PgPool;
use std::collections::BTreeSet;
use thiserror::Error;
use uuid::Uuid;

pub const MAX_PARTICIPANTS: usize = 25;

#[derive(Debug, Error)]
pub enum GroupError {
    #[error("invalid {field}: {message}")]
    Validation {
        field: &'static str,
        message: String,
    },
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("group not found")]
    NotFound,
    #[error("forbidden")]
    Forbidden,
    #[error("message store error: {0}")]
    Store(String),
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct GroupConversationRecord {
    pub id: Uuid,
    pub name: String,
    pub created_by: Uuid,
}

pub fn validate_group_name(name: &str) -> Result<String, GroupError> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 100 {
        return Err(GroupError::Validation {
            field: "name",
            message: "must be 1-100 characters".to_string(),
        });
    }
    Ok(trimmed.to_string())
}

pub fn normalize_participants(
    creator_id: Uuid,
    member_ids: &[Uuid],
) -> Result<Vec<Uuid>, GroupError> {
    let mut participants: BTreeSet<Uuid> = BTreeSet::new();
    participants.insert(creator_id);
    participants.extend(member_ids.iter().copied());

    if participants.len() > MAX_PARTICIPANTS {
        return Err(GroupError::Validation {
            field: "member_ids",
            message: format!("must contain at most {MAX_PARTICIPANTS} participants"),
        });
    }

    Ok(participants.into_iter().collect())
}

pub async fn create_group_conversation(
    pool: &PgPool,
    creator_id: Uuid,
    name: &str,
    member_ids: &[Uuid],
) -> Result<GroupConversationRecord, GroupError> {
    let name = validate_group_name(name)?;
    let participants = normalize_participants(creator_id, member_ids)?;

    let mut tx = pool.begin().await?;
    let group = sqlx::query_as::<_, GroupConversationRecord>(
        "INSERT INTO group_conversations (name, created_by) VALUES ($1, $2) RETURNING id, name, created_by",
    )
    .bind(&name)
    .bind(creator_id)
    .fetch_one(&mut *tx)
    .await?;

    for participant_id in &participants {
        sqlx::query("INSERT INTO group_participants (conversation_id, user_id) VALUES ($1, $2)")
            .bind(group.id)
            .bind(participant_id)
            .execute(&mut *tx)
            .await?;
    }

    tx.commit().await?;
    Ok(group)
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct GroupParticipantRecord {
    pub user_id: Uuid,
    pub username: String,
    pub display_name: String,
    pub status_text: String,
    pub avatar_file_id: Option<Uuid>,
}

async fn group_creator(pool: &PgPool, group_id: Uuid) -> Result<Uuid, GroupError> {
    let creator: Option<Uuid> =
        sqlx::query_scalar("SELECT created_by FROM group_conversations WHERE id = $1")
            .bind(group_id)
            .fetch_optional(pool)
            .await?;
    creator.ok_or(GroupError::NotFound)
}

async fn require_participant(
    pool: &PgPool,
    group_id: Uuid,
    actor_id: Uuid,
) -> Result<Uuid, GroupError> {
    let creator_id = group_creator(pool, group_id).await?;
    let is_participant: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM group_participants WHERE conversation_id = $1 AND user_id = $2)",
    )
    .bind(group_id)
    .bind(actor_id)
    .fetch_one(pool)
    .await?;
    if !is_participant {
        return Err(GroupError::Forbidden);
    }
    Ok(creator_id)
}

pub async fn list_group_participants(
    pool: &PgPool,
    group_id: Uuid,
    actor_id: Uuid,
) -> Result<Vec<GroupParticipantRecord>, GroupError> {
    require_participant(pool, group_id, actor_id).await?;
    let rows = sqlx::query_as::<_, GroupParticipantRecord>(
        "SELECT p.user_id, u.username, u.display_name, u.status_text, u.avatar_file_id FROM group_participants p JOIN users u ON u.id = p.user_id WHERE p.conversation_id = $1 ORDER BY u.display_name, u.username",
    )
    .bind(group_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct GroupListRecord {
    pub id: Uuid,
    pub name: String,
    pub created_by: Uuid,
    pub participant_count: i64,
}

pub async fn list_groups_for_user(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Vec<GroupListRecord>, GroupError> {
    let rows = sqlx::query_as::<_, GroupListRecord>(
        "SELECT g.id, g.name, g.created_by, COUNT(p.user_id) AS participant_count FROM group_conversations g JOIN group_participants p ON p.conversation_id = g.id WHERE EXISTS (SELECT 1 FROM group_participants mine WHERE mine.conversation_id = g.id AND mine.user_id = $1) AND NOT EXISTS (SELECT 1 FROM group_conversation_hides h WHERE h.conversation_id = g.id AND h.user_id = $1) GROUP BY g.id, g.name, g.created_by, g.created_at ORDER BY g.created_at DESC, g.id",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn rename_group_conversation(
    pool: &PgPool,
    group_id: Uuid,
    actor_id: Uuid,
    name: &str,
) -> Result<GroupListRecord, GroupError> {
    require_participant(pool, group_id, actor_id).await?;
    let name = validate_group_name(name)?;
    sqlx::query("UPDATE group_conversations SET name = $1 WHERE id = $2")
        .bind(&name)
        .bind(group_id)
        .execute(pool)
        .await?;
    let record: Option<GroupListRecord> = sqlx::query_as(
        "SELECT g.id, g.name, g.created_by, COUNT(p.user_id) AS participant_count FROM group_conversations g LEFT JOIN group_participants p ON p.conversation_id = g.id WHERE g.id = $1 GROUP BY g.id, g.name, g.created_by",
    )
    .bind(group_id)
    .fetch_optional(pool)
    .await?;
    record.ok_or(GroupError::NotFound)
}

pub async fn hide_group_conversation(
    pool: &PgPool,
    group_id: Uuid,
    actor_id: Uuid,
) -> Result<(), GroupError> {
    require_participant(pool, group_id, actor_id).await?;
    sqlx::query(
        "INSERT INTO group_conversation_hides (conversation_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(group_id)
    .bind(actor_id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn add_group_member(
    pool: &PgPool,
    group_id: Uuid,
    actor_id: Uuid,
    new_member_id: Uuid,
) -> Result<(), GroupError> {
    require_participant(pool, group_id, actor_id).await?;

    let user_exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE id = $1)")
        .bind(new_member_id)
        .fetch_one(pool)
        .await?;
    if !user_exists {
        return Err(GroupError::Validation {
            field: "user_id",
            message: "user not found".to_string(),
        });
    }

    sqlx::query(
        "INSERT INTO group_participants (conversation_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(group_id)
    .bind(new_member_id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn remove_group_member(
    pool: &PgPool,
    group_id: Uuid,
    actor_id: Uuid,
    target_user_id: Uuid,
) -> Result<(), GroupError> {
    let creator_id = require_participant(pool, group_id, actor_id).await?;
    // The creator cannot be removed by somebody else, but may always
    // leave the group themselves.
    if target_user_id == creator_id && target_user_id != actor_id {
        return Err(GroupError::Forbidden);
    }

    let result =
        sqlx::query("DELETE FROM group_participants WHERE conversation_id = $1 AND user_id = $2")
            .bind(group_id)
            .bind(target_user_id)
            .execute(pool)
            .await?;
    if result.rows_affected() == 0 {
        return Err(GroupError::NotFound);
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct GroupWelcomeRecord {
    pub id: Uuid,
    pub conversation_id: Uuid,
    pub sender_user_id: Uuid,
    pub welcome_bytes: Vec<u8>,
    pub commit_bytes: Vec<u8>,
}

pub async fn store_group_welcome(
    pool: &PgPool,
    group_id: Uuid,
    sender_user_id: Uuid,
    recipient_user_id: Uuid,
    welcome_bytes: &[u8],
    commit_bytes: &[u8],
) -> Result<GroupWelcomeRecord, GroupError> {
    require_participant(pool, group_id, sender_user_id).await?;
    require_participant(pool, group_id, recipient_user_id).await?;

    let record = sqlx::query_as::<_, GroupWelcomeRecord>(
        "INSERT INTO group_welcomes (conversation_id, sender_user_id, recipient_user_id, welcome_bytes, commit_bytes) VALUES ($1, $2, $3, $4, $5) RETURNING id, conversation_id, sender_user_id, welcome_bytes, commit_bytes",
    )
    .bind(group_id)
    .bind(sender_user_id)
    .bind(recipient_user_id)
    .bind(welcome_bytes)
    .bind(commit_bytes)
    .fetch_one(pool)
    .await?;
    Ok(record)
}

pub async fn list_pending_group_welcomes(
    pool: &PgPool,
    recipient_user_id: Uuid,
) -> Result<Vec<GroupWelcomeRecord>, GroupError> {
    let rows = sqlx::query_as::<_, GroupWelcomeRecord>(
        "SELECT id, conversation_id, sender_user_id, welcome_bytes, commit_bytes FROM group_welcomes WHERE recipient_user_id = $1 AND consumed_at IS NULL ORDER BY created_at",
    )
    .bind(recipient_user_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn mark_group_welcome_consumed(
    pool: &PgPool,
    welcome_id: Uuid,
    recipient_user_id: Uuid,
) -> Result<bool, GroupError> {
    let result = sqlx::query(
        "UPDATE group_welcomes SET consumed_at = now() WHERE id = $1 AND recipient_user_id = $2 AND consumed_at IS NULL",
    )
    .bind(welcome_id)
    .bind(recipient_user_id)
    .execute(pool)
    .await?;
    Ok(result.rows_affected() > 0)
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct GroupCommitRecord {
    pub id: Uuid,
    pub conversation_id: Uuid,
    pub sender_user_id: Uuid,
    pub commit_bytes: Vec<u8>,
}

pub async fn store_group_commit(
    pool: &PgPool,
    group_id: Uuid,
    sender_user_id: Uuid,
    commit_bytes: &[u8],
) -> Result<GroupCommitRecord, GroupError> {
    require_participant(pool, group_id, sender_user_id).await?;
    if commit_bytes.is_empty() {
        return Err(GroupError::Validation {
            field: "commit_b64",
            message: "must not be empty".to_string(),
        });
    }

    let record = sqlx::query_as::<_, GroupCommitRecord>(
        "INSERT INTO group_commits (conversation_id, sender_user_id, commit_bytes) VALUES ($1, $2, $3) RETURNING id, conversation_id, sender_user_id, commit_bytes",
    )
    .bind(group_id)
    .bind(sender_user_id)
    .bind(commit_bytes)
    .fetch_one(pool)
    .await?;
    Ok(record)
}

pub async fn list_group_commits(
    pool: &PgPool,
    group_id: Uuid,
    actor_user_id: Uuid,
) -> Result<Vec<GroupCommitRecord>, GroupError> {
    require_participant(pool, group_id, actor_user_id).await?;

    let rows = sqlx::query_as::<_, GroupCommitRecord>(
        "SELECT id, conversation_id, sender_user_id, commit_bytes FROM group_commits WHERE conversation_id = $1 ORDER BY created_at, id",
    )
    .bind(group_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn user_is_group_participant(
    pool: &PgPool,
    group_id: Uuid,
    user_id: Uuid,
) -> Result<bool, GroupError> {
    match require_participant(pool, group_id, user_id).await {
        Ok(_) => Ok(true),
        Err(GroupError::Forbidden | GroupError::NotFound) => Ok(false),
        Err(error) => Err(error),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GroupMessageRecord {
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

pub async fn send_group_message(
    pool: &PgPool,
    scylla: &scylla::client::session::Session,
    group_id: Uuid,
    sender_user_id: Uuid,
    ciphertext: &[u8],
    attachment_ids: &[Uuid],
    reply_to_id: Option<Uuid>,
) -> Result<GroupMessageRecord, GroupError> {
    require_participant(pool, group_id, sender_user_id).await?;
    if ciphertext.is_empty() || ciphertext.len() > 65_536 {
        return Err(GroupError::Validation {
            field: "ciphertext",
            message: "must be 1-65536 bytes".to_string(),
        });
    }
    if let Err(message) =
        crate::files::validate_attachments(pool, attachment_ids, sender_user_id, "group", group_id)
            .await
    {
        return Err(GroupError::Validation {
            field: "attachment_ids",
            message,
        });
    }

    if let Some(target_id) = reply_to_id {
        require_group_reply_target(scylla, group_id, target_id).await?;
    }

    let id = Uuid::now_v7();
    let created_at_ms = now_ms();
    scylla
        .query_unpaged(
            "INSERT INTO discord.group_messages (conversation_id, created_at_ms, id, sender_id, ciphertext, attachment_ids, reply_to_id) VALUES (?, ?, ?, ?, ?, ?, ?)",
            (
                group_id,
                created_at_ms,
                id,
                sender_user_id,
                ciphertext.to_vec(),
                attachment_ids.to_vec(),
                reply_to_id,
            ),
        )
        .await
        .map_err(|error| GroupError::Store(error.to_string()))?;

    for file_id in attachment_ids {
        crate::files::link_file_to_message(pool, *file_id, id).await?;
    }

    // A new message reopens the group for every participant.
    sqlx::query("DELETE FROM group_conversation_hides WHERE conversation_id = $1")
        .bind(group_id)
        .execute(pool)
        .await?;

    Ok(GroupMessageRecord {
        id,
        conversation_id: group_id,
        sender_user_id,
        ciphertext: ciphertext.to_vec(),
        created_at_ms,
        attachment_ids: attachment_ids.to_vec(),
        reply_to_id,
        edited_at_ms: None,
    })
}

async fn require_group_reply_target(
    scylla: &scylla::client::session::Session,
    group_id: Uuid,
    target_id: Uuid,
) -> Result<(), GroupError> {
    let result = scylla
        .query_unpaged(
            "SELECT created_at_ms FROM discord.group_messages WHERE conversation_id = ? AND id = ? LIMIT 1 ALLOW FILTERING",
            (group_id, target_id),
        )
        .await
        .map_err(|error| GroupError::Store(error.to_string()))?;
    let rows_result = result
        .into_rows_result()
        .map_err(|error| GroupError::Store(error.to_string()))?;
    let mut rows = rows_result
        .rows::<(i64,)>()
        .map_err(|error| GroupError::Store(error.to_string()))?;
    let found = match rows.next() {
        Some(Ok(_)) => true,
        Some(Err(error)) => return Err(GroupError::Store(error.to_string())),
        None => false,
    };
    if found {
        Ok(())
    } else {
        Err(GroupError::Validation {
            field: "reply_to_id",
            message: "must reference an existing message in this group".to_string(),
        })
    }
}

pub async fn list_group_messages(
    pool: &PgPool,
    scylla: &scylla::client::session::Session,
    group_id: Uuid,
    actor_user_id: Uuid,
    limit: u32,
    before_ms: Option<i64>,
) -> Result<Vec<GroupMessageRecord>, GroupError> {
    require_participant(pool, group_id, actor_user_id).await?;
    let limit = limit.clamp(1, 100) as i32;

    let result = match before_ms {
        Some(before_ms) => {
            scylla
                .query_unpaged(
                    "SELECT id, conversation_id, sender_id, ciphertext, created_at_ms, attachment_ids, reply_to_id, edited_at_ms FROM discord.group_messages WHERE conversation_id = ? AND created_at_ms < ? ORDER BY created_at_ms DESC, id DESC LIMIT ?",
                    (group_id, before_ms, limit),
                )
                .await
        }
        None => {
            scylla
                .query_unpaged(
                    "SELECT id, conversation_id, sender_id, ciphertext, created_at_ms, attachment_ids, reply_to_id, edited_at_ms FROM discord.group_messages WHERE conversation_id = ? ORDER BY created_at_ms DESC, id DESC LIMIT ?",
                    (group_id, limit),
                )
                .await
        }
    }
    .map_err(|error| GroupError::Store(error.to_string()))?;

    let rows_result = result
        .into_rows_result()
        .map_err(|error| GroupError::Store(error.to_string()))?;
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
        .map_err(|error| GroupError::Store(error.to_string()))?;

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
        ) = row.map_err(|error| GroupError::Store(error.to_string()))?;
        messages.push(GroupMessageRecord {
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

async fn find_group_message(
    scylla: &scylla::client::session::Session,
    group_id: Uuid,
    message_id: Uuid,
) -> Result<Option<GroupMessageRecord>, GroupError> {
    let result = scylla
        .query_unpaged(
            "SELECT id, conversation_id, sender_id, ciphertext, created_at_ms, attachment_ids, reply_to_id, edited_at_ms FROM discord.group_messages WHERE conversation_id = ? AND id = ? LIMIT 1 ALLOW FILTERING",
            (group_id, message_id),
        )
        .await
        .map_err(|error| GroupError::Store(error.to_string()))?;
    let rows_result = result
        .into_rows_result()
        .map_err(|error| GroupError::Store(error.to_string()))?;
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
        .map_err(|error| GroupError::Store(error.to_string()))?;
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
        ) = row.map_err(|error| GroupError::Store(error.to_string()))?;
        return Ok(Some(GroupMessageRecord {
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

async fn require_own_group_message(
    pool: &PgPool,
    scylla: &scylla::client::session::Session,
    group_id: Uuid,
    actor_user_id: Uuid,
    message_id: Uuid,
) -> Result<GroupMessageRecord, GroupError> {
    require_participant(pool, group_id, actor_user_id).await?;
    let existing = find_group_message(scylla, group_id, message_id)
        .await?
        .ok_or(GroupError::NotFound)?;
    if existing.sender_user_id != actor_user_id {
        return Err(GroupError::Forbidden);
    }
    Ok(existing)
}

pub async fn edit_group_message(
    pool: &PgPool,
    scylla: &scylla::client::session::Session,
    group_id: Uuid,
    actor_user_id: Uuid,
    message_id: Uuid,
    ciphertext: &[u8],
) -> Result<GroupMessageRecord, GroupError> {
    if ciphertext.is_empty() || ciphertext.len() > 65_536 {
        return Err(GroupError::Validation {
            field: "ciphertext",
            message: "must be 1-65536 bytes".to_string(),
        });
    }
    let mut existing =
        require_own_group_message(pool, scylla, group_id, actor_user_id, message_id).await?;
    let edited_at_ms = now_ms();
    scylla
        .query_unpaged(
            "UPDATE discord.group_messages SET ciphertext = ?, edited_at_ms = ? WHERE conversation_id = ? AND created_at_ms = ? AND id = ?",
            (
                ciphertext,
                edited_at_ms,
                group_id,
                existing.created_at_ms,
                message_id,
            ),
        )
        .await
        .map_err(|error| GroupError::Store(error.to_string()))?;
    existing.ciphertext = ciphertext.to_vec();
    existing.edited_at_ms = Some(edited_at_ms);
    Ok(existing)
}

pub async fn delete_group_message(
    pool: &PgPool,
    scylla: &scylla::client::session::Session,
    group_id: Uuid,
    actor_user_id: Uuid,
    message_id: Uuid,
) -> Result<GroupMessageRecord, GroupError> {
    let existing =
        require_own_group_message(pool, scylla, group_id, actor_user_id, message_id).await?;
    scylla
        .query_unpaged(
            "DELETE FROM discord.group_messages WHERE conversation_id = ? AND created_at_ms = ? AND id = ?",
            (group_id, existing.created_at_ms, message_id),
        )
        .await
        .map_err(|error| GroupError::Store(error.to_string()))?;
    Ok(existing)
}

#[cfg(test)]
mod tests {
    use super::{normalize_participants, validate_group_name};
    use uuid::Uuid;

    #[test]
    fn participants_always_include_creator_without_duplicates() {
        let creator = Uuid::nil();
        let other = Uuid::from_u128(1);

        let participants = normalize_participants(creator, &[other, other, creator]).unwrap();

        assert_eq!(participants, vec![creator, other]);
    }

    #[test]
    fn group_name_is_trimmed_and_checked() {
        assert_eq!(validate_group_name("  Crew  ").unwrap(), "Crew");
        assert!(validate_group_name("   ").is_err());
    }
}

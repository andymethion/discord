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

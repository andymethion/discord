use sqlx::PgPool;
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum ServerError {
    #[error("invalid {field}: {message}")]
    Validation {
        field: &'static str,
        message: String,
    },
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("server not found")]
    ServerNotFound,
    #[error("channel not found")]
    ChannelNotFound,
    #[error("forbidden")]
    Forbidden,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum EncryptionMode {
    #[default]
    Encrypted,
    Unencrypted,
}

impl EncryptionMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            EncryptionMode::Encrypted => "encrypted",
            EncryptionMode::Unencrypted => "unencrypted",
        }
    }

    pub fn parse(value: &str) -> Result<Self, ServerError> {
        match value {
            "encrypted" => Ok(EncryptionMode::Encrypted),
            "unencrypted" => Ok(EncryptionMode::Unencrypted),
            _ => Err(ServerError::Validation {
                field: "encryption_mode",
                message: "must be 'encrypted' or 'unencrypted'".to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct ServerRecord {
    pub id: Uuid,
    pub name: String,
    pub encryption_mode: String,
    pub owner_id: Uuid,
}

pub fn validate_server_name(name: &str) -> Result<String, ServerError> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 100 {
        return Err(ServerError::Validation {
            field: "name",
            message: "must be 1-100 characters".to_string(),
        });
    }
    Ok(trimmed.to_string())
}

pub async fn create_server(
    pool: &PgPool,
    owner_id: Uuid,
    name: &str,
    encryption_mode: EncryptionMode,
) -> Result<ServerRecord, ServerError> {
    let name = validate_server_name(name)?;
    let mut tx = pool.begin().await?;

    let server = sqlx::query_as::<_, ServerRecord>(
        "INSERT INTO servers (name, encryption_mode, owner_id) VALUES ($1, $2, $3) RETURNING id, name, encryption_mode, owner_id",
    )
    .bind(&name)
    .bind(encryption_mode.as_str())
    .bind(owner_id)
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query("INSERT INTO server_members (server_id, user_id, role) VALUES ($1, $2, 'owner')")
        .bind(server.id)
        .bind(owner_id)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;
    Ok(server)
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct ChannelRecord {
    pub id: Uuid,
    pub server_id: Uuid,
    pub name: String,
    pub kind: String,
    pub position: i32,
}

pub fn validate_channel_name(name: &str) -> Result<String, ServerError> {
    let normalized = name.trim().to_lowercase();
    let valid = (1..=32).contains(&normalized.len())
        && normalized
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphanumeric())
        && normalized
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'));
    if !valid {
        return Err(ServerError::Validation {
            field: "name",
            message: "must be 1-32 characters using letters, digits, '-' or '_'".to_string(),
        });
    }
    Ok(normalized)
}

pub async fn create_channel(
    pool: &PgPool,
    server_id: Uuid,
    actor_id: Uuid,
    name: &str,
) -> Result<ChannelRecord, ServerError> {
    let name = validate_channel_name(name)?;
    let mut tx = pool.begin().await?;

    let server_row: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM servers WHERE id = $1 FOR UPDATE")
            .bind(server_id)
            .fetch_optional(&mut *tx)
            .await?;
    if server_row.is_none() {
        return Err(ServerError::ServerNotFound);
    }

    let role: Option<String> =
        sqlx::query_scalar("SELECT role FROM server_members WHERE server_id = $1 AND user_id = $2")
            .bind(server_id)
            .bind(actor_id)
            .fetch_optional(&mut *tx)
            .await?;

    match role.as_deref() {
        Some("owner") | Some("admin") => {}
        _ => return Err(ServerError::Forbidden),
    }

    let position: i32 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(position), -1) + 1 FROM channels WHERE server_id = $1",
    )
    .bind(server_id)
    .fetch_one(&mut *tx)
    .await?;

    let channel = sqlx::query_as::<_, ChannelRecord>(
        "INSERT INTO channels (server_id, name, kind, position) VALUES ($1, $2, 'text', $3) RETURNING id, server_id, name, kind, position",
    )
    .bind(server_id)
    .bind(name)
    .bind(position)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(channel)
}

#[cfg(test)]
mod tests {
    use super::{validate_channel_name, validate_server_name, EncryptionMode};

    #[test]
    fn encryption_mode_defaults_to_encrypted() {
        assert_eq!(EncryptionMode::default(), EncryptionMode::Encrypted);
        assert_eq!(EncryptionMode::Encrypted.as_str(), "encrypted");
        assert_eq!(EncryptionMode::Unencrypted.as_str(), "unencrypted");
    }

    #[test]
    fn channel_name_is_lowercased_and_checked() {
        assert_eq!(
            validate_channel_name("  General-Chat_1 ").unwrap(),
            "general-chat_1"
        );
        assert!(validate_channel_name("has space").is_err());
        assert!(validate_channel_name("").is_err());
        assert!(validate_channel_name(&"x".repeat(33)).is_err());
    }

    #[test]
    fn server_name_is_trimmed_and_checked() {
        assert_eq!(
            validate_server_name("  My Community  ").unwrap(),
            "My Community"
        );
        assert!(validate_server_name("   ").is_err());
        assert!(validate_server_name(&"x".repeat(101)).is_err());
    }
}

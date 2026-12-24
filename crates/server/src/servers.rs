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

#[cfg(test)]
mod tests {
    use super::{validate_server_name, EncryptionMode};

    #[test]
    fn encryption_mode_defaults_to_encrypted() {
        assert_eq!(EncryptionMode::default(), EncryptionMode::Encrypted);
        assert_eq!(EncryptionMode::Encrypted.as_str(), "encrypted");
        assert_eq!(EncryptionMode::Unencrypted.as_str(), "unencrypted");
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

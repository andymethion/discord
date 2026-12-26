use super::password::{hash_password, PasswordError};
use sqlx::PgPool;
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum AuthError {
    #[error("invalid {field}: {message}")]
    Validation {
        field: &'static str,
        message: String,
    },
    #[error("an account with this email or username already exists")]
    DuplicateIdentifier,
    #[error("invalid email or password")]
    InvalidCredentials,
    #[error("invalid or expired session")]
    InvalidSession,
    #[error("invalid access token")]
    InvalidToken,
    #[error("password hashing failed: {0}")]
    Password(#[from] PasswordError),
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct UserRecord {
    pub id: Uuid,
    pub email: String,
    pub username: String,
    pub display_name: String,
    pub password_hash: String,
    pub avatar_file_id: Option<Uuid>,
}

pub struct NewUser {
    pub email: String,
    pub username: String,
    pub display_name: Option<String>,
    pub password: String,
}

pub async fn register_user(pool: &PgPool, new_user: NewUser) -> Result<UserRecord, AuthError> {
    let (email, username, display_name) = validate_profile(
        &new_user.email,
        &new_user.username,
        new_user.display_name.as_deref(),
    )?;
    validate_password(&new_user.password)?;
    let password_hash = hash_password(&new_user.password)?;

    let record = sqlx::query_as::<_, UserRecord>(
        "INSERT INTO users (email, username, display_name, password_hash) VALUES ($1, $2, $3, $4) RETURNING id, email, username, display_name, password_hash, avatar_file_id",
    )
    .bind(email)
    .bind(username)
    .bind(display_name)
    .bind(password_hash)
    .fetch_one(pool)
    .await
    .map_err(map_insert_error)?;

    Ok(record)
}

pub async fn find_user_summary(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Option<discord_core::auth::UserSummary>, AuthError> {
    #[derive(sqlx::FromRow)]
    struct UserRow {
        id: Uuid,
        email: String,
        username: String,
        display_name: String,
        avatar_file_id: Option<Uuid>,
    }

    let row = sqlx::query_as::<_, UserRow>(
        "SELECT id, email, username, display_name, avatar_file_id FROM users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?;

    Ok(row.map(|row| discord_core::auth::UserSummary {
        id: row.id.to_string(),
        email: row.email,
        username: row.username,
        display_name: row.display_name,
        avatar_file_id: row.avatar_file_id.map(|id| id.to_string()),
    }))
}

pub fn validate_display_name(display_name: &str) -> Result<String, AuthError> {
    let trimmed = display_name.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 64 {
        return Err(AuthError::Validation {
            field: "display_name",
            message: "display_name must be between 1 and 64 characters".to_string(),
        });
    }
    Ok(trimmed.to_string())
}

pub async fn update_display_name(
    pool: &PgPool,
    user_id: Uuid,
    display_name: &str,
) -> Result<discord_core::auth::UserSummary, AuthError> {
    let display_name = validate_display_name(display_name)?;
    #[derive(sqlx::FromRow)]
    struct UserRow {
        id: Uuid,
        email: String,
        username: String,
        display_name: String,
        avatar_file_id: Option<Uuid>,
    }
    let row = sqlx::query_as::<_, UserRow>(
        "UPDATE users SET display_name = $1 WHERE id = $2 RETURNING id, email, username, display_name, avatar_file_id",
    )
    .bind(display_name)
    .bind(user_id)
    .fetch_optional(pool)
    .await?;
    row.map(|row| discord_core::auth::UserSummary {
        id: row.id.to_string(),
        email: row.email,
        username: row.username,
        display_name: row.display_name,
        avatar_file_id: row.avatar_file_id.map(|id| id.to_string()),
    })
    .ok_or(AuthError::InvalidSession)
}

pub fn validate_status_text(status_text: &str) -> Result<String, AuthError> {
    let trimmed = status_text.trim();
    if trimmed.chars().count() > 100 {
        return Err(AuthError::Validation {
            field: "status_text",
            message: "status_text must be at most 100 characters".to_string(),
        });
    }
    Ok(trimmed.to_string())
}

pub async fn set_status_text(
    pool: &PgPool,
    user_id: Uuid,
    status_text: &str,
) -> Result<String, AuthError> {
    let status_text = validate_status_text(status_text)?;
    let updated: Option<String> =
        sqlx::query_scalar("UPDATE users SET status_text = $1 WHERE id = $2 RETURNING status_text")
            .bind(&status_text)
            .bind(user_id)
            .fetch_optional(pool)
            .await?;
    updated.ok_or(AuthError::InvalidSession)
}

pub async fn server_ids_for_user(pool: &PgPool, user_id: Uuid) -> Result<Vec<Uuid>, AuthError> {
    let ids: Vec<Uuid> =
        sqlx::query_scalar("SELECT server_id FROM server_members WHERE user_id = $1")
            .bind(user_id)
            .fetch_all(pool)
            .await?;
    Ok(ids)
}

pub async fn set_avatar_file(pool: &PgPool, user_id: Uuid, file_id: Uuid) -> Result<(), AuthError> {
    let file = crate::files::get_file(pool, file_id)
        .await
        .map_err(AuthError::Database)?;
    let valid = file.as_ref().is_some_and(|file| {
        file.uploader_id == user_id && file.context_kind == "avatar" && file.context_id == user_id
    });
    if !valid {
        return Err(AuthError::Validation {
            field: "file_id",
            message: "file is not an avatar upload by this user".to_string(),
        });
    }
    sqlx::query("UPDATE users SET avatar_file_id = $1 WHERE id = $2")
        .bind(file_id)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn block_user(
    pool: &PgPool,
    blocker_id: Uuid,
    blocked_id: Uuid,
) -> Result<(), AuthError> {
    if blocker_id == blocked_id {
        return Err(AuthError::Validation {
            field: "blocked_id",
            message: "cannot block yourself".to_string(),
        });
    }
    if find_user_summary(pool, blocked_id).await?.is_none() {
        return Err(AuthError::Validation {
            field: "blocked_id",
            message: "user not found".to_string(),
        });
    }
    sqlx::query(
        "INSERT INTO blocked_users (blocker_id, blocked_id) VALUES ($1, $2) ON CONFLICT (blocker_id, blocked_id) DO NOTHING",
    )
    .bind(blocker_id)
    .bind(blocked_id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn unblock_user(
    pool: &PgPool,
    blocker_id: Uuid,
    blocked_id: Uuid,
) -> Result<(), AuthError> {
    let result = sqlx::query("DELETE FROM blocked_users WHERE blocker_id = $1 AND blocked_id = $2")
        .bind(blocker_id)
        .bind(blocked_id)
        .execute(pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(AuthError::Validation {
            field: "blocked_id",
            message: "user is not blocked".to_string(),
        });
    }
    Ok(())
}

pub async fn list_blocked_users(
    pool: &PgPool,
    blocker_id: Uuid,
) -> Result<Vec<discord_core::auth::UserSummary>, AuthError> {
    let rows: Vec<(Uuid, String, String, String, Option<Uuid>)> = sqlx::query_as(
        "SELECT u.id, u.email, u.username, u.display_name, u.avatar_file_id FROM blocked_users b JOIN users u ON u.id = b.blocked_id WHERE b.blocker_id = $1 ORDER BY u.username",
    )
    .bind(blocker_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, email, username, display_name, avatar_file_id)| {
            discord_core::auth::UserSummary {
                id: id.to_string(),
                email,
                username,
                display_name,
                avatar_file_id: avatar_file_id.map(|value| value.to_string()),
            }
        })
        .collect())
}

pub async fn set_recovery_vault(
    pool: &PgPool,
    user_id: Uuid,
    ciphertext: &str,
) -> Result<(), AuthError> {
    sqlx::query("UPDATE users SET recovery_vault_ciphertext = $1 WHERE id = $2")
        .bind(ciphertext)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn get_recovery_vault(pool: &PgPool, user_id: Uuid) -> Result<Option<String>, AuthError> {
    let ciphertext: Option<Option<String>> =
        sqlx::query_scalar("SELECT recovery_vault_ciphertext FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_optional(pool)
            .await?;
    Ok(ciphertext.flatten())
}

pub async fn search_users(
    pool: &PgPool,
    query: &str,
) -> Result<Vec<discord_core::auth::UserSummary>, AuthError> {
    let pattern = format!("%{}%", query.trim().to_lowercase());

    #[derive(sqlx::FromRow)]
    struct UserRow {
        id: Uuid,
        email: String,
        username: String,
        display_name: String,
        avatar_file_id: Option<Uuid>,
    }

    let rows = sqlx::query_as::<_, UserRow>(
        "SELECT id, email, username, display_name, avatar_file_id FROM users WHERE lower(username) LIKE $1 OR lower(display_name) LIKE $1 ORDER BY username LIMIT 20",
    )
    .bind(pattern)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|row| discord_core::auth::UserSummary {
            id: row.id.to_string(),
            email: row.email,
            username: row.username,
            display_name: row.display_name,
            avatar_file_id: row.avatar_file_id.map(|id| id.to_string()),
        })
        .collect())
}

fn map_insert_error(error: sqlx::Error) -> AuthError {
    if let Some(database_error) = error.as_database_error() {
        if database_error.code().as_deref() == Some("23505") {
            return AuthError::DuplicateIdentifier;
        }
    }
    AuthError::Database(error)
}

pub fn validate_profile(
    email: &str,
    username: &str,
    display_name: Option<&str>,
) -> Result<(String, String, String), AuthError> {
    discord_core::validation::validate_profile(email, username, display_name)
        .map_err(map_validation_error)
}

fn map_validation_error(error: discord_core::validation::ValidationError) -> AuthError {
    AuthError::Validation {
        field: error.field,
        message: error.message,
    }
}

pub fn normalize_email(email: &str) -> Result<String, AuthError> {
    discord_core::validation::normalize_email(email).map_err(map_validation_error)
}

pub fn normalize_username(username: &str) -> Result<String, AuthError> {
    discord_core::validation::normalize_username(username).map_err(map_validation_error)
}

pub fn validate_password(password: &str) -> Result<(), AuthError> {
    discord_core::validation::validate_password(password).map_err(map_validation_error)
}

#[cfg(test)]
mod tests {
    use super::{
        normalize_email, normalize_username, validate_display_name, validate_password,
        validate_profile, validate_status_text,
    };

    #[test]
    fn email_is_trimmed_and_lowercased() {
        assert_eq!(
            normalize_email("  Alice@Example.COM ").unwrap(),
            "alice@example.com"
        );
    }

    #[test]
    fn email_without_domain_is_rejected() {
        assert!(normalize_email("alice@").is_err());
        assert!(normalize_email("alice.example.com").is_err());
    }

    #[test]
    fn username_is_trimmed_and_lowercased() {
        assert_eq!(normalize_username("  Alice_1 ").unwrap(), "alice_1");
    }

    #[test]
    fn username_with_invalid_characters_is_rejected() {
        assert!(normalize_username("al ice").is_err());
        assert!(normalize_username("ab").is_err());
        assert!(normalize_username("_alice").is_err());
    }

    #[test]
    fn short_password_is_rejected() {
        assert!(validate_password("short").is_err());
        assert!(validate_password("long-enough-password").is_ok());
    }

    #[test]
    fn status_text_is_trimmed_and_bounded() {
        assert_eq!(validate_status_text("  Busy atm  ").unwrap(), "Busy atm");
        assert_eq!(validate_status_text("   ").unwrap(), "");
        assert!(validate_status_text(&"x".repeat(100)).is_ok());
        assert!(validate_status_text(&"x".repeat(101)).is_err());
    }

    #[test]
    fn display_name_update_is_trimmed_and_bounded() {
        assert_eq!(
            validate_display_name("  Alice Cooper  ").unwrap(),
            "Alice Cooper"
        );
        assert!(validate_display_name("   ").is_err());
        assert!(validate_display_name(&"x".repeat(65)).is_err());
        assert!(validate_display_name(&"x".repeat(64)).is_ok());
    }

    #[test]
    fn empty_display_name_falls_back_to_username() {
        assert_eq!(
            validate_profile("alice@example.com", "alice", Some("  ")).unwrap(),
            (
                "alice@example.com".to_string(),
                "alice".to_string(),
                "alice".to_string()
            )
        );
    }
}

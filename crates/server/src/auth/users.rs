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
        "INSERT INTO users (email, username, display_name, password_hash) VALUES ($1, $2, $3, $4) RETURNING id, email, username, display_name, password_hash",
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
    }

    let row = sqlx::query_as::<_, UserRow>(
        "SELECT id, email, username, display_name FROM users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?;

    Ok(row.map(|row| discord_core::auth::UserSummary {
        id: row.id.to_string(),
        email: row.email,
        username: row.username,
        display_name: row.display_name,
    }))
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
    let email = normalize_email(email)?;
    let username = normalize_username(username)?;
    let display_name = match display_name.map(str::trim).filter(|name| !name.is_empty()) {
        Some(name) => {
            if name.chars().count() > 64 {
                return Err(AuthError::Validation {
                    field: "display_name",
                    message: "must be at most 64 characters".to_string(),
                });
            }
            name.to_string()
        }
        None => username.clone(),
    };
    Ok((email, username, display_name))
}

pub fn normalize_email(email: &str) -> Result<String, AuthError> {
    let normalized = email.trim().to_lowercase();
    let valid = normalized.len() <= 254
        && !normalized.chars().any(char::is_whitespace)
        && normalized.matches('@').count() == 1
        && normalized.split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty()
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
        });
    if !valid {
        return Err(AuthError::Validation {
            field: "email",
            message: "must be a valid email address".to_string(),
        });
    }
    Ok(normalized)
}

pub fn normalize_username(username: &str) -> Result<String, AuthError> {
    let normalized = username.trim().to_lowercase();
    let valid = (3..=32).contains(&normalized.len())
        && normalized
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphanumeric())
        && normalized
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.'));
    if !valid {
        return Err(AuthError::Validation {
            field: "username",
            message: "must be 3-32 characters using letters, digits, '_' or '.'".to_string(),
        });
    }
    Ok(normalized)
}

pub fn validate_password(password: &str) -> Result<(), AuthError> {
    if password.chars().count() < 8 {
        return Err(AuthError::Validation {
            field: "password",
            message: "must be at least 8 characters".to_string(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{normalize_email, normalize_username, validate_password, validate_profile};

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

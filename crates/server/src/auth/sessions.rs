use super::password::verify_password;
use super::users::{normalize_email, AuthError};
use crate::config::Config;
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub sid: String,
    pub exp: usize,
    pub iat: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TokenPair {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: u64,
}

pub async fn sign_in(
    pool: &PgPool,
    config: &Config,
    email: &str,
    password: &str,
) -> Result<TokenPair, AuthError> {
    let email = normalize_email(email).map_err(|_| AuthError::InvalidCredentials)?;

    #[derive(sqlx::FromRow)]
    struct CredentialRow {
        id: Uuid,
        password_hash: String,
    }

    let user = sqlx::query_as::<_, CredentialRow>(
        "SELECT id, password_hash FROM users WHERE lower(email) = $1",
    )
    .bind(email)
    .fetch_optional(pool)
    .await?;

    let Some(user) = user else {
        return Err(AuthError::InvalidCredentials);
    };
    if !verify_password(password, &user.password_hash) {
        return Err(AuthError::InvalidCredentials);
    }

    create_session(pool, config, user.id).await
}

pub async fn start_session(
    pool: &PgPool,
    config: &Config,
    user_id: Uuid,
) -> Result<TokenPair, AuthError> {
    create_session(pool, config, user_id).await
}

pub async fn refresh(
    pool: &PgPool,
    config: &Config,
    refresh_token: &str,
) -> Result<TokenPair, AuthError> {
    let mut tx = pool.begin().await?;

    #[derive(sqlx::FromRow)]
    struct ActiveSession {
        user_id: Uuid,
        still_valid: bool,
    }

    let session = sqlx::query_as::<_, ActiveSession>(
        "SELECT user_id, expires_at > now() AS still_valid FROM sessions WHERE refresh_token_hash = $1 AND revoked_at IS NULL FOR UPDATE",
    )
    .bind(hash_refresh_token(refresh_token))
    .fetch_optional(&mut *tx)
    .await?;

    let Some(session) = session.filter(|session| session.still_valid) else {
        return Err(AuthError::InvalidSession);
    };

    sqlx::query("UPDATE sessions SET revoked_at = now() WHERE refresh_token_hash = $1")
        .bind(hash_refresh_token(refresh_token))
        .execute(&mut *tx)
        .await?;

    let new_refresh_token = random_token();
    let session_id: Uuid = sqlx::query_scalar(
        "INSERT INTO sessions (user_id, refresh_token_hash, expires_at) VALUES ($1, $2, now() + ($3::bigint * interval '1 second')) RETURNING id",
    )
    .bind(session.user_id)
    .bind(hash_refresh_token(&new_refresh_token))
    .bind(config.refresh_token_ttl_seconds as i64)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(TokenPair {
        access_token: issue_access_token(config, session.user_id, session_id)?,
        refresh_token: new_refresh_token,
        expires_in: config.access_token_ttl_seconds,
    })
}

pub async fn logout(pool: &PgPool, refresh_token: &str) -> Result<(), AuthError> {
    sqlx::query("UPDATE sessions SET revoked_at = now() WHERE refresh_token_hash = $1 AND revoked_at IS NULL")
        .bind(hash_refresh_token(refresh_token))
        .execute(pool)
        .await?;
    Ok(())
}

pub fn issue_access_token(
    config: &Config,
    user_id: Uuid,
    session_id: Uuid,
) -> Result<String, AuthError> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| AuthError::InvalidToken)?
        .as_secs() as usize;
    let claims = Claims {
        sub: user_id.to_string(),
        sid: session_id.to_string(),
        iat: now,
        exp: now + config.access_token_ttl_seconds as usize,
    };
    let key = EncodingKey::from_secret(config.jwt_secret.as_bytes())
        .map_err(|_| AuthError::InvalidToken)?;
    encode(&Header::default(), &claims, &key).map_err(|_| AuthError::InvalidToken)
}

pub fn verify_access_token(config: &Config, token: &str) -> Result<Claims, AuthError> {
    let key = DecodingKey::from_secret(config.jwt_secret.as_bytes())
        .map_err(|_| AuthError::InvalidToken)?;
    let data = decode::<Claims>(token, &key, &Validation::new(Algorithm::HS256))
        .map_err(|_| AuthError::InvalidToken)?;
    Ok(data.claims)
}

async fn create_session(
    pool: &PgPool,
    config: &Config,
    user_id: Uuid,
) -> Result<TokenPair, AuthError> {
    let refresh_token = random_token();
    let session_id: Uuid = sqlx::query_scalar(
        "INSERT INTO sessions (user_id, refresh_token_hash, expires_at) VALUES ($1, $2, now() + ($3::bigint * interval '1 second')) RETURNING id",
    )
    .bind(user_id)
    .bind(hash_refresh_token(&refresh_token))
    .bind(config.refresh_token_ttl_seconds as i64)
    .fetch_one(pool)
    .await?;

    Ok(TokenPair {
        access_token: issue_access_token(config, user_id, session_id)?,
        refresh_token,
        expires_in: config.access_token_ttl_seconds,
    })
}

fn random_token() -> String {
    rand::random::<[u8; 32]>()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn hash_refresh_token(token: &str) -> String {
    Sha256::digest(token.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::issue_access_token;
    use crate::auth::users::AuthError;
    use crate::config::Config;
    use std::collections::HashMap;
    use uuid::Uuid;

    #[test]
    fn access_token_round_trips_user_and_session() {
        let config = Config::from_vars(HashMap::new()).unwrap();
        let user_id = Uuid::new_v4();
        let session_id = Uuid::new_v4();

        let token = issue_access_token(&config, user_id, session_id).unwrap();
        let claims = super::verify_access_token(&config, &token).unwrap();

        assert_eq!(claims.sub, user_id.to_string());
        assert_eq!(claims.sid, session_id.to_string());
    }

    #[test]
    fn tampered_access_token_is_rejected() {
        let config = Config::from_vars(HashMap::new()).unwrap();
        let token = issue_access_token(&config, Uuid::new_v4(), Uuid::new_v4()).unwrap();

        let result = super::verify_access_token(&config, &format!("{token}x"));

        assert!(matches!(result, Err(AuthError::InvalidToken)));
    }
}

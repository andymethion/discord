use crate::config::Config;
use crate::servers::{get_server_with_role, require_channel_access, ServerError};
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct VoiceParticipantRecord {
    pub user_id: Uuid,
    pub username: String,
    pub display_name: String,
}

#[derive(Debug, Serialize)]
struct VideoGrant {
    room: String,
    #[serde(rename = "roomJoin")]
    room_join: bool,
    #[serde(rename = "canPublish")]
    can_publish: bool,
    #[serde(rename = "canSubscribe")]
    can_subscribe: bool,
}

#[derive(Debug, Serialize)]
struct LiveKitClaims {
    iss: String,
    sub: String,
    name: String,
    iat: i64,
    nbf: i64,
    exp: i64,
    video: VideoGrant,
}

pub fn room_name(server_id: Uuid, channel_id: Uuid) -> String {
    format!("server-{server_id}-channel-{channel_id}")
}

pub fn dm_room_name(conversation_id: Uuid) -> String {
    format!("dm-{conversation_id}")
}

pub fn group_room_name(group_id: Uuid) -> String {
    format!("group-{group_id}")
}

pub fn mint_livekit_token(
    config: &Config,
    user_id: Uuid,
    username: &str,
    room: &str,
) -> Result<String, ServerError> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| ServerError::Validation {
            field: "created_at",
            message: "clock is before the Unix epoch".to_string(),
        })?
        .as_secs() as i64;
    let claims = LiveKitClaims {
        iss: config.livekit_api_key.clone(),
        sub: user_id.to_string(),
        name: username.to_string(),
        iat: now,
        nbf: now,
        exp: now + 3600,
        video: VideoGrant {
            room: room.to_string(),
            room_join: true,
            can_publish: true,
            can_subscribe: true,
        },
    };
    let key = jsonwebtoken::EncodingKey::from_secret(config.livekit_api_secret.as_bytes())
        .map_err(|error| ServerError::Store(error.to_string()))?;
    jsonwebtoken::encode(&jsonwebtoken::Header::default(), &claims, &key)
        .map_err(|error| ServerError::Store(error.to_string()))
}

async fn require_voice_channel(
    pool: &PgPool,
    server_id: Uuid,
    channel_id: Uuid,
    actor_id: Uuid,
) -> Result<String, ServerError> {
    require_channel_access(pool, channel_id, actor_id).await?;
    let row: Option<(Uuid, String)> =
        sqlx::query_as("SELECT server_id, kind FROM channels WHERE id = $1")
            .bind(channel_id)
            .fetch_optional(pool)
            .await?;
    match row {
        Some((row_server_id, kind)) if row_server_id == server_id && kind == "voice" => Ok(kind),
        Some((row_server_id, _)) if row_server_id == server_id => Err(ServerError::Validation {
            field: "channel_id",
            message: "channel is not a voice channel".to_string(),
        }),
        _ => Err(ServerError::ChannelNotFound),
    }
}

async fn username_of(pool: &PgPool, user_id: Uuid) -> Result<String, ServerError> {
    let username: Option<String> = sqlx::query_scalar("SELECT username FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(pool)
        .await?;
    username.ok_or(ServerError::MemberNotFound)
}

pub async fn mint_dm_voice_token(
    pool: &PgPool,
    config: &Config,
    conversation_id: Uuid,
    actor_id: Uuid,
) -> Result<(String, String), ServerError> {
    let is_participant =
        crate::conversations::user_is_direct_participant(pool, conversation_id, actor_id)
            .await
            .map_err(|error| match error {
                crate::conversations::ConversationError::Database(db_error) => {
                    ServerError::Database(db_error)
                }
                _ => ServerError::Forbidden,
            })?;
    if !is_participant {
        return Err(ServerError::Forbidden);
    }
    let username = username_of(pool, actor_id).await?;
    let room = dm_room_name(conversation_id);
    let token = mint_livekit_token(config, actor_id, &username, &room)?;
    Ok((room, token))
}

pub async fn mint_group_voice_token(
    pool: &PgPool,
    config: &Config,
    group_id: Uuid,
    actor_id: Uuid,
) -> Result<(String, String), ServerError> {
    let is_participant = crate::groups::user_is_group_participant(pool, group_id, actor_id)
        .await
        .map_err(|error| match error {
            crate::groups::GroupError::Database(db_error) => ServerError::Database(db_error),
            _ => ServerError::Forbidden,
        })?;
    if !is_participant {
        return Err(ServerError::Forbidden);
    }
    let username = username_of(pool, actor_id).await?;
    let room = group_room_name(group_id);
    let token = mint_livekit_token(config, actor_id, &username, &room)?;
    Ok((room, token))
}

pub async fn join_voice_channel(
    pool: &PgPool,
    config: &Config,
    server_id: Uuid,
    channel_id: Uuid,
    actor_id: Uuid,
) -> Result<(String, String), ServerError> {
    require_voice_channel(pool, server_id, channel_id, actor_id).await?;
    crate::servers::require_not_timed_out(pool, server_id, actor_id).await?;
    let username = username_of(pool, actor_id).await?;
    sqlx::query(
        "INSERT INTO voice_presences (channel_id, user_id) VALUES ($1, $2) ON CONFLICT (channel_id, user_id) DO UPDATE SET joined_at = now()",
    )
    .bind(channel_id)
    .bind(actor_id)
    .execute(pool)
    .await?;
    let room = room_name(server_id, channel_id);
    let token = mint_livekit_token(config, actor_id, &username, &room)?;
    Ok((room, token))
}

pub async fn leave_voice_channel(
    pool: &PgPool,
    server_id: Uuid,
    channel_id: Uuid,
    actor_id: Uuid,
) -> Result<(), ServerError> {
    require_voice_channel(pool, server_id, channel_id, actor_id).await?;
    sqlx::query("DELETE FROM voice_presences WHERE channel_id = $1 AND user_id = $2")
        .bind(channel_id)
        .bind(actor_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn list_voice_participants(
    pool: &PgPool,
    server_id: Uuid,
    channel_id: Uuid,
    actor_id: Uuid,
) -> Result<Vec<VoiceParticipantRecord>, ServerError> {
    // Membership is required even to ask who is present.
    get_server_with_role(pool, server_id, actor_id).await?;
    require_voice_channel(pool, server_id, channel_id, actor_id).await?;
    let participants = sqlx::query_as::<_, VoiceParticipantRecord>(
        "SELECT vp.user_id, u.username, u.display_name FROM voice_presences vp JOIN users u ON u.id = vp.user_id WHERE vp.channel_id = $1 ORDER BY vp.joined_at, vp.user_id",
    )
    .bind(channel_id)
    .fetch_all(pool)
    .await?;
    Ok(participants)
}

#[cfg(test)]
mod tests {
    use super::room_name;
    use std::collections::HashMap;
    use uuid::Uuid;

    #[test]
    fn room_name_is_scoped_to_server_and_channel() {
        let server = Uuid::nil();
        let channel = Uuid::nil();
        assert_eq!(
            room_name(server, channel),
            "server-00000000-0000-0000-0000-000000000000-channel-00000000-0000-0000-0000-000000000000"
        );
    }

    #[test]
    fn minted_token_has_three_parts_and_livekit_claims() {
        let config = crate::config::Config::from_vars(HashMap::new()).unwrap();
        let user = Uuid::nil();
        let token = super::mint_livekit_token(&config, user, "olga", "room-1").unwrap();
        assert_eq!(token.split('.').count(), 3);
        // Issuer must be the LiveKit API key so LiveKit accepts the token.
        let payload_b64 = token.split('.').nth(1).unwrap();
        let mut padded = payload_b64.to_string();
        while padded.len() % 4 != 0 {
            padded.push('=');
        }
        use base64::Engine;
        let raw = base64::engine::general_purpose::URL_SAFE
            .decode(padded.as_bytes())
            .unwrap();
        let claims: serde_json::Value = serde_json::from_slice(&raw).unwrap();
        assert_eq!(claims["iss"], "devkey");
        assert_eq!(claims["sub"], user.to_string());
        assert_eq!(claims["name"], "olga");
        assert_eq!(claims["video"]["room"], "room-1");
        assert_eq!(claims["video"]["canPublish"], true);
    }
}

use sha2::{Digest, Sha256};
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
    #[error("member not found")]
    MemberNotFound,
    #[error("forbidden")]
    Forbidden,
    #[error("invalid or expired invitation")]
    InvalidInvite,
    #[error("invite not found")]
    InviteNotFound,
    #[error("message store error: {0}")]
    Store(String),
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
    pub icon_file_id: Option<Uuid>,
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
        "INSERT INTO servers (name, encryption_mode, owner_id) VALUES ($1, $2, $3) RETURNING id, name, encryption_mode, owner_id, icon_file_id",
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

    let member_role_id: Uuid = sqlx::query_scalar(
        "INSERT INTO roles (server_id, name, permissions, position, is_default) VALUES ($1, 'Member', $2, 0, true) RETURNING id",
    )
    .bind(server.id)
    .bind(discord_core::servers::PERM_VIEW_CHANNELS | discord_core::servers::PERM_SEND_MESSAGES)
    .fetch_one(&mut *tx)
    .await?;
    let _ = member_role_id;
    let admin_role_id: Uuid = sqlx::query_scalar(
        "INSERT INTO roles (server_id, name, permissions, position, is_default) VALUES ($1, 'Admin', $2, 1, false) RETURNING id",
    )
    .bind(server.id)
    .bind(discord_core::servers::PERM_ALL)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("INSERT INTO server_member_roles (user_id, role_id) VALUES ($1, $2)")
        .bind(owner_id)
        .bind(admin_role_id)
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
    pub category_id: Option<Uuid>,
    pub is_private: bool,
    pub parent_id: Option<Uuid>,
    pub thread_root_message_id: Option<Uuid>,
    pub topic: String,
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

pub fn validate_channel_topic(topic: &str) -> Result<String, ServerError> {
    let trimmed = topic.trim();
    if trimmed.chars().count() > 200 {
        return Err(ServerError::Validation {
            field: "topic",
            message: "must be at most 200 characters".to_string(),
        });
    }
    Ok(trimmed.to_string())
}

pub async fn create_channel(
    pool: &PgPool,
    server_id: Uuid,
    actor_id: Uuid,
    name: &str,
) -> Result<ChannelRecord, ServerError> {
    create_channel_with_visibility(pool, server_id, actor_id, name, false).await
}

pub async fn create_channel_with_visibility(
    pool: &PgPool,
    server_id: Uuid,
    actor_id: Uuid,
    name: &str,
    is_private: bool,
) -> Result<ChannelRecord, ServerError> {
    create_channel_full(pool, server_id, actor_id, name, is_private, "text", 0).await
}

pub async fn create_channel_full(
    pool: &PgPool,
    server_id: Uuid,
    actor_id: Uuid,
    name: &str,
    is_private: bool,
    kind: &str,
    slowmode_seconds: i32,
) -> Result<ChannelRecord, ServerError> {
    if !(0..=MAX_SLOWMODE_SECONDS).contains(&slowmode_seconds) {
        return Err(ServerError::Validation {
            field: "slowmode_seconds",
            message: format!("must be between 0 and {MAX_SLOWMODE_SECONDS}"),
        });
    }
    if kind != "text" && kind != "forum" && kind != "voice" {
        return Err(ServerError::Validation {
            field: "kind",
            message: "must be text, forum or voice".to_string(),
        });
    }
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

    let allowed = match role.as_deref() {
        Some("owner") | Some("admin") => true,
        Some(_) => {
            let assigned: Vec<i64> = sqlx::query_scalar(
                "SELECT r.permissions FROM roles r JOIN server_member_roles smr ON smr.role_id = r.id WHERE r.server_id = $1 AND smr.user_id = $2",
            )
            .bind(server_id)
            .bind(actor_id)
            .fetch_all(&mut *tx)
            .await?;
            if assigned.is_empty() {
                let default_permissions: Option<i64> = sqlx::query_scalar(
                    "SELECT permissions FROM roles WHERE server_id = $1 AND is_default",
                )
                .bind(server_id)
                .fetch_optional(&mut *tx)
                .await?;
                default_permissions
                    .map(|permissions| {
                        permissions & discord_core::servers::PERM_MANAGE_CHANNELS != 0
                    })
                    .unwrap_or(false)
            } else {
                assigned.iter().any(|permissions| {
                    permissions & discord_core::servers::PERM_MANAGE_CHANNELS != 0
                })
            }
        }
        _ => false,
    };
    if !allowed {
        return Err(ServerError::Forbidden);
    }

    let position: i32 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(position), -1) + 1 FROM channels WHERE server_id = $1",
    )
    .bind(server_id)
    .fetch_one(&mut *tx)
    .await?;

    let channel = sqlx::query_as::<_, ChannelRecord>(
        "INSERT INTO channels (server_id, name, kind, is_private, position) VALUES ($1, $2, $3, $4, $5) RETURNING id, server_id, name, kind, position, category_id, is_private, parent_id, thread_root_message_id, topic",
    )
    .bind(server_id)
    .bind(name)
    .bind(kind)
    .bind(is_private)
    .bind(position)
    .fetch_one(&mut *tx)
    .await?;

    if slowmode_seconds > 0 {
        sqlx::query("INSERT INTO channel_slowmodes (channel_id, seconds) VALUES ($1, $2)")
            .bind(channel.id)
            .bind(slowmode_seconds)
            .execute(&mut *tx)
            .await?;
    }

    if is_private {
        sqlx::query(
            "INSERT INTO channel_members (channel_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
        )
        .bind(channel.id)
        .bind(actor_id)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    Ok(channel)
}

pub struct CreatedInvite {
    pub id: Uuid,
    pub server_id: Uuid,
    pub code: String,
}

pub fn generate_invite_code() -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    (0..12)
        .map(|_| {
            let index = rand::random::<u8>() as usize % ALPHABET.len();
            ALPHABET[index] as char
        })
        .collect()
}

pub fn hash_invite_code(code: &str) -> String {
    Sha256::digest(code.trim().to_uppercase().as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct InviteListRecord {
    pub id: Uuid,
    pub created_by: Uuid,
    pub created_at_ms: i64,
    pub expires_at_ms: Option<i64>,
    pub max_uses: Option<i32>,
    pub used_count: i32,
    pub revoked: bool,
}

pub async fn list_invites(
    pool: &PgPool,
    server_id: Uuid,
    actor_id: Uuid,
) -> Result<Vec<InviteListRecord>, ServerError> {
    require_permission(
        pool,
        server_id,
        actor_id,
        discord_core::servers::PERM_MANAGE_GUILD,
    )
    .await?;
    let rows = sqlx::query_as::<_, (Uuid, Uuid, i64, Option<i64>, Option<i32>, i32, bool)>(
        "SELECT id, created_by, (extract(epoch from created_at) * 1000)::bigint, (extract(epoch from expires_at) * 1000)::bigint, max_uses, used_count, revoked_at IS NOT NULL FROM invitations WHERE server_id = $1 ORDER BY created_at DESC, id DESC",
    )
    .bind(server_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(id, created_by, created_at_ms, expires_at_ms, max_uses, used_count, revoked)| {
                InviteListRecord {
                    id,
                    created_by,
                    created_at_ms,
                    expires_at_ms,
                    max_uses,
                    used_count,
                    revoked,
                }
            },
        )
        .collect())
}

pub async fn revoke_invite(
    pool: &PgPool,
    server_id: Uuid,
    invite_id: Uuid,
    actor_id: Uuid,
) -> Result<(), ServerError> {
    require_permission(
        pool,
        server_id,
        actor_id,
        discord_core::servers::PERM_MANAGE_GUILD,
    )
    .await?;
    let result =
        sqlx::query("UPDATE invitations SET revoked_at = now() WHERE id = $1 AND server_id = $2")
            .bind(invite_id)
            .bind(server_id)
            .execute(pool)
            .await?;
    if result.rows_affected() == 0 {
        return Err(ServerError::InviteNotFound);
    }
    Ok(())
}

pub async fn create_invite(
    pool: &PgPool,
    server_id: Uuid,
    actor_id: Uuid,
    max_uses: Option<i32>,
    expires_in_seconds: Option<i64>,
) -> Result<CreatedInvite, ServerError> {
    if max_uses.is_some_and(|uses| uses <= 0) {
        return Err(ServerError::Validation {
            field: "max_uses",
            message: "must be positive".to_string(),
        });
    }
    if expires_in_seconds.is_some_and(|seconds| seconds <= 0) {
        return Err(ServerError::Validation {
            field: "expires_in_seconds",
            message: "must be positive".to_string(),
        });
    }

    require_permission(
        pool,
        server_id,
        actor_id,
        discord_core::servers::PERM_CREATE_INSTANT_INVITE,
    )
    .await?;

    let mut tx = pool.begin().await?;
    let server_row: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM servers WHERE id = $1 FOR UPDATE")
            .bind(server_id)
            .fetch_optional(&mut *tx)
            .await?;
    if server_row.is_none() {
        return Err(ServerError::ServerNotFound);
    }

    let code = generate_invite_code();
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO invitations (server_id, code_hash, created_by, max_uses, expires_at) VALUES ($1, $2, $3, $4, CASE WHEN $5 IS NULL THEN NULL ELSE now() + ($5::bigint * interval '1 second') END) RETURNING id",
    )
    .bind(server_id)
    .bind(hash_invite_code(&code))
    .bind(actor_id)
    .bind(max_uses)
    .bind(expires_in_seconds)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(CreatedInvite {
        id,
        server_id,
        code,
    })
}

pub async fn join_server_by_invite(
    pool: &PgPool,
    user_id: Uuid,
    code: &str,
) -> Result<ServerRecord, ServerError> {
    let mut tx = pool.begin().await?;

    #[derive(sqlx::FromRow)]
    struct InviteRow {
        id: Uuid,
        server_id: Uuid,
        still_valid: bool,
    }

    let invite = sqlx::query_as::<_, InviteRow>(
        "SELECT id, server_id, (revoked_at IS NULL AND (expires_at IS NULL OR expires_at > now()) AND (max_uses IS NULL OR used_count < max_uses)) AS still_valid FROM invitations WHERE code_hash = $1 FOR UPDATE",
    )
    .bind(hash_invite_code(code))
    .fetch_optional(&mut *tx)
    .await?;

    let Some(invite) = invite.filter(|invite| invite.still_valid) else {
        return Err(ServerError::InvalidInvite);
    };

    let is_banned: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM server_bans WHERE server_id = $1 AND user_id = $2)",
    )
    .bind(invite.server_id)
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await?;
    if is_banned {
        return Err(ServerError::Forbidden);
    }

    let already_member: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM server_members WHERE server_id = $1 AND user_id = $2)",
    )
    .bind(invite.server_id)
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await?;

    if !already_member {
        sqlx::query(
            "INSERT INTO server_members (server_id, user_id, role) VALUES ($1, $2, 'member')",
        )
        .bind(invite.server_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
        sqlx::query("UPDATE invitations SET used_count = used_count + 1 WHERE id = $1")
            .bind(invite.id)
            .execute(&mut *tx)
            .await?;
    }

    let server = sqlx::query_as::<_, ServerRecord>(
        "SELECT id, name, encryption_mode, owner_id, icon_file_id FROM servers WHERE id = $1",
    )
    .bind(invite.server_id)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(server)
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct ServerWithRole {
    pub id: Uuid,
    pub name: String,
    pub encryption_mode: String,
    pub owner_id: Uuid,
    pub role: String,
    pub icon_file_id: Option<Uuid>,
}

pub async fn get_server_with_role(
    pool: &PgPool,
    server_id: Uuid,
    user_id: Uuid,
) -> Result<ServerWithRole, ServerError> {
    sqlx::query_as::<_, ServerWithRole>(
        "SELECT s.id, s.name, s.encryption_mode, s.owner_id, m.role, s.icon_file_id FROM servers s JOIN server_members m ON m.server_id = s.id WHERE s.id = $1 AND m.user_id = $2",
    )
    .bind(server_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await?
    .ok_or(ServerError::Forbidden)
}

pub async fn list_servers_for_user(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Vec<ServerWithRole>, ServerError> {
    let servers = sqlx::query_as::<_, ServerWithRole>(
        "SELECT s.id, s.name, s.encryption_mode, s.owner_id, m.role, s.icon_file_id FROM servers s JOIN server_members m ON m.server_id = s.id WHERE m.user_id = $1 ORDER BY s.created_at, s.id",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    Ok(servers)
}

pub async fn list_channels_for_member(
    pool: &PgPool,
    server_id: Uuid,
    user_id: Uuid,
) -> Result<Vec<ChannelRecord>, ServerError> {
    let membership = get_server_with_role(pool, server_id, user_id).await?;
    let channels = sqlx::query_as::<_, ChannelRecord>(
        "SELECT id, server_id, name, kind, position, category_id, is_private, parent_id, thread_root_message_id, topic FROM channels WHERE server_id = $1 AND kind IN ('text', 'forum', 'voice') ORDER BY position, id",
    )
    .bind(server_id)
    .fetch_all(pool)
    .await?;

    let mut visible = Vec::new();
    for channel in channels {
        if channel_accessible_by(pool, channel.id, user_id, &membership.role).await? {
            visible.push(channel);
        }
    }
    Ok(visible)
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct MemberRecord {
    pub user_id: Uuid,
    pub username: String,
    pub display_name: String,
    pub role: String,
    pub status_text: String,
    pub avatar_file_id: Option<Uuid>,
    #[sqlx(default)]
    pub timeout_until_ms: Option<i64>,
    #[sqlx(default)]
    pub color: Option<i32>,
}

pub async fn list_members_for_member(
    pool: &PgPool,
    server_id: Uuid,
    user_id: Uuid,
) -> Result<Vec<MemberRecord>, ServerError> {
    get_server_with_role(pool, server_id, user_id).await?;
    let members = sqlx::query_as::<_, MemberRecord>(
        "SELECT m.user_id, u.username, u.display_name, m.role, u.status_text, u.avatar_file_id, (extract(epoch from m.timeout_until) * 1000)::bigint AS timeout_until_ms, rc.color AS color FROM server_members m JOIN users u ON u.id = m.user_id
        LEFT JOIN LATERAL (
            SELECT r.color AS color FROM server_member_roles smr
            JOIN roles r ON r.id = smr.role_id
            WHERE smr.user_id = m.user_id AND r.server_id = m.server_id AND r.color <> 0
            ORDER BY r.position DESC LIMIT 1
        ) rc ON true
        WHERE m.server_id = $1 ORDER BY u.display_name, u.username",
    )
    .bind(server_id)
    .fetch_all(pool)
    .await?;
    Ok(members)
}

pub async fn remove_server_member(
    pool: &PgPool,
    server_id: Uuid,
    actor_id: Uuid,
    target_user_id: Uuid,
) -> Result<(), ServerError> {
    let actor_membership = get_server_with_role(pool, server_id, actor_id).await?;
    if target_user_id == actor_membership.owner_id {
        return Err(ServerError::Forbidden);
    }
    if actor_id != target_user_id {
        require_permission(
            pool,
            server_id,
            actor_id,
            discord_core::servers::PERM_KICK_MEMBERS,
        )
        .await?;
        let actor_ceiling = role_ceiling(pool, server_id, actor_id).await?;
        if !actor_ceiling.bypass {
            let target_ceiling = role_ceiling(pool, server_id, target_user_id).await?;
            if target_ceiling.highest_position >= actor_ceiling.highest_position {
                return Err(ServerError::Forbidden);
            }
        }
    }

    let result = sqlx::query("DELETE FROM server_members WHERE server_id = $1 AND user_id = $2")
        .bind(server_id)
        .bind(target_user_id)
        .execute(pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(ServerError::MemberNotFound);
    }
    Ok(())
}

async fn require_server_owner(
    pool: &PgPool,
    server_id: Uuid,
    actor_id: Uuid,
) -> Result<(), ServerError> {
    let membership = get_server_with_role(pool, server_id, actor_id).await?;
    if membership.role != "owner" {
        return Err(ServerError::Forbidden);
    }
    Ok(())
}

pub async fn rename_server(
    pool: &PgPool,
    server_id: Uuid,
    actor_id: Uuid,
    name: &str,
) -> Result<ServerRecord, ServerError> {
    require_server_owner(pool, server_id, actor_id).await?;
    let name = validate_server_name(name)?;
    let record = sqlx::query_as::<_, ServerRecord>(
        "UPDATE servers SET name = $1 WHERE id = $2 RETURNING id, name, encryption_mode, owner_id, icon_file_id",
    )
    .bind(name)
    .bind(server_id)
    .fetch_optional(pool)
    .await?;
    match record {
        Some(record) => Ok(record),
        None => Err(ServerError::ServerNotFound),
    }
}

pub async fn delete_server(
    pool: &PgPool,
    server_id: Uuid,
    actor_id: Uuid,
) -> Result<(), ServerError> {
    require_server_owner(pool, server_id, actor_id).await?;
    let result = sqlx::query("DELETE FROM servers WHERE id = $1")
        .bind(server_id)
        .execute(pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(ServerError::ServerNotFound);
    }
    Ok(())
}

pub async fn rename_channel(
    pool: &PgPool,
    server_id: Uuid,
    channel_id: Uuid,
    actor_id: Uuid,
    name: &str,
) -> Result<ChannelRecord, ServerError> {
    require_server_admin(pool, server_id, actor_id).await?;
    let name = validate_channel_name(name)?;
    let record = sqlx::query_as::<_, ChannelRecord>(
        "UPDATE channels SET name = $1 WHERE id = $2 AND server_id = $3 RETURNING id, server_id, name, kind, position, category_id, is_private, parent_id, thread_root_message_id, topic",
    )
    .bind(name)
    .bind(channel_id)
    .bind(server_id)
    .fetch_optional(pool)
    .await?;
    match record {
        Some(record) => Ok(record),
        None => Err(ServerError::ChannelNotFound),
    }
}

pub async fn delete_channel(
    pool: &PgPool,
    server_id: Uuid,
    channel_id: Uuid,
    actor_id: Uuid,
) -> Result<(), ServerError> {
    require_server_admin(pool, server_id, actor_id).await?;
    let result = sqlx::query("DELETE FROM channels WHERE id = $1 AND server_id = $2")
        .bind(channel_id)
        .bind(server_id)
        .execute(pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(ServerError::ChannelNotFound);
    }
    Ok(())
}

pub async fn set_channel_topic(
    pool: &PgPool,
    server_id: Uuid,
    channel_id: Uuid,
    actor_id: Uuid,
    topic: &str,
) -> Result<ChannelRecord, ServerError> {
    require_server_admin(pool, server_id, actor_id).await?;
    let topic = validate_channel_topic(topic)?;
    let record = sqlx::query_as::<_, ChannelRecord>(
        "UPDATE channels SET topic = $1 WHERE id = $2 AND server_id = $3 RETURNING id, server_id, name, kind, position, category_id, is_private, parent_id, thread_root_message_id, topic",
    )
    .bind(topic)
    .bind(channel_id)
    .bind(server_id)
    .fetch_optional(pool)
    .await?;
    match record {
        Some(record) => Ok(record),
        None => Err(ServerError::ChannelNotFound),
    }
}

pub async fn set_server_icon(
    pool: &PgPool,
    server_id: Uuid,
    actor_id: Uuid,
    file_id: Uuid,
) -> Result<ServerRecord, ServerError> {
    require_server_owner(pool, server_id, actor_id).await?;
    let file = crate::files::get_file(pool, file_id)
        .await
        .map_err(ServerError::Database)?;
    let valid = file.as_ref().is_some_and(|file| {
        file.uploader_id == actor_id
            && file.context_kind == "server"
            && file.context_id == server_id
    });
    if !valid {
        return Err(ServerError::Validation {
            field: "file_id",
            message: "file is not a server icon upload by this user".to_string(),
        });
    }
    let record = sqlx::query_as::<_, ServerRecord>(
        "UPDATE servers SET icon_file_id = $1 WHERE id = $2 RETURNING id, name, encryption_mode, owner_id, icon_file_id",
    )
    .bind(file_id)
    .bind(server_id)
    .fetch_optional(pool)
    .await?;
    match record {
        Some(record) => Ok(record),
        None => Err(ServerError::ServerNotFound),
    }
}

pub const MAX_PINS_PER_CHANNEL: i64 = 50;

#[derive(Debug, Clone, PartialEq)]
pub struct PinnedMessageRecord {
    pub message_id: Uuid,
    pub kind: String,
    pub pinned_by: Uuid,
    pub pinned_by_display_name: String,
    pub pinned_at_ms: i64,
    pub author_id: Uuid,
    pub author_display_name: String,
    pub body: Option<String>,
    pub ciphertext: Option<Vec<u8>>,
    pub message_created_at_ms: i64,
}

async fn user_display_name(pool: &PgPool, user_id: Uuid) -> Result<String, ServerError> {
    let name: Option<String> = sqlx::query_scalar("SELECT display_name FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(pool)
        .await?;
    Ok(name.unwrap_or_else(|| user_id.to_string()))
}

async fn resolve_pinned_message(
    pool: &PgPool,
    scylla: &scylla::client::session::Session,
    channel_id: Uuid,
    message_id: Uuid,
    kind: &str,
) -> Result<Option<PinnedMessageRecord>, ServerError> {
    let pin_row: Option<(Uuid, i64)> = sqlx::query_as(
        "SELECT pinned_by, (extract(epoch from created_at) * 1000)::bigint FROM pinned_messages WHERE channel_id = $1 AND message_id = $2",
    )
    .bind(channel_id)
    .bind(message_id)
    .fetch_optional(pool)
    .await?;
    let Some((pinned_by, pinned_at_ms)) = pin_row else {
        return Ok(None);
    };
    let (author_id, body, ciphertext, message_created_at_ms) = if kind == "direct" {
        let result = scylla
            .query_unpaged(
                "SELECT sender_id, ciphertext, created_at_ms FROM discord.direct_messages WHERE conversation_id = ? AND id = ? LIMIT 1 ALLOW FILTERING",
                (channel_id, message_id),
            )
            .await
            .map_err(|error| ServerError::Store(error.to_string()))?;
        let rows_result = result
            .into_rows_result()
            .map_err(|error| ServerError::Store(error.to_string()))?;
        let rows = rows_result
            .rows::<(Uuid, Vec<u8>, i64)>()
            .map_err(|error| ServerError::Store(error.to_string()))?;
        let mut found = None;
        for row in rows {
            let (sender_id, ciphertext, created_at_ms) =
                row.map_err(|error| ServerError::Store(error.to_string()))?;
            found = Some((sender_id, None, Some(ciphertext), created_at_ms));
            break;
        }
        match found {
            Some(values) => values,
            None => return Ok(None),
        }
    } else if kind == "encrypted" || kind == "group" {
        match find_encrypted_channel_message(scylla, channel_id, message_id).await? {
            Some(record) => (
                record.sender_user_id,
                None,
                Some(record.ciphertext),
                record.created_at_ms,
            ),
            None => return Ok(None),
        }
    } else {
        let result = scylla
            .query_unpaged(
                "SELECT author_id, body, created_at_ms FROM discord.messages WHERE channel_id = ? AND id = ? AND deleted_at_ms IS NULL LIMIT 1 ALLOW FILTERING",
                (channel_id, message_id),
            )
            .await
            .map_err(|error| ServerError::Store(error.to_string()))?;
        let rows_result = result
            .into_rows_result()
            .map_err(|error| ServerError::Store(error.to_string()))?;
        let rows = rows_result
            .rows::<(Uuid, String, i64)>()
            .map_err(|error| ServerError::Store(error.to_string()))?;
        let mut found = None;
        for row in rows {
            let (author_id, body, created_at_ms) =
                row.map_err(|error| ServerError::Store(error.to_string()))?;
            found = Some((author_id, body, created_at_ms));
        }
        match found {
            Some((author_id, body, created_at_ms)) => (author_id, Some(body), None, created_at_ms),
            None => return Ok(None),
        }
    };
    Ok(Some(PinnedMessageRecord {
        message_id,
        kind: kind.to_string(),
        pinned_by,
        pinned_by_display_name: user_display_name(pool, pinned_by).await?,
        pinned_at_ms,
        author_id,
        author_display_name: user_display_name(pool, author_id).await?,
        body,
        ciphertext,
        message_created_at_ms,
    }))
}

pub async fn pin_message(
    pool: &PgPool,
    scylla: &scylla::client::session::Session,
    server_id: Uuid,
    channel_id: Uuid,
    actor_user_id: Uuid,
    message_id: Uuid,
    kind: &str,
) -> Result<PinnedMessageRecord, ServerError> {
    require_permission(
        pool,
        server_id,
        actor_user_id,
        discord_core::servers::PERM_PIN_MESSAGES,
    )
    .await?;
    if kind != "text" && kind != "encrypted" {
        return Err(ServerError::Validation {
            field: "kind",
            message: "must be text or encrypted".to_string(),
        });
    }
    // The message must exist (and, for encrypted channels, the actor must
    // be a member of the encrypted channel).
    if kind == "encrypted" {
        require_encrypted_channel_member(pool, server_id, channel_id, actor_user_id).await?;
        if find_encrypted_channel_message(scylla, channel_id, message_id)
            .await?
            .is_none()
        {
            return Err(ServerError::ChannelNotFound);
        }
    } else if resolve_text_message_exists(scylla, channel_id, message_id).await? {
        // exists; fall through
    } else {
        return Err(ServerError::ChannelNotFound);
    }
    let existing: Option<(Uuid,)> = sqlx::query_as(
        "SELECT pinned_by FROM pinned_messages WHERE channel_id = $1 AND message_id = $2",
    )
    .bind(channel_id)
    .bind(message_id)
    .fetch_optional(pool)
    .await?;
    if existing.is_none() {
        let count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM pinned_messages WHERE channel_id = $1")
                .bind(channel_id)
                .fetch_one(pool)
                .await?;
        if count >= MAX_PINS_PER_CHANNEL {
            return Err(ServerError::Validation {
                field: "pins",
                message: "channel already has the maximum number of pinned messages".to_string(),
            });
        }
        sqlx::query(
            "INSERT INTO pinned_messages (channel_id, message_id, kind, pinned_by) VALUES ($1, $2, $3, $4) ON CONFLICT (channel_id, message_id) DO NOTHING",
        )
        .bind(channel_id)
        .bind(message_id)
        .bind(kind)
        .bind(actor_user_id)
        .execute(pool)
        .await?;
    }
    resolve_pinned_message(pool, scylla, channel_id, message_id, kind)
        .await?
        .ok_or(ServerError::ChannelNotFound)
}

async fn resolve_text_message_exists(
    scylla: &scylla::client::session::Session,
    channel_id: Uuid,
    message_id: Uuid,
) -> Result<bool, ServerError> {
    let result = scylla
        .query_unpaged(
            "SELECT created_at_ms FROM discord.messages WHERE channel_id = ? AND id = ? AND deleted_at_ms IS NULL LIMIT 1 ALLOW FILTERING",
            (channel_id, message_id),
        )
        .await
        .map_err(|error| ServerError::Store(error.to_string()))?;
    let rows_result = result
        .into_rows_result()
        .map_err(|error| ServerError::Store(error.to_string()))?;
    let mut rows = rows_result
        .rows::<(i64,)>()
        .map_err(|error| ServerError::Store(error.to_string()))?;
    Ok(rows.next().is_some())
}

pub async fn unpin_message(
    pool: &PgPool,
    server_id: Uuid,
    channel_id: Uuid,
    actor_user_id: Uuid,
    message_id: Uuid,
) -> Result<(), ServerError> {
    require_permission(
        pool,
        server_id,
        actor_user_id,
        discord_core::servers::PERM_PIN_MESSAGES,
    )
    .await?;
    let result =
        sqlx::query("DELETE FROM pinned_messages WHERE channel_id = $1 AND message_id = $2")
            .bind(channel_id)
            .bind(message_id)
            .execute(pool)
            .await?;
    if result.rows_affected() == 0 {
        return Err(ServerError::ChannelNotFound);
    }
    Ok(())
}

pub async fn list_pinned_messages(
    pool: &PgPool,
    scylla: &scylla::client::session::Session,
    server_id: Uuid,
    channel_id: Uuid,
    actor_user_id: Uuid,
) -> Result<Vec<PinnedMessageRecord>, ServerError> {
    let membership = get_server_with_role(pool, server_id, actor_user_id).await?;
    if !channel_accessible_by(pool, channel_id, actor_user_id, &membership.role).await? {
        return Err(ServerError::Forbidden);
    }
    let pins: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT message_id, kind FROM pinned_messages WHERE channel_id = $1 ORDER BY created_at DESC, message_id",
    )
    .bind(channel_id)
    .fetch_all(pool)
    .await?;
    let mut records = Vec::new();
    for (message_id, kind) in pins {
        if let Some(record) =
            resolve_pinned_message(pool, scylla, channel_id, message_id, &kind).await?
        {
            records.push(record);
        }
    }
    Ok(records)
}

async fn require_direct_context_participant(
    pool: &PgPool,
    conversation_id: Uuid,
    actor_id: Uuid,
) -> Result<(), ServerError> {
    match crate::conversations::user_is_direct_participant(pool, conversation_id, actor_id).await {
        Ok(true) => Ok(()),
        Ok(false) => Err(ServerError::Forbidden),
        Err(crate::conversations::ConversationError::Database(db_error)) => {
            Err(ServerError::Database(db_error))
        }
        Err(error) => Err(ServerError::Store(error.to_string())),
    }
}

async fn require_group_context_participant(
    pool: &PgPool,
    group_id: Uuid,
    actor_id: Uuid,
) -> Result<(), ServerError> {
    match crate::groups::user_is_group_participant(pool, group_id, actor_id).await {
        Ok(true) => Ok(()),
        Ok(false) => Err(ServerError::Forbidden),
        Err(crate::groups::GroupError::Database(db_error)) => Err(ServerError::Database(db_error)),
        Err(error) => Err(ServerError::Store(error.to_string())),
    }
}

async fn insert_context_pin(
    pool: &PgPool,
    scylla: &scylla::client::session::Session,
    context_id: Uuid,
    message_id: Uuid,
    kind: &str,
    actor_id: Uuid,
) -> Result<PinnedMessageRecord, ServerError> {
    let existing: Option<(Uuid,)> = sqlx::query_as(
        "SELECT pinned_by FROM pinned_messages WHERE channel_id = $1 AND message_id = $2",
    )
    .bind(context_id)
    .bind(message_id)
    .fetch_optional(pool)
    .await?;
    if existing.is_none() {
        let count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM pinned_messages WHERE channel_id = $1")
                .bind(context_id)
                .fetch_one(pool)
                .await?;
        if count >= MAX_PINS_PER_CHANNEL {
            return Err(ServerError::Validation {
                field: "pins",
                message: "already has the maximum number of pinned messages".to_string(),
            });
        }
        sqlx::query(
            "INSERT INTO pinned_messages (channel_id, message_id, kind, pinned_by) VALUES ($1, $2, $3, $4) ON CONFLICT (channel_id, message_id) DO NOTHING",
        )
        .bind(context_id)
        .bind(message_id)
        .bind(kind)
        .bind(actor_id)
        .execute(pool)
        .await?;
    }
    resolve_pinned_message(pool, scylla, context_id, message_id, kind)
        .await?
        .ok_or(ServerError::ChannelNotFound)
}

async fn list_context_pins(
    pool: &PgPool,
    scylla: &scylla::client::session::Session,
    context_id: Uuid,
    kind: &str,
) -> Result<Vec<PinnedMessageRecord>, ServerError> {
    let pins: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT message_id, kind FROM pinned_messages WHERE channel_id = $1 AND kind = $2 ORDER BY created_at DESC, message_id",
    )
    .bind(context_id)
    .bind(kind)
    .fetch_all(pool)
    .await?;
    let mut records = Vec::new();
    for (message_id, pin_kind) in pins {
        if let Some(record) =
            resolve_pinned_message(pool, scylla, context_id, message_id, &pin_kind).await?
        {
            records.push(record);
        }
    }
    Ok(records)
}

async fn delete_context_pin(
    pool: &PgPool,
    context_id: Uuid,
    message_id: Uuid,
) -> Result<(), ServerError> {
    let result =
        sqlx::query("DELETE FROM pinned_messages WHERE channel_id = $1 AND message_id = $2")
            .bind(context_id)
            .bind(message_id)
            .execute(pool)
            .await?;
    if result.rows_affected() == 0 {
        return Err(ServerError::ChannelNotFound);
    }
    Ok(())
}

pub async fn pin_direct_message(
    pool: &PgPool,
    scylla: &scylla::client::session::Session,
    conversation_id: Uuid,
    message_id: Uuid,
    actor_id: Uuid,
) -> Result<PinnedMessageRecord, ServerError> {
    require_direct_context_participant(pool, conversation_id, actor_id).await?;
    let exists = {
        let result = scylla
            .query_unpaged(
                "SELECT sender_id FROM discord.direct_messages WHERE conversation_id = ? AND id = ? LIMIT 1 ALLOW FILTERING",
                (conversation_id, message_id),
            )
            .await
            .map_err(|error| ServerError::Store(error.to_string()))?;
        let rows_result = result
            .into_rows_result()
            .map_err(|error| ServerError::Store(error.to_string()))?;
        let mut rows = rows_result
            .rows::<(Uuid,)>()
            .map_err(|error| ServerError::Store(error.to_string()))?;
        rows.next().is_some()
    };
    if !exists {
        return Err(ServerError::ChannelNotFound);
    }
    insert_context_pin(
        pool,
        scylla,
        conversation_id,
        message_id,
        "direct",
        actor_id,
    )
    .await
}

pub async fn unpin_direct_message(
    pool: &PgPool,
    conversation_id: Uuid,
    message_id: Uuid,
    actor_id: Uuid,
) -> Result<(), ServerError> {
    require_direct_context_participant(pool, conversation_id, actor_id).await?;
    delete_context_pin(pool, conversation_id, message_id).await
}

pub async fn list_direct_pins(
    pool: &PgPool,
    scylla: &scylla::client::session::Session,
    conversation_id: Uuid,
    actor_id: Uuid,
) -> Result<Vec<PinnedMessageRecord>, ServerError> {
    require_direct_context_participant(pool, conversation_id, actor_id).await?;
    list_context_pins(pool, scylla, conversation_id, "direct").await
}

pub async fn pin_group_message(
    pool: &PgPool,
    scylla: &scylla::client::session::Session,
    group_id: Uuid,
    message_id: Uuid,
    actor_id: Uuid,
) -> Result<PinnedMessageRecord, ServerError> {
    require_group_context_participant(pool, group_id, actor_id).await?;
    if find_encrypted_channel_message(scylla, group_id, message_id)
        .await?
        .is_none()
    {
        return Err(ServerError::ChannelNotFound);
    }
    insert_context_pin(pool, scylla, group_id, message_id, "group", actor_id).await
}

pub async fn unpin_group_message(
    pool: &PgPool,
    group_id: Uuid,
    message_id: Uuid,
    actor_id: Uuid,
) -> Result<(), ServerError> {
    require_group_context_participant(pool, group_id, actor_id).await?;
    delete_context_pin(pool, group_id, message_id).await
}

pub async fn list_group_pins(
    pool: &PgPool,
    scylla: &scylla::client::session::Session,
    group_id: Uuid,
    actor_id: Uuid,
) -> Result<Vec<PinnedMessageRecord>, ServerError> {
    require_group_context_participant(pool, group_id, actor_id).await?;
    list_context_pins(pool, scylla, group_id, "group").await
}

pub async fn require_encrypted_channel_member(
    pool: &PgPool,
    server_id: Uuid,
    channel_id: Uuid,
    actor_id: Uuid,
) -> Result<(), ServerError> {
    let row: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT c.server_id, s.encryption_mode FROM channels c JOIN servers s ON s.id = c.server_id WHERE c.id = $1",
    )
    .bind(channel_id)
    .fetch_optional(pool)
    .await?;

    let Some((channel_server_id, encryption_mode)) = row else {
        return Err(ServerError::ChannelNotFound);
    };
    if channel_server_id != server_id {
        return Err(ServerError::ChannelNotFound);
    }
    if encryption_mode != "encrypted" {
        return Err(ServerError::Validation {
            field: "encryption_mode",
            message: "channel belongs to an unencrypted server".to_string(),
        });
    }

    let membership = get_server_with_role(pool, server_id, actor_id).await?;
    if !channel_accessible_by(pool, channel_id, actor_id, &membership.role).await? {
        return Err(ServerError::Forbidden);
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct ChannelWelcomeRecord {
    pub id: Uuid,
    pub channel_id: Uuid,
    pub sender_user_id: Uuid,
    pub welcome_bytes: Vec<u8>,
    pub commit_bytes: Vec<u8>,
}

pub async fn store_channel_welcome(
    pool: &PgPool,
    server_id: Uuid,
    channel_id: Uuid,
    sender_user_id: Uuid,
    recipient_user_id: Uuid,
    welcome_bytes: &[u8],
    commit_bytes: &[u8],
) -> Result<ChannelWelcomeRecord, ServerError> {
    require_encrypted_channel_member(pool, server_id, channel_id, sender_user_id).await?;
    get_server_with_role(pool, server_id, recipient_user_id).await?;

    let record = sqlx::query_as::<_, ChannelWelcomeRecord>(
        "INSERT INTO channel_welcomes (channel_id, sender_user_id, recipient_user_id, welcome_bytes, commit_bytes) VALUES ($1, $2, $3, $4, $5) RETURNING id, channel_id, sender_user_id, welcome_bytes, commit_bytes",
    )
    .bind(channel_id)
    .bind(sender_user_id)
    .bind(recipient_user_id)
    .bind(welcome_bytes)
    .bind(commit_bytes)
    .fetch_one(pool)
    .await?;
    Ok(record)
}

pub async fn list_pending_channel_welcomes(
    pool: &PgPool,
    recipient_user_id: Uuid,
) -> Result<Vec<ChannelWelcomeRecord>, ServerError> {
    let rows = sqlx::query_as::<_, ChannelWelcomeRecord>(
        "SELECT id, channel_id, sender_user_id, welcome_bytes, commit_bytes FROM channel_welcomes WHERE recipient_user_id = $1 AND consumed_at IS NULL ORDER BY created_at",
    )
    .bind(recipient_user_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn mark_channel_welcome_consumed(
    pool: &PgPool,
    welcome_id: Uuid,
    recipient_user_id: Uuid,
) -> Result<bool, ServerError> {
    let result = sqlx::query(
        "UPDATE channel_welcomes SET consumed_at = now() WHERE id = $1 AND recipient_user_id = $2 AND consumed_at IS NULL",
    )
    .bind(welcome_id)
    .bind(recipient_user_id)
    .execute(pool)
    .await?;
    Ok(result.rows_affected() > 0)
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct ChannelCommitRecord {
    pub id: Uuid,
    pub channel_id: Uuid,
    pub sender_user_id: Uuid,
    pub commit_bytes: Vec<u8>,
}

pub async fn store_channel_commit(
    pool: &PgPool,
    server_id: Uuid,
    channel_id: Uuid,
    sender_user_id: Uuid,
    commit_bytes: &[u8],
) -> Result<ChannelCommitRecord, ServerError> {
    require_encrypted_channel_member(pool, server_id, channel_id, sender_user_id).await?;
    if commit_bytes.is_empty() {
        return Err(ServerError::Validation {
            field: "commit_b64",
            message: "must not be empty".to_string(),
        });
    }

    let record = sqlx::query_as::<_, ChannelCommitRecord>(
        "INSERT INTO channel_commits (channel_id, sender_user_id, commit_bytes) VALUES ($1, $2, $3) RETURNING id, channel_id, sender_user_id, commit_bytes",
    )
    .bind(channel_id)
    .bind(sender_user_id)
    .bind(commit_bytes)
    .fetch_one(pool)
    .await?;
    Ok(record)
}

pub async fn list_channel_commits(
    pool: &PgPool,
    server_id: Uuid,
    channel_id: Uuid,
    actor_user_id: Uuid,
) -> Result<Vec<ChannelCommitRecord>, ServerError> {
    require_encrypted_channel_member(pool, server_id, channel_id, actor_user_id).await?;

    let rows = sqlx::query_as::<_, ChannelCommitRecord>(
        "SELECT id, channel_id, sender_user_id, commit_bytes FROM channel_commits WHERE channel_id = $1 ORDER BY created_at, id",
    )
    .bind(channel_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

#[derive(Debug, Clone, PartialEq)]
pub struct EncryptedChannelMessageRecord {
    pub id: Uuid,
    pub channel_id: Uuid,
    pub sender_user_id: Uuid,
    pub ciphertext: Vec<u8>,
    pub created_at_ms: i64,
    pub attachment_ids: Vec<Uuid>,
    pub reply_to_id: Option<Uuid>,
    pub edited_at_ms: Option<i64>,
}

pub const MAX_SLOWMODE_SECONDS: i32 = 21600;

fn slowmode_now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

pub async fn slowmode_for_channel(pool: &PgPool, channel_id: Uuid) -> Result<i32, ServerError> {
    let seconds: Option<i32> =
        sqlx::query_scalar("SELECT seconds FROM channel_slowmodes WHERE channel_id = $1")
            .bind(channel_id)
            .fetch_optional(pool)
            .await?;
    Ok(seconds.unwrap_or(0))
}

/// Every server member who can currently access a channel (public, or
/// private with an explicit grant or a granting role), threads included
/// through their parent. The actor must access the channel too.
pub async fn list_accessible_channel_members(
    pool: &PgPool,
    server_id: Uuid,
    channel_id: Uuid,
    actor_id: Uuid,
) -> Result<Vec<MemberRecord>, ServerError> {
    let channel_server_id = require_channel_access(pool, channel_id, actor_id).await?;
    if channel_server_id != server_id {
        return Err(ServerError::ChannelNotFound);
    }
    let members = list_members_for_member(pool, server_id, actor_id).await?;
    let mut accessible = Vec::new();
    for member in members {
        if channel_accessible_by(pool, channel_id, member.user_id, &member.role).await? {
            accessible.push(member);
        }
    }
    Ok(accessible)
}

pub async fn list_slowmodes_for_server(
    pool: &PgPool,
    server_id: Uuid,
) -> Result<std::collections::HashMap<Uuid, i32>, ServerError> {
    let rows: Vec<(Uuid, i32)> = sqlx::query_as(
        "SELECT cs.channel_id, cs.seconds FROM channel_slowmodes cs JOIN channels c ON c.id = cs.channel_id WHERE c.server_id = $1",
    )
    .bind(server_id)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().collect())
}

pub async fn set_slowmode(
    pool: &PgPool,
    server_id: Uuid,
    channel_id: Uuid,
    actor_id: Uuid,
    seconds: i32,
) -> Result<i32, ServerError> {
    require_permission(
        pool,
        server_id,
        actor_id,
        discord_core::servers::PERM_MANAGE_CHANNELS,
    )
    .await?;
    let channel_server: Option<Uuid> =
        sqlx::query_scalar("SELECT server_id FROM channels WHERE id = $1")
            .bind(channel_id)
            .fetch_optional(pool)
            .await?;
    if channel_server != Some(server_id) {
        return Err(ServerError::ChannelNotFound);
    }
    if !(0..=MAX_SLOWMODE_SECONDS).contains(&seconds) {
        return Err(ServerError::Validation {
            field: "seconds",
            message: format!("must be between 0 and {MAX_SLOWMODE_SECONDS}"),
        });
    }
    if seconds == 0 {
        sqlx::query("DELETE FROM channel_slowmodes WHERE channel_id = $1")
            .bind(channel_id)
            .execute(pool)
            .await?;
    } else {
        sqlx::query(
            "INSERT INTO channel_slowmodes (channel_id, seconds) VALUES ($1, $2) ON CONFLICT (channel_id) DO UPDATE SET seconds = EXCLUDED.seconds, updated_at = now()",
        )
        .bind(channel_id)
        .bind(seconds)
        .execute(pool)
        .await?;
    }
    Ok(seconds)
}

/// Enforces a channel's slowmode for one send attempt. Owners and admins
/// are exempt.
pub async fn check_slowmode(
    pool: &PgPool,
    server_id: Uuid,
    channel_id: Uuid,
    actor_id: Uuid,
) -> Result<(), ServerError> {
    let seconds = slowmode_for_channel(pool, channel_id).await?;
    if seconds <= 0 {
        return Ok(());
    }
    let membership = get_server_with_role(pool, server_id, actor_id).await?;
    if membership.role == "owner" || membership.role == "admin" {
        return Ok(());
    }
    let last: Option<i64> = sqlx::query_scalar(
        "SELECT last_sent_at_ms FROM channel_last_sent WHERE channel_id = $1 AND user_id = $2",
    )
    .bind(channel_id)
    .bind(actor_id)
    .fetch_optional(pool)
    .await?;
    if let Some(last) = last {
        let wait_ms = i64::from(seconds) * 1000 - (slowmode_now_ms() - last);
        if wait_ms > 0 {
            return Err(ServerError::Validation {
                field: "slowmode",
                message: format!("retry in {}s", (wait_ms + 999) / 1000),
            });
        }
    }
    Ok(())
}

pub async fn record_channel_send(
    pool: &PgPool,
    channel_id: Uuid,
    actor_id: Uuid,
) -> Result<(), ServerError> {
    sqlx::query(
        "INSERT INTO channel_last_sent (channel_id, user_id, last_sent_at_ms) VALUES ($1, $2, $3) ON CONFLICT (channel_id, user_id) DO UPDATE SET last_sent_at_ms = EXCLUDED.last_sent_at_ms",
    )
    .bind(channel_id)
    .bind(actor_id)
    .bind(slowmode_now_ms())
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn is_channel_locked(pool: &PgPool, channel_id: Uuid) -> Result<bool, ServerError> {
    let locked: Option<Uuid> =
        sqlx::query_scalar("SELECT channel_id FROM channel_locks WHERE channel_id = $1")
            .bind(channel_id)
            .fetch_optional(pool)
            .await?;
    Ok(locked.is_some())
}

pub async fn list_locked_channels(
    pool: &PgPool,
    server_id: Uuid,
) -> Result<std::collections::HashSet<Uuid>, ServerError> {
    let rows: Vec<Uuid> = sqlx::query_scalar(
        "SELECT cl.channel_id FROM channel_locks cl JOIN channels c ON c.id = cl.channel_id WHERE c.server_id = $1",
    )
    .bind(server_id)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().collect())
}

pub async fn set_channel_lock(
    pool: &PgPool,
    server_id: Uuid,
    channel_id: Uuid,
    actor_id: Uuid,
    locked: bool,
) -> Result<bool, ServerError> {
    require_permission(
        pool,
        server_id,
        actor_id,
        discord_core::servers::PERM_MANAGE_CHANNELS,
    )
    .await?;
    let channel_server: Option<Uuid> =
        sqlx::query_scalar("SELECT server_id FROM channels WHERE id = $1")
            .bind(channel_id)
            .fetch_optional(pool)
            .await?;
    if channel_server != Some(server_id) {
        return Err(ServerError::ChannelNotFound);
    }
    if locked {
        sqlx::query(
            "INSERT INTO channel_locks (channel_id, locked_by) VALUES ($1, $2) ON CONFLICT (channel_id) DO UPDATE SET locked_by = EXCLUDED.locked_by, locked_at = now()",
        )
        .bind(channel_id)
        .bind(actor_id)
        .execute(pool)
        .await?;
    } else {
        sqlx::query("DELETE FROM channel_locks WHERE channel_id = $1")
            .bind(channel_id)
            .execute(pool)
            .await?;
    }
    Ok(locked)
}

/// Rejects sends to a locked channel unless the actor is a server
/// owner or admin.
pub async fn check_channel_lock(
    pool: &PgPool,
    server_id: Uuid,
    channel_id: Uuid,
    actor_id: Uuid,
) -> Result<(), ServerError> {
    if !is_channel_locked(pool, channel_id).await? {
        return Ok(());
    }
    let membership = get_server_with_role(pool, server_id, actor_id).await?;
    if membership.role == "owner" || membership.role == "admin" {
        return Ok(());
    }
    Err(ServerError::Validation {
        field: "locked",
        message: "channel is locked".to_string(),
    })
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct AuditEntryRecord {
    pub id: Uuid,
    pub actor_id: Uuid,
    pub actor_username: String,
    pub actor_display_name: String,
    pub action: String,
    pub target: String,
    pub created_at_ms: i64,
}

/// Best-effort audit trail insert; failures never break the main action.
pub async fn log_audit(pool: &PgPool, server_id: Uuid, actor_id: Uuid, action: &str, target: &str) {
    let _ = sqlx::query(
        "INSERT INTO audit_entries (server_id, actor_id, action, target) VALUES ($1, $2, $3, $4)",
    )
    .bind(server_id)
    .bind(actor_id)
    .bind(action)
    .bind(target)
    .execute(pool)
    .await;
}

pub async fn list_audit_entries(
    pool: &PgPool,
    server_id: Uuid,
    actor_id: Uuid,
) -> Result<Vec<AuditEntryRecord>, ServerError> {
    require_permission(
        pool,
        server_id,
        actor_id,
        discord_core::servers::PERM_VIEW_AUDIT_LOG,
    )
    .await?;
    let rows = sqlx::query_as::<_, AuditEntryRecord>(
        "SELECT a.id, a.actor_id, u.username AS actor_username, u.display_name AS actor_display_name, a.action, a.target, (extract(epoch from a.created_at) * 1000)::bigint AS created_at_ms FROM audit_entries a JOIN users u ON u.id = a.actor_id WHERE a.server_id = $1 ORDER BY a.created_at DESC, a.id DESC LIMIT 100",
    )
    .bind(server_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub const MAX_TIMEOUT_SECONDS: i64 = 2_419_200;

pub async fn set_member_timeout(
    pool: &PgPool,
    server_id: Uuid,
    target_user_id: Uuid,
    actor_id: Uuid,
    timeout_seconds: i64,
) -> Result<Option<i64>, ServerError> {
    require_permission(
        pool,
        server_id,
        actor_id,
        discord_core::servers::PERM_MODERATE_MEMBERS,
    )
    .await?;
    if !(0..=MAX_TIMEOUT_SECONDS).contains(&timeout_seconds) {
        return Err(ServerError::Validation {
            field: "timeout_seconds",
            message: format!("must be between 0 and {MAX_TIMEOUT_SECONDS}"),
        });
    }
    require_not_managing_owner(pool, server_id, target_user_id, actor_id).await?;
    let actor_ceiling = role_ceiling(pool, server_id, actor_id).await?;
    if !actor_ceiling.bypass {
        let target_ceiling = role_ceiling(pool, server_id, target_user_id).await?;
        if target_ceiling.highest_position >= actor_ceiling.highest_position {
            return Err(ServerError::Forbidden);
        }
    } else {
        get_server_with_role(pool, server_id, target_user_id).await?;
    }
    if timeout_seconds == 0 {
        sqlx::query(
            "UPDATE server_members SET timeout_until = NULL WHERE server_id = $1 AND user_id = $2",
        )
        .bind(server_id)
        .bind(target_user_id)
        .execute(pool)
        .await?;
        return Ok(None);
    }
    let until_ms = slowmode_now_ms() + timeout_seconds * 1000;
    sqlx::query(
        "UPDATE server_members SET timeout_until = to_timestamp($3::double precision / 1000.0) WHERE server_id = $1 AND user_id = $2",
    )
    .bind(server_id)
    .bind(target_user_id)
    .bind(until_ms as f64)
    .execute(pool)
    .await?;
    Ok(Some(until_ms))
}

pub async fn require_not_timed_out(
    pool: &PgPool,
    server_id: Uuid,
    actor_id: Uuid,
) -> Result<(), ServerError> {
    let timed_out: Option<bool> = sqlx::query_scalar(
        "SELECT timeout_until IS NOT NULL AND timeout_until > now() FROM server_members WHERE server_id = $1 AND user_id = $2",
    )
    .bind(server_id)
    .bind(actor_id)
    .fetch_optional(pool)
    .await?;
    if timed_out.unwrap_or(false) {
        return Err(ServerError::Forbidden);
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct BanRecord {
    pub user_id: Uuid,
    pub username: String,
    pub display_name: String,
    pub reason: String,
    pub banned_by: Uuid,
    pub created_at_ms: i64,
}

pub async fn ban_member(
    pool: &PgPool,
    server_id: Uuid,
    target_user_id: Uuid,
    actor_id: Uuid,
    reason: &str,
) -> Result<(), ServerError> {
    require_permission(
        pool,
        server_id,
        actor_id,
        discord_core::servers::PERM_BAN_MEMBERS,
    )
    .await?;
    require_not_managing_owner(pool, server_id, target_user_id, actor_id).await?;
    let actor_ceiling = role_ceiling(pool, server_id, actor_id).await?;
    if !actor_ceiling.bypass {
        let target_ceiling = role_ceiling(pool, server_id, target_user_id).await?;
        if target_ceiling.highest_position >= actor_ceiling.highest_position {
            return Err(ServerError::Forbidden);
        }
    } else {
        get_server_with_role(pool, server_id, target_user_id).await?;
    }
    let reason = reason.trim();
    if reason.chars().count() > 512 {
        return Err(ServerError::Validation {
            field: "reason",
            message: "must be at most 512 characters".to_string(),
        });
    }
    let mut tx = pool.begin().await?;
    sqlx::query(
        "INSERT INTO server_bans (server_id, user_id, banned_by, reason) VALUES ($1, $2, $3, $4) ON CONFLICT (server_id, user_id) DO UPDATE SET banned_by = EXCLUDED.banned_by, reason = EXCLUDED.reason",
    )
    .bind(server_id)
    .bind(target_user_id)
    .bind(actor_id)
    .bind(reason)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "DELETE FROM server_member_roles WHERE user_id = $1 AND role_id IN (SELECT id FROM roles WHERE server_id = $2)",
    )
    .bind(target_user_id)
    .bind(server_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "DELETE FROM channel_members WHERE user_id = $1 AND channel_id IN (SELECT id FROM channels WHERE server_id = $2)",
    )
    .bind(target_user_id)
    .bind(server_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM server_members WHERE server_id = $1 AND user_id = $2")
        .bind(server_id)
        .bind(target_user_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn unban_member(
    pool: &PgPool,
    server_id: Uuid,
    target_user_id: Uuid,
    actor_id: Uuid,
) -> Result<(), ServerError> {
    require_permission(
        pool,
        server_id,
        actor_id,
        discord_core::servers::PERM_BAN_MEMBERS,
    )
    .await?;
    let result = sqlx::query("DELETE FROM server_bans WHERE server_id = $1 AND user_id = $2")
        .bind(server_id)
        .bind(target_user_id)
        .execute(pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(ServerError::MemberNotFound);
    }
    Ok(())
}

pub async fn list_bans(
    pool: &PgPool,
    server_id: Uuid,
    actor_id: Uuid,
) -> Result<Vec<BanRecord>, ServerError> {
    require_permission(
        pool,
        server_id,
        actor_id,
        discord_core::servers::PERM_BAN_MEMBERS,
    )
    .await?;
    let rows = sqlx::query_as::<_, BanRecord>(
        "SELECT b.user_id, u.username, u.display_name, b.reason, b.banned_by, (extract(epoch from b.created_at) * 1000)::bigint AS created_at_ms FROM server_bans b JOIN users u ON u.id = b.user_id WHERE b.server_id = $1 ORDER BY b.created_at DESC, b.user_id",
    )
    .bind(server_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn send_encrypted_channel_message(
    pool: &PgPool,
    scylla: &scylla::client::session::Session,
    server_id: Uuid,
    channel_id: Uuid,
    sender_user_id: Uuid,
    ciphertext: &[u8],
    attachment_ids: &[Uuid],
    reply_to_id: Option<Uuid>,
) -> Result<EncryptedChannelMessageRecord, ServerError> {
    require_encrypted_channel_member(pool, server_id, channel_id, sender_user_id).await?;
    require_permission(
        pool,
        server_id,
        sender_user_id,
        discord_core::servers::PERM_SEND_MESSAGES,
    )
    .await?;
    check_slowmode(pool, server_id, channel_id, sender_user_id).await?;
    check_channel_lock(pool, server_id, channel_id, sender_user_id).await?;
    require_not_timed_out(pool, server_id, sender_user_id).await?;
    if ciphertext.is_empty() || ciphertext.len() > 65_536 {
        return Err(ServerError::Validation {
            field: "ciphertext",
            message: "must be 1-65536 bytes".to_string(),
        });
    }
    if let Err(message) = crate::files::validate_attachments(
        pool,
        attachment_ids,
        sender_user_id,
        "channel",
        channel_id,
    )
    .await
    {
        return Err(ServerError::Validation {
            field: "attachment_ids",
            message,
        });
    }

    let id = Uuid::now_v7();
    let created_at_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0);

    if let Some(target_id) = reply_to_id {
        require_encrypted_reply_target(scylla, channel_id, target_id).await?;
    }

    scylla
        .query_unpaged(
            "INSERT INTO discord.group_messages (conversation_id, created_at_ms, id, sender_id, ciphertext, attachment_ids, reply_to_id) VALUES (?, ?, ?, ?, ?, ?, ?)",
            (
                channel_id,
                created_at_ms,
                id,
                sender_user_id,
                ciphertext.to_vec(),
                attachment_ids.to_vec(),
                reply_to_id,
            ),
        )
        .await
        .map_err(|error| ServerError::Store(error.to_string()))?;

    for file_id in attachment_ids {
        crate::files::link_file_to_message(pool, *file_id, id).await?;
    }
    record_channel_send(pool, channel_id, sender_user_id).await?;

    Ok(EncryptedChannelMessageRecord {
        id,
        channel_id,
        sender_user_id,
        ciphertext: ciphertext.to_vec(),
        created_at_ms,
        attachment_ids: attachment_ids.to_vec(),
        reply_to_id,
        edited_at_ms: None,
    })
}

async fn require_encrypted_reply_target(
    scylla: &scylla::client::session::Session,
    channel_id: Uuid,
    target_id: Uuid,
) -> Result<(), ServerError> {
    let result = scylla
        .query_unpaged(
            "SELECT created_at_ms FROM discord.group_messages WHERE conversation_id = ? AND id = ? LIMIT 1 ALLOW FILTERING",
            (channel_id, target_id),
        )
        .await
        .map_err(|error| ServerError::Store(error.to_string()))?;
    let rows_result = result
        .into_rows_result()
        .map_err(|error| ServerError::Store(error.to_string()))?;
    let mut rows = rows_result
        .rows::<(i64,)>()
        .map_err(|error| ServerError::Store(error.to_string()))?;
    let found = match rows.next() {
        Some(Ok(_)) => true,
        Some(Err(error)) => return Err(ServerError::Store(error.to_string())),
        None => false,
    };
    if found {
        Ok(())
    } else {
        Err(ServerError::Validation {
            field: "reply_to_id",
            message: "must reference an existing message in this channel".to_string(),
        })
    }
}

pub async fn list_encrypted_channel_messages(
    pool: &PgPool,
    scylla: &scylla::client::session::Session,
    server_id: Uuid,
    channel_id: Uuid,
    actor_user_id: Uuid,
    limit: u32,
    before_ms: Option<i64>,
) -> Result<Vec<EncryptedChannelMessageRecord>, ServerError> {
    require_encrypted_channel_member(pool, server_id, channel_id, actor_user_id).await?;
    let limit = limit.clamp(1, 100) as i32;

    // Members of an encrypted server never receive ciphertexts from before
    // they joined: the joined_at column bounds the visible history.
    let joined_at_ms: i64 = sqlx::query_scalar(
        "SELECT (extract(epoch from joined_at) * 1000)::bigint FROM server_members WHERE server_id = $1 AND user_id = $2",
    )
    .bind(server_id)
    .bind(actor_user_id)
    .fetch_one(pool)
    .await?;

    let result = match before_ms {
        Some(before_ms) => {
            scylla
                .query_unpaged(
                    "SELECT id, conversation_id, sender_id, ciphertext, created_at_ms, attachment_ids, reply_to_id, edited_at_ms FROM discord.group_messages WHERE conversation_id = ? AND created_at_ms >= ? AND created_at_ms < ? ORDER BY created_at_ms DESC, id DESC LIMIT ?",
                    (channel_id, joined_at_ms, before_ms, limit),
                )
                .await
        }
        None => {
            scylla
                .query_unpaged(
                    "SELECT id, conversation_id, sender_id, ciphertext, created_at_ms, attachment_ids, reply_to_id, edited_at_ms FROM discord.group_messages WHERE conversation_id = ? AND created_at_ms >= ? ORDER BY created_at_ms DESC, id DESC LIMIT ?",
                    (channel_id, joined_at_ms, limit),
                )
                .await
        }
    }
    .map_err(|error| ServerError::Store(error.to_string()))?;

    let rows_result = result
        .into_rows_result()
        .map_err(|error| ServerError::Store(error.to_string()))?;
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
        .map_err(|error| ServerError::Store(error.to_string()))?;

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
        ) = row.map_err(|error| ServerError::Store(error.to_string()))?;
        messages.push(EncryptedChannelMessageRecord {
            id,
            channel_id: conversation_id,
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

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct CategoryRecord {
    pub id: Uuid,
    pub server_id: Uuid,
    pub name: String,
    pub position: i32,
}

pub fn validate_category_name(name: &str) -> Result<String, ServerError> {
    let trimmed = name.trim();
    if (1..=100).contains(&trimmed.chars().count()) {
        Ok(trimmed.to_string())
    } else {
        Err(ServerError::Validation {
            field: "name",
            message: "must be 1-100 characters".to_string(),
        })
    }
}

async fn require_server_admin(
    pool: &PgPool,
    server_id: Uuid,
    actor_id: Uuid,
) -> Result<(), ServerError> {
    require_permission(
        pool,
        server_id,
        actor_id,
        discord_core::servers::PERM_MANAGE_CHANNELS,
    )
    .await
}

async fn find_encrypted_channel_message(
    scylla: &scylla::client::session::Session,
    channel_id: Uuid,
    message_id: Uuid,
) -> Result<Option<EncryptedChannelMessageRecord>, ServerError> {
    let result = scylla
        .query_unpaged(
            "SELECT id, conversation_id, sender_id, ciphertext, created_at_ms, attachment_ids, reply_to_id, edited_at_ms FROM discord.group_messages WHERE conversation_id = ? AND id = ? LIMIT 1 ALLOW FILTERING",
            (channel_id, message_id),
        )
        .await
        .map_err(|error| ServerError::Store(error.to_string()))?;
    let rows_result = result
        .into_rows_result()
        .map_err(|error| ServerError::Store(error.to_string()))?;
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
        .map_err(|error| ServerError::Store(error.to_string()))?;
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
        ) = row.map_err(|error| ServerError::Store(error.to_string()))?;
        return Ok(Some(EncryptedChannelMessageRecord {
            id,
            channel_id: conversation_id,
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

async fn require_own_encrypted_channel_message(
    pool: &PgPool,
    scylla: &scylla::client::session::Session,
    server_id: Uuid,
    channel_id: Uuid,
    actor_user_id: Uuid,
    message_id: Uuid,
) -> Result<EncryptedChannelMessageRecord, ServerError> {
    require_encrypted_channel_member(pool, server_id, channel_id, actor_user_id).await?;
    let existing = find_encrypted_channel_message(scylla, channel_id, message_id)
        .await?
        .ok_or(ServerError::ChannelNotFound)?;
    if existing.sender_user_id != actor_user_id {
        return Err(ServerError::Forbidden);
    }
    Ok(existing)
}

pub async fn edit_encrypted_channel_message(
    pool: &PgPool,
    scylla: &scylla::client::session::Session,
    server_id: Uuid,
    channel_id: Uuid,
    actor_user_id: Uuid,
    message_id: Uuid,
    ciphertext: &[u8],
) -> Result<EncryptedChannelMessageRecord, ServerError> {
    if ciphertext.is_empty() || ciphertext.len() > 65_536 {
        return Err(ServerError::Validation {
            field: "ciphertext",
            message: "must be 1-65536 bytes".to_string(),
        });
    }
    let mut existing = require_own_encrypted_channel_message(
        pool,
        scylla,
        server_id,
        channel_id,
        actor_user_id,
        message_id,
    )
    .await?;
    let edited_at_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0);
    scylla
        .query_unpaged(
            "UPDATE discord.group_messages SET ciphertext = ?, edited_at_ms = ? WHERE conversation_id = ? AND created_at_ms = ? AND id = ?",
            (
                ciphertext,
                edited_at_ms,
                channel_id,
                existing.created_at_ms,
                message_id,
            ),
        )
        .await
        .map_err(|error| ServerError::Store(error.to_string()))?;
    existing.ciphertext = ciphertext.to_vec();
    existing.edited_at_ms = Some(edited_at_ms);
    Ok(existing)
}

pub async fn delete_encrypted_channel_message(
    pool: &PgPool,
    scylla: &scylla::client::session::Session,
    server_id: Uuid,
    channel_id: Uuid,
    actor_user_id: Uuid,
    message_id: Uuid,
) -> Result<EncryptedChannelMessageRecord, ServerError> {
    require_encrypted_channel_member(pool, server_id, channel_id, actor_user_id).await?;
    let existing = find_encrypted_channel_message(scylla, channel_id, message_id)
        .await?
        .ok_or(ServerError::ChannelNotFound)?;
    if existing.sender_user_id != actor_user_id {
        // Members with MANAGE_MESSAGES may moderate other members' messages.
        require_permission(
            pool,
            server_id,
            actor_user_id,
            discord_core::servers::PERM_MANAGE_MESSAGES,
        )
        .await?;
    }
    scylla
        .query_unpaged(
            "DELETE FROM discord.group_messages WHERE conversation_id = ? AND created_at_ms = ? AND id = ?",
            (channel_id, existing.created_at_ms, message_id),
        )
        .await
        .map_err(|error| ServerError::Store(error.to_string()))?;
    Ok(existing)
}

pub async fn create_category(
    pool: &PgPool,
    server_id: Uuid,
    actor_id: Uuid,
    name: &str,
    position: Option<i32>,
) -> Result<CategoryRecord, ServerError> {
    let name = validate_category_name(name)?;
    require_server_admin(pool, server_id, actor_id).await?;
    let position = match position {
        Some(position) => position,
        None => sqlx::query_scalar(
            "SELECT COALESCE(MAX(position), -1) + 1 FROM channel_categories WHERE server_id = $1",
        )
        .bind(server_id)
        .fetch_one(pool)
        .await?,
    };
    let record = sqlx::query_as::<_, CategoryRecord>(
        "INSERT INTO channel_categories (server_id, name, position) VALUES ($1, $2, $3) RETURNING id, server_id, name, position",
    )
    .bind(server_id)
    .bind(name)
    .bind(position)
    .fetch_one(pool)
    .await?;
    Ok(record)
}

pub async fn list_categories(
    pool: &PgPool,
    server_id: Uuid,
    actor_id: Uuid,
) -> Result<Vec<CategoryRecord>, ServerError> {
    get_server_with_role(pool, server_id, actor_id).await?;
    let records = sqlx::query_as::<_, CategoryRecord>(
        "SELECT id, server_id, name, position FROM channel_categories WHERE server_id = $1 ORDER BY position, id",
    )
    .bind(server_id)
    .fetch_all(pool)
    .await?;
    Ok(records)
}

pub async fn update_category(
    pool: &PgPool,
    server_id: Uuid,
    category_id: Uuid,
    actor_id: Uuid,
    name: Option<&str>,
    position: Option<i32>,
) -> Result<CategoryRecord, ServerError> {
    require_server_admin(pool, server_id, actor_id).await?;
    let validated_name = match name {
        Some(name) => Some(validate_category_name(name)?),
        None => None,
    };
    let record = sqlx::query_as::<_, CategoryRecord>(
        "UPDATE channel_categories SET name = COALESCE($3, name), position = COALESCE($4, position) WHERE id = $1 AND server_id = $2 RETURNING id, server_id, name, position",
    )
    .bind(category_id)
    .bind(server_id)
    .bind(validated_name)
    .bind(position)
    .fetch_optional(pool)
    .await?;
    match record {
        Some(record) => Ok(record),
        None => Err(ServerError::ChannelNotFound),
    }
}

pub async fn delete_category(
    pool: &PgPool,
    server_id: Uuid,
    category_id: Uuid,
    actor_id: Uuid,
) -> Result<(), ServerError> {
    require_server_admin(pool, server_id, actor_id).await?;
    let result = sqlx::query("DELETE FROM channel_categories WHERE id = $1 AND server_id = $2")
        .bind(category_id)
        .bind(server_id)
        .execute(pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(ServerError::ChannelNotFound);
    }
    Ok(())
}

pub async fn assign_channel_category(
    pool: &PgPool,
    server_id: Uuid,
    channel_id: Uuid,
    actor_id: Uuid,
    category_id: Option<Uuid>,
) -> Result<ChannelRecord, ServerError> {
    require_server_admin(pool, server_id, actor_id).await?;
    if let Some(category_id) = category_id {
        let valid: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM channel_categories WHERE id = $1 AND server_id = $2",
        )
        .bind(category_id)
        .bind(server_id)
        .fetch_optional(pool)
        .await?;
        if valid.is_none() {
            return Err(ServerError::Validation {
                field: "category_id",
                message: "must reference a category in this server".to_string(),
            });
        }
    }
    let record = sqlx::query_as::<_, ChannelRecord>(
        "UPDATE channels SET category_id = $3 WHERE id = $1 AND server_id = $2 RETURNING id, server_id, name, kind, position, category_id, is_private, parent_id, thread_root_message_id, topic",
    )
    .bind(channel_id)
    .bind(server_id)
    .bind(category_id)
    .fetch_optional(pool)
    .await?;
    match record {
        Some(record) => Ok(record),
        None => Err(ServerError::ChannelNotFound),
    }
}

/// Decides whether a server member with the given role may see a channel:
/// public channels are visible to every member, private ones only to
/// owner/admins and explicitly listed users.
pub async fn channel_accessible_by(
    pool: &PgPool,
    channel_id: Uuid,
    user_id: Uuid,
    server_role: &str,
) -> Result<bool, ServerError> {
    if server_role == "owner" || server_role == "admin" {
        return Ok(true);
    }
    // Threads inherit the visibility of their parent channel.
    let mut current_id = channel_id;
    let row: Option<(Uuid, bool, Option<Uuid>)> = loop {
        let row: Option<(Uuid, bool, Option<Uuid>)> =
            sqlx::query_as("SELECT server_id, is_private, parent_id FROM channels WHERE id = $1")
                .bind(current_id)
                .fetch_optional(pool)
                .await?;
        match row {
            Some((server_id, is_private, Some(parent_id))) => {
                let _ = (server_id, is_private);
                current_id = parent_id;
                continue;
            }
            other => break other,
        }
    };
    let channel_id = current_id;
    match row {
        None => Ok(false),
        Some((_, _, Some(_))) => Ok(false),
        Some((_, false, None)) => Ok(true),
        Some((server_id, true, None)) => {
            let listed: Option<Uuid> = sqlx::query_scalar(
                "SELECT user_id FROM channel_members WHERE channel_id = $1 AND user_id = $2",
            )
            .bind(channel_id)
            .bind(user_id)
            .fetch_optional(pool)
            .await?;
            if listed.is_some() {
                return Ok(true);
            }
            let granted: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM channel_roles cr JOIN roles r ON r.id = cr.role_id WHERE cr.channel_id = $1 AND r.server_id = $2 AND (r.is_default OR EXISTS(SELECT 1 FROM server_member_roles smr WHERE smr.role_id = r.id AND smr.user_id = $3)))",
            )
            .bind(channel_id)
            .bind(server_id)
            .bind(user_id)
            .fetch_one(pool)
            .await?;
            Ok(granted)
        }
    }
}

/// Resolves the channel's server and checks membership plus private-channel
/// access. Returns the server id on success.
pub async fn require_channel_access(
    pool: &PgPool,
    channel_id: Uuid,
    user_id: Uuid,
) -> Result<Uuid, ServerError> {
    let server_id: Option<Uuid> =
        sqlx::query_scalar("SELECT server_id FROM channels WHERE id = $1")
            .bind(channel_id)
            .fetch_optional(pool)
            .await?;
    let Some(server_id) = server_id else {
        return Err(ServerError::ChannelNotFound);
    };
    let membership = get_server_with_role(pool, server_id, user_id).await?;
    if channel_accessible_by(pool, channel_id, user_id, &membership.role).await? {
        Ok(server_id)
    } else {
        Err(ServerError::Forbidden)
    }
}

pub async fn add_channel_member(
    pool: &PgPool,
    server_id: Uuid,
    channel_id: Uuid,
    actor_id: Uuid,
    target_user_id: Uuid,
) -> Result<(), ServerError> {
    require_server_admin(pool, server_id, actor_id).await?;
    let channel_server: Option<Uuid> =
        sqlx::query_scalar("SELECT server_id FROM channels WHERE id = $1")
            .bind(channel_id)
            .fetch_optional(pool)
            .await?;
    if channel_server != Some(server_id) {
        return Err(ServerError::ChannelNotFound);
    }
    // The target must belong to the server.
    get_server_with_role(pool, server_id, target_user_id).await?;
    sqlx::query(
        "INSERT INTO channel_members (channel_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(channel_id)
    .bind(target_user_id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn remove_channel_member(
    pool: &PgPool,
    server_id: Uuid,
    channel_id: Uuid,
    actor_id: Uuid,
    target_user_id: Uuid,
) -> Result<(), ServerError> {
    require_server_admin(pool, server_id, actor_id).await?;
    let channel_server: Option<Uuid> =
        sqlx::query_scalar("SELECT server_id FROM channels WHERE id = $1")
            .bind(channel_id)
            .fetch_optional(pool)
            .await?;
    if channel_server != Some(server_id) {
        return Err(ServerError::ChannelNotFound);
    }
    sqlx::query("DELETE FROM channel_members WHERE channel_id = $1 AND user_id = $2")
        .bind(channel_id)
        .bind(target_user_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn list_channel_members(
    pool: &PgPool,
    server_id: Uuid,
    channel_id: Uuid,
    actor_id: Uuid,
) -> Result<Vec<MemberRecord>, ServerError> {
    require_channel_access(pool, channel_id, actor_id).await?;
    let channel_server: Option<Uuid> =
        sqlx::query_scalar("SELECT server_id FROM channels WHERE id = $1")
            .bind(channel_id)
            .fetch_optional(pool)
            .await?;
    if channel_server != Some(server_id) {
        return Err(ServerError::ChannelNotFound);
    }
    let members = sqlx::query_as::<_, MemberRecord>(
        "SELECT cm.user_id, u.username, u.display_name, sm.role, u.status_text, u.avatar_file_id, (extract(epoch from sm.timeout_until) * 1000)::bigint AS timeout_until_ms FROM channel_members cm JOIN users u ON u.id = cm.user_id JOIN server_members sm ON sm.server_id = $2 AND sm.user_id = cm.user_id WHERE cm.channel_id = $1 ORDER BY u.username",
    )
    .bind(channel_id)
    .bind(server_id)
    .fetch_all(pool)
    .await?;
    Ok(members)
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct RoleRecord {
    pub id: Uuid,
    pub server_id: Uuid,
    pub name: String,
    pub permissions: i64,
    pub position: i32,
    pub is_default: bool,
    pub color: i32,
}

fn validate_role_color(color: Option<u32>) -> Result<i32, ServerError> {
    match color {
        Some(value) if value > 0x00ff_ffff => Err(ServerError::Validation {
            field: "color",
            message: "must be a 24-bit RGB value".to_string(),
        }),
        Some(value) => Ok(value as i32),
        None => Ok(0),
    }
}

fn validate_permissions(permissions: i64) -> Result<i64, ServerError> {
    if permissions < 0 || permissions & !discord_core::servers::PERM_ALL != 0 {
        return Err(ServerError::Validation {
            field: "permissions",
            message: "contains unknown permission bits".to_string(),
        });
    }
    Ok(permissions)
}

/// Effective permission bitmask for a server member. Legacy owner/admin
/// roles keep every permission. Explicitly assigned roles are authoritative;
/// members without any assigned role fall back to the default role.
pub async fn effective_permissions(
    pool: &PgPool,
    server_id: Uuid,
    user_id: Uuid,
) -> Result<i64, ServerError> {
    let membership = get_server_with_role(pool, server_id, user_id).await?;
    if membership.role == "owner" || membership.role == "admin" {
        return Ok(discord_core::servers::PERM_ALL);
    }
    let assigned: Vec<i64> = sqlx::query_scalar(
        "SELECT r.permissions FROM roles r JOIN server_member_roles smr ON smr.role_id = r.id WHERE r.server_id = $1 AND smr.user_id = $2",
    )
    .bind(server_id)
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    if !assigned.is_empty() {
        let combined = assigned.iter().fold(0, |acc, value| acc | value);
        if combined & discord_core::servers::PERM_ADMINISTRATOR != 0 {
            return Ok(discord_core::servers::PERM_ALL);
        }
        return Ok(combined);
    }
    let default_permissions: Option<i64> =
        sqlx::query_scalar("SELECT permissions FROM roles WHERE server_id = $1 AND is_default")
            .bind(server_id)
            .fetch_optional(pool)
            .await?;
    Ok(default_permissions.unwrap_or(
        discord_core::servers::PERM_VIEW_CHANNELS | discord_core::servers::PERM_SEND_MESSAGES,
    ))
}

pub async fn require_permission(
    pool: &PgPool,
    server_id: Uuid,
    user_id: Uuid,
    permission: i64,
) -> Result<(), ServerError> {
    let effective = effective_permissions(pool, server_id, user_id).await?;
    if effective & permission == permission {
        Ok(())
    } else {
        Err(ServerError::Forbidden)
    }
}

async fn load_role_in_server(
    pool: &PgPool,
    server_id: Uuid,
    role_id: Uuid,
) -> Result<RoleRecord, ServerError> {
    let record: Option<RoleRecord> = sqlx::query_as(
        "SELECT id, server_id, name, permissions, position, is_default, color FROM roles WHERE id = $1 AND server_id = $2",
    )
    .bind(role_id)
    .bind(server_id)
    .fetch_optional(pool)
    .await?;
    record.ok_or(ServerError::Validation {
        field: "role_id",
        message: "must reference a role in this server".to_string(),
    })
}

struct RoleCeiling {
    /// Server owners and legacy admins bypass hierarchy limits (their
    /// effective permissions are already PERM_ALL).
    bypass: bool,
    highest_position: i32,
}

async fn role_ceiling(
    pool: &PgPool,
    server_id: Uuid,
    actor_id: Uuid,
) -> Result<RoleCeiling, ServerError> {
    let membership = get_server_with_role(pool, server_id, actor_id).await?;
    if membership.role == "owner" {
        return Ok(RoleCeiling {
            bypass: true,
            highest_position: i32::MAX,
        });
    }
    if membership.role == "admin" {
        return Ok(RoleCeiling {
            bypass: true,
            highest_position: i32::MAX - 1,
        });
    }
    let positions: Vec<i32> = sqlx::query_scalar(
        "SELECT r.position FROM roles r JOIN server_member_roles smr ON smr.role_id = r.id WHERE r.server_id = $1 AND smr.user_id = $2",
    )
    .bind(server_id)
    .bind(actor_id)
    .fetch_all(pool)
    .await?;
    if let Some(highest) = positions.into_iter().max() {
        return Ok(RoleCeiling {
            bypass: false,
            highest_position: highest,
        });
    }
    let default_position: Option<i32> =
        sqlx::query_scalar("SELECT position FROM roles WHERE server_id = $1 AND is_default")
            .bind(server_id)
            .fetch_optional(pool)
            .await?;
    Ok(RoleCeiling {
        bypass: false,
        highest_position: default_position.unwrap_or(0),
    })
}

async fn require_role_below_ceiling(
    pool: &PgPool,
    server_id: Uuid,
    actor_id: Uuid,
    role_position: i32,
) -> Result<RoleCeiling, ServerError> {
    let ceiling = role_ceiling(pool, server_id, actor_id).await?;
    if !ceiling.bypass && role_position > ceiling.highest_position {
        return Err(ServerError::Forbidden);
    }
    Ok(ceiling)
}

async fn require_permissions_subset(
    pool: &PgPool,
    server_id: Uuid,
    actor_id: Uuid,
    granted: i64,
) -> Result<(), ServerError> {
    let effective = effective_permissions(pool, server_id, actor_id).await?;
    if granted & !effective != 0 {
        return Err(ServerError::Forbidden);
    }
    Ok(())
}

async fn require_not_managing_owner(
    pool: &PgPool,
    server_id: Uuid,
    target_user_id: Uuid,
    actor_id: Uuid,
) -> Result<(), ServerError> {
    let target = get_server_with_role(pool, server_id, target_user_id).await?;
    if target.role != "owner" {
        return Ok(());
    }
    let actor = get_server_with_role(pool, server_id, actor_id).await?;
    if actor.role == "owner" {
        Ok(())
    } else {
        Err(ServerError::Forbidden)
    }
}

pub async fn create_role(
    pool: &PgPool,
    server_id: Uuid,
    actor_id: Uuid,
    name: &str,
    permissions: i64,
    position: Option<i32>,
    color: Option<u32>,
) -> Result<RoleRecord, ServerError> {
    require_permission(
        pool,
        server_id,
        actor_id,
        discord_core::servers::PERM_MANAGE_ROLES,
    )
    .await?;
    let name = validate_category_name(name)?;
    let permissions = validate_permissions(permissions)?;
    let color = validate_role_color(color)?;
    require_permissions_subset(pool, server_id, actor_id, permissions).await?;
    let ceiling = role_ceiling(pool, server_id, actor_id).await?;
    let position = match position {
        Some(position) => {
            if !ceiling.bypass && position > ceiling.highest_position {
                return Err(ServerError::Forbidden);
            }
            position
        }
        None => {
            if ceiling.bypass {
                sqlx::query_scalar(
                    "SELECT COALESCE(MAX(position), -1) + 1 FROM roles WHERE server_id = $1",
                )
                .bind(server_id)
                .fetch_one(pool)
                .await?
            } else {
                ceiling.highest_position
            }
        }
    };
    let record = sqlx::query_as::<_, RoleRecord>(
        "INSERT INTO roles (server_id, name, permissions, position, color) VALUES ($1, $2, $3, $4, $5) RETURNING id, server_id, name, permissions, position, is_default, color",
    )
    .bind(server_id)
    .bind(name)
    .bind(permissions)
    .bind(position)
    .bind(color)
    .fetch_one(pool)
    .await
    .map_err(|error| match error {
        sqlx::Error::Database(db_error) if db_error.is_unique_violation() => {
            ServerError::Validation {
                field: "name",
                message: "a role with this name already exists".to_string(),
            }
        }
        other => ServerError::Database(other),
    })?;
    Ok(record)
}

pub async fn list_roles(
    pool: &PgPool,
    server_id: Uuid,
    actor_id: Uuid,
) -> Result<Vec<RoleRecord>, ServerError> {
    get_server_with_role(pool, server_id, actor_id).await?;
    let records = sqlx::query_as::<_, RoleRecord>(
        "SELECT id, server_id, name, permissions, position, is_default, color FROM roles WHERE server_id = $1 ORDER BY position, id",
    )
    .bind(server_id)
    .fetch_all(pool)
    .await?;
    Ok(records)
}

pub async fn update_role(
    pool: &PgPool,
    server_id: Uuid,
    role_id: Uuid,
    actor_id: Uuid,
    name: Option<&str>,
    permissions: Option<i64>,
    position: Option<i32>,
    color: Option<u32>,
) -> Result<RoleRecord, ServerError> {
    require_permission(
        pool,
        server_id,
        actor_id,
        discord_core::servers::PERM_MANAGE_ROLES,
    )
    .await?;
    let validated_name = match name {
        Some(name) => Some(validate_category_name(name)?),
        None => None,
    };
    let validated_permissions = match permissions {
        Some(permissions) => Some(validate_permissions(permissions)?),
        None => None,
    };
    let existing = load_role_in_server(pool, server_id, role_id)
        .await
        .map_err(|error| match error {
            ServerError::Validation { .. } => ServerError::ChannelNotFound,
            other => other,
        })?;
    require_role_below_ceiling(pool, server_id, actor_id, existing.position).await?;
    if let Some(granted) = validated_permissions {
        require_permissions_subset(pool, server_id, actor_id, granted).await?;
    }
    if let Some(new_position) = position {
        require_role_below_ceiling(pool, server_id, actor_id, new_position).await?;
    }
    let record = sqlx::query_as::<_, RoleRecord>(
        "UPDATE roles SET name = COALESCE($3, name), permissions = COALESCE($4, permissions), position = COALESCE($5, position), color = COALESCE($6, color) WHERE id = $1 AND server_id = $2 RETURNING id, server_id, name, permissions, position, is_default, color",
    )
    .bind(role_id)
    .bind(server_id)
    .bind(validated_name)
    .bind(validated_permissions)
    .bind(position)
    .bind(color.map(|value| value as i32))
    .fetch_optional(pool)
    .await?;
    match record {
        Some(record) => Ok(record),
        None => Err(ServerError::ChannelNotFound),
    }
}

pub async fn delete_role(
    pool: &PgPool,
    server_id: Uuid,
    role_id: Uuid,
    actor_id: Uuid,
) -> Result<(), ServerError> {
    require_permission(
        pool,
        server_id,
        actor_id,
        discord_core::servers::PERM_MANAGE_ROLES,
    )
    .await?;
    let existing = load_role_in_server(pool, server_id, role_id)
        .await
        .map_err(|error| match error {
            ServerError::Validation { .. } => ServerError::ChannelNotFound,
            other => other,
        })?;
    require_role_below_ceiling(pool, server_id, actor_id, existing.position).await?;
    match existing.is_default {
        true => Err(ServerError::Validation {
            field: "role_id",
            message: "the default role cannot be deleted".to_string(),
        }),
        false => {
            sqlx::query("DELETE FROM roles WHERE id = $1 AND server_id = $2")
                .bind(role_id)
                .bind(server_id)
                .execute(pool)
                .await?;
            Ok(())
        }
    }
}

async fn require_role_in_server(
    pool: &PgPool,
    server_id: Uuid,
    role_id: Uuid,
) -> Result<(), ServerError> {
    let exists: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM roles WHERE id = $1 AND server_id = $2")
            .bind(role_id)
            .bind(server_id)
            .fetch_optional(pool)
            .await?;
    if exists.is_some() {
        Ok(())
    } else {
        Err(ServerError::Validation {
            field: "role_id",
            message: "must reference a role in this server".to_string(),
        })
    }
}

pub async fn assign_role_to_member(
    pool: &PgPool,
    server_id: Uuid,
    target_user_id: Uuid,
    actor_id: Uuid,
    role_id: Uuid,
) -> Result<(), ServerError> {
    require_permission(
        pool,
        server_id,
        actor_id,
        discord_core::servers::PERM_MANAGE_ROLES,
    )
    .await?;
    let role = load_role_in_server(pool, server_id, role_id).await?;
    require_role_below_ceiling(pool, server_id, actor_id, role.position).await?;
    require_permissions_subset(pool, server_id, actor_id, role.permissions).await?;
    require_not_managing_owner(pool, server_id, target_user_id, actor_id).await?;
    get_server_with_role(pool, server_id, target_user_id).await?;
    sqlx::query(
        "INSERT INTO server_member_roles (user_id, role_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(target_user_id)
    .bind(role_id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn remove_role_from_member(
    pool: &PgPool,
    server_id: Uuid,
    target_user_id: Uuid,
    actor_id: Uuid,
    role_id: Uuid,
) -> Result<(), ServerError> {
    require_permission(
        pool,
        server_id,
        actor_id,
        discord_core::servers::PERM_MANAGE_ROLES,
    )
    .await?;
    let role = load_role_in_server(pool, server_id, role_id).await?;
    require_role_below_ceiling(pool, server_id, actor_id, role.position).await?;
    require_not_managing_owner(pool, server_id, target_user_id, actor_id).await?;
    sqlx::query("DELETE FROM server_member_roles WHERE user_id = $1 AND role_id = $2")
        .bind(target_user_id)
        .bind(role_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn grant_channel_role(
    pool: &PgPool,
    server_id: Uuid,
    channel_id: Uuid,
    actor_id: Uuid,
    role_id: Uuid,
) -> Result<(), ServerError> {
    require_permission(
        pool,
        server_id,
        actor_id,
        discord_core::servers::PERM_MANAGE_CHANNELS,
    )
    .await?;
    require_role_in_server(pool, server_id, role_id).await?;
    let channel_server: Option<Uuid> =
        sqlx::query_scalar("SELECT server_id FROM channels WHERE id = $1")
            .bind(channel_id)
            .fetch_optional(pool)
            .await?;
    if channel_server != Some(server_id) {
        return Err(ServerError::ChannelNotFound);
    }
    sqlx::query(
        "INSERT INTO channel_roles (channel_id, role_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(channel_id)
    .bind(role_id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn revoke_channel_role(
    pool: &PgPool,
    server_id: Uuid,
    channel_id: Uuid,
    actor_id: Uuid,
    role_id: Uuid,
) -> Result<(), ServerError> {
    require_permission(
        pool,
        server_id,
        actor_id,
        discord_core::servers::PERM_MANAGE_CHANNELS,
    )
    .await?;
    sqlx::query("DELETE FROM channel_roles WHERE channel_id = $1 AND role_id = $2")
        .bind(channel_id)
        .bind(role_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub fn validate_thread_title(title: &str) -> Result<String, ServerError> {
    let trimmed = title.trim();
    if (1..=100).contains(&trimmed.chars().count()) {
        Ok(trimmed.to_string())
    } else {
        Err(ServerError::Validation {
            field: "title",
            message: "must be 1-100 characters".to_string(),
        })
    }
}

pub async fn create_thread(
    pool: &PgPool,
    server_id: Uuid,
    parent_channel_id: Uuid,
    actor_id: Uuid,
    title: &str,
    root_message_id: Option<Uuid>,
) -> Result<ChannelRecord, ServerError> {
    let title = validate_thread_title(title)?;
    let membership = get_server_with_role(pool, server_id, actor_id).await?;
    if !channel_accessible_by(pool, parent_channel_id, actor_id, &membership.role).await? {
        return Err(ServerError::Forbidden);
    }
    let parent: Option<(Uuid, Uuid, String, String)> = sqlx::query_as(
        "SELECT c.id, c.server_id, c.kind, s.encryption_mode FROM channels c JOIN servers s ON s.id = c.server_id WHERE c.id = $1",
    )
    .bind(parent_channel_id)
    .fetch_optional(pool)
    .await?;
    let Some((_, parent_server_id, parent_kind, _encryption_mode)) = parent else {
        return Err(ServerError::ChannelNotFound);
    };
    if parent_server_id != server_id || (parent_kind != "text" && parent_kind != "forum") {
        return Err(ServerError::ChannelNotFound);
    }
    if root_message_id.is_some() {
        // Root messages are only recorded as a link; existence in the parent
        // channel is checked by the messages service when posting replies.
    }
    let position: i32 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(position), -1) + 1 FROM channels WHERE server_id = $1",
    )
    .bind(server_id)
    .fetch_one(pool)
    .await?;
    let record = sqlx::query_as::<_, ChannelRecord>(
        "INSERT INTO channels (server_id, name, kind, position, parent_id, thread_root_message_id) VALUES ($1, $2, 'thread', $3, $4, $5) RETURNING id, server_id, name, kind, position, category_id, is_private, parent_id, thread_root_message_id, topic",
    )
    .bind(server_id)
    .bind(title)
    .bind(position)
    .bind(parent_channel_id)
    .bind(root_message_id)
    .fetch_one(pool)
    .await?;
    Ok(record)
}

pub async fn list_threads(
    pool: &PgPool,
    server_id: Uuid,
    parent_channel_id: Uuid,
    actor_id: Uuid,
) -> Result<Vec<ChannelRecord>, ServerError> {
    let membership = get_server_with_role(pool, server_id, actor_id).await?;
    if !channel_accessible_by(pool, parent_channel_id, actor_id, &membership.role).await? {
        return Err(ServerError::Forbidden);
    }
    let records = sqlx::query_as::<_, ChannelRecord>(
        "SELECT id, server_id, name, kind, position, category_id, is_private, parent_id, thread_root_message_id, topic FROM channels WHERE server_id = $1 AND parent_id = $2 AND kind = 'thread' ORDER BY created_at, id",
    )
    .bind(server_id)
    .bind(parent_channel_id)
    .fetch_all(pool)
    .await?;
    Ok(records)
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct ForumTagRecord {
    pub id: Uuid,
    pub forum_id: Uuid,
    pub name: String,
}

async fn require_forum(
    pool: &PgPool,
    server_id: Uuid,
    forum_id: Uuid,
    actor_id: Uuid,
) -> Result<(), ServerError> {
    require_channel_access(pool, forum_id, actor_id).await?;
    let row: Option<(Uuid, String)> =
        sqlx::query_as("SELECT server_id, kind FROM channels WHERE id = $1")
            .bind(forum_id)
            .fetch_optional(pool)
            .await?;
    match row {
        Some((row_server_id, kind)) if row_server_id == server_id && kind == "forum" => Ok(()),
        _ => Err(ServerError::ChannelNotFound),
    }
}

pub async fn create_forum_tag(
    pool: &PgPool,
    server_id: Uuid,
    forum_id: Uuid,
    actor_id: Uuid,
    name: &str,
) -> Result<ForumTagRecord, ServerError> {
    require_permission(
        pool,
        server_id,
        actor_id,
        discord_core::servers::PERM_MANAGE_CHANNELS,
    )
    .await?;
    require_forum(pool, server_id, forum_id, actor_id).await?;
    let trimmed = name.trim();
    if !(1..=50).contains(&trimmed.chars().count()) {
        return Err(ServerError::Validation {
            field: "name",
            message: "must be 1-50 characters".to_string(),
        });
    }
    let record = sqlx::query_as::<_, ForumTagRecord>(
        "INSERT INTO forum_tags (forum_id, name) VALUES ($1, $2) RETURNING id, forum_id, name",
    )
    .bind(forum_id)
    .bind(trimmed)
    .fetch_one(pool)
    .await
    .map_err(|error| match error {
        sqlx::Error::Database(db_error) if db_error.is_unique_violation() => {
            ServerError::Validation {
                field: "name",
                message: "a tag with this name already exists in this forum".to_string(),
            }
        }
        other => ServerError::Database(other),
    })?;
    Ok(record)
}

pub async fn list_forum_tags(
    pool: &PgPool,
    server_id: Uuid,
    forum_id: Uuid,
    actor_id: Uuid,
) -> Result<Vec<ForumTagRecord>, ServerError> {
    require_forum(pool, server_id, forum_id, actor_id).await?;
    let records = sqlx::query_as::<_, ForumTagRecord>(
        "SELECT id, forum_id, name FROM forum_tags WHERE forum_id = $1 ORDER BY name",
    )
    .bind(forum_id)
    .fetch_all(pool)
    .await?;
    Ok(records)
}

pub async fn assign_tag_to_topic(
    pool: &PgPool,
    server_id: Uuid,
    forum_id: Uuid,
    topic_id: Uuid,
    actor_id: Uuid,
    tag_id: Uuid,
) -> Result<(), ServerError> {
    require_forum(pool, server_id, forum_id, actor_id).await?;
    let topic: Option<(Uuid, String)> =
        sqlx::query_as("SELECT server_id, kind FROM channels WHERE id = $1")
            .bind(topic_id)
            .fetch_optional(pool)
            .await?;
    let tag_forum: Option<Uuid> =
        sqlx::query_scalar("SELECT forum_id FROM forum_tags WHERE id = $1")
            .bind(tag_id)
            .fetch_optional(pool)
            .await?;
    match (topic, tag_forum) {
        (Some((topic_server_id, kind)), Some(tag_forum_id))
            if topic_server_id == server_id && kind == "thread" && tag_forum_id == forum_id =>
        {
            sqlx::query(
                "INSERT INTO thread_tags (thread_id, tag_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
            )
            .bind(topic_id)
            .bind(tag_id)
            .execute(pool)
            .await?;
            Ok(())
        }
        _ => Err(ServerError::Validation {
            field: "tag_id",
            message: "must reference a tag of this forum and a topic of this forum".to_string(),
        }),
    }
}

pub async fn list_forum_topics(
    pool: &PgPool,
    server_id: Uuid,
    forum_id: Uuid,
    actor_id: Uuid,
) -> Result<Vec<(ChannelRecord, Vec<String>)>, ServerError> {
    require_forum(pool, server_id, forum_id, actor_id).await?;
    let topics = sqlx::query_as::<_, ChannelRecord>(
        "SELECT id, server_id, name, kind, position, category_id, is_private, parent_id, thread_root_message_id, topic FROM channels WHERE server_id = $1 AND parent_id = $2 AND kind = 'thread' ORDER BY created_at, id",
    )
    .bind(server_id)
    .bind(forum_id)
    .fetch_all(pool)
    .await?;
    let mut result = Vec::new();
    for topic in topics {
        let tags: Vec<String> = sqlx::query_scalar(
            "SELECT ft.name FROM thread_tags tt JOIN forum_tags ft ON ft.id = tt.tag_id WHERE tt.thread_id = $1 ORDER BY ft.name",
        )
        .bind(topic.id)
        .fetch_all(pool)
        .await?;
        result.push((topic, tags));
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::{
        generate_invite_code, hash_invite_code, validate_channel_name, validate_channel_topic,
        validate_server_name, EncryptionMode,
    };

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
    fn channel_topic_is_trimmed_and_bounded() {
        assert_eq!(
            validate_channel_topic("  Bienvenue !  ").unwrap(),
            "Bienvenue !"
        );
        assert_eq!(validate_channel_topic("   ").unwrap(), "");
        assert!(validate_channel_topic(&"x".repeat(200)).is_ok());
        assert!(validate_channel_topic(&"x".repeat(201)).is_err());
    }

    #[test]
    fn invite_codes_are_long_and_hashed_before_storage() {
        let code = generate_invite_code();

        assert_eq!(code.len(), 12);
        assert!(code.chars().all(|ch| ch.is_ascii_alphanumeric()));
        assert_ne!(hash_invite_code(&code), code);
        assert_eq!(hash_invite_code(&code), hash_invite_code(&code));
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

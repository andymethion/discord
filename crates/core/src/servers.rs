use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateServerRequest {
    pub name: String,
    #[serde(default)]
    pub encryption_mode: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpdateServerRequest {
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ServerSummary {
    pub id: String,
    pub name: String,
    pub encryption_mode: String,
    pub owner_id: String,
    pub role: String,
    #[serde(default)]
    pub icon_file_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateChannelRequest {
    pub name: String,
    #[serde(default)]
    pub is_private: bool,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub slowmode_seconds: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SetChannelTopicRequest {
    pub topic: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpdateChannelRequest {
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ForumTagSummary {
    pub id: String,
    pub forum_id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateForumTagRequest {
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssignTagRequest {
    pub tag_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ForumTopicSummary {
    pub topic: ChannelSummary,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateThreadRequest {
    pub title: String,
    #[serde(default)]
    pub root_message_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AddChannelMemberRequest {
    pub user_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChannelSummary {
    pub id: String,
    pub server_id: String,
    pub name: String,
    pub kind: String,
    pub position: i32,
    #[serde(default)]
    pub category_id: Option<String>,
    #[serde(default)]
    pub is_private: bool,
    #[serde(default)]
    pub parent_id: Option<String>,
    #[serde(default)]
    pub thread_root_message_id: Option<String>,
    #[serde(default)]
    pub topic: String,
    #[serde(default)]
    pub slowmode_seconds: i32,
    #[serde(default)]
    pub locked: bool,
}

// Discord permission bitfield (same bit positions as Discord's API).
pub const PERM_CREATE_INSTANT_INVITE: i64 = 1 << 0;
pub const PERM_KICK_MEMBERS: i64 = 1 << 1;
pub const PERM_BAN_MEMBERS: i64 = 1 << 2;
pub const PERM_ADMINISTRATOR: i64 = 1 << 3;
pub const PERM_MANAGE_CHANNELS: i64 = 1 << 4;
pub const PERM_MANAGE_GUILD: i64 = 1 << 5;
pub const PERM_ADD_REACTIONS: i64 = 1 << 6;
pub const PERM_VIEW_AUDIT_LOG: i64 = 1 << 7;
pub const PERM_PRIORITY_SPEAKER: i64 = 1 << 8;
pub const PERM_STREAM: i64 = 1 << 9;
pub const PERM_VIEW_CHANNEL: i64 = 1 << 10;
pub const PERM_SEND_MESSAGES: i64 = 1 << 11;
pub const PERM_SEND_TTS_MESSAGES: i64 = 1 << 12;
pub const PERM_MANAGE_MESSAGES: i64 = 1 << 13;
pub const PERM_EMBED_LINKS: i64 = 1 << 14;
pub const PERM_ATTACH_FILES: i64 = 1 << 15;
pub const PERM_READ_MESSAGE_HISTORY: i64 = 1 << 16;
pub const PERM_MENTION_EVERYONE: i64 = 1 << 17;
pub const PERM_USE_EXTERNAL_EMOJIS: i64 = 1 << 18;
pub const PERM_VIEW_GUILD_INSIGHTS: i64 = 1 << 19;
pub const PERM_CONNECT: i64 = 1 << 20;
pub const PERM_SPEAK: i64 = 1 << 21;
pub const PERM_MUTE_MEMBERS: i64 = 1 << 22;
pub const PERM_DEAFEN_MEMBERS: i64 = 1 << 23;
pub const PERM_MOVE_MEMBERS: i64 = 1 << 24;
pub const PERM_USE_VAD: i64 = 1 << 25;
pub const PERM_CHANGE_NICKNAME: i64 = 1 << 26;
pub const PERM_MANAGE_NICKNAMES: i64 = 1 << 27;
pub const PERM_MANAGE_ROLES: i64 = 1 << 28;
pub const PERM_MANAGE_WEBHOOKS: i64 = 1 << 29;
pub const PERM_MANAGE_GUILD_EXPRESSIONS: i64 = 1 << 30;
pub const PERM_USE_APPLICATION_COMMANDS: i64 = 1 << 31;
pub const PERM_REQUEST_TO_SPEAK: i64 = 1 << 32;
pub const PERM_MANAGE_EVENTS: i64 = 1 << 33;
pub const PERM_MANAGE_THREADS: i64 = 1 << 34;
pub const PERM_CREATE_PUBLIC_THREADS: i64 = 1 << 35;
pub const PERM_CREATE_PRIVATE_THREADS: i64 = 1 << 36;
pub const PERM_USE_EXTERNAL_STICKERS: i64 = 1 << 37;
pub const PERM_SEND_MESSAGES_IN_THREADS: i64 = 1 << 38;
pub const PERM_USE_EMBEDDED_ACTIVITIES: i64 = 1 << 39;
pub const PERM_MODERATE_MEMBERS: i64 = 1 << 40;
pub const PERM_VIEW_CREATOR_MONETIZATION_ANALYTICS: i64 = 1 << 41;
pub const PERM_USE_SOUNDBOARD: i64 = 1 << 42;
pub const PERM_CREATE_GUILD_EXPRESSIONS: i64 = 1 << 43;
pub const PERM_CREATE_EVENTS: i64 = 1 << 44;
pub const PERM_USE_EXTERNAL_SOUNDS: i64 = 1 << 45;
pub const PERM_SEND_VOICE_MESSAGES: i64 = 1 << 46;
pub const PERM_SEND_POLLS: i64 = 1 << 47;
pub const PERM_USE_EXTERNAL_APPS: i64 = 1 << 48;
pub const PERM_PIN_MESSAGES: i64 = 1 << 49;
pub const PERM_ALL: i64 = (1 << 50) - 1;
// Legacy name kept for existing call sites.
pub const PERM_VIEW_CHANNELS: i64 = PERM_VIEW_CHANNEL;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoleSummary {
    pub id: String,
    pub server_id: String,
    pub name: String,
    pub permissions: i64,
    pub position: i32,
    pub is_default: bool,
    #[serde(default)]
    pub color: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateRoleRequest {
    pub name: String,
    pub permissions: i64,
    #[serde(default)]
    pub position: Option<i32>,
    #[serde(default)]
    pub color: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct UpdateRoleRequest {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub permissions: Option<i64>,
    #[serde(default)]
    pub position: Option<i32>,
    #[serde(default)]
    pub color: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssignRoleRequest {
    pub role_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CategorySummary {
    pub id: String,
    pub server_id: String,
    pub name: String,
    pub position: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateCategoryRequest {
    pub name: String,
    #[serde(default)]
    pub position: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct UpdateCategoryRequest {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub position: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SetChannelLockRequest {
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SetSlowmodeRequest {
    pub seconds: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssignCategoryRequest {
    #[serde(default)]
    pub category_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JoinServerRequest {
    pub code: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateInviteRequest {
    #[serde(default)]
    pub max_uses: Option<i32>,
    #[serde(default)]
    pub expires_in_seconds: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InviteListSummary {
    pub id: String,
    pub server_id: String,
    pub created_by: String,
    pub created_at_ms: i64,
    pub expires_at_ms: Option<i64>,
    pub max_uses: Option<i32>,
    pub used_count: i32,
    pub revoked: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InviteSummary {
    pub id: String,
    pub server_id: String,
    pub code: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoreChannelWelcomeRequest {
    pub recipient_user_id: String,
    pub welcome_b64: String,
    pub commit_b64: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChannelWelcomeSummary {
    pub id: String,
    pub channel_id: String,
    pub sender_user_id: String,
    pub welcome_b64: String,
    pub commit_b64: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoreChannelCommitRequest {
    pub commit_b64: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChannelCommitSummary {
    pub id: String,
    pub channel_id: String,
    pub sender_user_id: String,
    pub commit_b64: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SendEncryptedChannelMessageRequest {
    pub ciphertext_b64: String,
    #[serde(default)]
    pub attachment_ids: Vec<String>,
    #[serde(default)]
    pub reply_to_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EditEncryptedChannelMessageRequest {
    pub ciphertext_b64: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PinMessageRequest {
    pub message_id: String,
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PinnedMessageSummary {
    pub message_id: String,
    pub kind: String,
    pub pinned_by: String,
    pub pinned_by_display_name: String,
    pub pinned_at_ms: i64,
    pub author_id: String,
    pub author_display_name: String,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub ciphertext_b64: Option<String>,
    pub message_created_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EncryptedChannelMessageSummary {
    pub id: String,
    pub channel_id: String,
    pub sender_user_id: String,
    pub ciphertext_b64: String,
    pub created_at_ms: i64,
    #[serde(default)]
    pub attachment_ids: Vec<String>,
    #[serde(default)]
    pub reply_to_id: Option<String>,
    #[serde(default)]
    pub edited_at_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PresignAttachmentRequest {
    pub filename: String,
    pub content_type: String,
    pub size_bytes: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PresignAttachmentResponse {
    pub file_id: String,
    pub upload_url: String,
    pub object_key: String,
    pub expires_in: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct CompleteAttachmentRequest {
    #[serde(default)]
    pub checksum_sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AttachmentSummary {
    pub id: String,
    pub bucket: String,
    pub object_key: String,
    pub content_type: Option<String>,
    pub size_bytes: Option<i64>,
    pub context_kind: String,
    pub context_id: String,
    pub message_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DownloadUrlResponse {
    pub download_url: String,
    pub expires_in: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemberSummary {
    pub user_id: String,
    pub username: String,
    pub display_name: String,
    pub role: String,
    #[serde(default)]
    pub status_text: String,
    #[serde(default)]
    pub avatar_file_id: Option<String>,
    #[serde(default)]
    pub timeout_until_ms: Option<i64>,
    #[serde(default)]
    pub color: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuditEntrySummary {
    pub id: String,
    pub actor_id: String,
    pub actor_username: String,
    pub actor_display_name: String,
    pub action: String,
    pub target: String,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SetTimeoutRequest {
    pub timeout_seconds: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BanMemberRequest {
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BanEntrySummary {
    pub user_id: String,
    pub username: String,
    pub display_name: String,
    pub reason: String,
    pub banned_by: String,
    pub created_at_ms: i64,
}

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateDirectConversationRequest {
    pub peer_user_id: String,
    pub peer_device_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DirectConversationResponse {
    pub conversation_id: String,
    pub peer_user_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_package_b64: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoreWelcomeRequest {
    pub recipient_user_id: String,
    pub welcome_b64: String,
    pub commit_b64: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoreWelcomeResponse {
    pub id: String,
    pub conversation_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SendDirectMessageRequest {
    pub ciphertext_b64: String,
    #[serde(default)]
    pub attachment_ids: Vec<String>,
    #[serde(default)]
    pub reply_to_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EditDirectMessageRequest {
    pub ciphertext_b64: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DirectMessageSummary {
    pub id: String,
    pub conversation_id: String,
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
pub struct DirectConversationListItem {
    pub conversation_id: String,
    pub peer_user_id: String,
    pub peer_username: String,
    pub peer_display_name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoreCommitRequest {
    pub commit_b64: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CommitSummary {
    pub id: String,
    pub conversation_id: String,
    pub sender_user_id: String,
    pub commit_b64: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PendingWelcomeSummary {
    pub id: String,
    pub conversation_id: String,
    pub sender_user_id: String,
    pub welcome_b64: String,
    pub commit_b64: String,
}

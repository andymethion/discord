use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MarkReadRequest {
    pub context_kind: String,
    pub context_id: String,
    pub last_read_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadPositionSummary {
    pub context_kind: String,
    pub context_id: String,
    pub last_read_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnreadCountSummary {
    pub context_kind: String,
    pub context_id: String,
    #[serde(default)]
    pub server_id: Option<String>,
    pub unread_count: i64,
}

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchHitSummary {
    pub message_id: String,
    pub channel_id: String,
    pub author_id: String,
    pub body: String,
    pub created_at_ms: i64,
}

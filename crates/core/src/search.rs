use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchHitSummary {
    pub message_id: String,
    pub channel_id: String,
    #[serde(default)]
    pub channel_name: String,
    pub author_id: String,
    #[serde(default)]
    pub author_display_name: String,
    pub body: String,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchBackfillSummary {
    pub indexed: usize,
}

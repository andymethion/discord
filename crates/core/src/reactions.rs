use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AddReactionRequest {
    pub context_kind: String,
    pub context_id: String,
    pub message_id: String,
    pub emoji: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReactionSummary {
    pub user_id: String,
    pub message_id: String,
    pub emoji: String,
}

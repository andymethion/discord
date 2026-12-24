use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JoinVoiceResponse {
    pub livekit_url: String,
    pub token: String,
    pub room_name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoiceParticipantSummary {
    pub user_id: String,
    pub username: String,
    pub display_name: String,
}

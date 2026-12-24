use crate::messages::MessageSummary;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RealtimeEvent {
    #[serde(rename = "type")]
    pub event_type: String,
    pub channel_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<MessageSummary>,
}

impl RealtimeEvent {
    pub fn message_created(message: MessageSummary) -> Self {
        Self {
            event_type: "message.created".to_string(),
            channel_id: message.channel_id.clone(),
            author_id: Some(message.author_id.clone()),
            message: Some(message),
        }
    }

    pub fn message_updated(message: MessageSummary) -> Self {
        Self {
            event_type: "message.updated".to_string(),
            channel_id: message.channel_id.clone(),
            author_id: Some(message.author_id.clone()),
            message: Some(message),
        }
    }

    pub fn message_deleted(message: MessageSummary) -> Self {
        Self {
            event_type: "message.deleted".to_string(),
            channel_id: message.channel_id.clone(),
            author_id: Some(message.author_id.clone()),
            message: Some(message),
        }
    }

    pub fn presence_online(server_id: &str, user_id: &str) -> Self {
        Self {
            event_type: "presence.online".to_string(),
            channel_id: server_id.to_string(),
            author_id: Some(user_id.to_string()),
            message: None,
        }
    }

    pub fn presence_offline(server_id: &str, user_id: &str) -> Self {
        Self {
            event_type: "presence.offline".to_string(),
            channel_id: server_id.to_string(),
            author_id: Some(user_id.to_string()),
            message: None,
        }
    }

    pub fn typing_start(channel_id: &str, author_id: &str) -> Self {
        Self {
            event_type: "typing.start".to_string(),
            channel_id: channel_id.to_string(),
            author_id: Some(author_id.to_string()),
            message: None,
        }
    }
}

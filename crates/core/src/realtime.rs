use crate::conversations::DirectMessageSummary;
use crate::groups::GroupMessageSummary;
use crate::messages::MessageSummary;
use crate::servers::EncryptedChannelMessageSummary;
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direct_message: Option<DirectMessageSummary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_message: Option<GroupMessageSummary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encrypted_channel_message: Option<EncryptedChannelMessageSummary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poll: Option<crate::messages::PollSummary>,
}

impl RealtimeEvent {
    pub fn message_created(message: MessageSummary) -> Self {
        Self {
            event_type: "message.created".to_string(),
            channel_id: message.channel_id.clone(),
            author_id: Some(message.author_id.clone()),
            message: Some(message),
            direct_message: None,
            group_message: None,
            encrypted_channel_message: None,
            status_text: None,
            poll: None,
        }
    }

    pub fn message_updated(message: MessageSummary) -> Self {
        Self {
            event_type: "message.updated".to_string(),
            channel_id: message.channel_id.clone(),
            author_id: Some(message.author_id.clone()),
            message: Some(message),
            direct_message: None,
            group_message: None,
            encrypted_channel_message: None,
            status_text: None,
            poll: None,
        }
    }

    pub fn message_deleted(message: MessageSummary) -> Self {
        Self {
            event_type: "message.deleted".to_string(),
            channel_id: message.channel_id.clone(),
            author_id: Some(message.author_id.clone()),
            message: Some(message),
            direct_message: None,
            group_message: None,
            encrypted_channel_message: None,
            status_text: None,
            poll: None,
        }
    }

    pub fn presence_online(server_id: &str, user_id: &str) -> Self {
        Self {
            event_type: "presence.online".to_string(),
            channel_id: server_id.to_string(),
            author_id: Some(user_id.to_string()),
            message: None,
            direct_message: None,
            group_message: None,
            encrypted_channel_message: None,
            status_text: None,
            poll: None,
        }
    }

    pub fn presence_offline(server_id: &str, user_id: &str) -> Self {
        Self {
            event_type: "presence.offline".to_string(),
            channel_id: server_id.to_string(),
            author_id: Some(user_id.to_string()),
            message: None,
            direct_message: None,
            group_message: None,
            encrypted_channel_message: None,
            status_text: None,
            poll: None,
        }
    }

    pub fn direct_message_created(message: DirectMessageSummary) -> Self {
        Self {
            event_type: "direct_message.created".to_string(),
            channel_id: message.conversation_id.clone(),
            author_id: Some(message.sender_user_id.clone()),
            message: None,
            direct_message: Some(message),
            group_message: None,
            encrypted_channel_message: None,
            status_text: None,
            poll: None,
        }
    }

    pub fn direct_message_updated(message: DirectMessageSummary) -> Self {
        Self {
            event_type: "direct_message.updated".to_string(),
            channel_id: message.conversation_id.clone(),
            author_id: Some(message.sender_user_id.clone()),
            message: None,
            direct_message: Some(message),
            group_message: None,
            encrypted_channel_message: None,
            status_text: None,
            poll: None,
        }
    }

    pub fn direct_message_deleted(message: DirectMessageSummary) -> Self {
        Self {
            event_type: "direct_message.deleted".to_string(),
            channel_id: message.conversation_id.clone(),
            author_id: Some(message.sender_user_id.clone()),
            message: None,
            direct_message: Some(message),
            group_message: None,
            encrypted_channel_message: None,
            status_text: None,
            poll: None,
        }
    }

    pub fn group_message_created(message: GroupMessageSummary) -> Self {
        Self {
            event_type: "group_message.created".to_string(),
            channel_id: message.conversation_id.clone(),
            author_id: Some(message.sender_user_id.clone()),
            message: None,
            direct_message: None,
            group_message: Some(message),
            encrypted_channel_message: None,
            status_text: None,
            poll: None,
        }
    }

    pub fn group_message_updated(message: GroupMessageSummary) -> Self {
        Self {
            event_type: "group_message.updated".to_string(),
            channel_id: message.conversation_id.clone(),
            author_id: Some(message.sender_user_id.clone()),
            message: None,
            direct_message: None,
            group_message: Some(message),
            encrypted_channel_message: None,
            status_text: None,
            poll: None,
        }
    }

    pub fn group_message_deleted(message: GroupMessageSummary) -> Self {
        Self {
            event_type: "group_message.deleted".to_string(),
            channel_id: message.conversation_id.clone(),
            author_id: Some(message.sender_user_id.clone()),
            message: None,
            direct_message: None,
            group_message: Some(message),
            encrypted_channel_message: None,
            status_text: None,
            poll: None,
        }
    }

    pub fn encrypted_channel_message_created(message: EncryptedChannelMessageSummary) -> Self {
        Self {
            event_type: "encrypted_channel_message.created".to_string(),
            channel_id: message.channel_id.clone(),
            author_id: Some(message.sender_user_id.clone()),
            message: None,
            direct_message: None,
            group_message: None,
            encrypted_channel_message: Some(message),
            status_text: None,
            poll: None,
        }
    }

    pub fn encrypted_channel_message_updated(message: EncryptedChannelMessageSummary) -> Self {
        Self {
            event_type: "encrypted_channel_message.updated".to_string(),
            channel_id: message.channel_id.clone(),
            author_id: Some(message.sender_user_id.clone()),
            message: None,
            direct_message: None,
            group_message: None,
            encrypted_channel_message: Some(message),
            status_text: None,
            poll: None,
        }
    }

    pub fn encrypted_channel_message_deleted(message: EncryptedChannelMessageSummary) -> Self {
        Self {
            event_type: "encrypted_channel_message.deleted".to_string(),
            channel_id: message.channel_id.clone(),
            author_id: Some(message.sender_user_id.clone()),
            message: None,
            direct_message: None,
            group_message: None,
            encrypted_channel_message: Some(message),
            status_text: None,
            poll: None,
        }
    }

    /// Synthetic client-side event emitted after each (re)connect so the
    /// UI reloads the current context and picks up missed messages.
    pub fn connection_resynced(channel_id: &str) -> Self {
        Self {
            event_type: "connection.resynced".to_string(),
            channel_id: channel_id.to_string(),
            author_id: None,
            message: None,
            direct_message: None,
            group_message: None,
            encrypted_channel_message: None,
            status_text: None,
            poll: None,
        }
    }

    pub fn channel_pinned(channel_id: &str) -> Self {
        Self {
            event_type: "channel.pinned".to_string(),
            channel_id: channel_id.to_string(),
            author_id: None,
            message: None,
            direct_message: None,
            group_message: None,
            encrypted_channel_message: None,
            status_text: None,
            poll: None,
        }
    }

    pub fn channel_unpinned(channel_id: &str) -> Self {
        Self {
            event_type: "channel.unpinned".to_string(),
            channel_id: channel_id.to_string(),
            author_id: None,
            message: None,
            direct_message: None,
            group_message: None,
            encrypted_channel_message: None,
            status_text: None,
            poll: None,
        }
    }

    pub fn presence_status(server_id: &str, user_id: &str, status_text: &str) -> Self {
        Self {
            event_type: "presence.status".to_string(),
            channel_id: server_id.to_string(),
            author_id: Some(user_id.to_string()),
            message: None,
            direct_message: None,
            group_message: None,
            encrypted_channel_message: None,
            status_text: Some(status_text.to_string()),
            poll: None,
        }
    }

    pub fn voice_joined(channel_id: &str, user_id: &str) -> Self {
        Self {
            event_type: "voice.joined".to_string(),
            channel_id: channel_id.to_string(),
            author_id: Some(user_id.to_string()),
            message: None,
            direct_message: None,
            group_message: None,
            encrypted_channel_message: None,
            status_text: None,
            poll: None,
        }
    }

    pub fn voice_left(channel_id: &str, user_id: &str) -> Self {
        Self {
            event_type: "voice.left".to_string(),
            channel_id: channel_id.to_string(),
            author_id: Some(user_id.to_string()),
            message: None,
            direct_message: None,
            group_message: None,
            encrypted_channel_message: None,
            status_text: None,
            poll: None,
        }
    }

    pub fn poll_deleted(channel_id: &str) -> Self {
        Self {
            event_type: "poll.deleted".to_string(),
            channel_id: channel_id.to_string(),
            author_id: None,
            message: None,
            direct_message: None,
            group_message: None,
            encrypted_channel_message: None,
            status_text: None,
            poll: None,
        }
    }

    pub fn poll_created(poll: crate::messages::PollSummary) -> Self {
        Self {
            event_type: "poll.created".to_string(),
            channel_id: poll.channel_id.clone(),
            author_id: None,
            message: None,
            direct_message: None,
            group_message: None,
            encrypted_channel_message: None,
            status_text: None,
            poll: Some(poll),
        }
    }

    pub fn poll_voted(poll: crate::messages::PollSummary) -> Self {
        Self {
            event_type: "poll.voted".to_string(),
            channel_id: poll.channel_id.clone(),
            author_id: None,
            message: None,
            direct_message: None,
            group_message: None,
            encrypted_channel_message: None,
            status_text: None,
            poll: Some(poll),
        }
    }

    pub fn typing_start(channel_id: &str, author_id: &str) -> Self {
        Self {
            event_type: "typing.start".to_string(),
            channel_id: channel_id.to_string(),
            author_id: Some(author_id.to_string()),
            message: None,
            direct_message: None,
            group_message: None,
            encrypted_channel_message: None,
            status_text: None,
            poll: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::RealtimeEvent;

    #[test]
    fn voice_presence_event_shapes() {
        let joined = RealtimeEvent::voice_joined("chan-1", "user-9");
        assert_eq!(joined.event_type, "voice.joined");
        assert_eq!(joined.channel_id, "chan-1");
        assert_eq!(joined.author_id.as_deref(), Some("user-9"));
        let left = RealtimeEvent::voice_left("chan-1", "user-9");
        assert_eq!(left.event_type, "voice.left");
        assert_eq!(left.channel_id, "chan-1");
        assert_eq!(left.author_id.as_deref(), Some("user-9"));
    }

    #[test]
    fn connection_resynced_event_shape() {
        let event = RealtimeEvent::connection_resynced("chan-1");
        assert_eq!(event.event_type, "connection.resynced");
        assert_eq!(event.channel_id, "chan-1");
        assert!(event.author_id.is_none());
        assert!(event.message.is_none());
        assert!(event.direct_message.is_none());
        assert!(event.group_message.is_none());
        assert!(event.encrypted_channel_message.is_none());
    }
}

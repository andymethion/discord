use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateMessageRequest {
    pub body: String,
    #[serde(default)]
    pub attachment_ids: Vec<String>,
    #[serde(default)]
    pub reply_to_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MessageSummary {
    pub id: String,
    pub channel_id: String,
    pub author_id: String,
    pub body: String,
    pub created_at_ms: i64,
    pub edited_at_ms: Option<i64>,
    #[serde(default)]
    pub attachment_ids: Vec<String>,
    #[serde(default)]
    pub reply_to_id: Option<String>,
    #[serde(default)]
    pub webhook_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreatePollRequest {
    pub question: String,
    pub options: Vec<String>,
    #[serde(default)]
    pub duration_seconds: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VotePollRequest {
    pub option_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PollOptionSummary {
    pub id: String,
    pub label: String,
    pub votes: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PollSummary {
    pub id: String,
    pub channel_id: String,
    pub message_id: String,
    pub question: String,
    #[serde(default)]
    pub created_by: String,
    pub options: Vec<PollOptionSummary>,
    pub total_votes: i64,
    pub user_vote_option_id: Option<String>,
    #[serde(default)]
    pub expires_at_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveMessageRequest {
    pub kind: String,
    pub context_id: String,
    pub message_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedMessageSummary {
    pub kind: String,
    pub context_id: String,
    pub message_id: String,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateWebhookRequest {
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WebhookSummary {
    pub id: String,
    pub channel_id: String,
    pub name: String,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreatedWebhookSummary {
    pub id: String,
    pub channel_id: String,
    pub name: String,
    pub created_at_ms: i64,
    pub token: String,
}

/// Whether a message text contains a mass-mention token (`@everyone` or
/// `@channel`) as a whole word, ignoring surrounding punctuation.
pub fn contains_mass_mention(text: &str) -> bool {
    text.split_whitespace().any(|token| {
        let trimmed = token.trim_matches(|c: char| !c.is_alphanumeric() && c != '@');
        trimmed == "@everyone" || trimmed == "@channel"
    })
}

#[cfg(test)]
mod tests {
    use super::contains_mass_mention;

    #[test]
    fn mass_mention_tokens() {
        assert!(contains_mass_mention("@everyone hello"));
        assert!(contains_mass_mention("hi @channel, please"));
        assert!(contains_mass_mention("(@everyone)"));
        assert!(!contains_mass_mention("@everyone-is-cool"));
        assert!(!contains_mass_mention("@everyone2"));
        assert!(!contains_mass_mention("hello team"));
        assert!(!contains_mass_mention("mail me@everyone.com"));
    }
}

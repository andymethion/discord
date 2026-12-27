/// Desktop notifications are only shown for messages written by other people.
pub fn should_notify(author_id: Option<&str>, current_user_id: &str) -> bool {
    author_id != Some(current_user_id)
}

/// Parses the persisted notifications preference; anything unreadable
/// or absent defaults to enabled.
pub fn parse_notifications_enabled(json: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(json)
        .ok()
        .and_then(|value| value.get("notifications_enabled").and_then(|v| v.as_bool()))
        .unwrap_or(true)
}

pub fn preferences_path() -> std::path::PathBuf {
    match std::env::var_os("HOME") {
        Some(home) => std::path::PathBuf::from(home)
            .join(".config")
            .join("discord-client")
            .join("preferences.json"),
        None => std::env::temp_dir().join("discord-client-preferences.json"),
    }
}

pub fn load_notifications_enabled() -> bool {
    match std::fs::read_to_string(preferences_path()) {
        Ok(contents) => parse_notifications_enabled(&contents),
        Err(_) => true,
    }
}

pub fn save_notifications_enabled(enabled: bool) {
    let path = preferences_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let contents = serde_json::json!({ "notifications_enabled": enabled }).to_string();
    let _ = std::fs::write(path, contents);
}

/// Same as [`should_notify`], additionally gated by the user's
/// notification preference.
pub fn should_notify_with(enabled: bool, author_id: Option<&str>, current_user_id: &str) -> bool {
    enabled && should_notify(author_id, current_user_id)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationsMode {
    All,
    Mentions,
    Off,
}

impl NotificationsMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            NotificationsMode::All => "all",
            NotificationsMode::Mentions => "mentions",
            NotificationsMode::Off => "off",
        }
    }

    pub fn next(&self) -> Self {
        match self {
            NotificationsMode::All => NotificationsMode::Mentions,
            NotificationsMode::Mentions => NotificationsMode::Off,
            NotificationsMode::Off => NotificationsMode::All,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            NotificationsMode::All => "Notifications: All",
            NotificationsMode::Mentions => "Notifications: Mentions only",
            NotificationsMode::Off => "Notifications: Off",
        }
    }
}

/// Parses the persisted notifications mode. The legacy
/// `notifications_enabled` flag still maps: false -> Off, else All.
pub fn parse_notifications_mode(json: &str) -> NotificationsMode {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else {
        return NotificationsMode::All;
    };
    match value.get("notifications_mode").and_then(|v| v.as_str()) {
        Some("mentions") => NotificationsMode::Mentions,
        Some("off") => NotificationsMode::Off,
        Some("all") => NotificationsMode::All,
        _ if value.get("notifications_enabled").and_then(|v| v.as_bool()) == Some(false) => {
            NotificationsMode::Off
        }
        _ => NotificationsMode::All,
    }
}

pub fn load_notifications_mode() -> NotificationsMode {
    match std::fs::read_to_string(preferences_path()) {
        Ok(contents) => parse_notifications_mode(&contents),
        Err(_) => NotificationsMode::All,
    }
}

pub fn save_notifications_mode(mode: NotificationsMode) {
    let path = preferences_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    // Merge with any existing preferences so other keys survive.
    let mut value: serde_json::Value = std::fs::read_to_string(&path)
        .ok()
        .and_then(|contents| serde_json::from_str(&contents).ok())
        .unwrap_or_else(|| serde_json::json!({}));
    if let Some(object) = value.as_object_mut() {
        object.insert(
            "notifications_mode".to_string(),
            serde_json::json!(mode.as_str()),
        );
        object.insert(
            "notifications_enabled".to_string(),
            serde_json::json!(mode != NotificationsMode::Off),
        );
    }
    let _ = std::fs::write(path, value.to_string());
}

/// Whether a message preview mentions the given username as `@username`
/// (followed by a non-username character or the end of the text).
pub fn preview_mentions_user(preview: &str, username: &str) -> bool {
    if username.is_empty() {
        return false;
    }
    let needle = format!("@{username}");
    let mut search_from = 0;
    while let Some(relative) = preview[search_from..].find(&needle) {
        let start = search_from + relative;
        let after = start + needle.len();
        let boundary_ok = preview[after..]
            .chars()
            .next()
            .map(|c| !(c.is_alphanumeric() || c == '_' || c == '.'))
            .unwrap_or(true);
        if boundary_ok {
            return true;
        }
        search_from = start + 1;
    }
    false
}

pub fn should_notify_for_mode(
    mode: NotificationsMode,
    author_id: Option<&str>,
    current_user_id: &str,
    mentions_me: bool,
) -> bool {
    if !should_notify(author_id, current_user_id) {
        return false;
    }
    match mode {
        NotificationsMode::All => true,
        NotificationsMode::Mentions => mentions_me,
        NotificationsMode::Off => false,
    }
}

pub fn notification_text(context_kind: &str, preview: &str) -> (String, String) {
    let title = match context_kind {
        "direct" => "New direct message",
        "group" => "New group message",
        _ => "New channel message",
    };
    let body: String = if preview.chars().count() > 100 {
        let mut truncated: String = preview.chars().take(100).collect();
        truncated.push('…');
        truncated
    } else {
        preview.to_string()
    };
    (title.to_string(), body)
}

/// Shows a desktop notification on a best-effort basis; failures (no D-Bus
/// session, headless machine) are ignored.
pub fn show_notification(context_kind: &str, preview: &str) {
    let (title, body) = notification_text(context_kind, preview);
    let _ = notify_rust::Notification::new()
        .appname("Discord")
        .summary(&title)
        .body(&body)
        .show();
}

#[cfg(test)]
mod tests {
    use super::{
        notification_text, parse_notifications_enabled, parse_notifications_mode,
        preview_mentions_user, should_notify, should_notify_for_mode, should_notify_with,
        NotificationsMode,
    };

    #[test]
    fn own_messages_do_not_notify() {
        assert!(!should_notify(Some("me"), "me"));
        assert!(should_notify(Some("someone-else"), "me"));
        assert!(should_notify(None, "me"));
    }

    #[test]
    fn notifications_preference_parsing() {
        assert!(parse_notifications_enabled(
            r#"{"notifications_enabled":true}"#
        ));
        assert!(!parse_notifications_enabled(
            r#"{"notifications_enabled":false}"#
        ));
        assert!(parse_notifications_enabled("{}"));
        assert!(parse_notifications_enabled("not json"));
        assert!(parse_notifications_enabled(r#"{"other":1}"#));
    }

    #[test]
    fn enabled_preference_gates_notifications() {
        assert!(should_notify_with(true, Some("other"), "me"));
        assert!(!should_notify_with(false, Some("other"), "me"));
        assert!(!should_notify_with(true, Some("me"), "me"));
        assert!(!should_notify_with(false, Some("me"), "me"));
    }

    #[test]
    fn notifications_mode_parsing() {
        assert_eq!(
            parse_notifications_mode(r#"{"notifications_mode":"mentions"}"#),
            NotificationsMode::Mentions
        );
        assert_eq!(
            parse_notifications_mode(r#"{"notifications_mode":"off"}"#),
            NotificationsMode::Off
        );
        assert_eq!(
            parse_notifications_mode(r#"{"notifications_mode":"all"}"#),
            NotificationsMode::All
        );
        assert_eq!(
            parse_notifications_mode(r#"{"notifications_mode":"bogus"}"#),
            NotificationsMode::All
        );
        assert_eq!(
            parse_notifications_mode(r#"{"notifications_enabled":false}"#),
            NotificationsMode::Off
        );
        assert_eq!(
            parse_notifications_mode(r#"{"notifications_enabled":true}"#),
            NotificationsMode::All
        );
        assert_eq!(parse_notifications_mode("{}"), NotificationsMode::All);
        assert_eq!(parse_notifications_mode("not json"), NotificationsMode::All);
    }

    #[test]
    fn mode_gates_notifications() {
        assert!(should_notify_for_mode(
            NotificationsMode::All,
            Some("other"),
            "me",
            false
        ));
        assert!(!should_notify_for_mode(
            NotificationsMode::All,
            Some("me"),
            "me",
            true
        ));
        assert!(should_notify_for_mode(
            NotificationsMode::Mentions,
            Some("other"),
            "me",
            true
        ));
        assert!(!should_notify_for_mode(
            NotificationsMode::Mentions,
            Some("other"),
            "me",
            false
        ));
        assert!(!should_notify_for_mode(
            NotificationsMode::Mentions,
            Some("me"),
            "me",
            true
        ));
        assert!(!should_notify_for_mode(
            NotificationsMode::Off,
            Some("other"),
            "me",
            true
        ));
    }

    #[test]
    fn preview_mention_rules() {
        assert!(preview_mentions_user("@bob hi", "bob"));
        assert!(preview_mentions_user("hi @bob,", "bob"));
        assert!(preview_mentions_user("hi @bob", "bob"));
        assert!(!preview_mentions_user("@bobby hi", "bob"));
        assert!(!preview_mentions_user("@bob2 hi", "bob"));
        assert!(!preview_mentions_user("bob@ hi", "bob"));
        assert!(!preview_mentions_user("hello", "bob"));
        assert!(!preview_mentions_user("@bob", ""));
    }

    #[test]
    fn notification_text_uses_context_and_preview() {
        let (title, body) = notification_text("direct", "hello there");
        assert_eq!(title, "New direct message");
        assert_eq!(body, "hello there");

        let (title, body) = notification_text("channel", "hi team");
        assert_eq!(title, "New channel message");
        assert_eq!(body, "hi team");

        let (title, _) = notification_text("group", "hi");
        assert_eq!(title, "New group message");
    }

    #[test]
    fn long_previews_are_truncated() {
        let long = "x".repeat(200);
        let (_, body) = notification_text("channel", &long);
        assert!(body.chars().count() <= 101);
        assert!(body.ends_with('…'));
    }
}

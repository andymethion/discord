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
        notification_text, parse_notifications_enabled, should_notify, should_notify_with,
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

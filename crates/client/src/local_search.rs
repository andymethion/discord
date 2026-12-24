/// Case-insensitive substring search over locally decrypted messages.
/// Returns the ids of messages whose text contains the query.
pub fn search_texts(entries: &[(String, String)], query: &str) -> Vec<String> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }
    entries
        .iter()
        .filter(|(_, text)| text.to_lowercase().contains(&needle))
        .map(|(id, _)| id.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::search_texts;

    fn entries() -> Vec<(String, String)> {
        vec![
            ("1".to_string(), "Deploy the Rust binary".to_string()),
            ("2".to_string(), "lunch at noon?".to_string()),
            ("3".to_string(), "another RUST releaSE".to_string()),
        ]
    }

    #[test]
    fn matches_case_insensitively() {
        assert_eq!(search_texts(&entries(), "rust"), vec!["1", "3"]);
        assert_eq!(search_texts(&entries(), "RUST BINARY"), vec!["1"]);
    }

    #[test]
    fn empty_query_matches_nothing() {
        assert!(search_texts(&entries(), "").is_empty());
        assert!(search_texts(&entries(), "   ").is_empty());
    }

    #[test]
    fn no_match_returns_empty() {
        assert!(search_texts(&entries(), "python").is_empty());
    }
}

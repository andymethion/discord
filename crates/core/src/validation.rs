use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
#[error("invalid {field}: {message}")]
pub struct ValidationError {
    pub field: &'static str,
    pub message: String,
}

fn invalid(field: &'static str, message: &str) -> ValidationError {
    ValidationError {
        field,
        message: message.to_string(),
    }
}

pub fn normalize_email(email: &str) -> Result<String, ValidationError> {
    let normalized = email.trim().to_lowercase();
    let valid = normalized.len() <= 254
        && !normalized.chars().any(char::is_whitespace)
        && normalized.matches('@').count() == 1
        && normalized.split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty()
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
        });
    if !valid {
        return Err(invalid("email", "must be a valid email address"));
    }
    Ok(normalized)
}

pub fn normalize_username(username: &str) -> Result<String, ValidationError> {
    let normalized = username.trim().to_lowercase();
    let valid = (3..=32).contains(&normalized.len())
        && normalized
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphanumeric())
        && normalized
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.'));
    if !valid {
        return Err(invalid(
            "username",
            "must be 3-32 characters using letters, digits, '_' or '.'",
        ));
    }
    Ok(normalized)
}

pub fn validate_password(password: &str) -> Result<(), ValidationError> {
    if password.chars().count() < 8 {
        return Err(invalid("password", "must be at least 8 characters"));
    }
    Ok(())
}

pub fn validate_profile(
    email: &str,
    username: &str,
    display_name: Option<&str>,
) -> Result<(String, String, String), ValidationError> {
    let email = normalize_email(email)?;
    let username = normalize_username(username)?;
    let display_name = match display_name.map(str::trim).filter(|name| !name.is_empty()) {
        Some(name) => {
            if name.chars().count() > 64 {
                return Err(invalid("display_name", "must be at most 64 characters"));
            }
            name.to_string()
        }
        None => username.clone(),
    };
    Ok((email, username, display_name))
}

#[cfg(test)]
mod tests {
    use super::{normalize_email, normalize_username};

    #[test]
    fn email_is_normalized() {
        assert_eq!(
            normalize_email(" Alice@Example.com ").unwrap(),
            "alice@example.com"
        );
    }

    #[test]
    fn username_is_normalized() {
        assert_eq!(normalize_username(" Alice_1 ").unwrap(), "alice_1");
    }
}

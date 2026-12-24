pub fn validate_sign_in(email: &str, password: &str) -> Result<(), String> {
    discord_core::validation::normalize_email(email).map_err(|error| error.message)?;
    if password.is_empty() {
        return Err("password is required".to_string());
    }
    Ok(())
}

pub fn validate_sign_up(
    email: &str,
    username: &str,
    password: &str,
    confirm_password: &str,
) -> Result<(), String> {
    discord_core::validation::validate_profile(email, username, None)
        .map_err(|error| error.message)?;
    discord_core::validation::validate_password(password).map_err(|error| error.message)?;
    if password != confirm_password {
        return Err("passwords do not match".to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{validate_sign_in, validate_sign_up};

    #[test]
    fn sign_in_requires_email_and_password() {
        assert!(validate_sign_in("", "password123").is_err());
        assert!(validate_sign_in("alice@example.com", "").is_err());
        assert!(validate_sign_in("alice@example.com", "password123").is_ok());
    }

    #[test]
    fn sign_up_requires_matching_passwords() {
        assert!(
            validate_sign_up("alice@example.com", "alice", "password123", "password124").is_err()
        );
        assert!(
            validate_sign_up("alice@example.com", "alice", "password123", "password123").is_ok()
        );
    }

    #[test]
    fn sign_up_rejects_short_password_and_bad_username() {
        assert!(validate_sign_up("alice@example.com", "alice", "short", "short").is_err());
        assert!(
            validate_sign_up("alice@example.com", "al ice", "password123", "password123").is_err()
        );
    }
}

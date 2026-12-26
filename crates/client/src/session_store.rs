use discord_core::auth::UserSummary;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoredSession {
    pub access_token: String,
    pub refresh_token: String,
    #[serde(default)]
    pub expires_at_ms: Option<i64>,
    #[serde(default)]
    pub device_id: Option<String>,
    pub user: UserSummary,
}

pub trait SessionStore: Send + Sync {
    fn load(&self) -> Result<Option<StoredSession>, String>;
    fn save(&self, session: &StoredSession) -> Result<(), String>;
    fn clear(&self) -> Result<(), String>;
}

#[derive(Default)]
pub struct MemorySessionStore {
    inner: Mutex<Option<StoredSession>>,
}

impl SessionStore for MemorySessionStore {
    fn load(&self) -> Result<Option<StoredSession>, String> {
        Ok(self
            .inner
            .lock()
            .map_err(|_| "session store lock poisoned".to_string())?
            .clone())
    }

    fn save(&self, session: &StoredSession) -> Result<(), String> {
        *self
            .inner
            .lock()
            .map_err(|_| "session store lock poisoned".to_string())? = Some(session.clone());
        Ok(())
    }

    fn clear(&self) -> Result<(), String> {
        *self
            .inner
            .lock()
            .map_err(|_| "session store lock poisoned".to_string())? = None;
        Ok(())
    }
}

pub struct KeyringSessionStore;

impl KeyringSessionStore {
    fn entry() -> Result<keyring::Entry, String> {
        keyring::Entry::new("discord-client", "session").map_err(|error| error.to_string())
    }
}

impl SessionStore for KeyringSessionStore {
    fn load(&self) -> Result<Option<StoredSession>, String> {
        match Self::entry()?.get_password() {
            Ok(json) => serde_json::from_str(&json)
                .map(Some)
                .map_err(|error| format!("stored session is invalid: {error}")),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    }

    fn save(&self, session: &StoredSession) -> Result<(), String> {
        let json = serde_json::to_string(session).map_err(|error| error.to_string())?;
        Self::entry()?
            .set_password(&json)
            .map_err(|error| error.to_string())
    }

    fn clear(&self) -> Result<(), String> {
        match Self::entry()?.delete_credential() {
            Ok(()) => Ok(()),
            Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(error.to_string()),
        }
    }
}

pub fn default_store() -> Box<dyn SessionStore> {
    Box::new(KeyringSessionStore)
}

#[cfg(test)]
mod tests {
    use super::{MemorySessionStore, SessionStore, StoredSession};
    use discord_core::auth::UserSummary;

    fn sample() -> StoredSession {
        StoredSession {
            access_token: "access".to_string(),
            refresh_token: "refresh".to_string(),
            expires_at_ms: None,
            device_id: None,
            user: UserSummary {
                id: "1".to_string(),
                email: "alice@example.com".to_string(),
                username: "alice".to_string(),
                display_name: "Alice".to_string(),
                avatar_file_id: None,
            },
        }
    }

    #[test]
    fn memory_store_round_trips_and_clears() {
        let store = MemorySessionStore::default();
        assert!(store.load().unwrap().is_none());

        store.save(&sample()).unwrap();
        assert_eq!(store.load().unwrap(), Some(sample()));

        store.clear().unwrap();
        assert!(store.load().unwrap().is_none());
    }
}

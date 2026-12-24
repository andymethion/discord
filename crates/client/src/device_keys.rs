use base64::{engine::general_purpose::STANDARD, Engine};
use ed25519_dalek::SigningKey;
use x25519_dalek::{PublicKey as X25519PublicKey, StaticSecret};

const KEYRING_SERVICE: &str = "discord-client";
const SIGNING_SECRET_ACCOUNT: &str = "device-signing-secret";
const ENCRYPTION_SECRET_ACCOUNT: &str = "device-encryption-secret";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceKeyPair {
    signing_secret: String,
    encryption_secret: String,
    signing_public_key: String,
    encryption_public_key: String,
}

impl DeviceKeyPair {
    pub fn signing_secret(&self) -> &str {
        &self.signing_secret
    }

    pub fn encryption_secret(&self) -> &str {
        &self.encryption_secret
    }

    pub fn signing_public_key(&self) -> &str {
        &self.signing_public_key
    }

    pub fn encryption_public_key(&self) -> &str {
        &self.encryption_public_key
    }

    pub fn from_secrets_b64(signing_secret: &str, encryption_secret: &str) -> Result<Self, String> {
        let signing_bytes = decode_32(signing_secret)?;
        let encryption_bytes = decode_32(encryption_secret)?;
        Ok(Self::from_secret_bytes(signing_bytes, encryption_bytes))
    }

    fn from_secret_bytes(signing_secret: [u8; 32], encryption_secret: [u8; 32]) -> Self {
        let signing_key = SigningKey::from_bytes(&signing_secret);
        let encryption_key = StaticSecret::from(encryption_secret);
        Self {
            signing_secret: STANDARD.encode(signing_secret),
            encryption_secret: STANDARD.encode(encryption_secret),
            signing_public_key: STANDARD.encode(signing_key.verifying_key().to_bytes()),
            encryption_public_key: STANDARD
                .encode(X25519PublicKey::from(&encryption_key).to_bytes()),
        }
    }

    pub fn save_to_keyring(&self) -> Result<(), String> {
        entry(SIGNING_SECRET_ACCOUNT)?
            .set_password(&self.signing_secret)
            .map_err(|error| error.to_string())?;
        entry(ENCRYPTION_SECRET_ACCOUNT)?
            .set_password(&self.encryption_secret)
            .map_err(|error| error.to_string())
    }

    pub fn load_from_keyring() -> Result<Option<Self>, String> {
        let signing = match entry(SIGNING_SECRET_ACCOUNT)?.get_password() {
            Ok(value) => value,
            Err(keyring::Error::NoEntry) => return Ok(None),
            Err(error) => return Err(error.to_string()),
        };
        let encryption = match entry(ENCRYPTION_SECRET_ACCOUNT)?.get_password() {
            Ok(value) => value,
            Err(keyring::Error::NoEntry) => {
                return Err("stored device keys are incomplete".to_string());
            }
            Err(error) => return Err(error.to_string()),
        };
        Self::from_secrets_b64(&signing, &encryption).map(Some)
    }

    pub fn delete_from_keyring(&self) -> Result<(), String> {
        for account in [SIGNING_SECRET_ACCOUNT, ENCRYPTION_SECRET_ACCOUNT] {
            match entry(account)?.delete_credential() {
                Ok(()) => {}
                Err(keyring::Error::NoEntry) => {}
                Err(error) => return Err(error.to_string()),
            }
        }
        Ok(())
    }
}

pub fn generate_device_keys() -> DeviceKeyPair {
    let mut csprng = getrandom::rand_core::UnwrapErr(getrandom::SysRng);
    let signing_key = SigningKey::generate(&mut csprng);
    let encryption_key = StaticSecret::random_from_rng(&mut csprng);
    DeviceKeyPair::from_secret_bytes(signing_key.to_bytes(), encryption_key.to_bytes())
}

fn entry(account: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(KEYRING_SERVICE, account).map_err(|error| error.to_string())
}

fn decode_32(value: &str) -> Result<[u8; 32], String> {
    let bytes = STANDARD
        .decode(value)
        .map_err(|error| format!("invalid stored device key: {error}"))?;
    bytes
        .as_slice()
        .try_into()
        .map_err(|_| "stored device key has the wrong length".to_string())
}

#[cfg(test)]
mod tests {
    use base64::{engine::general_purpose::STANDARD, Engine};

    use super::{generate_device_keys, DeviceKeyPair};

    #[test]
    fn generated_keys_have_full_length_public_parts() {
        let keys = generate_device_keys();

        assert_eq!(
            STANDARD.decode(keys.signing_public_key()).unwrap().len(),
            32
        );
        assert_eq!(
            STANDARD.decode(keys.encryption_public_key()).unwrap().len(),
            32
        );
        assert_eq!(STANDARD.decode(keys.signing_secret()).unwrap().len(), 32);
        assert_eq!(STANDARD.decode(keys.encryption_secret()).unwrap().len(), 32);
    }

    #[test]
    fn rebuilt_keys_derive_the_same_public_parts() {
        let keys = generate_device_keys();
        let rebuilt =
            DeviceKeyPair::from_secrets_b64(keys.signing_secret(), keys.encryption_secret())
                .unwrap();

        assert_eq!(rebuilt.signing_public_key(), keys.signing_public_key());
        assert_eq!(
            rebuilt.encryption_public_key(),
            keys.encryption_public_key()
        );
    }
}

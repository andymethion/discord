use crate::device_keys::DeviceKeyPair;
use base64::{engine::general_purpose::STANDARD, Engine};
use bip39::Mnemonic;
use chacha20poly1305::{aead::Aead, Key, KeyInit, XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Serialize, Deserialize)]
struct VaultPayload {
    signing_secret: String,
    encryption_secret: String,
}

pub fn generate_recovery_phrase() -> String {
    let mut entropy = [0u8; 32];
    getrandom::fill(&mut entropy).expect("fill recovery phrase entropy");
    Mnemonic::from_entropy(&entropy)
        .expect("build recovery phrase")
        .to_string()
}

pub fn encrypt_vault(phrase: &str, keys: &DeviceKeyPair) -> Result<String, String> {
    let key = vault_key(phrase)?;
    let payload = VaultPayload {
        signing_secret: keys.signing_secret().to_string(),
        encryption_secret: keys.encryption_secret().to_string(),
    };
    let plaintext = serde_json::to_vec(&payload).map_err(|error| error.to_string())?;

    let mut nonce = [0u8; 24];
    getrandom::fill(&mut nonce).map_err(|error| error.to_string())?;
    let key_array = Key::try_from(&key[..]).expect("vault key is 32 bytes");
    let nonce_array = XNonce::try_from(&nonce[..]).expect("vault nonce is 24 bytes");
    let ciphertext = XChaCha20Poly1305::new(&key_array)
        .encrypt(&nonce_array, plaintext.as_ref())
        .map_err(|error| format!("vault encryption failed: {error}"))?;

    let mut stored = nonce.to_vec();
    stored.extend_from_slice(&ciphertext);
    Ok(STANDARD.encode(stored))
}

pub fn decrypt_vault(phrase: &str, ciphertext_b64: &str) -> Result<DeviceKeyPair, String> {
    let key = vault_key(phrase)?;
    let stored = STANDARD
        .decode(ciphertext_b64)
        .map_err(|error| format!("invalid vault data: {error}"))?;
    if stored.len() <= 24 {
        return Err("vault data is too short".to_string());
    }
    let (nonce, ciphertext) = stored.split_at(24);
    let key_array = Key::try_from(&key[..]).expect("vault key is 32 bytes");
    let nonce_array = XNonce::try_from(nonce).map_err(|_| "invalid vault nonce".to_string())?;
    let plaintext = XChaCha20Poly1305::new(&key_array)
        .decrypt(&nonce_array, ciphertext)
        .map_err(|error| format!("vault decryption failed: {error}"))?;
    let payload: VaultPayload = serde_json::from_slice(&plaintext)
        .map_err(|error| format!("invalid vault payload: {error}"))?;
    DeviceKeyPair::from_secrets_b64(&payload.signing_secret, &payload.encryption_secret)
}

fn vault_key(phrase: &str) -> Result<[u8; 32], String> {
    let mnemonic = Mnemonic::parse(phrase.trim())
        .map_err(|error| format!("invalid recovery phrase: {error}"))?;
    let seed = mnemonic.to_seed("");
    let mut hasher = Sha256::new();
    hasher.update(b"discord-recovery-vault-v1");
    hasher.update(seed);
    Ok(hasher.finalize().into())
}

#[cfg(test)]
mod tests {
    use super::{decrypt_vault, encrypt_vault, generate_recovery_phrase};
    use crate::device_keys::generate_device_keys;

    #[test]
    fn vault_round_trips_device_keys_with_the_same_phrase() {
        let phrase = generate_recovery_phrase();
        let keys = generate_device_keys();

        let ciphertext = encrypt_vault(&phrase, &keys).unwrap();
        let restored = decrypt_vault(&phrase, &ciphertext).unwrap();

        assert_eq!(restored.signing_public_key(), keys.signing_public_key());
        assert_eq!(
            restored.encryption_public_key(),
            keys.encryption_public_key()
        );
    }

    #[test]
    fn wrong_phrase_cannot_decrypt_the_vault() {
        let phrase = generate_recovery_phrase();
        let other_phrase = generate_recovery_phrase();
        let keys = generate_device_keys();
        let ciphertext = encrypt_vault(&phrase, &keys).unwrap();

        assert!(decrypt_vault(&other_phrase, &ciphertext).is_err());
    }

    #[test]
    fn invalid_phrase_is_rejected() {
        let keys = generate_device_keys();

        assert!(encrypt_vault("not a valid phrase", &keys).is_err());
        assert!(decrypt_vault("not a valid phrase", "AAAA").is_err());
    }
}

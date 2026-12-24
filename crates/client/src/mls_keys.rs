use crate::device_keys::DeviceKeyPair;
use base64::{engine::general_purpose::STANDARD, Engine};
use ed25519_dalek::SigningKey;
use openmls::prelude::tls_codec::Serialize as _;
use openmls::prelude::{tls_codec::*, *};
use openmls_basic_credential::SignatureKeyPair;
use openmls_rust_crypto::RustCrypto;
use openmls_sqlite_storage::{Codec, Connection, SqliteStorageProvider};
use serde::{de::DeserializeOwned, Serialize};
use std::path::{Path, PathBuf};

pub const CIPHERSUITE: Ciphersuite = Ciphersuite::MLS_128_DHKEMX25519_AES128GCM_SHA256_Ed25519;

#[derive(Default)]
pub struct JsonCodec;

impl Codec for JsonCodec {
    type Error = serde_json::Error;

    fn to_vec<T: Serialize>(value: &T) -> Result<Vec<u8>, Self::Error> {
        serde_json::to_vec(value)
    }

    fn from_slice<T: DeserializeOwned>(slice: &[u8]) -> Result<T, Self::Error> {
        serde_json::from_slice(slice)
    }
}

pub struct MlsProvider {
    crypto: RustCrypto,
    storage: SqliteStorageProvider<JsonCodec, Connection>,
}

impl OpenMlsProvider for MlsProvider {
    type CryptoProvider = RustCrypto;
    type RandProvider = RustCrypto;
    type StorageProvider = SqliteStorageProvider<JsonCodec, Connection>;

    fn crypto(&self) -> &Self::CryptoProvider {
        &self.crypto
    }

    fn rand(&self) -> &Self::RandProvider {
        &self.crypto
    }

    fn storage(&self) -> &Self::StorageProvider {
        &self.storage
    }
}

impl MlsProvider {
    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let connection =
            Connection::open(path).map_err(|error| format!("open MLS storage: {error}"))?;
        let mut storage = SqliteStorageProvider::new(connection);
        storage
            .run_migrations()
            .map_err(|error| format!("run MLS storage migrations: {error}"))?;
        Ok(Self {
            crypto: RustCrypto::default(),
            storage,
        })
    }
}

pub fn default_provider_path() -> PathBuf {
    dirs::data_dir()
        .expect("user data directory")
        .join("discord")
        .join("mls.sqlite3")
}

pub fn credential_and_signer(
    provider: &MlsProvider,
    user_id: &str,
    device_keys: &DeviceKeyPair,
) -> Result<(CredentialWithKey, SignatureKeyPair), String> {
    let secret_bytes = STANDARD
        .decode(device_keys.signing_secret())
        .map_err(|error| format!("invalid device signing key: {error}"))?;
    let signing_key = SigningKey::from_bytes(
        secret_bytes
            .as_slice()
            .try_into()
            .map_err(|_| "device signing key has the wrong length".to_string())?,
    );
    let signature_keys = SignatureKeyPair::from_raw(
        SignatureScheme::ED25519,
        secret_bytes,
        signing_key.verifying_key().to_bytes().to_vec(),
    );
    signature_keys
        .store(provider.storage())
        .map_err(|error| format!("store MLS signature key: {error}"))?;

    let credential = CredentialWithKey {
        credential: BasicCredential::new(user_id.as_bytes().to_vec()).into(),
        signature_key: signature_keys.to_public_vec().into(),
    };
    Ok((credential, signature_keys))
}

/// Generates a KeyPackage with a fresh MLS signing key for this device. A
/// second device of the same user must not reuse the first device's MLS
/// signing key: MLS rejects duplicate signature keys within one group.
pub fn generate_key_package_with_fresh_signer(
    provider: &MlsProvider,
    user_id: &str,
) -> Result<(Vec<u8>, Vec<u8>, SignatureKeyPair), String> {
    let signature_keys = SignatureKeyPair::new(CIPHERSUITE.signature_algorithm())
        .map_err(|error| format!("generate MLS signature key: {error}"))?;
    signature_keys
        .store(provider.storage())
        .map_err(|error| format!("store MLS signature key: {error}"))?;

    let credential = CredentialWithKey {
        credential: BasicCredential::new(user_id.as_bytes().to_vec()).into(),
        signature_key: signature_keys.to_public_vec().into(),
    };
    let bundle = KeyPackage::builder()
        .build(CIPHERSUITE, provider, &signature_keys, credential)
        .map_err(|error| format!("build key package: {error}"))?;
    let key_package = bundle
        .key_package()
        .tls_serialize_detached()
        .map_err(|error| format!("serialize key package: {error}"))?;
    let hash_ref = bundle
        .key_package()
        .hash_ref(provider.crypto())
        .map_err(|error| format!("hash key package: {error}"))?
        .tls_serialize_detached()
        .map_err(|error| format!("serialize key package hash: {error}"))?;
    Ok((key_package, hash_ref, signature_keys))
}

pub fn generate_key_package(
    provider: &MlsProvider,
    user_id: &str,
    device_keys: &DeviceKeyPair,
) -> Result<(Vec<u8>, Vec<u8>), String> {
    let (credential, signature_keys) = credential_and_signer(provider, user_id, device_keys)?;
    let bundle = KeyPackage::builder()
        .build(CIPHERSUITE, provider, &signature_keys, credential)
        .map_err(|error| format!("build key package: {error}"))?;
    let key_package = bundle
        .key_package()
        .tls_serialize_detached()
        .map_err(|error| format!("serialize key package: {error}"))?;
    let hash_ref = bundle
        .key_package()
        .hash_ref(provider.crypto())
        .map_err(|error| format!("hash key package: {error}"))?
        .tls_serialize_detached()
        .map_err(|error| format!("serialize key package hash: {error}"))?;
    Ok((key_package, hash_ref))
}

#[cfg(test)]
mod tests {
    use super::{generate_key_package, MlsProvider};
    use crate::device_keys::generate_device_keys;
    use std::path::PathBuf;

    fn temp_db_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("discord-mls-test-{name}-{}.db", std::process::id()))
    }

    #[test]
    fn generated_key_package_persists_across_provider_reopen() {
        let path = temp_db_path("roundtrip");
        let _ = std::fs::remove_file(&path);
        let keys = generate_device_keys();

        let (key_package, hash_ref) = {
            let provider = MlsProvider::open(&path).unwrap();
            generate_key_package(&provider, "user-1", &keys).unwrap()
        };

        assert!(!key_package.is_empty());
        assert_eq!(hash_ref.len(), 33);

        let provider = MlsProvider::open(&path).unwrap();
        let (second_package, second_hash_ref) =
            generate_key_package(&provider, "user-1", &keys).unwrap();
        assert!(!second_package.is_empty());
        assert_ne!(second_hash_ref, hash_ref);

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn default_provider_path_is_inside_the_app_data_directory() {
        let path = super::default_provider_path();

        assert!(path.ends_with("discord/mls.sqlite3"));
    }
}

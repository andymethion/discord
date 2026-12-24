use crate::mls_keys::{MlsProvider, CIPHERSUITE};
use openmls::prelude::{tls_codec::*, *};
use openmls_basic_credential::SignatureKeyPair;

fn group_id_hex(group: &MlsGroup) -> String {
    group
        .group_id()
        .as_slice()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Creates a two-member group with the peer identified by their KeyPackage,
/// merges the pending commit locally, and returns the MLS group id plus the
/// serialized Welcome and commit to deliver to the peer through the server.
pub fn establish_direct(
    provider: &MlsProvider,
    credential: &CredentialWithKey,
    signer: &SignatureKeyPair,
    mut peer_key_package_bytes: &[u8],
) -> Result<(String, Vec<u8>, Vec<u8>), String> {
    let peer_key_package_in = KeyPackageIn::tls_deserialize(&mut peer_key_package_bytes)
        .map_err(|error| format!("invalid peer key package: {error}"))?;
    let peer_key_package = peer_key_package_in
        .validate(provider.crypto(), ProtocolVersion::Mls10)
        .map_err(|error| format!("invalid peer key package: {error}"))?;

    let create_config = MlsGroupCreateConfig::builder()
        .ciphersuite(CIPHERSUITE)
        .use_ratchet_tree_extension(true)
        .build();
    let mut group = MlsGroup::new(provider, signer, &create_config, credential.clone())
        .map_err(|error| format!("create MLS group: {error}"))?;

    let (commit_out, welcome_out, _group_info) = group
        .add_members(provider, signer, core::slice::from_ref(&peer_key_package))
        .map_err(|error| format!("add peer to MLS group: {error}"))?;
    group
        .merge_pending_commit(provider)
        .map_err(|error| format!("merge pending commit: {error}"))?;

    let welcome_bytes = welcome_out
        .to_bytes()
        .map_err(|error| format!("serialize welcome: {error}"))?;
    let commit_bytes = commit_out
        .to_bytes()
        .map_err(|error| format!("serialize commit: {error}"))?;

    Ok((group_id_hex(&group), welcome_bytes, commit_bytes))
}

/// Joins a group from a Welcome delivered through the server and returns the
/// MLS group id, which must match the creator's.
pub fn join_direct(provider: &MlsProvider, welcome_bytes: &[u8]) -> Result<String, String> {
    let mls_message = MlsMessageIn::tls_deserialize_exact(welcome_bytes)
        .map_err(|error| format!("invalid welcome message: {error}"))?;
    let welcome = match mls_message.extract() {
        MlsMessageBodyIn::Welcome(welcome) => welcome,
        _ => return Err("expected a welcome message".to_string()),
    };

    let join_config = MlsGroupJoinConfig::builder()
        .use_ratchet_tree_extension(true)
        .build();
    let group = StagedWelcome::new_from_welcome(provider, &join_config, welcome, None)
        .map_err(|error| format!("stage welcome: {error}"))?
        .into_group(provider)
        .map_err(|error| format!("join MLS group: {error}"))?;

    Ok(group_id_hex(&group))
}

fn load_group(provider: &MlsProvider, group_id_hex: &str) -> Result<MlsGroup, String> {
    let group_id_bytes = (0..group_id_hex.len())
        .step_by(2)
        .map(|index| {
            u8::from_str_radix(&group_id_hex[index..index + 2], 16)
                .map_err(|_| "invalid group id".to_string())
        })
        .collect::<Result<Vec<u8>, String>>()?;
    let group_id = GroupId::from_slice(&group_id_bytes);
    MlsGroup::load(provider.storage(), &group_id)
        .map_err(|error| format!("load MLS group: {error}"))?
        .ok_or_else(|| "MLS group not found in local storage".to_string())
}

pub fn encrypt_direct(
    provider: &MlsProvider,
    group_id_hex: &str,
    signer: &SignatureKeyPair,
    plaintext: &[u8],
) -> Result<Vec<u8>, String> {
    let mut group = load_group(provider, group_id_hex)?;
    let encrypted = group
        .create_message(provider, signer, plaintext)
        .map_err(|error| format!("encrypt message: {error}"))?
        .to_bytes()
        .map_err(|error| format!("serialize encrypted message: {error}"))?;
    Ok(encrypted)
}

pub fn decrypt_direct(
    provider: &MlsProvider,
    group_id_hex: &str,
    ciphertext: &[u8],
) -> Result<Vec<u8>, String> {
    let mut group = load_group(provider, group_id_hex)?;
    let mls_message = MlsMessageIn::tls_deserialize_exact(ciphertext)
        .map_err(|error| format!("invalid encrypted message: {error}"))?;
    let protocol_message = mls_message
        .try_into_protocol_message()
        .map_err(|error| format!("invalid encrypted message: {error}"))?;
    let processed = group
        .process_message(provider, protocol_message)
        .map_err(|error| format!("decrypt message: {error}"))?;

    match processed.into_content() {
        ProcessedMessageContent::ApplicationMessage(message) => Ok(message.into_bytes()),
        _ => Err("expected an application message".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::{decrypt_direct, encrypt_direct, establish_direct, join_direct};
    use crate::device_keys::generate_device_keys;
    use crate::mls_keys::{credential_and_signer, generate_key_package, MlsProvider};
    use std::path::PathBuf;

    fn temp_db_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "discord-mls-session-{name}-{}.db",
            std::process::id()
        ))
    }

    #[test]
    fn creator_and_joiner_end_up_in_the_same_group() {
        let alice_path = temp_db_path("alice");
        let bob_path = temp_db_path("bob");
        let _ = std::fs::remove_file(&alice_path);
        let _ = std::fs::remove_file(&bob_path);

        let alice_provider = MlsProvider::open(&alice_path).unwrap();
        let bob_provider = MlsProvider::open(&bob_path).unwrap();
        let alice_keys = generate_device_keys();
        let bob_keys = generate_device_keys();

        let (bob_key_package, _) =
            generate_key_package(&bob_provider, "user-bob", &bob_keys).unwrap();

        let (alice_credential, alice_signer) =
            credential_and_signer(&alice_provider, "user-alice", &alice_keys).unwrap();
        let (group_id, welcome_bytes, _commit_bytes) = establish_direct(
            &alice_provider,
            &alice_credential,
            &alice_signer,
            &bob_key_package,
        )
        .unwrap();

        let bob_group_id = join_direct(&bob_provider, &welcome_bytes).unwrap();
        assert_eq!(bob_group_id, group_id);

        let _ = std::fs::remove_file(&alice_path);
        let _ = std::fs::remove_file(&bob_path);
    }

    #[test]
    fn parties_exchange_encrypted_messages_both_ways() {
        let alice_path = temp_db_path("alice-msg");
        let bob_path = temp_db_path("bob-msg");
        let _ = std::fs::remove_file(&alice_path);
        let _ = std::fs::remove_file(&bob_path);

        let alice_provider = MlsProvider::open(&alice_path).unwrap();
        let bob_provider = MlsProvider::open(&bob_path).unwrap();
        let alice_keys = generate_device_keys();
        let bob_keys = generate_device_keys();

        let (bob_key_package, _) =
            generate_key_package(&bob_provider, "user-bob", &bob_keys).unwrap();
        let (alice_credential, alice_signer) =
            credential_and_signer(&alice_provider, "user-alice", &alice_keys).unwrap();
        let (group_id, welcome_bytes, _commit) =
            establish_direct(&alice_provider, &alice_credential, &alice_signer, &bob_key_package)
                .unwrap();
        join_direct(&bob_provider, &welcome_bytes).unwrap();

        let ciphertext =
            encrypt_direct(&alice_provider, &group_id, &alice_signer, b"hello bob").unwrap();
        assert_ne!(ciphertext, b"hello bob".to_vec());
        let decrypted = decrypt_direct(&bob_provider, &group_id, &ciphertext).unwrap();
        assert_eq!(decrypted, b"hello bob");

        let (bob_credential, bob_signer) =
            credential_and_signer(&bob_provider, "user-bob", &bob_keys).unwrap();
        let _ = bob_credential;
        let reply = encrypt_direct(&bob_provider, &group_id, &bob_signer, b"hello alice").unwrap();
        let decrypted_reply = decrypt_direct(&alice_provider, &group_id, &reply).unwrap();
        assert_eq!(decrypted_reply, b"hello alice");

        let _ = std::fs::remove_file(&alice_path);
        let _ = std::fs::remove_file(&bob_path);
    }
}

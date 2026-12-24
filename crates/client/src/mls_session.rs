use crate::mls_keys::{MlsProvider, CIPHERSUITE};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub fn group_map_path() -> PathBuf {
    dirs::data_dir()
        .expect("user data directory")
        .join("discord")
        .join("direct_groups.json")
}

pub fn load_group_map(path: &Path) -> HashMap<String, String> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|contents| serde_json::from_str(&contents).ok())
        .unwrap_or_default()
}

pub fn save_group_map(path: &Path, map: &HashMap<String, String>) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    std::fs::write(
        path,
        serde_json::to_string(map).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())
}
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
fn parse_key_package(
    provider: &MlsProvider,
    peer_key_package_bytes: &[u8],
) -> Result<KeyPackage, String> {
    let mut reader = peer_key_package_bytes;
    let key_package_in = KeyPackageIn::tls_deserialize(&mut reader)
        .map_err(|error| format!("invalid peer key package: {error}"))?;
    key_package_in
        .validate(provider.crypto(), ProtocolVersion::Mls10)
        .map_err(|error| format!("invalid peer key package: {error}"))
}

pub fn establish_direct(
    provider: &MlsProvider,
    credential: &CredentialWithKey,
    signer: &SignatureKeyPair,
    peer_key_package_bytes: &[u8],
) -> Result<(String, Vec<u8>, Vec<u8>), String> {
    establish_group(provider, credential, signer, &[peer_key_package_bytes])
}

/// Creates a group and adds every peer identified by their KeyPackage.
/// Returns the group id plus the serialized Welcome and commit; with no
/// peers the Welcome/commit are empty.
pub fn establish_group(
    provider: &MlsProvider,
    credential: &CredentialWithKey,
    signer: &SignatureKeyPair,
    peer_key_package_bytes: &[&[u8]],
) -> Result<(String, Vec<u8>, Vec<u8>), String> {
    let mut peer_key_packages = Vec::new();
    for bytes in peer_key_package_bytes {
        peer_key_packages.push(parse_key_package(provider, bytes)?);
    }
    let peer_refs: &[KeyPackage] = &peer_key_packages;

    let create_config = MlsGroupCreateConfig::builder()
        .ciphersuite(CIPHERSUITE)
        .use_ratchet_tree_extension(true)
        .build();
    let mut group = MlsGroup::new(provider, signer, &create_config, credential.clone())
        .map_err(|error| format!("create MLS group: {error}"))?;

    if peer_refs.is_empty() {
        return Ok((group_id_hex(&group), Vec::new(), Vec::new()));
    }

    let (commit_out, welcome_out, _group_info) = group
        .add_members(provider, signer, peer_refs)
        .map_err(|error| format!("add peers to MLS group: {error}"))?;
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

/// Encrypts arbitrary file bytes with the group key before they leave the
/// client. The result is opaque to the server and to Garage.
pub fn encrypt_file(
    provider: &MlsProvider,
    group_id_hex: &str,
    signer: &SignatureKeyPair,
    plaintext: &[u8],
) -> Result<Vec<u8>, String> {
    encrypt_direct(provider, group_id_hex, signer, plaintext)
}

/// Decrypts file bytes previously produced by [`encrypt_file`].
pub fn decrypt_file(
    provider: &MlsProvider,
    group_id_hex: &str,
    ciphertext: &[u8],
) -> Result<Vec<u8>, String> {
    decrypt_direct(provider, group_id_hex, ciphertext)
}

/// Derives the shared LiveKit E2EE room key for an encrypted voice channel
/// from the MLS exporter secret of its group. Every current group member
/// derives the same key; the server and the media server never see it.
pub fn export_group_secret(provider: &MlsProvider, group_id_hex: &str) -> Result<Vec<u8>, String> {
    let group = load_group(provider, group_id_hex)?;
    let exported = group
        .export_secret(provider.crypto(), "livekit-e2ee", b"discord-voice-v1", 32)
        .map_err(|error| format!("export group secret: {error}"))?;
    Ok(exported.as_slice().to_vec())
}

/// Adds a new leaf identified by a fresh KeyPackage to an existing group and
/// returns the Welcome (for the new member) and commit (for existing members).
pub fn add_member_to_group(
    provider: &MlsProvider,
    group_id_hex: &str,
    signer: &SignatureKeyPair,
    new_key_package_bytes: &[u8],
) -> Result<(Vec<u8>, Vec<u8>), String> {
    let new_key_package = parse_key_package(provider, new_key_package_bytes)?;
    let mut group = load_group(provider, group_id_hex)?;
    let (commit_out, welcome_out, _group_info) = group
        .add_members(provider, signer, core::slice::from_ref(&new_key_package))
        .map_err(|error| format!("add member to MLS group: {error}"))?;
    group
        .merge_pending_commit(provider)
        .map_err(|error| format!("merge pending commit: {error}"))?;
    let welcome_bytes = welcome_out
        .to_bytes()
        .map_err(|error| format!("serialize welcome: {error}"))?;
    let commit_bytes = commit_out
        .to_bytes()
        .map_err(|error| format!("serialize commit: {error}"))?;
    Ok((welcome_bytes, commit_bytes))
}

/// Alias used when the new leaf is another device of the same user.
pub fn add_device_to_group(
    provider: &MlsProvider,
    group_id_hex: &str,
    signer: &SignatureKeyPair,
    new_key_package_bytes: &[u8],
) -> Result<(Vec<u8>, Vec<u8>), String> {
    add_member_to_group(provider, group_id_hex, signer, new_key_package_bytes)
}

/// Processes a commit produced by another member (for example when a new
/// device joins) so this device advances to the same epoch.
pub fn apply_commit(
    provider: &MlsProvider,
    group_id_hex: &str,
    commit_bytes: &[u8],
) -> Result<(), String> {
    let mut group = load_group(provider, group_id_hex)?;
    let mls_message = MlsMessageIn::tls_deserialize_exact(commit_bytes)
        .map_err(|error| format!("invalid commit message: {error}"))?;
    let protocol_message = mls_message
        .try_into_protocol_message()
        .map_err(|error| format!("invalid commit message: {error}"))?;
    let processed = group
        .process_message(provider, protocol_message)
        .map_err(|error| format!("apply commit: {error}"))?;
    match processed.into_content() {
        ProcessedMessageContent::StagedCommitMessage(staged_commit) => group
            .merge_staged_commit(provider, *staged_commit)
            .map_err(|error| format!("merge staged commit: {error}"))?,
        _ => return Err("expected a commit message".to_string()),
    }
    Ok(())
}

pub fn member_leaf_index(
    provider: &MlsProvider,
    group_id_hex: &str,
    identity: &[u8],
) -> Result<LeafNodeIndex, String> {
    let group = load_group(provider, group_id_hex)?;
    let found = group
        .members()
        .find(|member| member.credential.serialized_content() == identity)
        .map(|member| member.index);
    found.ok_or_else(|| "member not found in MLS group".to_string())
}

/// Removes a member leaf from the group, merges the pending commit locally,
/// and returns the commit bytes to deliver to the remaining members.
pub fn remove_member_from_group(
    provider: &MlsProvider,
    group_id_hex: &str,
    signer: &SignatureKeyPair,
    leaf_index: LeafNodeIndex,
) -> Result<Vec<u8>, String> {
    let mut group = load_group(provider, group_id_hex)?;
    let (commit_out, _welcome, _group_info) = group
        .remove_members(provider, signer, &[leaf_index])
        .map_err(|error| format!("remove member from MLS group: {error}"))?;
    group
        .merge_pending_commit(provider)
        .map_err(|error| format!("merge pending commit: {error}"))?;
    commit_out
        .to_bytes()
        .map_err(|error| format!("serialize commit: {error}"))
}

#[derive(Debug, Clone, PartialEq)]
pub struct SyncOutcome {
    /// (identity, Welcome bytes) for each newly added member.
    pub welcomes: Vec<(String, Vec<u8>)>,
    /// Commit bytes in application order for existing members.
    pub commits: Vec<Vec<u8>>,
}

/// Brings the group membership in line with the desired identity set:
/// leaves whose identity is no longer desired are removed first, then
/// missing identities are added from the provided KeyPackages.
pub fn sync_group_membership(
    provider: &MlsProvider,
    group_id_hex: &str,
    signer: &SignatureKeyPair,
    desired_user_ids: &[String],
    key_packages_by_user: &HashMap<String, Vec<u8>>,
) -> Result<SyncOutcome, String> {
    let mut group = load_group(provider, group_id_hex)?;
    let existing: Vec<(LeafNodeIndex, String)> = group
        .members()
        .map(|member| {
            (
                member.index,
                String::from_utf8_lossy(member.credential.serialized_content()).into_owned(),
            )
        })
        .collect();

    let mut commits: Vec<Vec<u8>> = Vec::new();

    let removals: Vec<LeafNodeIndex> = existing
        .iter()
        .filter(|(_, identity)| !desired_user_ids.contains(identity))
        .map(|(index, _)| *index)
        .collect();
    if !removals.is_empty() {
        let (commit_out, _welcome, _group_info) = group
            .remove_members(provider, signer, &removals)
            .map_err(|error| format!("remove stale members: {error}"))?;
        group
            .merge_pending_commit(provider)
            .map_err(|error| format!("merge removal commit: {error}"))?;
        commits.push(
            commit_out
                .to_bytes()
                .map_err(|error| format!("serialize removal commit: {error}"))?,
        );
    }

    let existing_identities: Vec<String> = existing
        .iter()
        .map(|(_, identity)| identity.clone())
        .collect();
    let additions: Vec<&String> = desired_user_ids
        .iter()
        .filter(|identity| !existing_identities.contains(identity))
        .collect();

    let mut welcomes: Vec<(String, Vec<u8>)> = Vec::new();
    if !additions.is_empty() {
        let mut new_key_packages = Vec::new();
        for identity in &additions {
            let bytes = key_packages_by_user
                .get(*identity)
                .ok_or_else(|| format!("no key package available for {identity}"))?;
            new_key_packages.push(parse_key_package(provider, bytes)?);
        }
        let (commit_out, welcome_out, _group_info) = group
            .add_members(provider, signer, &new_key_packages)
            .map_err(|error| format!("add missing members: {error}"))?;
        group
            .merge_pending_commit(provider)
            .map_err(|error| format!("merge addition commit: {error}"))?;
        let welcome_bytes = welcome_out
            .to_bytes()
            .map_err(|error| format!("serialize welcome: {error}"))?;
        for identity in &additions {
            welcomes.push((identity.to_string(), welcome_bytes.clone()));
        }
        commits.push(
            commit_out
                .to_bytes()
                .map_err(|error| format!("serialize addition commit: {error}"))?,
        );
    }

    Ok(SyncOutcome { welcomes, commits })
}

#[cfg(test)]
mod tests {
    use super::{
        add_device_to_group, add_member_to_group, apply_commit, decrypt_direct, decrypt_file,
        encrypt_direct, encrypt_file, establish_direct, establish_group, export_group_secret,
        join_direct, load_group_map, member_leaf_index, remove_member_from_group, save_group_map,
        sync_group_membership,
    };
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
    fn establish_group_adds_several_members_who_can_all_decrypt() {
        let alice_path = temp_db_path("alice-multi");
        let bob_path = temp_db_path("bob-multi");
        let charlie_path = temp_db_path("charlie-multi");
        for path in [&alice_path, &bob_path, &charlie_path] {
            let _ = std::fs::remove_file(path);
        }

        let alice_provider = MlsProvider::open(&alice_path).unwrap();
        let bob_provider = MlsProvider::open(&bob_path).unwrap();
        let charlie_provider = MlsProvider::open(&charlie_path).unwrap();
        let alice_keys = generate_device_keys();
        let bob_keys = generate_device_keys();

        let (bob_kp, _) = generate_key_package(&bob_provider, "user-bob", &bob_keys).unwrap();
        let (charlie_kp, _, charlie_signer) =
            crate::mls_keys::generate_key_package_with_fresh_signer(
                &charlie_provider,
                "user-charlie",
            )
            .unwrap();

        let (alice_credential, alice_signer) =
            credential_and_signer(&alice_provider, "user-alice", &alice_keys).unwrap();
        let (group_id, welcome, _commit) = establish_group(
            &alice_provider,
            &alice_credential,
            &alice_signer,
            &[bob_kp.as_slice(), charlie_kp.as_slice()],
        )
        .unwrap();

        assert_eq!(join_direct(&bob_provider, &welcome).unwrap(), group_id);
        assert_eq!(join_direct(&charlie_provider, &welcome).unwrap(), group_id);

        let encrypted =
            encrypt_direct(&alice_provider, &group_id, &alice_signer, b"hello channel").unwrap();
        assert_eq!(
            decrypt_direct(&bob_provider, &group_id, &encrypted).unwrap(),
            b"hello channel"
        );
        assert_eq!(
            decrypt_direct(&charlie_provider, &group_id, &encrypted).unwrap(),
            b"hello channel"
        );
        let _ = charlie_signer;

        for path in [&alice_path, &bob_path, &charlie_path] {
            let _ = std::fs::remove_file(path);
        }
    }

    #[test]
    fn group_map_round_trips_through_a_file() {
        let path = std::env::temp_dir().join(format!(
            "discord-group-map-test-{}.json",
            std::process::id()
        ));
        let mut map = std::collections::HashMap::new();
        map.insert("conv1".to_string(), "group1".to_string());

        save_group_map(&path, &map).unwrap();
        let loaded = load_group_map(&path);

        assert_eq!(loaded.get("conv1").map(String::as_str), Some("group1"));
        let _ = std::fs::remove_file(&path);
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
        let (group_id, welcome_bytes, _commit) = establish_direct(
            &alice_provider,
            &alice_credential,
            &alice_signer,
            &bob_key_package,
        )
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

    #[test]
    fn group_members_derive_the_same_exported_secret() {
        let alice_path = temp_db_path("alice-export");
        let bob_path = temp_db_path("bob-export");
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
        let (group_id, welcome_bytes, _commit) = establish_direct(
            &alice_provider,
            &alice_credential,
            &alice_signer,
            &bob_key_package,
        )
        .unwrap();
        join_direct(&bob_provider, &welcome_bytes).unwrap();

        let alice_secret = export_group_secret(&alice_provider, &group_id).unwrap();
        let bob_secret = export_group_secret(&bob_provider, &group_id).unwrap();

        assert_eq!(alice_secret.len(), 32);
        assert_eq!(alice_secret, bob_secret);

        let _ = std::fs::remove_file(&alice_path);
        let _ = std::fs::remove_file(&bob_path);
    }

    #[test]
    fn encrypted_file_round_trips_between_parties() {
        let alice_path = temp_db_path("alice-file");
        let bob_path = temp_db_path("bob-file");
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
        let (group_id, welcome_bytes, _commit) = establish_direct(
            &alice_provider,
            &alice_credential,
            &alice_signer,
            &bob_key_package,
        )
        .unwrap();
        join_direct(&bob_provider, &welcome_bytes).unwrap();

        let file_bytes = b"\x89PNG\r\n\x1a\nfake image content";
        let ciphertext =
            encrypt_file(&alice_provider, &group_id, &alice_signer, file_bytes).unwrap();
        assert_ne!(ciphertext, file_bytes.to_vec());
        assert!(!ciphertext.starts_with(b"\x89PNG"));

        let decrypted = decrypt_file(&bob_provider, &group_id, &ciphertext).unwrap();
        assert_eq!(decrypted, file_bytes);

        let _ = std::fs::remove_file(&alice_path);
        let _ = std::fs::remove_file(&bob_path);
    }

    #[test]
    fn second_device_of_the_same_user_joins_the_existing_group() {
        let alice_path = temp_db_path("alice-dev1");
        let alice2_path = temp_db_path("alice-dev2");
        let bob_path = temp_db_path("bob-dev");
        for path in [&alice_path, &alice2_path, &bob_path] {
            let _ = std::fs::remove_file(path);
        }

        let alice_provider = MlsProvider::open(&alice_path).unwrap();
        let alice2_provider = MlsProvider::open(&alice2_path).unwrap();
        let bob_provider = MlsProvider::open(&bob_path).unwrap();
        let alice_keys = generate_device_keys();
        let bob_keys = generate_device_keys();

        let (bob_kp, _) = generate_key_package(&bob_provider, "user-bob", &bob_keys).unwrap();
        let (alice_credential, alice_signer) =
            credential_and_signer(&alice_provider, "user-alice", &alice_keys).unwrap();
        let (group_id, welcome, _commit) =
            establish_direct(&alice_provider, &alice_credential, &alice_signer, &bob_kp).unwrap();
        join_direct(&bob_provider, &welcome).unwrap();

        let (alice2_kp, _, alice2_signer) =
            crate::mls_keys::generate_key_package_with_fresh_signer(&alice2_provider, "user-alice")
                .unwrap();
        let (welcome2, commit2) =
            add_device_to_group(&alice_provider, &group_id, &alice_signer, &alice2_kp).unwrap();

        let joined_group_id = join_direct(&alice2_provider, &welcome2).unwrap();
        assert_eq!(joined_group_id, group_id);
        apply_commit(&bob_provider, &group_id, &commit2).unwrap();

        let encrypted = encrypt_direct(
            &alice2_provider,
            &group_id,
            &alice2_signer,
            b"from second device",
        )
        .unwrap();
        let decrypted = decrypt_direct(&bob_provider, &group_id, &encrypted).unwrap();
        assert_eq!(decrypted, b"from second device");

        for path in [&alice_path, &alice2_path, &bob_path] {
            let _ = std::fs::remove_file(path);
        }
    }

    #[test]
    fn adding_then_removing_a_member_updates_who_can_decrypt() {
        let alice_path = temp_db_path("alice-grp");
        let bob_path = temp_db_path("bob-grp");
        let charlie_path = temp_db_path("charlie-grp");
        for path in [&alice_path, &bob_path, &charlie_path] {
            let _ = std::fs::remove_file(path);
        }

        let alice_provider = MlsProvider::open(&alice_path).unwrap();
        let bob_provider = MlsProvider::open(&bob_path).unwrap();
        let charlie_provider = MlsProvider::open(&charlie_path).unwrap();
        let alice_keys = generate_device_keys();
        let bob_keys = generate_device_keys();

        let (bob_kp, _) = generate_key_package(&bob_provider, "user-bob", &bob_keys).unwrap();
        let (alice_credential, alice_signer) =
            credential_and_signer(&alice_provider, "user-alice", &alice_keys).unwrap();
        let (group_id, welcome, _commit) =
            establish_direct(&alice_provider, &alice_credential, &alice_signer, &bob_kp).unwrap();
        join_direct(&bob_provider, &welcome).unwrap();

        let (charlie_kp, _, charlie_signer) =
            crate::mls_keys::generate_key_package_with_fresh_signer(
                &charlie_provider,
                "user-charlie",
            )
            .unwrap();
        let (charlie_welcome, add_commit) =
            add_member_to_group(&alice_provider, &group_id, &alice_signer, &charlie_kp).unwrap();
        join_direct(&charlie_provider, &charlie_welcome).unwrap();
        apply_commit(&bob_provider, &group_id, &add_commit).unwrap();

        let from_charlie =
            encrypt_direct(&charlie_provider, &group_id, &charlie_signer, b"hi all").unwrap();
        assert_eq!(
            decrypt_direct(&alice_provider, &group_id, &from_charlie).unwrap(),
            b"hi all"
        );

        let bob_index = member_leaf_index(&alice_provider, &group_id, b"user-bob").unwrap();
        let remove_commit =
            remove_member_from_group(&alice_provider, &group_id, &alice_signer, bob_index).unwrap();
        apply_commit(&charlie_provider, &group_id, &remove_commit).unwrap();

        let after_removal =
            encrypt_direct(&alice_provider, &group_id, &alice_signer, b"bob is gone").unwrap();
        assert_eq!(
            decrypt_direct(&charlie_provider, &group_id, &after_removal).unwrap(),
            b"bob is gone"
        );
        assert!(decrypt_direct(&bob_provider, &group_id, &after_removal).is_err());

        for path in [&alice_path, &bob_path, &charlie_path] {
            let _ = std::fs::remove_file(path);
        }
    }

    #[test]
    fn sync_membership_adds_and_removes_leaves_to_match_desired_set() {
        let alice_path = temp_db_path("alice-sync");
        let bob_path = temp_db_path("bob-sync");
        let charlie_path = temp_db_path("charlie-sync");
        for path in [&alice_path, &bob_path, &charlie_path] {
            let _ = std::fs::remove_file(path);
        }

        let alice_provider = MlsProvider::open(&alice_path).unwrap();
        let bob_provider = MlsProvider::open(&bob_path).unwrap();
        let charlie_provider = MlsProvider::open(&charlie_path).unwrap();
        let alice_keys = generate_device_keys();
        let bob_keys = generate_device_keys();

        let (bob_kp, _) = generate_key_package(&bob_provider, "user-bob", &bob_keys).unwrap();
        let (alice_credential, alice_signer) =
            credential_and_signer(&alice_provider, "user-alice", &alice_keys).unwrap();
        let (group_id, welcome, _commit) =
            establish_direct(&alice_provider, &alice_credential, &alice_signer, &bob_kp).unwrap();
        join_direct(&bob_provider, &welcome).unwrap();

        let (charlie_kp, _, _charlie_signer) =
            crate::mls_keys::generate_key_package_with_fresh_signer(
                &charlie_provider,
                "user-charlie",
            )
            .unwrap();
        let mut key_packages = std::collections::HashMap::new();
        key_packages.insert("user-charlie".to_string(), charlie_kp);

        let outcome = sync_group_membership(
            &alice_provider,
            &group_id,
            &alice_signer,
            &["user-alice".to_string(), "user-charlie".to_string()],
            &key_packages,
        )
        .unwrap();

        assert_eq!(outcome.welcomes.len(), 1);
        assert_eq!(outcome.welcomes[0].0, "user-charlie");
        assert!(!outcome.commits.is_empty());

        join_direct(&charlie_provider, &outcome.welcomes[0].1).unwrap();
        for commit in &outcome.commits {
            let _ = apply_commit(&bob_provider, &group_id, commit);
        }

        let encrypted =
            encrypt_direct(&alice_provider, &group_id, &alice_signer, b"after sync").unwrap();
        assert_eq!(
            decrypt_direct(&charlie_provider, &group_id, &encrypted).unwrap(),
            b"after sync"
        );
        assert!(decrypt_direct(&bob_provider, &group_id, &encrypted).is_err());

        for path in [&alice_path, &bob_path, &charlie_path] {
            let _ = std::fs::remove_file(path);
        }
    }
}

use openmls::prelude::{tls_codec::*, *};
use openmls_basic_credential::SignatureKeyPair;
use openmls_rust_crypto::OpenMlsRustCrypto;

const CIPHERSUITE: Ciphersuite = Ciphersuite::MLS_128_DHKEMX25519_AES128GCM_SHA256_Ed25519;

struct Party {
    provider: OpenMlsRustCrypto,
    credential: CredentialWithKey,
    signature_keys: SignatureKeyPair,
    key_package_bundle: Option<KeyPackageBundle>,
}

impl Party {
    fn new(identity: &str) -> Self {
        let provider = OpenMlsRustCrypto::default();
        let credential = BasicCredential::new(identity.as_bytes().to_vec());
        let signature_keys = SignatureKeyPair::new(CIPHERSUITE.signature_algorithm()).unwrap();
        signature_keys.store(provider.storage()).unwrap();
        Self {
            provider,
            credential: CredentialWithKey {
                credential: credential.into(),
                signature_key: signature_keys.to_public_vec().into(),
            },
            signature_keys,
            key_package_bundle: None,
        }
    }

    fn generate_key_package(&mut self) {
        self.key_package_bundle = Some(
            KeyPackage::builder()
                .build(
                    CIPHERSUITE,
                    &self.provider,
                    &self.signature_keys,
                    self.credential.clone(),
                )
                .unwrap(),
        );
    }
}

/// Establishes a two-member MLS group and delivers one encrypted message.
/// Returns the decrypted plaintext, proving the Welcome/KeyPackage flow works
/// with locally generated credentials before any server storage exists.
pub fn run_two_party_demo() -> Result<Vec<u8>, String> {
    let mut alice = Party::new("alice");
    let mut bob = Party::new("bob");
    bob.generate_key_package();
    let bob_key_package = bob
        .key_package_bundle
        .as_ref()
        .unwrap()
        .key_package()
        .clone();

    let create_config = MlsGroupCreateConfig::builder()
        .ciphersuite(CIPHERSUITE)
        .use_ratchet_tree_extension(true)
        .build();
    let mut alice_group = MlsGroup::new(
        &alice.provider,
        &alice.signature_keys,
        &create_config,
        alice.credential.clone(),
    )
    .map_err(|error| error.to_string())?;

    let (_commit, welcome_out, _group_info) = alice_group
        .add_members(
            &alice.provider,
            &alice.signature_keys,
            core::slice::from_ref(&bob_key_package),
        )
        .map_err(|error| error.to_string())?;
    alice_group
        .merge_pending_commit(&alice.provider)
        .map_err(|error| error.to_string())?;

    let welcome = match MlsMessageIn::from(welcome_out).extract() {
        MlsMessageBodyIn::Welcome(welcome) => welcome,
        _ => return Err("expected a welcome message".to_string()),
    };
    let join_config = MlsGroupJoinConfig::builder()
        .use_ratchet_tree_extension(true)
        .build();
    let mut bob_group = StagedWelcome::new_from_welcome(&bob.provider, &join_config, welcome, None)
        .map_err(|error| error.to_string())?
        .into_group(&bob.provider)
        .map_err(|error| error.to_string())?;

    let encrypted = alice_group
        .create_message(&alice.provider, &alice.signature_keys, b"hello from alice")
        .map_err(|error| error.to_string())?
        .to_bytes()
        .map_err(|error| error.to_string())?;
    let mls_message =
        MlsMessageIn::tls_deserialize_exact(encrypted).map_err(|error| error.to_string())?;
    let protocol_message = mls_message
        .try_into_protocol_message()
        .map_err(|error| error.to_string())?;
    let processed = bob_group
        .process_message(&bob.provider, protocol_message)
        .map_err(|error| error.to_string())?;

    match processed.into_content() {
        ProcessedMessageContent::ApplicationMessage(message) => Ok(message.into_bytes()),
        _ => Err("expected an application message".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::run_two_party_demo;

    #[test]
    fn two_parties_exchange_an_encrypted_message() {
        let decrypted = run_two_party_demo().unwrap();

        assert_eq!(decrypted, b"hello from alice");
    }
}

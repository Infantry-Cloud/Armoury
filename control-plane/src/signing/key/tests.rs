//! The public key forms that the control plane trusts, and a `Debug` that shows no private key.

use super::*;

/// A P-256 public key that cosign 3.1.6 wrote (also in `signing/tests.rs`).
const PUBLIC: &str = "-----BEGIN PUBLIC KEY-----
MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEl2yGPXdE9Bt9dFeEp2qTcZMk8IXX
t7YhOo8Proopqk7ebi0dkaWXYDXDY/LNXrR67Y3D+BU0kQLRoc0FdNDGEw==
-----END PUBLIC KEY-----
";

#[test]
fn a_p256_public_key_has_a_standard_pem_and_a_der_fingerprint() {
    let key = PublicKey::from_pem(PUBLIC).unwrap();
    assert_eq!(key.pem, PUBLIC);
    // Known answer: `openssl pkey -pubin -outform DER | shasum -a 256`.
    assert_eq!(
        key.fingerprint,
        "sha256:c62bdd0195e65496a42853ca1f0e415a7e9204d92eeff67a28bffbe0ff5a7710"
    );
    // Other line breaks give the same key.
    let joined = PUBLIC.replace("XX\nt7", "XXt7");
    assert_eq!(PublicKey::from_pem(&joined).unwrap(), key);
}

#[test]
fn anything_but_a_p256_public_key_is_refused() {
    let not_a_key = "-----BEGIN PUBLIC KEY-----\nbm8ga2V5\n-----END PUBLIC KEY-----\n";
    assert!(PublicKey::from_pem(not_a_key).is_err());
    assert!(PublicKey::from_pem("").is_err());
    // A P-256 key with its last byte cut off.
    let short = STANDARD.encode(&der_of(PUBLIC).unwrap()[..90]);
    assert!(PublicKey::from_pem(&format!("{PEM_BEGIN}\n{short}\n{PEM_END}")).is_err());
}

#[test]
fn previous_keys_are_pem_blocks_and_a_bad_block_is_named() {
    assert_eq!(previous_keys("").unwrap(), Vec::new());
    let two = previous_keys(&format!("{PUBLIC}\n{PUBLIC}")).unwrap();
    assert_eq!(two.len(), 2);
    let bad = format!("{PUBLIC}-----BEGIN PUBLIC KEY-----\nbm8ga2V5\n-----END PUBLIC KEY-----\n");
    assert!(previous_keys(&bad).unwrap_err().contains("block 2"));
    assert!(previous_keys(&format!("{PUBLIC}trailing text")).is_err());
}

#[test]
fn trust_holds_each_key_once_and_debug_shows_no_private_key() {
    let key = PublicKey::from_pem(PUBLIC).unwrap();
    let trust = Trust::new(&key, vec![key.clone()]);
    assert_eq!(trust.keys.len(), 1);
    let signing = SigningKey {
        encrypted: b"encrypted private key bytes".to_vec().into(),
        password: "a password".into(),
        public: key,
    };
    let shown = format!("{signing:?}");
    assert!(shown.contains("sha256:"), "{shown}");
    assert!(
        !shown.contains("encrypted private") && !shown.contains("a password"),
        "{shown}"
    );
}

/// A stand-in cosign: a shell script with `body`, in its own scratch folder.
fn fake_cosign(body: &str) -> Cosign {
    use std::os::unix::fs::PermissionsExt;
    let scratch = std::env::temp_dir().join(format!("armoury-key-test-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&scratch).unwrap();
    let program = scratch.join("cosign");
    std::fs::write(&program, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    Cosign { program, scratch }
}

#[tokio::test]
async fn a_cosign_that_a_signal_ends_is_an_error_and_not_a_refusal() {
    let key = PublicKey::from_pem(PUBLIC).unwrap();
    let trust = Trust::new(&key, Vec::new());
    let verifies = async |cosign: &Cosign| {
        let result = trust
            .verifies(cosign, &key.fingerprint, b"statement", b"{}")
            .await;
        std::fs::remove_dir_all(&cosign.scratch).unwrap();
        result
    };
    // An exit status is cosign's verdict: the signature does not verify.
    assert!(!verifies(&fake_cosign("exit 1")).await.unwrap());
    // No exit status is no verdict: a checkpoint must not read as untrusted.
    let error = verifies(&fake_cosign("kill -9 $$")).await.unwrap_err();
    assert!(error.to_string().contains("a signal"), "{error}");
}

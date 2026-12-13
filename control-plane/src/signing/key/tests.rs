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

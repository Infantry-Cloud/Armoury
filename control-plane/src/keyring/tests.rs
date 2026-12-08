//! Keyring unit tests: the cipher (AES-256-GCM), one data key per credential, the record binding
//! (AAD), rotation and the redacted `Debug`.

// NOTE: named here, not taken from `super::*`, so the tests hold their own cipher.
use aws_lc_rs::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};

use super::*;

/// A master key Secret value made at run time, so no key is a literal in the source (CodeQL).
fn secret_value() -> String {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).unwrap();
    hex::encode(bytes)
}

/// The master key of a Secret value, derived here and not by the keyring.
fn master_key(secret: &str) -> [u8; 32] {
    Sha256::digest(secret.as_bytes()).into()
}

/// Opens `nonce || sealed || tag` with AES-256-GCM used directly, not through the keyring.
fn open_aes_256_gcm(key: &[u8], aad: &[u8], stored: &[u8]) -> Option<Vec<u8>> {
    let key = LessSafeKey::new(UnboundKey::new(&AES_256_GCM, key).ok()?);
    let (nonce, sealed) = stored.split_at_checked(12)?;
    let nonce = Nonce::try_assume_unique_for_key(nonce).ok()?;
    let mut sealed = sealed.to_vec();
    let plaintext = key.open_in_place(nonce, Aad::from(aad), &mut sealed).ok()?;
    Some(plaintext.to_vec())
}

#[test]
fn the_cipher_is_aes_256_gcm_with_the_record_id_as_aad() {
    let secret = secret_value();
    let keys = MasterKeys::new(&secret, None).unwrap();
    let (id, other) = (Uuid::now_v7(), Uuid::now_v7());
    let sealed = keys.seal(id, b"read-only token").unwrap();
    // Envelope: the master key opens the data key, and the data key opens the credential.
    let master = master_key(&secret);
    let data_key = open_aes_256_gcm(&master, id.as_bytes(), &sealed.wrapped_key)
        .expect("the wrapped key is AES-256-GCM under the master key, AAD = record ID");
    assert_eq!(
        open_aes_256_gcm(&data_key, id.as_bytes(), &sealed.ciphertext).as_deref(),
        Some(b"read-only token".as_slice()),
        "the ciphertext is AES-256-GCM under the data key, AAD = record ID"
    );
    // A 96-bit nonce before and a 128-bit tag after each sealed value.
    assert_eq!(sealed.wrapped_key.len(), 12 + 32 + 16);
    assert_eq!(sealed.ciphertext.len(), 12 + b"read-only token".len() + 16);
    // Neither part opens with another AAD, and the master key does not open the credential.
    for aad in [other.as_bytes().as_slice(), b""] {
        assert_eq!(open_aes_256_gcm(&data_key, aad, &sealed.ciphertext), None);
        assert_eq!(open_aes_256_gcm(&master, aad, &sealed.wrapped_key), None);
    }
    assert_eq!(
        open_aes_256_gcm(&master, id.as_bytes(), &sealed.ciphertext),
        None
    );
}

#[test]
fn each_credential_has_its_own_256_bit_data_key() {
    let secret = secret_value();
    let keys = MasterKeys::new(&secret, None).unwrap();
    let master = master_key(&secret);
    let data_key = |id: Uuid, plaintext: &[u8]| {
        let sealed = keys.seal(id, plaintext).unwrap();
        open_aes_256_gcm(&master, id.as_bytes(), &sealed.wrapped_key).unwrap()
    };
    let (first, second) = (Uuid::now_v7(), Uuid::now_v7());
    // Two credentials, and the first one sealed again as an edit of its connection does.
    let data_keys = [
        data_key(first, b"one"),
        data_key(second, b"two"),
        data_key(first, b"one"),
    ];
    for (index, key) in data_keys.iter().enumerate() {
        assert_eq!(key.len(), 32, "a 256-bit data key");
        assert_ne!(key.as_slice(), master.as_slice(), "not the master key");
        for earlier in &data_keys[..index] {
            assert_ne!(key, earlier, "a data key is used for one credential only");
        }
    }
}

#[test]
fn a_sealed_credential_opens_for_its_record() {
    let keys = MasterKeys::new(&secret_value(), None).unwrap();
    let id = Uuid::now_v7();
    let sealed = keys.seal(id, b"read-only token").unwrap();
    assert_eq!(sealed.key_id, keys.current_id());
    assert_eq!(sealed.key_id.len(), 16);
    assert!(!sealed.ciphertext.windows(5).any(|part| part == b"token"));
    assert_eq!(keys.open(id, &sealed).unwrap(), b"read-only token");
    // Each credential has its own data key and nonces.
    assert_ne!(keys.seal(id, b"read-only token").unwrap(), sealed);
}

#[test]
fn a_ciphertext_moved_to_another_record_fails_to_open() {
    let keys = MasterKeys::new(&secret_value(), None).unwrap();
    let (owner, other) = (Uuid::now_v7(), Uuid::now_v7());
    let sealed = keys.seal(owner, b"secret").unwrap();
    assert!(matches!(keys.open(other, &sealed), Err(Error::Unreadable)));
    // Only the ciphertext moved: the other record's own data key does not open it either.
    let mut spliced = keys.seal(other, b"other").unwrap();
    spliced.ciphertext = sealed.ciphertext.clone();
    assert!(matches!(keys.open(other, &spliced), Err(Error::Unreadable)));
}

#[test]
fn rotation_rewraps_every_data_key_without_loss() {
    let (key_a, key_b) = (secret_value(), secret_value());
    let before = MasterKeys::new(&key_a, None).unwrap();
    let records: Vec<(Uuid, Sealed)> = (0..3)
        .map(|index| {
            let id = Uuid::now_v7();
            (
                id,
                before
                    .seal(id, format!("secret {index}").as_bytes())
                    .unwrap(),
            )
        })
        .collect();
    let rotated = MasterKeys::new(&key_b, Some(&key_a)).unwrap();
    let after_rotation = MasterKeys::new(&key_b, None).unwrap();
    for (index, (id, sealed)) in records.iter().enumerate() {
        let moved = rotated.rewrap(*id, sealed).unwrap().unwrap();
        assert_eq!(moved.key_id, rotated.current_id());
        assert_ne!(moved.key_id, sealed.key_id);
        assert_eq!(
            moved.ciphertext, sealed.ciphertext,
            "only the data key is rewrapped"
        );
        // The previous key is no longer needed.
        let opened = after_rotation.open(*id, &moved).unwrap();
        assert_eq!(opened, format!("secret {index}").as_bytes());
        assert_eq!(
            rotated.rewrap(*id, &moved).unwrap(),
            None,
            "already current"
        );
    }
    // Without the previous key, an old row names its unknown key ID.
    assert!(matches!(
        after_rotation.open(records[0].0, &records[0].1),
        Err(Error::UnknownKey(id)) if id == before.current_id()
    ));
}

#[test]
fn a_short_secret_is_refused_and_debug_shows_no_key() {
    assert!(matches!(
        MasterKeys::new("short", None),
        Err(Error::TooShort("ARMOURY_MASTER_KEY"))
    ));
    let (key_a, key_b) = (secret_value(), secret_value());
    let keys = MasterKeys::new(&key_a, Some(&key_b)).unwrap();
    let shown = format!("{keys:?}");
    assert!(shown.contains(keys.current_id()));
    assert!(!shown.contains(&key_a) && !shown.contains("key: ["));
    let sealed = keys.seal(Uuid::now_v7(), b"secret").unwrap();
    assert!(!format!("{sealed:?}").contains("ciphertext"));
}

//! Keyring unit tests: the record binding (AAD), rotation and the redacted `Debug`.

use super::*;

/// A master key Secret value made at run time, so no key is a literal in the source (CodeQL).
fn secret_value() -> String {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).unwrap();
    hex::encode(bytes)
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

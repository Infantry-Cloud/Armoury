//! Story 4.5 `armoury bundle verify` tests (no database; a created fleet bundle, the pinned cosign):
//! a changed byte in any entry's data and another key each fail verification (architecture "Offline
//! feed bundles", items 2 and 7); `bundle_verify_tar` covers the tar file's own bytes.

use std::process::{Command, Stdio};

use serde_json::Value;

use crate::blackbox::{
    TestResult,
    bundle::{
        Fleet, KeyPair,
        archive::{ENTRIES, Entry, entry_like, raw, verified, written},
        cosign,
    },
    secret,
};

const SIGNATURE: &str = "manifest.json.sigstore.json";

/// The byte positions to change in `entry`: its first, middle and last byte; in the signature also
/// one byte of each field, with the two that `cosign verify-blob` does not check (probe 2026-12-12).
fn positions(entry: &Entry) -> TestResult<Vec<usize>> {
    let size = entry.bytes.len();
    assert!(size > 0, "{} is empty", entry.path);
    let mut positions = vec![0, size / 2, size - 1];
    if entry.path == SIGNATURE {
        let signature: Value = serde_json::from_slice(&entry.bytes)?;
        let text = std::str::from_utf8(&entry.bytes)?;
        let within = |value: &Value, at: &dyn Fn(&str) -> usize| -> TestResult<usize> {
            let value = value.as_str().ok_or("a signature field is no string")?;
            let start = text
                .find(value)
                .ok_or("a signature field is not in the file")?;
            Ok(start + at(value))
        };
        let middle = |value: &str| value.len() / 2;
        // The `3` of `v0.3`: cosign also takes `v0.2`.
        let version = |value: &str| value.find("v0.3").map_or(0, |at| at + 3);
        let material = &signature["verificationMaterial"]["publicKey"];
        let message = &signature["messageSignature"];
        positions.extend([
            within(&signature["mediaType"], &version)?,
            // cosign does not compare the hint with the key.
            within(&material["hint"], &middle)?,
            within(&message["messageDigest"]["digest"], &middle)?,
            within(&message["signature"], &middle)?,
        ]);
    }
    positions.sort_unstable();
    positions.dedup();
    Ok(positions)
}

#[test]
fn any_changed_byte_fails_verification() -> TestResult {
    let fleet = Fleet::create("tampered")?;
    let (tar, entries) = verified(&fleet)?;
    let changed = fleet.operator.work.path.join("changed.tar");
    let mut runs = 0;
    for entry in &entries {
        for at in positions(entry)? {
            let mut bytes = tar.clone();
            bytes[entry.data_at + at] ^= 1;
            std::fs::write(&changed, bytes)?;
            let run = fleet.verify(&changed)?;
            let what = format!("byte {at} of {} changed", entry.path);
            assert!(run.refused(), "{what}: {:?}\n{}", run.code, run.stdout);
            // The reason names the entry; a signature failure names the manifest.
            let named = if entry.path == SIGNATURE {
                "manifest.json"
            } else {
                &entry.path
            };
            assert!(run.reason_holds(&[named]), "{what}:\n{}", run.stderr);
            runs += 1;
        }
    }
    assert!(runs >= 3 * ENTRIES, "{runs} changed bundles");
    Ok(())
}

#[test]
fn another_key_fails() -> TestResult {
    let fleet = Fleet::create("otherkey")?;
    let (tar, entries) = verified(&fleet)?;
    let folder = &fleet.operator.work.path;
    let other = KeyPair::generate(&fleet.operator.work.folder("other")?, "other", &secret())?;
    let run = fleet.operator.verify(&other.public, &fleet.bundle)?;
    assert!(run.refused(), "{:?}\n{}", run.code, run.stdout);

    // An attacker signs the manifest again with a key of their own, as architecture item 6 signs.
    let signed = fleet.operator.work.folder("signed")?;
    std::fs::write(signed.join("manifest.json"), &entries[0].bytes)?;
    let signing = Command::new(cosign()?)
        .env_clear()
        .env("HOME", &signed)
        .env("COSIGN_PASSWORD", &other.password)
        .current_dir(&signed)
        .args(["sign-blob", "--key"])
        .arg(&other.private)
        .args([
            "--use-signing-config=false",
            "--tlog-upload=false",
            "--bundle",
            SIGNATURE,
            "manifest.json",
        ])
        .stdin(Stdio::null())
        .output()?;
    assert!(
        signing.status.success(),
        "{}",
        String::from_utf8_lossy(&signing.stderr)
    );
    // As `bundle create` writes it: some cosign binaries add a space after a comma.
    let signature = std::fs::read_to_string(signed.join(SIGNATURE))?
        .replace(", \"", ",\"")
        .into_bytes();
    let replaced = entry_like(
        &entries[1],
        SIGNATURE.as_bytes(),
        tar::EntryType::Regular,
        &signature,
    )?;
    let mut parts: Vec<&[u8]> = entries.iter().map(|entry| raw(&tar, entry)).collect();
    parts[1] = &replaced;
    let resigned = written(folder, &parts)?;
    // The control: it is a whole bundle for the attacker's key. The operator's key refuses it.
    let run = fleet.operator.verify(&other.public, &resigned)?;
    assert_eq!(run.code, Some(0), "the attacker's key:\n{}", run.stderr);
    let run = fleet.verify(&resigned)?;
    assert!(run.refused(), "{:?}\n{}", run.code, run.stdout);
    assert!(run.reason_holds(&["manifest.json"]), "{}", run.stderr);
    Ok(())
}

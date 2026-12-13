//! Story 4.5 `armoury bundle verify` tests (no database; a created fleet bundle, the pinned cosign):
//! a changed byte in any entry's data, another key and a signed manifest that breaks a rule each fail
//! (architecture "Offline feed bundles", items 2, 3 and 7); `bundle_verify_tar` has the tar file's bytes.

use std::{
    path::Path,
    process::{Command, Stdio},
};

use serde_json::Value;

use crate::blackbox::{
    TestResult,
    bundle::{
        Fleet, KeyPair,
        archive::{ENTRIES, Entry, SIGNATURE, entry_like, raw, verified, written},
        cosign,
    },
    secret,
};

/// The Sigstore bundle of `manifest`, signed in `folder` with `keys` as architecture item 6 signs.
fn signature_of(folder: &Path, keys: &KeyPair, manifest: &[u8]) -> TestResult<Vec<u8>> {
    std::fs::write(folder.join("manifest.json"), manifest)?;
    let signing = Command::new(cosign()?)
        .env_clear()
        .env("HOME", folder)
        .env("COSIGN_PASSWORD", &keys.password)
        .current_dir(folder)
        .args(["sign-blob", "--key"])
        .arg(&keys.private)
        .args([
            "--use-signing-config=false",
            "--tlog-upload=false",
            "--bundle",
            SIGNATURE,
            "manifest.json",
        ])
        .stdin(Stdio::null())
        .output()?;
    if !signing.status.success() {
        let stderr = String::from_utf8_lossy(&signing.stderr);
        return Err(format!("cosign sign-blob: {stderr}").into());
    }
    // As `bundle create` writes it: some cosign binaries add a space after a comma, and no value
    // holds one. Not through `serde_json::Value`, which puts the keys in another order.
    let mut signature = std::fs::read(folder.join(SIGNATURE))?;
    signature.retain(|byte| !byte.is_ascii_whitespace());
    Ok(signature)
}

/// How one byte is changed.
type Change = fn(u8) -> u8;

/// The public-key hint of a Sigstore bundle.
fn hint_of(signature: &[u8]) -> TestResult<String> {
    let signature: Value = serde_json::from_slice(signature)?;
    let hint = signature["verificationMaterial"]["publicKey"]["hint"].as_str();
    Ok(hint.ok_or("a signature without a hint")?.to_owned())
}

/// `byte` with its lowest bit flipped.
fn flipped(byte: u8) -> u8 {
    byte ^ 1
}

/// Another character of the base64 alphabet, so the signature value stays canonical base64.
fn other_base64(byte: u8) -> u8 {
    if byte == b'B' { b'C' } else { b'B' }
}

/// Each byte position to change in `entry` and how: its first, middle and last byte; in the signature
/// also one byte of each field, with the two that `cosign verify-blob` does not check (probe 2026-12-12).
fn positions(entry: &Entry) -> TestResult<Vec<(usize, Change)>> {
    let size = entry.bytes.len();
    assert!(size > 0, "{} is empty", entry.path);
    let mut positions: Vec<(usize, Change)> = Vec::new();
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
            // Still canonical base64 and the right digest: only cosign's verdict refuses it.
            (
                within(&message["signature"], &middle)?,
                other_base64 as Change,
            ),
            (within(&signature["mediaType"], &version)?, flipped),
            // cosign does not compare the hint with the key.
            (within(&material["hint"], &middle)?, flipped),
            (
                within(&message["messageDigest"]["digest"], &middle)?,
                flipped,
            ),
        ]);
    }
    positions.extend([
        (0, flipped as Change),
        (size / 2, flipped),
        (size - 1, flipped),
    ]);
    // Stable: at a shared position the field's own change, pushed first, is kept.
    positions.sort_by_key(|(at, _)| *at);
    positions.dedup_by_key(|(at, _)| *at);
    Ok(positions)
}

#[test]
fn any_changed_byte_fails_verification() -> TestResult {
    let fleet = Fleet::create("tampered")?;
    let (tar, entries) = verified(&fleet)?;
    let changed = fleet.operator.work.path.join("changed.tar");
    let mut runs = 0;
    for entry in &entries {
        for (at, change) in positions(entry)? {
            let mut bytes = tar.clone();
            bytes[entry.data_at + at] = change(bytes[entry.data_at + at]);
            std::fs::write(&changed, bytes)?;
            let run = fleet.verify(&changed)?;
            let what = format!("byte {at} of {} changed", entry.path);
            assert!(run.refused(), "{what}: {:?}\n{}", run.code, run.stdout);
            // The reason names the entry; the signature is checked before the manifest is read.
            let named = match entry.path.as_str() {
                "manifest.json" | SIGNATURE => {
                    "manifest.json: its signature does not verify".to_owned()
                }
                path => format!("{path}: its size or SHA-256 is not the manifest's"),
            };
            let reason = matches!(run.reasons().as_slice(), [reason] if reason.starts_with(&named));
            assert!(reason, "{what}: {named}:\n{}", run.stderr);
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
    let signature = signature_of(&signed, &other, &entries[0].bytes)?;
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

    // The attacker's signature with the operator's hint (no secret): only cosign's verdict refuses it.
    let text = std::str::from_utf8(&signature)?;
    let (theirs, ours) = (hint_of(&signature)?, hint_of(&entries[1].bytes)?);
    assert_eq!(text.matches(&theirs).count(), 1, "{text}");
    let hinted = text.replacen(&theirs, &ours, 1);
    let replaced = entry_like(
        &entries[1],
        SIGNATURE.as_bytes(),
        tar::EntryType::Regular,
        hinted.as_bytes(),
    )?;
    parts[1] = &replaced;
    let run = fleet.verify(&written(folder, &parts)?)?;
    assert!(run.refused(), "{:?}\n{}", run.code, run.stdout);
    let cosign_refused = matches!(run.reasons().as_slice(), [reason]
        if reason.starts_with("manifest.json: its signature does not verify")
            && reason.contains(": cosign: the tool exited with status"));
    assert!(cosign_refused, "cosign's own reason:\n{}", run.stderr);
    Ok(())
}

#[test]
fn a_signed_manifest_that_breaks_a_rule_fails() -> TestResult {
    let fleet = Fleet::create("signedrule")?;
    let (tar, entries) = verified(&fleet)?;
    let folder = &fleet.operator.work.path;
    let signed = fleet.operator.work.folder("signed")?;
    let manifest = std::str::from_utf8(&entries[0].bytes)?;
    // The operator's own key signs `manifest`; the bundle holds it in place of the first two entries.
    let resigned = |manifest: &str| -> TestResult<_> {
        let signature = signature_of(&signed, &fleet.operator.keys, manifest.as_bytes())?;
        let regular = tar::EntryType::Regular;
        let first = entry_like(&entries[0], b"manifest.json", regular, manifest.as_bytes())?;
        let second = entry_like(&entries[1], SIGNATURE.as_bytes(), regular, &signature)?;
        let mut parts: Vec<&[u8]> = entries.iter().map(|entry| raw(&tar, entry)).collect();
        parts[0] = &first;
        parts[1] = &second;
        fleet.verify(&written(folder, &parts)?)
    };
    // The control: the unchanged manifest, signed again in the same way, verifies.
    let run = resigned(manifest)?;
    assert_eq!(run.code, Some(0), "the same manifest:\n{}", run.stderr);
    // At the cap: the same manifest with spaces after it to exactly 1 MiB also verifies.
    let padded = manifest.to_owned() + &" ".repeat((1 << 20) - manifest.len());
    assert_eq!(padded.len(), 1 << 20);
    let run = resigned(&padded)?;
    assert_eq!(run.code, Some(0), "a 1 MiB manifest:\n{}", run.stderr);

    // Each case: the text that changes (`created_at` stays, as the header time), and its reason.
    let cases: [(&str, &str, &str, &[&str]); 3] = [
        (
            "format version 2",
            "\"format_version\": 1,",
            "\"format_version\": 2,",
            &["format version 2"],
        ),
        (
            "an unknown field",
            "\"format_version\": 1,",
            "\"format_version\": 1,\n  \"imported\": true,",
            &["unknown field", "imported"],
        ),
        (
            "an unknown component",
            "\"name\": \"kev\",",
            "\"name\": \"eol\",",
            &["its components", "eol"],
        ),
    ];
    for (what, from, to, reason) in cases {
        assert_eq!(manifest.matches(from).count(), 1, "{what}: {manifest}");
        let run = resigned(&manifest.replacen(from, to, 1))?;
        assert!(run.refused(), "{what}: {:?}\n{}", run.code, run.stderr);
        let parts = [&["manifest.json: "], reason].concat();
        assert!(run.reason_holds(&parts), "{what}:\n{}", run.stderr);
    }
    Ok(())
}

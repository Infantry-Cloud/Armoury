//! Story 4.5 `armoury bundle verify` tests (no database; a created fleet bundle, the pinned cosign):
//! a changed byte in any entry, an added, removed or repeated entry, and another key each fail
//! verification (architecture "Offline feed bundles", items 2 and 7).

use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use serde_json::Value;

use crate::blackbox::{
    TestResult,
    bundle::{
        Fleet, KeyPair,
        archive::{Entry, entries},
        cosign,
    },
    secret,
};

const SIGNATURE: &str = "manifest.json.sigstore.json";
/// The entries of a fleet bundle: the manifest, its signature and six component files.
const ENTRIES: usize = 8;
const BLOCK: usize = 512;

/// The created bundle and its entries, after the control: the bundle as created verifies.
fn verified(fleet: &Fleet) -> TestResult<(Vec<u8>, Vec<Entry>)> {
    let run = fleet.verify(&fleet.bundle)?;
    assert_eq!(run.code, Some(0), "the created bundle:\n{}", run.stderr);
    let tar = std::fs::read(&fleet.bundle)?;
    let entries = entries(&tar)?;
    assert_eq!(entries.len(), ENTRIES);
    Ok((tar, entries))
}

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

/// The whole of `entry` in the tar file: its header and its data blocks.
fn raw<'a>(tar: &'a [u8], entry: &Entry) -> &'a [u8] {
    let blocks = entry.bytes.len().div_ceil(BLOCK);
    &tar[entry.header_at..entry.data_at + blocks * BLOCK]
}

/// An entry with the header of `model` but this raw `name`, `kind` and `data`.
fn entry_like(
    model: &Entry,
    name: &[u8],
    kind: tar::EntryType,
    data: &[u8],
) -> TestResult<Vec<u8>> {
    let mut header = model.header.clone();
    let field = &mut header.as_old_mut().name;
    field.fill(0);
    field[..name.len()].copy_from_slice(name);
    header.set_entry_type(kind);
    header.set_size(data.len() as u64);
    if kind == tar::EntryType::Symlink {
        header.set_link_name("manifest.json")?;
    }
    header.set_cksum();
    let mut bytes = header.as_bytes().to_vec();
    bytes.extend_from_slice(data);
    bytes.resize(BLOCK + data.len().div_ceil(BLOCK) * BLOCK, 0);
    Ok(bytes)
}

/// Writes a tar file of `parts` with its end blocks; gives its path.
fn written(folder: &Path, parts: &[&[u8]]) -> TestResult<PathBuf> {
    let mut bytes = parts.concat();
    bytes.resize(bytes.len() + 2 * BLOCK, 0);
    let path = folder.join("entries.tar");
    std::fs::write(&path, bytes)?;
    Ok(path)
}

#[test]
fn an_added_removed_or_repeated_entry_fails() -> TestResult {
    let fleet = Fleet::create("entries")?;
    let (tar, entries) = verified(&fleet)?;
    let folder = &fleet.operator.work.path;
    let parts: Vec<&[u8]> = entries.iter().map(|entry| raw(&tar, entry)).collect();
    // The control: the same entries, put together again, verify.
    let run = fleet.verify(&written(folder, &parts)?)?;
    assert_eq!(run.code, Some(0), "the same entries:\n{}", run.stderr);

    let kev = entries
        .iter()
        .position(|entry| entry.path.starts_with("components/kev/"))
        .ok_or("the bundle has a KEV file")?;
    let model = &entries[kev];
    let without = |index: usize| -> Vec<&[u8]> {
        let mut parts = parts.clone();
        parts.remove(index);
        parts
    };
    let with = |extra: &'_ [u8]| -> Vec<Vec<u8>> {
        parts
            .iter()
            .map(|part| part.to_vec())
            .chain([extra.to_vec()])
            .collect()
    };
    let regular = tar::EntryType::Regular;
    let added = entry_like(model, b"components/kev/extra.json", regular, b"{}")?;
    let link = entry_like(model, b"components/kev/link", tar::EntryType::Symlink, b"")?;
    let parent = entry_like(model, b"components/../outside", regular, b"{}")?;
    let absolute = entry_like(model, b"/outside", regular, b"{}")?;
    // Each case and the entry that its reason names.
    let cases: [(&str, Vec<Vec<u8>>, &str); 7] = [
        (
            "a component file removed",
            without(kev).iter().map(|part| part.to_vec()).collect(),
            &model.path,
        ),
        (
            "the signature removed",
            without(1).iter().map(|part| part.to_vec()).collect(),
            SIGNATURE,
        ),
        ("a component file repeated", with(parts[kev]), &model.path),
        (
            "a file that the manifest does not list",
            with(&added),
            "components/kev/extra.json",
        ),
        ("a link", with(&link), "components/kev/link"),
        ("a path with `..`", with(&parent), "components/../outside"),
        ("an absolute path", with(&absolute), "/outside"),
    ];
    for (what, parts, named) in &cases {
        let parts: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
        let run = fleet.verify(&written(folder, &parts)?)?;
        assert!(run.refused(), "{what}: {:?}\n{}", run.code, run.stdout);
        assert!(run.reason_holds(&[named]), "{what}:\n{}", run.stderr);
    }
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
    let signature = std::fs::read(signed.join(SIGNATURE))?;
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

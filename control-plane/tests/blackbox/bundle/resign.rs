//! Bundles signed again after a change: the Sigstore bundle of a manifest, as `bundle create` signs
//! it, and a bundle whose end-of-life document fails validation under a valid signature (Story 4.9).

use std::{
    path::Path,
    process::{Command, Stdio},
};

use tar::EntryType::Regular;

use super::{
    KeyPair,
    archive::{BLOCK, SIGNATURE, entries, entry_like, raw},
    cosign,
};
use crate::blackbox::{TestResult, feed_archives::sha256_hex};

/// The Sigstore bundle of `manifest`, signed in `folder` with `keys` as architecture item 6 signs.
pub fn signature_of(folder: &Path, keys: &KeyPair, manifest: &[u8]) -> TestResult<Vec<u8>> {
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

/// `bundle` with its end-of-life document at schema 2.0.0 (same size), its manifest's checksum to
/// match, and the manifest signed again in `folder` with `keys`: only the document's validation fails.
pub fn end_of_life_schema_two(bundle: &Path, folder: &Path, keys: &KeyPair) -> TestResult<Vec<u8>> {
    let mut tar = std::fs::read(bundle)?;
    let found = entries(&tar)?;
    let [manifest, signature, files @ ..] = found.as_slice() else {
        return Err("a bundle without a manifest and its signature".into());
    };
    let document = files
        .iter()
        .find(|entry| entry.path.starts_with("components/end_of_life/"))
        .ok_or("a bundle without an end-of-life file")?;
    let (from, to) = (
        "\"schema_version\": \"1.2.1\"",
        "\"schema_version\": \"2.0.0\"",
    );
    let changed = std::str::from_utf8(&document.bytes)?.replacen(from, to, 1);
    let checksums = (sha256_hex(&document.bytes), sha256_hex(changed.as_bytes()));
    let listed = std::str::from_utf8(&manifest.bytes)?.replacen(&checksums.0, &checksums.1, 1);
    if changed.as_bytes() == document.bytes || listed.as_bytes() == manifest.bytes {
        return Err(format!("no schema_version 1.2.1 or checksum in {}", document.path).into());
    }
    for (entry, bytes) in [
        (document, changed.as_bytes()),
        (manifest, listed.as_bytes()),
    ] {
        tar[entry.data_at..entry.data_at + bytes.len()].copy_from_slice(bytes);
    }
    let signed = signature_of(folder, keys, listed.as_bytes())?;
    let mut rebuilt = raw(&tar, manifest).to_vec();
    rebuilt.extend(entry_like(
        signature,
        SIGNATURE.as_bytes(),
        Regular,
        &signed,
    )?);
    for entry in files {
        rebuilt.extend_from_slice(raw(&tar, entry));
    }
    rebuilt.resize(rebuilt.len() + 2 * BLOCK, 0);
    Ok(rebuilt)
}

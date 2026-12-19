//! The entries of a bundle's tar file, its manifest and components, the layout that every bundle has,
//! the members of a zip in it, and tar files put together from entries.

use std::{
    io::{Cursor, Read},
    path::{Path, PathBuf},
};

use jiff::Timestamp;
use serde_json::Value;

use super::Fleet;
use crate::blackbox::{TestResult, feed_archives::sha256_hex};

/// The entries of a fleet bundle: the manifest, its signature and seven component files.
pub const ENTRIES: usize = 9;
pub const BLOCK: usize = 512;
/// The second entry: the Sigstore bundle of the manifest.
pub const SIGNATURE: &str = "manifest.json.sigstore.json";
/// The components in their bundle order.
const COMPONENTS: [&str; 6] = ["grype_db", "kev", "epss", "cve_list", "osv", "end_of_life"];

/// One entry of a bundle's tar file.
pub struct Entry {
    pub path: String,
    /// True for a regular file.
    pub regular: bool,
    pub bytes: Vec<u8>,
    pub header: tar::Header,
    /// Where its header and its data start in the tar file.
    pub header_at: usize,
    pub data_at: usize,
}

/// The entries of `tar`, in archive order.
pub fn entries(tar: &[u8]) -> TestResult<Vec<Entry>> {
    let mut archive = tar::Archive::new(Cursor::new(tar));
    let mut found = Vec::new();
    for entry in archive.entries()? {
        let mut entry = entry?;
        let mut bytes = Vec::new();
        let header = entry.header().clone();
        let (header_at, data_at) = (entry.raw_header_position(), entry.raw_file_position());
        let path = String::from_utf8(entry.path_bytes().into_owned())?;
        entry.read_to_end(&mut bytes)?;
        found.push(Entry {
            path,
            regular: header.entry_type() == tar::EntryType::Regular,
            bytes,
            header,
            header_at: usize::try_from(header_at)?,
            data_at: usize::try_from(data_at)?,
        });
    }
    Ok(found)
}

/// The members of a zip, in archive order.
pub fn zip_members(bytes: &[u8]) -> TestResult<Vec<(String, Vec<u8>)>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
    let mut members = Vec::new();
    for index in 0..zip.len() {
        let mut member = zip.by_index(index)?;
        let name = member.name()?.into_owned();
        let mut content = Vec::new();
        member.read_to_end(&mut content)?;
        members.push((name, content));
    }
    Ok(members)
}

/// The bundle's `manifest.json`.
pub fn manifest(entries: &[Entry]) -> TestResult<Value> {
    let entry = entries
        .iter()
        .find(|entry| entry.path == "manifest.json")
        .ok_or("the bundle has no manifest.json")?;
    Ok(serde_json::from_slice(&entry.bytes)?)
}

/// The manifest's component `name`.
pub fn component<'a>(manifest: &'a Value, name: &str) -> TestResult<&'a Value> {
    manifest["components"]
        .as_array()
        .and_then(|components| components.iter().find(|found| found["name"] == name))
        .ok_or_else(|| format!("the manifest has no component {name}: {manifest}").into())
}

/// The content of the one file of component `name`.
pub fn only_file<'a>(entries: &'a [Entry], manifest: &Value, name: &str) -> TestResult<&'a [u8]> {
    let files = component(manifest, name)?["files"]
        .as_array()
        .ok_or_else(|| format!("{name} lists no files"))?;
    let [file] = files.as_slice() else {
        return Err(format!("{name} lists {} files, not one", files.len()).into());
    };
    entries
        .iter()
        .find(|entry| file["path"] == entry.path.as_str())
        .map(|entry| entry.bytes.as_slice())
        .ok_or_else(|| format!("the bundle has no entry {}", file["path"]).into())
}

/// Each file that the manifest lists, in its order: path, size and checksum.
pub fn listed_files(manifest: &Value) -> Vec<(String, u64, String)> {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    manifest["components"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|component| component["files"].as_array().into_iter().flatten())
        .map(|file| {
            (
                text(&file["path"]),
                file["size"].as_u64().unwrap_or(u64::MAX),
                text(&file["checksum"]),
            )
        })
        .collect()
}

/// The same facts of each tar entry after the manifest and its signature.
pub fn carried_files(entries: &[Entry]) -> Vec<(String, u64, String)> {
    entries
        .iter()
        .skip(2)
        .map(|entry| {
            (
                entry.path.clone(),
                entry.bytes.len() as u64,
                format!("sha256:{}", sha256_hex(&entry.bytes)),
            )
        })
        .collect()
}

/// The checks that hold for every bundle: the entry order, regular files only, the manifest's own
/// fields, the six components with their facts, and each listed file equal to its entry.
pub fn assert_layout(entries: &[Entry], manifest: &Value, files: usize) {
    let paths: Vec<&str> = entries.iter().map(|entry| entry.path.as_str()).collect();
    assert_eq!(
        paths.get(..2),
        Some(["manifest.json", SIGNATURE].as_slice()),
        "{paths:?}"
    );
    assert!(entries.iter().all(|entry| entry.regular), "{paths:?}");
    let mut fields: Vec<&str> = manifest
        .as_object()
        .into_iter()
        .flat_map(|fields| fields.keys().map(String::as_str))
        .collect();
    fields.sort_unstable();
    assert_eq!(
        fields,
        [
            "components",
            "created_at",
            "created_by",
            "format",
            "format_version",
            "scope"
        ]
    );
    assert_eq!(manifest["format"], "armoury-feed-bundle");
    assert_eq!(manifest["format_version"], 1);
    let time = |value: &Value| {
        value
            .as_str()
            .and_then(|text| text.parse::<Timestamp>().ok())
    };
    let created_at = time(&manifest["created_at"]);
    assert!(created_at.is_some(), "{manifest}");
    // `assert_layout` runs after `create` has exited; a manifest time is rounded to the second.
    let latest = Timestamp::now() + jiff::SignedDuration::from_secs(1);
    let created_by = manifest["created_by"].as_str().unwrap_or_default();
    assert!(
        created_by.contains(env!("CARGO_PKG_VERSION")),
        "created_by {created_by:?} holds the armoury version"
    );
    let components = manifest["components"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let names: Vec<&str> = components
        .iter()
        .filter_map(|component| component["name"].as_str())
        .collect();
    assert_eq!(names, COMPONENTS);
    for component in &components {
        let name = component["name"].as_str().unwrap_or_default();
        assert!(time(&component["published"]).is_some(), "{component}");
        // Retrieved during this run: after the manifest's start, not before.
        let retrieved_at = time(&component["retrieved_at"]);
        assert!(
            retrieved_at
                .is_some_and(|at| created_at.is_some_and(|start| start <= at) && at <= latest),
            "{name}: retrieved_at within the run, from {created_at:?} to {latest}: {component}"
        );
        let within = format!("components/{name}/");
        let all_within = component["files"].as_array().is_some_and(|files| {
            files.iter().all(|file| {
                file["path"]
                    .as_str()
                    .is_some_and(|path| path.starts_with(&within))
            })
        });
        assert!(
            all_within,
            "each file of {name} is below {within}: {component}"
        );
    }
    let listed = listed_files(manifest);
    assert_eq!(listed.len(), files, "{listed:?}");
    assert_eq!(listed, carried_files(entries));
}

/// The created bundle and its entries, after the control: the bundle as created verifies.
pub fn verified(fleet: &Fleet) -> TestResult<(Vec<u8>, Vec<Entry>)> {
    let run = fleet.verify(&fleet.bundle)?;
    assert_eq!(run.code, Some(0), "the created bundle:\n{}", run.stderr);
    let tar = std::fs::read(&fleet.bundle)?;
    let entries = entries(&tar)?;
    assert_eq!(entries.len(), ENTRIES);
    Ok((tar, entries))
}

/// The whole of `entry` in the tar file: its header and its data blocks.
pub fn raw<'a>(tar: &'a [u8], entry: &Entry) -> &'a [u8] {
    let blocks = entry.bytes.len().div_ceil(BLOCK);
    &tar[entry.header_at..entry.data_at + blocks * BLOCK]
}

/// An entry with the header of `model` but this raw `name`, `kind` and `data`.
pub fn entry_like(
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
pub fn written(folder: &Path, parts: &[&[u8]]) -> TestResult<PathBuf> {
    let mut bytes = parts.concat();
    bytes.resize(bytes.len() + 2 * BLOCK, 0);
    let path = folder.join("entries.tar");
    std::fs::write(&path, bytes)?;
    Ok(path)
}

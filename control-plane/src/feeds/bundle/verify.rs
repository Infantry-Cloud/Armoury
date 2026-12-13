//! `armoury bundle verify` (architecture "Offline feed bundles", items 2 and 7): one pass over the tar
//! file, then the cosign signature of the manifest, the manifest rules, each file's size and SHA-256
//! and the exact entry set. Story 4.6 runs the same check before an import.

use std::{
    collections::{HashMap, HashSet},
    io::{BufReader, Read},
    path::Path,
};

use sha2::{Digest, Sha256};

use super::{
    Error, create,
    manifest::{MANIFEST, MANIFEST_LIMIT, Manifest, SIGNATURE, time},
    run_folder,
};
use crate::signing::{Cosign, SIGNATURE_LIMIT};

/// The manifest, its signature and at most a few dozen component files.
const MAX_ENTRIES: usize = 256;
const RUN_FOLDER: &str = "armoury-bundle-verify-";
const BLOCK: usize = 512;

/// One component entry as the tar file holds it.
struct Seen {
    path: String,
    size: u64,
    checksum: String,
}

/// What one pass over the tar file read.
pub(super) struct Entries {
    manifest: Vec<u8>,
    signature: Vec<u8>,
    files: Vec<Seen>,
    /// The time in the first header, which must be the manifest's `created_at`.
    mtime: i64,
}

/// The manifest of `bundle` when every byte of it checks out against `public` (a PEM public key).
pub async fn verify(cosign: &Cosign, public: &Path, bundle: &Path) -> Result<Manifest, Error> {
    let path = bundle.to_path_buf();
    let read = tokio::task::spawn_blocking(move || read_entries(&path))
        .await
        .map_err(|error| Error::Entry(bundle.display().to_string(), error.to_string()))??;
    let at_manifest = |reason: String| Error::Entry(MANIFEST.to_owned(), reason);
    let folder = run_folder(&cosign.scratch, RUN_FOLDER)
        .map_err(|reason| at_manifest(format!("the scratch folder: {reason}")))?;
    let (manifest_file, signature) = (folder.path().join(MANIFEST), folder.path().join(SIGNATURE));
    std::fs::write(&manifest_file, &read.manifest)
        .map_err(|error| at_manifest(error.to_string()))?;
    std::fs::write(&signature, &read.signature).map_err(|error| at_manifest(error.to_string()))?;
    cosign
        .verify_blob(public, &manifest_file, &signature)
        .await
        .map_err(|error| {
            at_manifest(format!(
                "its signature does not verify with {}: {error}",
                public.display()
            ))
        })?;
    drop(folder);
    let manifest = Manifest::parse(&read.manifest).map_err(at_manifest)?;
    let created_at = time(&manifest.created_at, "created_at").map_err(at_manifest)?;
    if created_at.as_second() != read.mtime {
        return Err(at_manifest(
            "its tar header time is not its created_at".to_owned(),
        ));
    }
    compare(&manifest, &read.files)?;
    Ok(manifest)
}

/// One pass over the tar file in 512-byte blocks: each header must be the one `create` writes for its
/// path and size, padding zero, and exactly two zero blocks end the bundle.
pub(super) fn read_entries(bundle: &Path) -> Result<Entries, Error> {
    let unreadable = |error: std::io::Error| {
        Error::Entry(
            bundle.display().to_string(),
            format!("it is not a readable tar file: {error}"),
        )
    };
    let file = std::fs::File::open(bundle).map_err(unreadable)?;
    let mut reader = BufReader::new(file);
    let (mut manifest, mut signature, mut mtime) = (None, None, None);
    let mut files = Vec::new();
    let mut paths = HashSet::new();
    let mut block = [0_u8; BLOCK];
    for index in 0_usize..=MAX_ENTRIES {
        reader.read_exact(&mut block).map_err(unreadable)?;
        if block.iter().all(|byte| *byte == 0) {
            return match end_marker(&mut reader) {
                Ok(true) => Ok(Entries {
                    manifest: manifest.ok_or_else(|| missing(MANIFEST))?,
                    signature: signature.ok_or_else(|| missing(SIGNATURE))?,
                    files,
                    mtime: mtime.unwrap_or_default(),
                }),
                Ok(false) => Err(Error::Entry(
                    bundle.display().to_string(),
                    "exactly two zero blocks must end it, after its last entry".to_owned(),
                )),
                Err(error) => Err(unreadable(error)),
            };
        }
        let header = tar::Header::from_byte_slice(&block);
        let path = printable(&header.path_bytes()).ok_or_else(|| {
            Error::Entry(
                format!("entry {index}"),
                "its path is empty or holds a byte outside ASCII 0x21 to 0x7E".to_owned(),
            )
        })?;
        let refuse = |reason: &str| Err(Error::Entry(path.clone(), reason.to_owned()));
        if !header.entry_type().is_file() {
            return refuse("it is not a regular file");
        }
        if !safe(&path) {
            return refuse("its path is absolute, empty or has `.` or `..`");
        }
        if !paths.insert(path.clone()) {
            return refuse("it is repeated");
        }
        if index >= MAX_ENTRIES {
            return refuse("the bundle has too many entries");
        }
        match index {
            0 if path != MANIFEST => {
                return Err(Error::Entry(
                    MANIFEST.to_owned(),
                    format!("it is missing: the first entry is {path}"),
                ));
            }
            1 if path != SIGNATURE => {
                return Err(Error::Entry(
                    SIGNATURE.to_owned(),
                    format!("it is missing: the second entry is {path}"),
                ));
            }
            _ => {}
        }
        let size = header.size().unwrap_or(u64::MAX);
        let first = *mtime.get_or_insert(
            header
                .mtime()
                .ok()
                .and_then(|at| i64::try_from(at).ok())
                .unwrap_or(-1),
        );
        let written = create::header(&path, size, first)
            .map_err(|error| Error::Entry(path.clone(), error.to_string()))?;
        if written.as_bytes()[..] != block[..] {
            return refuse("its tar header is not the one `bundle create` writes");
        }
        let mut data = (&mut reader).take(size);
        let read = match index {
            0 => manifest
                .insert(read_capped(&mut data, MANIFEST_LIMIT, &path)?)
                .len() as u64,
            1 => signature
                .insert(read_capped(&mut data, SIGNATURE_LIMIT, &path)?)
                .len() as u64,
            _ => {
                let (read, checksum) = hashed(&mut data).map_err(unreadable)?;
                files.push(Seen {
                    path: path.clone(),
                    size: read,
                    checksum,
                });
                read
            }
        };
        if read != size {
            return refuse("it is cut short");
        }
        let mut padding = vec![0_u8; padding(size)];
        reader.read_exact(&mut padding).map_err(unreadable)?;
        if padding.iter().any(|byte| *byte != 0) {
            return refuse("its tar padding is not zero");
        }
    }
    Err(Error::Entry(
        bundle.display().to_string(),
        "the bundle has too many entries".to_owned(),
    ))
}

/// The path when each byte is visible ASCII (0x21 to 0x7E, no space), as in every bundle path.
/// NOTE: a control or bidi character in a hostile name could forge or hide text on the terminal.
fn printable(path: &[u8]) -> Option<String> {
    let graphic = !path.is_empty() && path.iter().all(u8::is_ascii_graphic);
    graphic.then(|| String::from_utf8_lossy(path).into_owned())
}

fn missing(path: &str) -> Error {
    Error::Entry(path.to_owned(), "it is missing".to_owned())
}

/// The zero bytes that fill an entry's data to whole blocks.
fn padding(size: u64) -> usize {
    usize::try_from(size % BLOCK as u64).map_or(0, |rest| (BLOCK - rest) % BLOCK)
}

/// After the first zero block: true when exactly one more zero block follows and the file ends
/// there, as `create` writes it (so one bundle is one sequence of bytes).
fn end_marker(reader: &mut impl Read) -> std::io::Result<bool> {
    let mut rest = Vec::with_capacity(BLOCK + 1);
    reader.take(BLOCK as u64 + 1).read_to_end(&mut rest)?;
    Ok(rest.len() == BLOCK && rest.iter().all(|byte| *byte == 0))
}

/// Each listed file is there with its size and SHA-256, in the manifest's order, and nothing else is.
fn compare(manifest: &Manifest, files: &[Seen]) -> Result<(), Error> {
    let seen: HashMap<&str, &Seen> = files
        .iter()
        .map(|file| (file.path.as_str(), file))
        .collect();
    for file in manifest.files() {
        let refuse = |reason: &str| Err(Error::Entry(file.path.clone(), reason.to_owned()));
        match seen.get(file.path.as_str()) {
            None => return refuse("it is missing"),
            Some(found) if found.size != file.size || found.checksum != file.checksum => {
                return refuse("its size or SHA-256 is not the manifest's");
            }
            Some(_) => {}
        }
    }
    let listed: Vec<&str> = manifest.files().map(|file| file.path.as_str()).collect();
    if let Some(extra) = files
        .iter()
        .find(|file| !listed.contains(&file.path.as_str()))
    {
        return Err(Error::Entry(
            extra.path.clone(),
            "the manifest does not list it".to_owned(),
        ));
    }
    if let Some((found, _)) = files
        .iter()
        .zip(&listed)
        .find(|(found, listed)| found.path != **listed)
    {
        return Err(Error::Entry(
            found.path.clone(),
            "it is not in the manifest's order".to_owned(),
        ));
    }
    Ok(())
}

/// A relative path of named parts: no `/` at the start, no empty, `.` or `..` part, no backslash.
fn safe(path: &str) -> bool {
    !path.contains('\\')
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

fn read_capped(entry: &mut impl Read, limit: u64, path: &str) -> Result<Vec<u8>, Error> {
    let mut bytes = Vec::new();
    entry
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| Error::Entry(path.to_owned(), error.to_string()))?;
    if bytes.len() as u64 > limit {
        return Err(Error::Entry(
            path.to_owned(),
            format!("it is larger than {limit} bytes"),
        ));
    }
    Ok(bytes)
}

/// The entry's size and `sha256:<hex>`, streamed.
fn hashed(entry: &mut impl Read) -> std::io::Result<(u64, String)> {
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; 1 << 16];
    let mut size = 0_u64;
    loop {
        let read = entry.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        size += read as u64;
        hasher.update(&buffer[..read]);
    }
    Ok((size, format!("sha256:{}", hex::encode(hasher.finalize()))))
}

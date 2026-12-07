//! Package archives: the feed checksum, a safe unpack (tar.gz, zip) that creates no link, and lock files.

use std::{
    fs::File,
    io::{Read, Write},
    path::{Component, Path, PathBuf},
    sync::atomic::AtomicBool,
};

use aws_lc_rs::digest;

use limits::{Budget, declared, too_large, too_many};
pub use limits::{Limits, bytes};

/// A zip link's target is its content; a longer one is no path.
const MAX_LINK: u64 = 4096;
/// Lock files that pin a package's dependency versions, in its root folder.
const LOCK_FILES: [&str; 10] = [
    "package-lock.json",
    "npm-shrinkwrap.json",
    "yarn.lock",
    "pnpm-lock.yaml",
    "poetry.lock",
    "Pipfile.lock",
    "uv.lock",
    "pdm.lock",
    "Cargo.lock",
    "go.mod",
];
/// The caveat of an SBOM whose dependency versions are not exact.
pub const NO_LOCK_FILE: &str = "no_lock_file";

/// How an archive is packed; a JAR (SBOM'd whole) and a POM are not unpacked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    TarGz,
    Zip,
    Jar,
    Pom,
}

/// A feed checksum (`sha512:`, `sha1:` or `sha256:` and hex) and the hash that checks it.
pub struct Checksum {
    expected: String,
    context: digest::Context,
}

impl Checksum {
    /// None for a digest in no known form.
    pub fn new(digest_text: &str) -> Option<Self> {
        let (name, hex) = digest_text.split_once(':')?;
        let algorithm = match name {
            "sha512" => &digest::SHA512,
            "sha256" => &digest::SHA256,
            "sha1" => &digest::SHA1_FOR_LEGACY_USE_ONLY,
            _ => return None,
        };
        Some(Self {
            expected: hex.to_owned(),
            context: digest::Context::new(algorithm),
        })
    }

    pub fn update(&mut self, bytes: &[u8]) {
        self.context.update(bytes);
    }

    pub fn matches(self) -> bool {
        hex::encode(self.context.finish().as_ref()) == self.expected
    }
}

/// Unpacks `archive` into the new folder `into`; Err names why the archive is refused. `stop`
/// ends it between entries, as the attempt that started it may be gone.
pub fn unpack(
    archive: &Path,
    format: Format,
    into: &Path,
    limits: &Limits,
    stop: &AtomicBool,
) -> Result<(), String> {
    let refused = |format: Format| Err(format!("a {format:?} file is not unpacked"));
    if matches!(format, Format::Jar | Format::Pom) {
        return refused(format);
    }
    let open = || File::open(archive).map_err(|error| format!("the archive did not open: {error}"));
    if format == Format::TarGz {
        declared(open()?, limits, stop)?;
    }
    std::fs::create_dir(into).map_err(|error| format!("the folder was not created: {error}"))?;
    let file = open()?;
    let mut budget = Budget::new(limits, stop);
    match format {
        Format::TarGz => {
            let mut tar = tar::Archive::new(flate2::read::MultiGzDecoder::new(file));
            let entries = tar.entries().map_err(unreadable)?;
            for entry in entries {
                let mut entry = entry.map_err(unreadable)?;
                budget.entry()?;
                let path = entry.path().map_err(unreadable)?.into_owned();
                let kind = entry.header().entry_type();
                if kind.is_symlink() || kind.is_hard_link() {
                    let target = entry.link_name().map_err(unreadable)?.unwrap_or_default();
                    link(&path, &target, kind.is_hard_link())?;
                } else if kind.is_dir() {
                    directory(into, &path)?;
                } else if kind.is_file() || kind == tar::EntryType::Continuous {
                    write(into, &path, &mut entry, &mut budget)?;
                }
            }
        }
        Format::Jar | Format::Pom => return refused(format),
        Format::Zip => {
            let mut zip = zip::ZipArchive::new(file).map_err(unreadable)?;
            if zip.len() > limits.entries {
                return Err(too_many(limits));
            }
            for index in 0..zip.len() {
                let mut entry = zip.by_index(index).map_err(unreadable)?;
                budget.entry()?;
                let path = PathBuf::from(entry.name().map_err(unreadable)?.as_ref());
                if entry.is_symlink() {
                    let mut target = String::new();
                    entry
                        .by_ref()
                        .take(MAX_LINK)
                        .read_to_string(&mut target)
                        .map_err(unreadable)?;
                    link(&path, Path::new(&target), false)?;
                } else if entry.is_dir() {
                    directory(into, &path)?;
                } else {
                    write(into, &path, &mut entry, &mut budget)?;
                }
            }
        }
    }
    Ok(())
}

/// The unpacked root: the end of the archive's chain of single top folders (npm `package/`, an
/// sdist's, a Go zip's `<host>/<path>@<version>/`), else the folder.
pub fn package_root(source: &Path) -> PathBuf {
    let mut root = source.to_owned();
    loop {
        let entries: Vec<_> = std::fs::read_dir(&root)
            .map(|entries| entries.flatten().collect())
            .unwrap_or_default();
        match entries.as_slice() {
            [only] if only.file_type().is_ok_and(|kind| kind.is_dir()) => root = only.path(),
            _ => return root,
        }
    }
}

/// The SBOM caveats of an unpacked package: `no_lock_file` without a lock file in its root.
pub fn caveats(source: &Path) -> Vec<String> {
    let root = package_root(source);
    if LOCK_FILES.iter().any(|name| root.join(name).is_file()) {
        Vec::new()
    } else {
        vec![NO_LOCK_FILE.to_owned()]
    }
}

fn unreadable(error: impl std::fmt::Display) -> String {
    format!("the archive is not readable: {error}")
}

/// The entry's path inside the folder; an absolute or `..` path is refused.
fn inside(path: &Path) -> Result<PathBuf, String> {
    let mut clean = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => clean.push(part),
            Component::CurDir => {}
            _ => {
                return Err(format!("the entry {} leaves the folder", path.display()));
            }
        }
    }
    Ok(clean)
}

/// A link is never created; one whose target leaves the folder refuses the archive.
fn link(path: &Path, target: &Path, hard: bool) -> Result<(), String> {
    let entry = inside(path)?;
    // A symlink resolves from its own folder, a hard link from the archive root.
    let mut resolved: Vec<_> = if hard {
        Vec::new()
    } else {
        entry
            .parent()
            .map_or_else(Vec::new, |parent| parent.components().collect())
    };
    for component in target.components() {
        let leaves = match component {
            Component::Normal(_) => {
                resolved.push(component);
                false
            }
            Component::CurDir => false,
            Component::ParentDir => resolved.pop().is_none(),
            Component::RootDir | Component::Prefix(_) => true,
        };
        if leaves {
            return Err(format!(
                "the link {} -> {} leaves the folder",
                path.display(),
                target.display()
            ));
        }
    }
    Ok(())
}

fn directory(into: &Path, path: &Path) -> Result<(), String> {
    let folder = into.join(inside(path)?);
    std::fs::create_dir_all(&folder).map_err(|error| written(path, &error))
}

/// Writes one file; past the unpacked budget the archive is refused.
fn write(
    into: &Path,
    path: &Path,
    content: &mut impl Read,
    budget: &mut Budget<'_>,
) -> Result<(), String> {
    let relative = inside(path)?;
    if relative.as_os_str().is_empty() {
        return Ok(());
    }
    let file = into.join(&relative);
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).map_err(|error| written(path, &error))?;
    }
    let mut out = File::create(&file).map_err(|error| written(path, &error))?;
    let left = budget.limits.unpacked.saturating_sub(budget.bytes);
    let copied = std::io::copy(&mut content.take(left + 1), &mut out)
        .map_err(|error| written(path, &error))?;
    out.flush().map_err(|error| written(path, &error))?;
    if copied > left {
        return Err(too_large(budget.limits));
    }
    budget.bytes += copied;
    Ok(())
}

fn written(path: &Path, error: &std::io::Error) -> String {
    format!("unpacking {} failed: {error}", path.display())
}

mod limits;
#[cfg(test)]
mod tests;

//! Run folders: one private folder per tool run (its HOME, TMPDIR and files), removed after it.

use std::path::{Path, PathBuf};

use uuid::Uuid;

use super::Error;

/// A folder `<parent>/<prefix><uuid>` with mode 0700, removed on drop.
#[derive(Debug)]
pub struct RunFolder(PathBuf);

impl RunFolder {
    pub fn create(parent: &Path, prefix: &str) -> Result<Self, Error> {
        use std::os::unix::fs::DirBuilderExt;
        let path = parent.join(format!("{prefix}{}", Uuid::now_v7()));
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&path)
            .map_err(Error::Io)?;
        Ok(Self(path))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for RunFolder {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.0) {
            tracing::warn!(folder = %self.0.display(), %error, "removing a run folder failed");
        }
    }
}

/// Removes the run folders named `<prefix>…` under `parent` that a killed process left behind
/// (SIGKILL, OOM kill); call before the jobs start, so no run of this process is removed.
pub fn sweep(parent: &Path, prefix: &str) -> usize {
    let entries = match std::fs::read_dir(parent) {
        Ok(entries) => entries,
        Err(error) => {
            tracing::warn!(folder = %parent.display(), %error, "listing old run folders failed");
            return 0;
        }
    };
    let mut removed = 0;
    for entry in entries.flatten() {
        if !entry.file_name().to_string_lossy().starts_with(prefix) {
            continue;
        }
        match std::fs::remove_dir_all(entry.path()) {
            Ok(()) => removed += 1,
            Err(error) => {
                tracing::warn!(folder = %entry.path().display(), %error, "removing an old run folder failed");
            }
        }
    }
    if removed > 0 {
        tracing::info!(removed, prefix, folder = %parent.display(), "removed run folders that a killed process left");
    }
    removed
}

/// Stderr without what changes per run: the elapsed-seconds prefix of Syft and Grype (`[0001] `)
/// and the run folder, so every attempt with the same cause gives the same reason.
pub fn steady(stderr: &str, folder: &Path) -> String {
    let unprefixed: Vec<&str> = stderr
        .split('\n')
        .map(|line| {
            line.strip_prefix('[')
                .and_then(|rest| rest.split_once("] "))
                .filter(|(seconds, _)| {
                    !seconds.is_empty() && seconds.bytes().all(|byte| byte.is_ascii_digit())
                })
                .map_or(line, |(_, rest)| rest)
        })
        .collect();
    unprefixed
        .join("\n")
        .replace(&folder.display().to_string(), "<run folder>")
}

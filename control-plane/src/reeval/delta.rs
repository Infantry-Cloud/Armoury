//! The delta between two Grype DBs: `grype db diff -o json <previous> <current>` through `tools`,
//! read as the normalised package keys and vulnerability IDs it names; Armoury never reads the DB.

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    time::Duration,
};

use serde::Deserialize;

use super::Error;
use crate::{
    feeds::{self, Database},
    inventory::{cpe_product, match_keys},
    tools,
};

/// The real diff of two daily DBs took 17.6 min in dev (spec Code Map).
const DIFF_TIMEOUT: Duration = Duration::from_secs(60 * 60);
/// The run folder prefix; `scan::RUN_FOLDER` (`armoury-grype-`) covers it in the start's sweep.
const RUN_FOLDER: &str = "armoury-grype-diff-";
/// A DB version folder keeps its SQLite file here (`<version>/6/vulnerability.db`).
const SCHEMA_FOLDER: &str = "6";

/// What selects stored SBOMs: package keys (`inventory::match_keys`) and vulnerability IDs.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Delta {
    pub keys: Vec<String>,
    pub ids: Vec<String>,
}

/// The diff schema of Grype 0.122.1 (`anchore.io/schema/grype/db-diff/json/0.6.0/results`); another
/// major version could move the fields that select work, so it is refused, never read as empty.
const SCHEMA_PREFIX: &str = "anchore.io/schema/grype/db-diff/json/0.";

/// The parts of Grype's diff document that Armoury reads.
#[derive(Deserialize)]
struct Document {
    schema: String,
    #[serde(default)]
    packages: Vec<PackageDiff>,
    #[serde(default)]
    vulnerabilities: Option<Changes>,
}

/// A package (or CPE) whose matches changed.
#[derive(Deserialize)]
struct PackageDiff {
    #[serde(default)]
    ecosystem: String,
    /// The package name, or the CPE product.
    #[serde(default)]
    name: String,
    #[serde(default)]
    cpe: String,
    #[serde(default)]
    vulnerabilities: Changes,
}

#[derive(Default, Deserialize)]
struct Changes {
    #[serde(default)]
    added: Vec<Id>,
    #[serde(default)]
    modified: Vec<Id>,
    #[serde(default)]
    removed: Vec<Id>,
}

impl Changes {
    fn ids(&self) -> impl Iterator<Item = &str> {
        self.added
            .iter()
            .chain(&self.modified)
            .chain(&self.removed)
            .map(|id| id.id.as_str())
    }
}

#[derive(Deserialize)]
struct Id {
    #[serde(default)]
    id: String,
}

/// Reads a diff document: every package key (a CPE entry also by its CPE's product) and every
/// vulnerability ID of the package and record sections.
#[cfg_attr(not(test), expect(dead_code, reason = "Story 4.15 T8"))]
pub fn parse(bytes: &[u8]) -> Result<Delta, serde_json::Error> {
    let document: Document = serde_json::from_slice(bytes)?;
    if !document.schema.starts_with(SCHEMA_PREFIX) {
        return Err(serde::de::Error::custom(format!(
            "unknown diff schema {:?}",
            document.schema
        )));
    }
    let mut keys = BTreeSet::new();
    let mut ids = BTreeSet::new();
    for package in &document.packages {
        if package.name.is_empty() {
            return Err(serde::de::Error::custom("a changed package has no name"));
        }
        keys.extend(match_keys(&package.name));
        if package.ecosystem == "cpe" {
            keys.extend(
                cpe_product(&package.cpe)
                    .iter()
                    .flat_map(|product| match_keys(product)),
            );
        }
        ids.extend(package.vulnerabilities.ids().map(str::to_owned));
    }
    if let Some(records) = &document.vulnerabilities {
        ids.extend(records.ids().map(str::to_owned));
    }
    keys.remove("");
    ids.remove("");
    Ok(Delta {
        keys: keys.into_iter().collect(),
        ids: ids.into_iter().collect(),
    })
}

/// Runs the diff from `previous` to `current` in its own run folder (its SQLite temp files land in
/// TMPDIR) and gives its JSON output.
#[cfg_attr(not(test), expect(dead_code, reason = "Story 4.15 T8"))]
pub async fn diff(grype: &Path, previous: &Database, current: &Database) -> Result<Vec<u8>, Error> {
    let folder = tools::RunFolder::create(&std::env::temp_dir(), RUN_FOLDER)?;
    let mut env = feeds::db_env(folder.path(), folder.path());
    env.push(("GRYPE_DB_AUTO_UPDATE".to_owned(), "false".to_owned()));
    // TODO: Grype 0.122.1's diff writes to both DBs (`ANALYZE`, DW-179); only the current one is scanned
    // again, so only it is copied. Re-check when the pinned Grype moves past 0.122.1.
    let args = vec![
        "db".to_owned(),
        "diff".to_owned(),
        "-o".to_owned(),
        "json".to_owned(),
        previous.folder.join(SCHEMA_FOLDER).display().to_string(),
        copy(current, folder.path().join("current")).await?,
    ];
    let output = tools::run(tools::Invocation {
        program: grype,
        args,
        env,
        timeout: DIFF_TIMEOUT,
        workdir: folder.path(),
    })
    .await
    .map_err(|error| match error {
        tools::Error::Exit { code, stderr } => tools::Error::Exit {
            code,
            stderr: tools::steady(&stderr, folder.path()),
        },
        other => other,
    })?;
    Ok(output.stdout)
}

/// Copies the files of `db`'s schema folder into `into` and gives the copy's path for Grype.
async fn copy(db: &Database, into: PathBuf) -> Result<String, Error> {
    let from = db.folder.join(SCHEMA_FOLDER);
    let path = into.display().to_string();
    tokio::task::spawn_blocking(move || -> std::io::Result<()> {
        std::fs::create_dir_all(&into)?;
        for entry in std::fs::read_dir(&from)? {
            let entry = entry?;
            if entry.file_type()?.is_file() {
                std::fs::copy(entry.path(), into.join(entry.file_name()))?;
            }
        }
        Ok(())
    })
    .await
    .map_err(|error| Error::Copy(std::io::Error::other(error)))?
    .map_err(Error::Copy)?;
    Ok(path)
}

#[cfg(test)]
mod tests;

//! Feeds capability: the Grype DB, fetched into its own version folder (`<feeds-dir>/grype/<version>/`)
//! and recorded once per version; the current DB is the activated folder with the latest `built`.

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use jiff::Timestamp;
use serde::Deserialize;
use serde_json::json;
use sqlx::PgPool;

use crate::{evidence, inventory::backoff, tools};

/// The default of `ARMOURY_FEEDS_DIR` (the chart's `feeds` emptyDir).
const DEFAULT_DIR: &str = "/var/lib/armoury/feeds";
/// The prefix of a fetch's staging folder in the feeds dir; a start removes those a killed fetch left.
const STAGING: &str = ".staging-";
/// The download is about 3.5 GB unpacked.
const UPDATE_TIMEOUT: Duration = Duration::from_secs(30 * 60);
const STATUS_TIMEOUT: Duration = Duration::from_secs(60);
const ACTOR: &str = "system:feeds";
const AIR_GAPPED_MISSING: &str = "no vulnerability database — import a feed bundle";
const CONNECTED_MISSING: &str = "no vulnerability database yet — the download has not finished";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("feeds store: {0}")]
    Sql(#[from] sqlx::Error),
    #[error("Grype: {0}")]
    Tool(#[from] tools::Error),
    #[error("the feeds folder: {0}")]
    Io(std::io::Error),
    #[error("Grype's DB status is not usable: {0}")]
    Status(String),
}

/// An activated Grype DB: its version and the folder that Grype gets as `GRYPE_DB_CACHE_DIR`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Database {
    pub version: String,
    pub folder: PathBuf,
}

/// What `grype db status -o json` reports.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    #[serde(default)]
    schema_version: String,
    #[serde(default)]
    from: String,
    #[serde(default)]
    built: String,
    #[serde(default)]
    valid: bool,
}

#[derive(Clone, Debug)]
pub struct Feeds {
    /// `<feeds-dir>/grype`.
    root: PathBuf,
    grype: PathBuf,
    air_gapped: bool,
    pool: PgPool,
}

impl Feeds {
    /// Prepares `<dir>/grype`, removes the staging folders of a killed fetch and reports a missing DB.
    pub fn open(dir: &Path, grype: PathBuf, air_gapped: bool, pool: PgPool) -> Result<Self, Error> {
        let root = dir.join("grype");
        std::fs::create_dir_all(&root).map_err(Error::Io)?;
        tools::sweep(&root, STAGING);
        let feeds = Self {
            root,
            grype,
            air_gapped,
            pool,
        };
        match feeds.current()? {
            Some(database) => {
                tracing::info!(version = database.version, "Grype DB present");
            }
            None => tracing::warn!(air_gapped, "{}", feeds.missing_reason()),
        }
        Ok(feeds)
    }

    pub fn air_gapped(&self) -> bool {
        self.air_gapped
    }

    /// Why no scan runs while there is no DB; Story 2.9 shows it as a coverage gap.
    pub fn missing_reason(&self) -> &'static str {
        if self.air_gapped {
            AIR_GAPPED_MISSING
        } else {
            CONNECTED_MISSING
        }
    }

    /// The activated DB with the latest `built`; None before the first one.
    pub fn current(&self) -> Result<Option<Database>, Error> {
        let mut latest: Option<(Timestamp, Database)> = None;
        for entry in std::fs::read_dir(&self.root).map_err(Error::Io)?.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(built) = built(&name) else {
                continue;
            };
            if !entry.path().is_dir() || latest.as_ref().is_some_and(|(at, _)| *at >= built) {
                continue;
            }
            let database = Database {
                version: name,
                folder: entry.path(),
            };
            latest = Some((built, database));
        }
        Ok(latest.map(|(_, database)| database))
    }

    /// Connected mode, at start: fetches the DB when none is present, retrying with backoff.
    pub async fn fetch_until_done(self) {
        let mut failures = 0;
        loop {
            match self.current() {
                Ok(Some(_)) => return,
                Ok(None) => match self.fetch().await {
                    Ok(version) => {
                        tracing::info!(version, "Grype DB downloaded and activated");
                        return;
                    }
                    Err(error) => {
                        failures += 1;
                        let wait = backoff(failures);
                        tracing::warn!(%error, retry_in = ?wait, "fetching the Grype DB failed");
                        tokio::time::sleep(wait).await;
                    }
                },
                Err(error) => {
                    failures += 1;
                    let wait = backoff(failures);
                    tracing::warn!(%error, retry_in = ?wait, "reading the feeds folder failed");
                    tokio::time::sleep(wait).await;
                }
            }
        }
    }

    /// `grype db update` into a staging folder, its status, the record, then the rename into place.
    async fn fetch(&self) -> Result<String, Error> {
        let staging = tools::RunFolder::create(&self.root, STAGING)?;
        let (cache, home) = (staging.path().join("db"), staging.path().join("home"));
        for folder in [&cache, &home] {
            std::fs::create_dir(folder).map_err(Error::Io)?;
        }
        let env = db_env(&cache, &home);
        let run = |args: &[&str], timeout| tools::Invocation {
            program: &self.grype,
            args: args.iter().map(|arg| (*arg).to_owned()).collect(),
            env: env.clone(),
            timeout,
            workdir: &home,
        };
        tools::run(run(&["db", "update"], UPDATE_TIMEOUT))
            .await
            .map_err(|error| steady(error, staging.path()))?;
        let output = tools::run(run(&["db", "status", "-o", "json"], STATUS_TIMEOUT))
            .await
            .map_err(|error| steady(error, staging.path()))?;
        let status: Status = serde_json::from_slice(&output.stdout)
            .map_err(|error| Error::Status(error.to_string()))?;
        let version = version(&status)?;
        // A database blip must not throw away the 3.5 GB download in the staging folder.
        let mut failures = 0;
        while let Err(error) = record(&self.pool, &status, &version).await {
            failures += 1;
            let wait = backoff(failures);
            tracing::warn!(%error, retry_in = ?wait, version, "recording the Grype DB failed; the download is kept");
            tokio::time::sleep(wait).await;
        }
        let target = self.root.join(&version);
        if !target.exists() {
            std::fs::rename(&cache, &target).map_err(Error::Io)?;
        }
        Ok(version)
    }
}

/// `ARMOURY_FEEDS_DIR`, else the chart's `feeds` emptyDir.
pub fn dir_from_env() -> PathBuf {
    std::env::var_os("ARMOURY_FEEDS_DIR")
        .filter(|value| !value.is_empty())
        .map_or_else(|| PathBuf::from(DEFAULT_DIR), PathBuf::from)
}

/// The DB version `<schemaVersion>_<built>` of a valid status.
fn version(status: &Status) -> Result<String, Error> {
    if !status.valid {
        return Err(Error::Status(
            "Grype reports the DB as not valid".to_owned(),
        ));
    }
    let version = format!("{}_{}", status.schema_version, status.built);
    match built(&version) {
        Some(_) if !status.from.is_empty() => Ok(version),
        _ => Err(Error::Status(format!(
            "no schema version, build time or source: {version:?}"
        ))),
    }
}

/// The `built` time of a version folder name like `v6.1.10_2026-12-05T06:20:24Z`; None otherwise.
pub fn built(name: &str) -> Option<Timestamp> {
    let (schema, built) = name.split_once('_')?;
    let numbers: Vec<&str> = schema.strip_prefix('v')?.split('.').collect();
    let numeric = |part: &&str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    if numbers.len() != 3 || !numbers.iter().all(numeric) || !built.ends_with('Z') {
        return None;
    }
    built.parse().ok()
}

/// The environment of a `grype db` run: its own HOME and TMPDIR, no update or age check.
fn db_env(cache: &Path, home: &Path) -> Vec<(String, String)> {
    let home = home.display().to_string();
    [
        ("HOME", home.clone()),
        ("TMPDIR", home),
        ("GRYPE_DB_CACHE_DIR", cache.display().to_string()),
        ("GRYPE_CHECK_FOR_APP_UPDATE", "false".to_owned()),
        ("GRYPE_DB_VALIDATE_AGE", "false".to_owned()),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_owned(), value))
    .collect()
}

fn steady(error: tools::Error, folder: &Path) -> Error {
    Error::Tool(match error {
        tools::Error::Exit { code, stderr } => tools::Error::Exit {
            code,
            stderr: tools::steady(&stderr, folder),
        },
        other => other,
    })
}

/// The DB row and `feed.grype_db.activated`, once per version.
async fn record(pool: &PgPool, status: &Status, version: &str) -> Result<(), Error> {
    let mut transaction = pool.begin().await?;
    let inserted: Option<String> = sqlx::query_scalar(
        "INSERT INTO feeds.grype_databases (version, schema_version, built, source, activated_at) \
         VALUES ($1, $2, $3::timestamptz, $4, now()) ON CONFLICT (version) DO NOTHING RETURNING version",
    )
    .bind(version)
    .bind(&status.schema_version)
    .bind(&status.built)
    .bind(&status.from)
    .fetch_optional(&mut *transaction)
    .await?;
    if inserted.is_some() {
        let fact = evidence::Fact {
            entry_type: "feed.grype_db.activated",
            subject: format!("grype_db:{version}"),
            payload: json!({
                "version": version,
                "schema_version": status.schema_version,
                "built": status.built,
                "source": status.from,
            }),
            payload_digest: None,
            tool_versions: json!({ "grype_db": version }),
            actor: ACTOR,
        };
        evidence::append(&mut transaction, &fact).await?;
    }
    transaction.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests;

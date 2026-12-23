//! Feeds capability: the Grype DB, downloaded on a schedule into its own version folder
//! (`<feeds-dir>/grype/<version>/`) and recorded once per version; the current DB is the activated
//! folder with the latest `built`, and the previous one is kept.

pub mod bundle;
mod listing;
mod schedule;
mod update;

pub use listing::Source;
pub use schedule::interval_from_env;

use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

use jiff::Timestamp;
use sqlx::PgPool;

use crate::tools;

/// The default of `ARMOURY_FEEDS_DIR` (the chart's `feeds` emptyDir).
const DEFAULT_DIR: &str = "/var/lib/armoury/feeds";
/// The prefix of an update's staging folder in the feeds dir; a start removes those a killed update left.
const STAGING: &str = ".staging-";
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
    #[error("the DB listing: {0}")]
    Listing(String),
    #[error("the DB archive: {0}")]
    Download(String),
    #[error("Grype's DB status is not usable: {0}")]
    Status(String),
}

/// An activated Grype DB: its version and the folder that Grype gets as `GRYPE_DB_CACHE_DIR`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Database {
    pub version: String,
    pub folder: PathBuf,
}

/// The last update failed: when and why; the current DB stays active.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateFailure {
    pub at: Timestamp,
    pub reason: String,
}

/// This process's last update of one feed; the first update after a start derives it again.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Check {
    /// The last update after which the feed's current data was confirmed active.
    pub succeeded_at: Option<Timestamp>,
    /// The last update failed: when and why; None after a success.
    pub failure: Option<UpdateFailure>,
    /// The newest failure, kept after a later success for Settings → Sources.
    pub last_failure: Option<UpdateFailure>,
}

impl Check {
    pub fn fail(&mut self, failure: UpdateFailure) {
        self.last_failure = Some(failure.clone());
        self.failure = Some(failure);
    }
}

#[derive(Clone, Debug)]
pub struct Feeds {
    /// `<feeds-dir>/grype`.
    root: PathBuf,
    grype: PathBuf,
    air_gapped: bool,
    pool: PgPool,
    /// Per process, like the folder it describes: the first update at start derives it again.
    check: Arc<Mutex<Check>>,
    /// The offline bundle imports of this process (Story 4.6), for Settings → Sources.
    bundle: Arc<Mutex<Check>>,
}

impl Feeds {
    /// Prepares `<dir>/grype`, removes the staging folders of a killed update and the versions past
    /// the retention, and reports a missing DB.
    pub fn open(dir: &Path, grype: PathBuf, air_gapped: bool, pool: PgPool) -> Result<Self, Error> {
        let root = dir.join("grype");
        std::fs::create_dir_all(&root).map_err(Error::Io)?;
        tools::sweep(&root, STAGING);
        update::prune(&root);
        let feeds = Self {
            root,
            grype,
            air_gapped,
            pool,
            check: Arc::default(),
            bundle: Arc::default(),
        };
        match feeds.current()? {
            Some(database) => {
                tracing::info!(version = database.version, "Grype DB present");
            }
            None => tracing::warn!(air_gapped, "{}", feeds.missing_reason()),
        }
        Ok(feeds)
    }

    /// The failure of the last update; None after a success or before any update.
    pub fn failure(&self) -> Option<UpdateFailure> {
        self.check().failure
    }

    /// The DB's last update in this process: success, failure and the newest failure.
    pub fn check(&self) -> Check {
        self.check
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn set_check(&self, update: impl FnOnce(&mut Check)) {
        update(&mut self.check.lock().unwrap_or_else(PoisonError::into_inner));
    }

    /// The bundle imports in this process: the last success and the newest failure.
    pub fn bundle_check(&self) -> Check {
        self.bundle
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn set_bundle_check(&self, update: impl FnOnce(&mut Check)) {
        update(&mut self.bundle.lock().unwrap_or_else(PoisonError::into_inner));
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
        Ok(self.activated()?.pop())
    }

    /// The current DB and the one before it (the Story 4.2 delta) from one listing; no previous
    /// after a Pod restart (the feeds folder is an emptyDir) or before a second version.
    #[cfg_attr(not(test), expect(dead_code, reason = "Story 4.15 T8"))]
    pub fn latest_two(&self) -> Result<(Option<Database>, Option<Database>), Error> {
        let mut activated = self.activated()?;
        let current = activated.pop();
        Ok((current, activated.pop()))
    }

    /// The activated version folders, oldest `built` first.
    fn activated(&self) -> Result<Vec<Database>, Error> {
        let mut found: Vec<(Timestamp, Database)> = Vec::new();
        for entry in std::fs::read_dir(&self.root).map_err(Error::Io)?.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(built) = built(&name) else {
                continue;
            };
            if !entry.path().is_dir() {
                continue;
            }
            let database = Database {
                version: name,
                folder: entry.path(),
            };
            found.push((built, database));
        }
        found.sort_by(|(left, a), (right, b)| left.cmp(right).then(a.version.cmp(&b.version)));
        Ok(found.into_iter().map(|(_, database)| database).collect())
    }

    /// The `grype` program, for the other `grype db` commands (the diff of Story 4.2).
    #[expect(dead_code, reason = "Story 4.15 T8")]
    pub fn grype(&self) -> &Path {
        &self.grype
    }
}

/// `ARMOURY_FEEDS_DIR`, else the chart's `feeds` emptyDir.
pub fn dir_from_env() -> PathBuf {
    std::env::var_os("ARMOURY_FEEDS_DIR")
        .filter(|value| !value.is_empty())
        .map_or_else(|| PathBuf::from(DEFAULT_DIR), PathBuf::from)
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
pub(crate) fn db_env(cache: &Path, home: &Path) -> Vec<(String, String)> {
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

#[cfg(test)]
mod tests;

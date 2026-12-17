//! One Grype DB update: the archive download with its SHA-256, `grype db import` and the status
//! check, the record, the activation by rename and the retention of two versions.

use std::{io::Write, path::Path, time::Duration};

use jiff::Timestamp;
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::PgConnection;

use super::{
    Error, Feeds, STAGING, built, db_env,
    listing::{Candidate, Source, read_listing},
    steady,
};
use crate::{evidence, inventory::backoff, tools};

/// The archive is about 208 MB; a larger answer is refused before it fills the feeds folder.
const ARCHIVE_LIMIT: u64 = 2 << 30;
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(30 * 60);
/// The import unpacks about 3.5 GB.
const IMPORT_TIMEOUT: Duration = Duration::from_secs(30 * 60);
const STATUS_TIMEOUT: Duration = Duration::from_secs(60);
/// The current version and the previous one, so a re-evaluation can compute the delta (Story 4.2).
const KEEP: usize = 2;
const ARCHIVE_FILE: &str = "db.tar.zst";
const ACTOR: &str = "system:feeds";

/// What `grype db status -o json` reports.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Status {
    #[serde(default)]
    schema_version: String,
    #[serde(default)]
    built: String,
    #[serde(default)]
    valid: bool,
}

/// What a successful update did.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Outcome {
    Activated {
        version: String,
        checksum: String,
    },
    /// The listed DB is present, or not newer than the current one: nothing downloaded.
    Current(String),
}

impl Feeds {
    /// Reads the listing and activates its DB when it is newer; nothing partial on any failure.
    pub(super) async fn update(&self, source: &Source) -> Result<Outcome, Error> {
        let candidate = read_listing(source).await?;
        let current_built = self.current()?.and_then(|db| built(&db.version));
        let listed_built = built(&candidate.version);
        if self.root.join(&candidate.version).is_dir()
            || current_built.is_some_and(|current| listed_built.is_some_and(|at| at <= current))
        {
            return Ok(Outcome::Current(candidate.version));
        }
        let staging = tools::RunFolder::create(&self.root, STAGING)?;
        let (cache, home) = (staging.path().join("db"), staging.path().join("home"));
        for folder in [&cache, &home] {
            std::fs::create_dir(folder).map_err(Error::Io)?;
        }
        let archive = staging.path().join(ARCHIVE_FILE);
        download(source, &candidate, &archive).await?;
        // The column keeps microseconds; the ledger payload must show the same time.
        let now = Timestamp::now();
        let retrieved_at = now.round(jiff::Unit::Microsecond).unwrap_or(now);
        self.import(&archive, &cache, &home, &candidate).await?;
        // A database blip must not throw away the 3.5 GB import in the staging folder.
        let mut failures = 0;
        loop {
            let error = match self.record_alone(&candidate, retrieved_at).await {
                Ok(()) => break,
                Err(Error::Sql(error)) => error,
                Err(refused) => return Err(refused),
            };
            failures += 1;
            let wait = backoff(failures);
            tracing::warn!(%error, retry_in = ?wait, version = candidate.version, "recording the Grype DB failed; the import is kept");
            tokio::time::sleep(wait).await;
        }
        std::fs::rename(&cache, self.root.join(&candidate.version)).map_err(Error::Io)?;
        prune(&self.root);
        Ok(Outcome::Activated {
            version: candidate.version,
            checksum: candidate.checksum,
        })
    }

    /// The DB row and its entry in a transaction of their own.
    async fn record_alone(
        &self,
        candidate: &Candidate,
        retrieved_at: Timestamp,
    ) -> Result<(), Error> {
        let mut transaction = self.pool.begin().await?;
        record(&mut transaction, candidate, retrieved_at).await?;
        transaction.commit().await?;
        Ok(())
    }

    /// `grype db import <archive>` into `cache`, then its status must be the listed DB (online and
    /// the bundle import).
    pub(super) async fn import(
        &self,
        archive: &Path,
        cache: &Path,
        home: &Path,
        candidate: &Candidate,
    ) -> Result<(), Error> {
        let env = db_env(cache, home);
        let run = |args: Vec<String>, timeout| tools::Invocation {
            program: &self.grype,
            args,
            env: env.clone(),
            timeout,
            workdir: home,
        };
        let import = vec!["db".into(), "import".into(), archive.display().to_string()];
        let status = ["db", "status", "-o", "json"].map(str::to_owned).to_vec();
        let folder = archive.parent().unwrap_or(home);
        tools::run(run(import, IMPORT_TIMEOUT))
            .await
            .map_err(|error| steady(error, folder))?;
        let output = tools::run(run(status, STATUS_TIMEOUT))
            .await
            .map_err(|error| steady(error, folder))?;
        let status: Status = serde_json::from_slice(&output.stdout)
            .map_err(|error| Error::Status(error.to_string()))?;
        check_status(&status, candidate)
    }
}

/// Downloads the archive into `into` (at most `ARCHIVE_LIMIT`), hashing while it streams; a
/// checksum that is not the listing's refuses it.
pub(super) async fn download(
    source: &Source,
    candidate: &Candidate,
    into: &Path,
) -> Result<(), Error> {
    let failed = |error: reqwest::Error| Error::Download(error.without_url().to_string());
    let mut response = source
        .http
        .get(candidate.archive.clone())
        .timeout(DOWNLOAD_TIMEOUT)
        .send()
        .await
        .map_err(failed)?;
    let status = response.status();
    if !status.is_success() {
        return Err(Error::Download(format!("it answered HTTP {status}")));
    }
    let too_large = || Error::Download(format!("it is larger than {ARCHIVE_LIMIT} bytes"));
    if response
        .content_length()
        .is_some_and(|length| length > ARCHIVE_LIMIT)
    {
        return Err(too_large());
    }
    let written = |error: std::io::Error| Error::Download(format!("writing it failed: {error}"));
    let mut file = std::fs::File::create(into).map_err(written)?;
    let mut hasher = Sha256::new();
    let mut size: u64 = 0;
    // ponytail: blocking writes of one chunk each on the async worker; chunks are small.
    while let Some(chunk) = response.chunk().await.map_err(failed)? {
        size += chunk.len() as u64;
        if size > ARCHIVE_LIMIT {
            return Err(too_large());
        }
        hasher.update(&chunk);
        file.write_all(&chunk).map_err(written)?;
    }
    file.flush().map_err(written)?;
    let actual = format!("sha256:{}", hex::encode(hasher.finalize()));
    if actual != candidate.checksum {
        return Err(Error::Download(format!(
            "its checksum {actual} is not the listing's {}",
            candidate.checksum
        )));
    }
    Ok(())
}

/// After the import Grype must report the listed DB as valid.
pub(super) fn check_status(status: &Status, candidate: &Candidate) -> Result<(), Error> {
    if !status.valid {
        return Err(Error::Status(
            "Grype reports the DB as not valid".to_owned(),
        ));
    }
    let same_built = status.built.parse::<Timestamp>().ok() == candidate.built.parse().ok();
    if status.schema_version != candidate.schema_version || !same_built {
        return Err(Error::Status(format!(
            "it is {} built {}, not the listed {} built {}",
            status.schema_version, status.built, candidate.schema_version, candidate.built
        )));
    }
    Ok(())
}

/// The DB row and `feed.grype_db.activated`, once per version, in the caller's transaction; the
/// source is the archive URL. A row from before Story 4.1 gets its checksum once; a recorded version
/// with another checksum is refused. True when it wrote the row.
pub(super) async fn record(
    transaction: &mut PgConnection,
    candidate: &Candidate,
    retrieved_at: Timestamp,
) -> Result<bool, Error> {
    let inserted: Option<String> = sqlx::query_scalar(
        "INSERT INTO feeds.grype_databases \
         (version, schema_version, built, source, checksum, retrieved_at, activated_at) \
         VALUES ($1, $2, $3::timestamptz, $4, $5, $6::timestamptz, now()) \
         ON CONFLICT (version) DO UPDATE \
         SET checksum = EXCLUDED.checksum, retrieved_at = EXCLUDED.retrieved_at \
         WHERE feeds.grype_databases.checksum IS NULL RETURNING version",
    )
    .bind(&candidate.version)
    .bind(&candidate.schema_version)
    .bind(&candidate.built)
    .bind(candidate.archive.as_str())
    .bind(&candidate.checksum)
    .bind(retrieved_at.to_string())
    .fetch_optional(&mut *transaction)
    .await?;
    let written = inserted.is_some();
    if written {
        let version = &candidate.version;
        let fact = evidence::Fact {
            entry_type: "feed.grype_db.activated",
            subject: format!("grype_db:{version}"),
            payload: json!({
                "version": version,
                "schema_version": candidate.schema_version,
                "built": candidate.built,
                "source": candidate.archive.as_str(),
                "checksum": candidate.checksum,
                "retrieved_at": retrieved_at.to_string(),
            }),
            payload_digest: None,
            tool_versions: json!({ "grype_db": version }),
            actor: ACTOR,
        };
        evidence::append(&mut *transaction, &fact).await?;
    } else {
        let stored: Option<String> =
            sqlx::query_scalar("SELECT checksum FROM feeds.grype_databases WHERE version = $1")
                .bind(&candidate.version)
                .fetch_one(&mut *transaction)
                .await?;
        if stored.as_deref() != Some(candidate.checksum.as_str()) {
            return Err(Error::Download(format!(
                "its checksum {} is not the {} recorded for {}",
                candidate.checksum,
                stored.unwrap_or_default(),
                candidate.version
            )));
        }
    }
    Ok(written)
}

/// Removes the version folders past the newest `KEEP`; a failed removal is logged and retried next time.
pub(super) fn prune(root: &Path) {
    let entries = match std::fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error) => {
            tracing::warn!(folder = %root.display(), %error, "listing the Grype DB versions failed");
            return;
        }
    };
    let mut versions: Vec<(Timestamp, std::path::PathBuf)> = entries
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| Some((built(&entry.file_name().to_string_lossy())?, entry.path())))
        .collect();
    versions.sort_by_key(|(built, _)| std::cmp::Reverse(*built));
    for (_, folder) in versions.into_iter().skip(KEEP) {
        match std::fs::remove_dir_all(&folder) {
            Ok(()) => tracing::info!(folder = %folder.display(), "an old Grype DB version removed"),
            Err(error) => {
                tracing::warn!(folder = %folder.display(), %error, "removing an old Grype DB version failed");
            }
        }
    }
}

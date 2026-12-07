//! Story 2.3 helpers: the pinned Syft binary, a fake Syft script, and waiting for SBOM rows and jobs.

use std::{os::unix::fs::PermissionsExt, path::PathBuf, time::Duration};

use sqlx::{PgConnection, query, query_scalar};

use super::{TestResult, nanos};

/// How long Syft may take for the stub image, a first run included.
pub const GENERATES_WITHIN: Duration = Duration::from_secs(120);

/// The Syft version that `mise.toml` pins for the tests and the image.
pub fn pinned_syft() -> TestResult<String> {
    include_str!("../../../mise.toml")
        .lines()
        .find_map(|line| line.strip_prefix(r#""aqua:anchore/syft" = ""#))
        .and_then(|rest| rest.strip_suffix('"'))
        .map(str::to_owned)
        .ok_or_else(|| "mise.toml pins no aqua:anchore/syft".into())
}

/// The real Syft binary on `PATH` (not a mise shim, which needs an environment Syft never gets).
pub fn syft_binary() -> TestResult<PathBuf> {
    real_binary("syft")
}

/// The real `program` on `PATH`, as `syft_binary` finds Syft (Grype too, Story 2.7).
pub fn real_binary(program: &str) -> TestResult<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .map(|folder| folder.join(program))
        .filter_map(|candidate| candidate.canonicalize().ok())
        .find(|real| real.file_name().is_some_and(|name| name == program))
        .ok_or_else(|| format!("no {program} binary on PATH; run `mise install`").into())
}

/// An executable script that stands in for Syft; `replace` changes what it does.
pub struct FakeSyft {
    pub path: PathBuf,
}

impl FakeSyft {
    pub fn new(body: &str) -> TestResult<Self> {
        let folder = std::env::temp_dir().join(format!("armoury-fake-syft-{}", nanos()));
        std::fs::create_dir_all(&folder)?;
        let fake = Self {
            path: folder.join("syft"),
        };
        fake.replace(body)?;
        Ok(fake)
    }

    /// Writes a new script beside it and renames it over, so a run never sees half a file.
    pub fn replace(&self, body: &str) -> TestResult {
        let next = self.path.with_extension("next");
        std::fs::write(&next, format!("#!/bin/sh\n{body}\n"))?;
        std::fs::set_permissions(&next, std::fs::Permissions::from_mode(0o755))?;
        std::fs::rename(&next, &self.path)?;
        Ok(())
    }
}

impl Drop for FakeSyft {
    fn drop(&mut self) {
        if let Some(folder) = self.path.parent() {
            let _ = std::fs::remove_dir_all(folder);
        }
    }
}

/// Polls until the artifact's SBOM row has `status`; false after `GENERATES_WITHIN`.
pub async fn sbom_becomes(
    sql: &mut PgConnection,
    artifact: &str,
    status: &str,
) -> TestResult<bool> {
    let started = std::time::Instant::now();
    while started.elapsed() < GENERATES_WITHIN {
        let found: Option<String> =
            query_scalar("SELECT status FROM inventory.sboms WHERE artifact_id = $1::uuid")
                .bind(artifact)
                .fetch_optional(&mut *sql)
                .await?;
        if found.as_deref() == Some(status) {
            return Ok(true);
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    Ok(false)
}

/// The one artifact's ID; an error unless exactly one exists.
pub async fn only_artifact(sql: &mut PgConnection) -> TestResult<String> {
    let ids: Vec<String> = query_scalar("SELECT id::text FROM inventory.artifacts")
        .fetch_all(sql)
        .await?;
    match ids.as_slice() {
        [id] => Ok(id.clone()),
        _ => Err(format!("expected one artifact, found {ids:?}").into()),
    }
}

/// SBOM jobs that are not finalised, per artifact ID, ordered.
pub async fn open_sbom_jobs(sql: &mut PgConnection) -> TestResult<Vec<String>> {
    Ok(query_scalar(
        "SELECT args->>'artifact_id' FROM river.river_job WHERE kind = 'inventory.sbom' \
         AND finalized_at IS NULL ORDER BY 1",
    )
    .fetch_all(sql)
    .await?)
}

/// Makes the waiting SBOM jobs due now, instead of after their backoff.
pub async fn run_sbom_jobs_now(sql: &mut PgConnection) -> TestResult {
    query(
        "UPDATE river.river_job SET state = 'available', scheduled_at = now() \
         WHERE kind = 'inventory.sbom' AND state IN ('retryable', 'scheduled')",
    )
    .execute(sql)
    .await?;
    Ok(())
}

/// How long one failing attempt of a fake Syft may run on a loaded runner.
pub const ATTEMPT_RUNS_WITHIN: f64 = 30.0;

/// Polls until the artifact's SBOM job is `retryable` after `attempt` attempts; gives the seconds
/// from that attempt's start (its stored error's `at`) to its next run.
/// NOTE: River schedules from the attempt's end, so this is the backoff plus the attempt's run
/// time, up to `ATTEMPT_RUNS_WITHIN`; one server clock gives both values, so no read lag counts.
pub async fn sbom_job_waits(
    sql: &mut PgConnection,
    artifact: &str,
    attempt: i32,
) -> TestResult<Option<f64>> {
    for _ in 0..240 {
        let wait: Option<f64> = query_scalar(
            "SELECT extract(epoch FROM job.scheduled_at - (error->>'at')::timestamptz)::float8 \
             FROM river.river_job job, unnest(job.errors) error \
             WHERE job.kind = 'inventory.sbom' AND job.args->>'artifact_id' = $1 \
             AND job.state = 'retryable' AND job.attempt = $2 \
             AND (error->>'attempt')::int = $2",
        )
        .bind(artifact)
        .bind(attempt)
        .fetch_optional(&mut *sql)
        .await?;
        if wait.is_some() {
            return Ok(wait);
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    Ok(None)
}

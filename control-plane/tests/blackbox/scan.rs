//! Story 2.4 helpers: a fake Grype script (DB import, status, diff and scan) with its DB listing
//! stub, a served control plane with one enumerated image and a stored SBOM, and waiting for scan
//! rows and jobs.

use std::{os::unix::fs::PermissionsExt, path::PathBuf, time::Duration};

use serde_json::Value;
use sqlx::{PgConnection, query, query_scalar};

use super::{
    Server, TestResult,
    connections::body,
    database::Store,
    grype_listing::GrypeListing,
    nanos,
    registry_image::Image,
    registry_stub::RegistryStub,
    sbom::{FakeSyft, only_artifact, sbom_becomes},
};

/// The real Grype 0.122.1 output that the fake prints (`--by-cve`, five matches).
pub const SCAN_OUTPUT: &str = include_str!("../fixtures/grype-scan.json");
/// The DB version that the fixture and the fake's `db status` name.
pub const DB_VERSION: &str = "v6.1.10_2026-12-05T06:20:24Z";
pub const DB_SCHEMA: &str = "v6.1.10";
pub const DB_BUILT: &str = "2026-12-05T06:20:24Z";
/// The source of a DB row before Story 4.1: the listing URL with the checksum query that Grype reported.
pub const DB_SOURCE: &str = "https://grype.anchore.io/databases/v6/vulnerability-db_v6.1.10_2026-12-05T00:21:50Z_1796451624.tar.zst?checksum=sha256%3A78c1b988c512d760d6145213c05c28da0d95dca1c90db157dba3991354b56ea8";
/// A syft-json SBOM with no package: enough for the SBOM job, which stores it as it is.
const SBOM: &str = r#"{"descriptor": {"name": "syft", "version": "1.57.2"}, "artifacts": []}"#;
/// What an SBOM holds for the fake Grype to print no match (`clean.json`).
pub const CLEAN_MARKER: &str = "armoury-test-clean";
/// The diff the fake prints without a `diff.json`: no change.
pub const EMPTY_DIFF: &str =
    r#"{"schema": "anchore.io/schema/grype/db-diff/json/0.6.0/results", "databases": {}}"#;
/// How long a scan may take, the SBOM before it included.
pub const SCANS_WITHIN: Duration = Duration::from_secs(120);

/// A fake Grype and its DB listing (`DB_VERSION`): `db import`, `db status`, `db diff` and scans, each
/// logged to `calls` and switched by files in `folder` (the methods below).
pub struct FakeGrype {
    pub folder: PathBuf,
    pub listing: GrypeListing,
}

impl FakeGrype {
    pub fn new() -> TestResult<Self> {
        let folder = std::env::temp_dir().join(format!("armoury-fake-grype-{}", nanos()));
        std::fs::create_dir_all(&folder)?;
        let listing = GrypeListing::start()?;
        listing.publish(DB_SCHEMA, DB_BUILT);
        let fake = Self { folder, listing };
        let script = format!(
            r#"#!/bin/sh
here='{here}'
echo "$*" >> "$here/calls"
case "$1" in
db)
  case "$2" in
  import)
    if [ -f "$here/fail-import" ]; then echo "[0001] ERROR unable to import the archive" >&2; exit 1; fi
    /bin/mkdir -p "$GRYPE_DB_CACHE_DIR/6" && : > "$GRYPE_DB_CACHE_DIR/6/vulnerability.db" \
      && /bin/cp "$3" "$GRYPE_DB_CACHE_DIR/6/status.json" ;;
  status)
    if [ -f "$here/status.json" ]; then /bin/cat "$here/status.json"; else /bin/cat "$GRYPE_DB_CACHE_DIR/6/status.json"; fi ;;
  diff)
    if [ -f "$here/fail-diff" ]; then echo "[0001] ERROR unable to diff the databases" >&2; exit 1; fi
    if [ ! -f "$5/vulnerability.db" ] || [ ! -f "$6/vulnerability.db" ]; then echo "ERROR no DB to diff" >&2; exit 1; fi
    echo "diff-built $(/usr/bin/sed -n 's/.*"built":"\([^"]*\)".*/\1/p' "$5/status.json") $(/usr/bin/sed -n 's/.*"built":"\([^"]*\)".*/\1/p' "$6/status.json")" >> "$here/calls"
    # As Grype 0.122.1: the diff writes to both DBs it opens, so their checksums no longer hold (DW-179).
    echo analyzed >> "$5/vulnerability.db" && echo analyzed >> "$6/vulnerability.db" || exit 1
    if [ -f "$here/diff.json" ]; then /bin/cat "$here/diff.json"; else echo '{empty}'; fi ;;
  *) echo "ERROR unexpected grype db $2" >&2; exit 9 ;;
  esac ;;
*)
  echo "$GRYPE_DB_CACHE_DIR $GRYPE_DB_AUTO_UPDATE" >> "$here/scan-env"
  [ -s "${{1#sbom:}}" ] || exit 7
  if [ ! -f "$GRYPE_DB_CACHE_DIR/6/vulnerability.db" ] || [ "$GRYPE_DB_AUTO_UPDATE" != false ]; then
    echo "ERROR no DB at $GRYPE_DB_CACHE_DIR, or auto-update on" >&2; exit 8
  fi
  if [ -s "$GRYPE_DB_CACHE_DIR/6/vulnerability.db" ]; then echo "failed to load vulnerability db: bad db checksum" >&2; exit 1; fi
  if [ -f "$here/fail" ]; then /bin/cat "$here/fail" >&2; exit 1; fi
  while [ -f "$here/slow" ]; do /bin/sleep 0.2; done
  out="$here/scan.json"
  if /usr/bin/grep -q '{clean}' "${{1#sbom:}}"; then out="$here/clean.json"; fi
  built=$(/usr/bin/sed -n 's/.*"built":"\([^"]*\)".*/\1/p' "$GRYPE_DB_CACHE_DIR/6/status.json" 2>/dev/null)
  if [ -n "$built" ]; then /usr/bin/sed "s/{built}/$built/" "$out"; else /bin/cat "$out"; fi ;;
esac
"#,
            here = fake.folder.display(),
            empty = EMPTY_DIFF,
            clean = CLEAN_MARKER,
            built = DB_BUILT,
        );
        let path = fake.program();
        std::fs::write(&path, script)?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))?;
        fake.output(SCAN_OUTPUT)?;
        let mut clean: serde_json::Value = serde_json::from_str(SCAN_OUTPUT)?;
        clean["matches"] = serde_json::json!([]);
        std::fs::write(fake.folder.join("clean.json"), clean.to_string())?;
        Ok(fake)
    }

    /// The `serve` settings of this Grype and its listing.
    pub fn env(&self) -> [(&'static str, Option<String>); 2] {
        [
            (
                "ARMOURY_TEST_GRYPE",
                Some(self.program().display().to_string()),
            ),
            ("ARMOURY_TEST_GRYPE_DB_LISTING", Some(self.listing.url())),
        ]
    }

    pub fn program(&self) -> PathBuf {
        self.folder.join("grype")
    }

    /// What the next scan prints; written beside and renamed over, so a run never sees half of it.
    pub fn output(&self, output: &str) -> TestResult {
        let next = self.folder.join("scan.next");
        std::fs::write(&next, output)?;
        std::fs::rename(next, self.folder.join("scan.json"))?;
        Ok(())
    }

    /// Makes every scan fail with `stderr`, or succeed again with None.
    pub fn fail(&self, stderr: Option<&str>) -> TestResult {
        let path = self.folder.join("fail");
        match stderr {
            Some(text) => std::fs::write(path, text)?,
            None => std::fs::remove_file(path)?,
        }
        Ok(())
    }

    /// What `db diff` prints from now on; None: `EMPTY_DIFF`.
    pub fn diff(&self, diff: Option<&str>) -> TestResult {
        let path = self.folder.join("diff.json");
        match diff {
            Some(text) => std::fs::write(path, text)?,
            None => std::fs::remove_file(path)?,
        }
        Ok(())
    }

    /// Makes `grype db diff` exit 1, or succeed again.
    pub fn fail_diff(&self, failing: bool) -> TestResult {
        let path = self.folder.join("fail-diff");
        if failing {
            std::fs::write(path, "")?;
        } else {
            std::fs::remove_file(path)?;
        }
        Ok(())
    }

    /// Makes every scan wait until it is false again.
    pub fn slow(&self, slow: bool) -> TestResult {
        let path = self.folder.join("slow");
        if slow {
            std::fs::write(path, "")?;
        } else {
            std::fs::remove_file(path)?;
        }
        Ok(())
    }

    /// Makes the DB listing answer 503, so no update succeeds.
    pub fn fail_update(&self) -> TestResult {
        self.listing.fail(true);
        Ok(())
    }

    /// Makes the DB listing answer again.
    pub fn allow_update(&self) -> TestResult {
        self.listing.fail(false);
        Ok(())
    }

    /// Makes `grype db import` fail, or succeed again.
    pub fn fail_import(&self, failing: bool) -> TestResult {
        let path = self.folder.join("fail-import");
        if failing {
            std::fs::write(path, "")?;
        } else {
            std::fs::remove_file(path)?;
        }
        Ok(())
    }

    /// What `db status` prints from now on, whatever was imported; None: the imported DB's status.
    pub fn status(&self, status: Option<&str>) -> TestResult {
        let path = self.folder.join("status.json");
        match status {
            Some(text) => std::fs::write(path, text)?,
            None => std::fs::remove_file(path)?,
        }
        Ok(())
    }

    /// Each scan's `GRYPE_DB_CACHE_DIR` and `GRYPE_DB_AUTO_UPDATE`, space-separated, one line each.
    pub fn scan_env(&self) -> Vec<String> {
        std::fs::read_to_string(self.folder.join("scan-env"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    /// The argv of every call so far, one line each.
    pub fn calls(&self) -> Vec<String> {
        std::fs::read_to_string(self.folder.join("calls"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }
}

impl Drop for FakeGrype {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// A served control plane whose Syft prints `SBOM` and whose Grype is `grype`, with `env` on top,
/// and one enumerated image; gives the artifact once its SBOM is `done`.
pub async fn served_with_sbom(
    store: &mut Store,
    grype: &FakeGrype,
    syft: &FakeSyft,
    env: Vec<(&'static str, Option<String>)>,
) -> TestResult<(Server, RegistryStub, String)> {
    store
        .settings
        .serve_env
        .push(("ARMOURY_TEST_SYFT", Some(syft.path.display().to_string())));
    store.settings.serve_env.extend(grype.env());
    store.settings.serve_env.extend(env);
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let registry = RegistryStub::anonymous()?;
    registry.image("team/app", "1", &Image::alpine("scan"));
    let saved = body(&registry.url(), "anonymous", "catalog", &[], Value::Null);
    let id = server.create_connection(&admin, &saved)?;
    server.wait_for_status(&admin, &id, "ok")?;
    let mut sql = store.sql().await?;
    let artifact = only_artifact(&mut sql).await?;
    if !sbom_becomes(&mut sql, &artifact, "done").await? {
        return Err(format!("no SBOM:\n{}", server.log()).into());
    }
    Ok((server, registry, artifact))
}

/// A fake Syft that prints a syft-json SBOM with no package.
pub fn fake_syft() -> TestResult<FakeSyft> {
    FakeSyft::new(&format!("echo '{SBOM}'"))
}

/// Polls until the artifact's scan row has `status`; false after `SCANS_WITHIN`.
pub async fn scan_becomes(
    sql: &mut PgConnection,
    artifact: &str,
    status: &str,
) -> TestResult<bool> {
    let started = std::time::Instant::now();
    while started.elapsed() < SCANS_WITHIN {
        let found: Option<String> =
            query_scalar("SELECT status FROM scan.scans WHERE artifact_id = $1::uuid")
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

/// The count of `scan.completed` entries.
pub async fn completed(sql: &mut PgConnection) -> TestResult<i64> {
    Ok(
        query_scalar("SELECT count(*) FROM evidence.ledger WHERE entry_type = 'scan.completed'")
            .fetch_one(sql)
            .await?,
    )
}

/// Polls until `count` scans have completed; false after `SCANS_WITHIN`.
pub async fn completed_becomes(sql: &mut PgConnection, count: i64) -> TestResult<bool> {
    let started = std::time::Instant::now();
    while started.elapsed() < SCANS_WITHIN {
        if completed(&mut *sql).await? == count {
            return Ok(true);
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    Ok(false)
}

/// A new scan job for the artifact, as a later re-evaluation would enqueue it.
pub async fn rescan(sql: &mut PgConnection, artifact: &str) -> TestResult {
    query(
        "INSERT INTO river.river_job (args, kind, max_attempts, queue, state, scheduled_at) \
         VALUES (jsonb_build_object('artifact_id', $1::text), 'scan.artifact', 32767, 'scan', \
         'available', now())",
    )
    .bind(artifact)
    .execute(sql)
    .await?;
    Ok(())
}

/// Makes the waiting scan jobs due now, instead of after their backoff.
pub async fn run_scan_jobs_now(sql: &mut PgConnection) -> TestResult {
    query(
        "UPDATE river.river_job SET state = 'available', scheduled_at = now() \
         WHERE kind = 'scan.artifact' AND state IN ('retryable', 'scheduled')",
    )
    .execute(sql)
    .await?;
    Ok(())
}

/// Scan jobs that are not finalised: (artifact ID, state), ordered.
pub async fn open_scan_jobs(sql: &mut PgConnection) -> TestResult<Vec<(String, String)>> {
    Ok(sqlx::query_as(
        "SELECT args->>'artifact_id', state::text FROM river.river_job WHERE kind = 'scan.artifact' \
         AND finalized_at IS NULL ORDER BY 1",
    )
    .fetch_all(sql)
    .await?)
}

/// Polls until the artifact's open scan job is `state` (after `attempt` attempts, when given);
/// false after `SCANS_WITHIN`.
pub async fn scan_job_becomes(
    sql: &mut PgConnection,
    artifact: &str,
    state: &str,
    attempt: Option<i16>,
) -> TestResult<bool> {
    let started = std::time::Instant::now();
    while started.elapsed() < SCANS_WITHIN {
        let found: i64 = query_scalar(
            "SELECT count(*) FROM river.river_job WHERE kind = 'scan.artifact' \
             AND finalized_at IS NULL AND args->>'artifact_id' = $1 AND state::text = $2 \
             AND ($3::int2 IS NULL OR attempt = $3)",
        )
        .bind(artifact)
        .bind(state)
        .bind(attempt)
        .fetch_one(&mut *sql)
        .await?;
        if found == 1 {
            return Ok(true);
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    Ok(false)
}

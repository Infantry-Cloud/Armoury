//! The OSV findings fixtures of Story 4.13: the `GHSA` record of npm `lib`, the artifact that holds
//! `lib`, the OSV rows and the passes, and a poll for a count.

use std::time::Duration;

use serde_json::{Value, json};
use sqlx::{PgConnection, query_as, query_scalar};

use super::{
    TestResult,
    findings::{checked, grype_db},
    posture::connection,
    records_stub::osv_record,
    software::packages,
};

pub const CVE: &str = "CVE-2026-1001";
pub const GHSA: &str = "GHSA-xxxx-yyyy-zzzz";
pub const LIB: &str = "pkg:npm/lib@1.0.0";
pub const SEVERE: &str = "CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H";
/// The registry connection of the artifacts.
pub const CONNECTION: &str = "00000000-0000-7000-8000-00000000000a";
/// A pass follows an activation within one 30 s tick; the rest is test slack.
const WITHIN: Duration = Duration::from_secs(120);

pub const OSV_COUNT: &str = "SELECT count(*) FROM scan.findings WHERE source = 'osv'";
pub const PASSES: &str =
    "SELECT count(*) FROM evidence.ledger WHERE entry_type = 'scan.osv_fleet_evaluated'";

/// The OSV findings: key ID, aliases, severity and its record, fix state and versions.
pub type OsvRow = (
    String,
    Vec<String>,
    String,
    Option<String>,
    String,
    Vec<String>,
);

/// `GHSA` (alias `CVE`): npm `lib` below 1.0.1, CVSS 3.1 9.8; withdrawn when `withdrawn` is given.
pub fn ghsa(modified: &str, withdrawn: Option<&str>) -> Value {
    let mut record = osv_record(GHSA, modified, &[CVE], "Lib breaks.");
    record["severity"] = json!([{ "type": "CVSS_V3", "score": SEVERE }]);
    if let Some(at) = withdrawn {
        record["withdrawn"] = json!(at);
    }
    record
}

/// Artifact 1, in scope with a `done` scan, holding npm `lib` 1.0.0; returns the Grype DB version.
pub async fn lib_on_artifact(sql: &mut PgConnection) -> TestResult<String> {
    let db = grype_db(sql).await?;
    connection(
        sql,
        CONNECTION,
        "https://registry-a.example",
        "status = 'ok', last_success_at = now()",
    )
    .await?;
    checked(sql, &db, &[(1, CONNECTION, false)]).await?;
    packages(sql, 1, &[("lib", "1.0.0", "npm", Some(LIB))]).await?;
    Ok(db)
}

pub async fn osv_rows(sql: &mut PgConnection) -> TestResult<Vec<OsvRow>> {
    Ok(query_as(
        "SELECT vulnerability_id, aliases, severity, severity_source, fix_state, fix_versions \
         FROM scan.findings WHERE source = 'osv' ORDER BY 1",
    )
    .fetch_all(sql)
    .await?)
}

/// Polls until `count` rows answer `select` (a `count(*)`); false after `WITHIN`.
pub async fn count_becomes(
    sql: &mut PgConnection,
    select: &'static str,
    count: i64,
) -> TestResult<bool> {
    let started = std::time::Instant::now();
    while started.elapsed() < WITHIN {
        let found: i64 = query_scalar(select).fetch_one(&mut *sql).await?;
        if found == count {
            return Ok(true);
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    Ok(false)
}

/// The `scan.osv_fleet_evaluated` payloads, oldest first.
pub async fn passes(sql: &mut PgConnection) -> TestResult<Vec<Value>> {
    Ok(query_scalar(
        "SELECT payload FROM evidence.ledger WHERE entry_type = 'scan.osv_fleet_evaluated' ORDER BY seq",
    )
    .fetch_all(sql)
    .await?)
}

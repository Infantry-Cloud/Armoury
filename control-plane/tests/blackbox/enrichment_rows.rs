//! Story 5.1 helpers: a KEV, EPSS or OSV snapshot and its entries written by SQL, as an activation
//! leaves them; the newest snapshot of a source is the current one.

use sqlx::{Connection, PgConnection, query, query_scalar};

use super::TestResult;

async fn snapshot(sql: &mut PgConnection, source: &str, version: &str) -> TestResult<i64> {
    Ok(query_scalar(
        "INSERT INTO enrichment.snapshots (source, version, published, retrieved_at, checksum, entries) \
         VALUES ($1, $2, now() - interval '1 day', now() - interval '30 minutes', \
         'sha256:' || encode(sha256(convert_to($2, 'UTF8')), 'hex'), 1) RETURNING id",
    )
    .bind(source)
    .bind(version)
    .fetch_one(sql)
    .await?)
}

/// KEV `version` with `(CVE ID, dateAdded)` entries.
pub async fn kev(sql: &mut PgConnection, version: &str, listed: &[(&str, &str)]) -> TestResult {
    let id = snapshot(sql, "kev", version).await?;
    for (cve, added) in listed {
        query("INSERT INTO enrichment.kev (snapshot_id, cve_id, date_added) VALUES ($1, $2, $3::text::date)")
            .bind(id)
            .bind(cve)
            .bind(added)
            .execute(&mut *sql)
            .await?;
    }
    Ok(())
}

/// EPSS `version` with `(CVE ID, value)` entries, each value the exact decimal.
pub async fn epss(sql: &mut PgConnection, version: &str, scores: &[(&str, &str)]) -> TestResult {
    let id = snapshot(sql, "epss", version).await?;
    for (cve, value) in scores {
        query("INSERT INTO enrichment.epss (snapshot_id, cve_id, value) VALUES ($1, $2, $3::text::numeric)")
            .bind(id)
            .bind(cve)
            .bind(value)
            .execute(&mut *sql)
            .await?;
    }
    Ok(())
}

/// OSV snapshots as `(version, record ID)`; each record joins on its own ID. The follower's pass for each
/// is already finished (mode and rules as `scan::osv` has them), so it leaves the test's rows alone.
/// NOTE: one transaction: between two of them the follower would start a pass of its own (DW-211).
pub async fn osv(sql: &mut PgConnection, snapshots: &[(&str, &str)]) -> TestResult {
    let mut transaction = sql.begin().await?;
    for (version, record) in snapshots {
        let id = snapshot(&mut transaction, "osv", version).await?;
        query(
            "INSERT INTO enrichment.osv_records (id, snapshot_id, keys, modified, summary, severity, affected) \
             VALUES ($1, $2, ARRAY[$1], '2026-12-10T08:00:00Z', 'Lib breaks.', '[]', '[]')",
        )
        .bind(record)
        .bind(id)
        .execute(&mut *transaction)
        .await?;
        query(
            "INSERT INTO scan.osv_runs (snapshot_id, mode, rules, started_at, finished_at, artifacts, \
             added, removed, not_evaluated) VALUES ($1, 'ids', 2, now(), now(), 0, 0, 0, 0)",
        )
        .bind(id)
        .execute(&mut *transaction)
        .await?;
    }
    transaction.commit().await?;
    Ok(())
}

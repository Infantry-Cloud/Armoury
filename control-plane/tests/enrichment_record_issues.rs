//! Story 4.4 issue tests (`test-db` step, served binary, rows written by SQL): the CVE List and OSV
//! records join an issue on any alias, each value keeps its own source label beside the Grype record's,
//! and the sentence follows the Q2 precedence (CNA, then Grype DB, then OSV).

use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, query, query_scalar};

use crate::{
    blackbox::{TestResult, enrichment_stub::EnrichmentStub, posture::timestamp},
    enrichment_issues::{CVE, GHSA, VECTOR, fleet, issue, served},
};

const CNA_VECTOR: &str = "CVSS:3.1/AV:N/AC:H/PR:N/UI:N/S:U/C:N/I:N/A:H";

/// A snapshot of `source` retrieved 30 minutes ago; gives its ID and retrieval in microseconds.
async fn snapshot(sql: &mut PgConnection, source: &str, version: &str) -> TestResult<(i64, i64)> {
    Ok(sqlx::query_as(
        "INSERT INTO enrichment.snapshots (source, version, published, retrieved_at, checksum, entries) \
         VALUES ($1, $2, now() - interval '1 day', now() - interval '30 minutes', \
         'sha256:' || repeat('a', 64), 1) \
         RETURNING id, floor(extract(epoch FROM retrieved_at) * 1000000)::bigint",
    )
    .bind(source)
    .bind(version)
    .fetch_one(sql)
    .await?)
}

async fn osv(
    sql: &mut PgConnection,
    snapshot: i64,
    id: &str,
    keys: &[&str],
    summary: &str,
) -> TestResult {
    query(
        "INSERT INTO enrichment.osv_records (id, snapshot_id, keys, modified, summary, severity, affected) \
         VALUES ($1, $2, $3, '2026-12-10T08:00:00Z', $4, $5::jsonb, '[]')",
    )
    .bind(id)
    .bind(snapshot)
    .bind(keys)
    .bind(summary)
    .bind(json!([{ "type": "CVSS_V3", "score": CNA_VECTOR }]).to_string())
    .execute(sql)
    .await?;
    Ok(())
}

fn microseconds(value: &Value) -> TestResult<i64> {
    Ok(timestamp(value)?.as_microsecond())
}

#[sqlx::test(migrations = false)]
async fn cna_and_osv_join_on_any_alias_and_keep_their_own_labels(superuser: PgPool) -> TestResult {
    let stub = EnrichmentStub::start()?;
    let (store, server, auditor) = served(&superuser, "enrichrecords", &stub).await?;
    let mut sql = store.sql().await?;
    // The key ID is the GHSA; only a CVE alias of place 2 reaches the CNA record.
    fleet(&mut sql, "high").await?;
    let (cve_snapshot, cve_retrieved) = snapshot(&mut sql, "cve_list", "2026-12-11").await?;
    query(
        "INSERT INTO enrichment.cve_records (cve_id, snapshot_id, state, assigner, description, cvss) \
         VALUES ($1, $2, 'PUBLISHED', 'GitHub_M', 'The CNA says this. More.', $3::jsonb)",
    )
    .bind(CVE)
    .bind(cve_snapshot)
    .bind(json!([{ "version": "3.1", "vector": CNA_VECTOR, "base_score": 5.9 }]).to_string())
    .execute(&mut sql)
    .await?;
    let (osv_snapshot, osv_retrieved) = snapshot(&mut sql, "osv", "2026-12-10T08:00:00Z").await?;
    osv(
        &mut sql,
        osv_snapshot,
        GHSA,
        &[CVE, GHSA],
        "The OSV summary. More.",
    )
    .await?;
    // An NVD-derived OSV record of the CVE alias, and one that sorts first but whose ID is no alias,
    // both come after the advisory whose ID is an alias.
    osv(&mut sql, osv_snapshot, CVE, &[CVE], "An NVD copy.").await?;
    osv(
        &mut sql,
        osv_snapshot,
        "ALSA-2026-0001",
        &["ALSA-2026-0001", CVE],
        "Not an alias.",
    )
    .await?;
    query("UPDATE scan.findings SET description = 'Grype says so. More.'")
        .execute(&mut sql)
        .await?;

    let found = issue(&server, &auditor)?;
    assert_eq!(found["vulnerability_id"], GHSA, "the key ID never changes");
    let details = &found["details"];
    let cna = &details["cna"];
    assert_eq!(
        (&cna["cve_id"], &cna["assigner"], &cna["version"]),
        (&json!(CVE), &json!("GitHub_M"), &json!("2026-12-11")),
        "{details}"
    );
    assert_eq!(
        cna["cvss"],
        json!([{ "version": "3.1", "vector": CNA_VECTOR, "base_score": 5.9 }])
    );
    assert_eq!(microseconds(&cna["retrieved_at"])?, cve_retrieved);
    let advisory = &details["osv"];
    assert_eq!(
        advisory["id"], GHSA,
        "an alias ID before a record that sorts first and an NVD-derived CVE record"
    );
    assert_eq!(
        advisory["severity"],
        json!([{ "type": "CVSS_V3", "score": CNA_VECTOR }])
    );
    assert_eq!(microseconds(&advisory["retrieved_at"])?, osv_retrieved);
    // The Grype record disagrees (9.8 against the CNA's 5.9): both stay, each with its source.
    assert_eq!(
        (
            &details["cvss"][0]["base_score"],
            &details["cvss"][0]["vector"]
        ),
        (&json!(9.8), &json!(VECTOR))
    );

    // Q2: the CNA sentence first, also over the Grype record's, then Grype's, then OSV's summary,
    // else its details.
    let sentence = &found["sentence"];
    assert_eq!(
        (&sentence["text"], &sentence["source"]),
        (&json!("The CNA says this."), &json!("cve_list"))
    );
    assert_eq!(microseconds(&sentence["retrieved_at"])?, cve_retrieved);
    query("UPDATE enrichment.cve_records SET description = NULL")
        .execute(&mut sql)
        .await?;
    let sentence = issue(&server, &auditor)?["sentence"].clone();
    assert_eq!(
        (&sentence["text"], &sentence["source"]),
        (&json!("Grype says so."), &json!("grype_db"))
    );
    query("UPDATE scan.findings SET description = NULL")
        .execute(&mut sql)
        .await?;
    let sentence = issue(&server, &auditor)?["sentence"].clone();
    assert_eq!(
        (&sentence["text"], &sentence["source"]),
        (&json!("The OSV summary."), &json!("osv"))
    );
    assert_eq!(microseconds(&sentence["retrieved_at"])?, osv_retrieved);
    query("UPDATE enrichment.osv_records SET summary = NULL, details = 'The OSV details. More.' WHERE id = $1")
        .bind(GHSA)
        .execute(&mut sql)
        .await?;
    let sentence = issue(&server, &auditor)?["sentence"].clone();
    assert_eq!(
        (&sentence["text"], &sentence["source"]),
        (&json!("The OSV details."), &json!("osv"))
    );

    // A withdrawn OSV record never joins: the next alias ID's record gives the block.
    query("UPDATE enrichment.osv_records SET withdrawn = now() WHERE id = $1")
        .bind(GHSA)
        .execute(&mut sql)
        .await?;
    assert_eq!(issue(&server, &auditor)?["details"]["osv"]["id"], CVE);

    // With a CVE key ID, its own record comes before another CVE alias's that sorts first.
    let second = "CVE-2025-0001";
    query(
        "INSERT INTO enrichment.cve_records (cve_id, snapshot_id, state, description, cvss) \
         VALUES ($1, $2, 'PUBLISHED', 'Another CVE.', '[]')",
    )
    .bind(second)
    .bind(cve_snapshot)
    .execute(&mut sql)
    .await?;
    query("UPDATE scan.findings SET vulnerability_id = $1, aliases = ARRAY[$1, $2]")
        .bind(CVE)
        .bind(second)
        .execute(&mut sql)
        .await?;
    let found = issue(&server, &auditor)?;
    assert_eq!(
        (
            &found["vulnerability_id"],
            &found["details"]["cna"]["cve_id"]
        ),
        (&json!(CVE), &json!(CVE))
    );

    // A REJECTED CVE record never joins.
    query("UPDATE enrichment.cve_records SET state = 'REJECTED'")
        .execute(&mut sql)
        .await?;
    assert!(issue(&server, &auditor)?["details"].get("cna").is_none());
    let snapshots: i64 = query_scalar("SELECT count(*) FROM enrichment.snapshots")
        .fetch_one(&mut sql)
        .await?;
    assert_eq!(
        snapshots, 2,
        "the served checks write nothing (closed ports)"
    );
    Ok(())
}

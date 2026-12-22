//! OSV re-fetch tests (`test-db` step, served binary, a CVE List and OSV stub): a fleet record not
//! fetched for 7 days is fetched again, and its correction supersedes with history (Story 4.4); a
//! `GHSA-` record stored without its severity word gets it once, and one without a word in OSV is
//! never written again (Story 4.14).

use std::time::Duration;

use serde_json::{Value, json};
use sqlx::{PgPool, query_as, query_scalar};

use crate::{
    blackbox::{
        TestResult,
        findings::{Finding, checked, finding, grype_db},
        osv::{GHSA, LIB, ghsa, lib_on_artifact},
        posture::connection,
        records_stub::{RecordsStub, osv_record},
    },
    enrichment_osv::A,
    enrichment_records::{recorded, served, snapshots_become},
};

#[sqlx::test(migrations = false)]
async fn a_fleet_record_not_fetched_for_7_days_is_fetched_again_and_superseded(
    superuser: PgPool,
) -> TestResult {
    let stub = RecordsStub::start()?;
    let id = "GHSA-ssss-tttt-uuuu";
    stub.publish_osv(
        osv_record(id, "2026-12-10T08:00:00Z", &["CVE-2026-0500"], "Refreshed."),
        &[],
    );
    let (store, server, _) = served(&superuser, "osvrefetch", &stub, "fleet", false).await?;
    let mut sql = store.sql().await?;
    // A record stored 8 days ago that joins a finding: no query lists it and its alias is covered.
    let mut transaction = sqlx::Connection::begin(&mut sql).await?;
    let db = grype_db(&mut transaction).await?;
    connection(
        &mut transaction,
        A,
        "https://registry-a.example",
        "status = 'ok', last_success_at = now()",
    )
    .await?;
    checked(&mut transaction, &db, &[(1, A, false)]).await?;
    finding(&mut transaction, 1, &Finding::new("CVE-2026-0500", "high")).await?;
    let old: i64 = query_scalar(
        "INSERT INTO enrichment.snapshots (source, version, published, retrieved_at, checksum, entries) \
         VALUES ('osv', '2026-11-01T00:00:00Z', '2026-11-01T00:00:00Z', now() - interval '8 days', \
         'sha256:' || repeat('0', 64), 1) RETURNING id",
    )
    .fetch_one(&mut *transaction)
    .await?;
    sqlx::query(
        "INSERT INTO enrichment.osv_records (id, snapshot_id, keys, modified, summary, severity, affected) \
         VALUES ($1, $2, ARRAY[$1, 'CVE-2026-0500'], '2026-11-01T00:00:00Z', 'Old.', '[]', '[]')",
    )
    .bind(id)
    .bind(old)
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;

    assert!(
        snapshots_become(&mut sql, "osv", 2).await?,
        "{}",
        server.log()
    );
    let rows = recorded(&mut sql, "osv").await?;
    let [(new, version, entries, _, _)] = rows.as_slice() else {
        return Err(format!("one recorded snapshot: {rows:?}").into());
    };
    assert_eq!((version.as_str(), *entries), ("2026-12-10T08:00:00Z", 1));
    let current: (String, i64) =
        query_as("SELECT summary, snapshot_id FROM enrichment.osv_records WHERE id = $1")
            .bind(id)
            .fetch_one(&mut sql)
            .await?;
    assert_eq!(current, ("Refreshed.".to_owned(), *new));
    let history: Vec<(String, i64)> =
        query_as("SELECT summary, snapshot_id FROM enrichment.osv_records_history")
            .fetch_all(&mut sql)
            .await?;
    assert_eq!(history, [("Old.".to_owned(), old)]);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_ghsa_record_stored_without_a_severity_is_read_again_once(
    superuser: PgPool,
) -> TestResult {
    let modified = "2026-12-10T08:00:00Z";
    let stub = RecordsStub::start()?;
    let mut record = ghsa(modified, None);
    record["severity"] = json!([]);
    record["database_specific"] = json!({ "severity": "HIGH" });
    // Another one, for which OSV has no word either.
    let wordless = "GHSA-wwww-wwww-wwww";
    let mut without = osv_record(wordless, modified, &[], "No word.");
    without["severity"] = json!([]);
    let (store, server, _) = served(&superuser, "osvghsaword", &stub, "fleet", false).await?;
    let mut sql = store.sql().await?;
    // As an earlier release stored it: the same `modified`, no severity.
    let old: i64 = query_scalar(
        "INSERT INTO enrichment.snapshots (source, version, published, retrieved_at, checksum, entries) \
         VALUES ('osv', $1, now(), now(), 'sha256:' || repeat('0', 64), 1) RETURNING id",
    )
    .bind(modified)
    .fetch_one(&mut sql)
    .await?;
    sqlx::query(
        "INSERT INTO enrichment.osv_records (id, snapshot_id, keys, modified, severity, affected) \
         SELECT id, $2, ARRAY[id], $3::timestamptz, '[]', '[]' FROM unnest($1::text[]) AS id",
    )
    .bind(vec![GHSA, wordless])
    .bind(old)
    .bind(modified)
    .execute(&mut sql)
    .await?;
    lib_on_artifact(&mut sql).await?;
    let query = [json!({ "package": { "purl": LIB } })];
    stub.publish_osv(without, &query);
    stub.publish_osv(record, &query);
    assert!(
        snapshots_become(&mut sql, "osv", 2).await?,
        "{}",
        server.log()
    );

    let severity: Value = query_scalar("SELECT severity FROM enrichment.osv_records WHERE id = $1")
        .bind(GHSA)
        .fetch_one(&mut sql)
        .await?;
    assert_eq!(
        severity,
        json!([{ "type": "database_specific", "score": "HIGH" }])
    );
    // Each check asks for the record that still has no word, so three of its requests are later checks.
    let asked = |id: &str| {
        let path = format!("GET /osv/v1/vulns/{id}");
        stub.requests().iter().filter(|sent| **sent == path).count()
    };
    let started = std::time::Instant::now();
    while asked(wordless) < 4 && started.elapsed() < Duration::from_secs(60) {
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    assert!(asked(wordless) >= 4, "{}", server.log());
    assert_eq!(asked(GHSA), 1, "a record with its word is not read again");
    let written = recorded(&mut sql, "osv").await?;
    let entries: Vec<i32> = written.iter().map(|row| row.2).collect();
    assert_eq!(
        entries,
        [1],
        "only the record that gained its word: {written:?}"
    );
    Ok(())
}

//! Story 4.4 OSV re-fetch test (`test-db` step, served binary, a CVE List and OSV stub): a fleet
//! record not fetched for 7 days is fetched again, and its correction supersedes with history.

use sqlx::{PgPool, query_as, query_scalar};

use crate::{
    blackbox::{
        TestResult,
        findings::{Finding, checked, finding, grype_db},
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

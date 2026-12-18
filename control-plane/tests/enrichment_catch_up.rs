//! Story 4.4 CVE List catch-up tests (`test-db` step, served binary, a CVE List and OSV stub): a missing
//! older delta fails the check, two deltas (one empty) catch up in order, and a bad delta writes nothing.

use jiff::{Timestamp, civil::Date, tz::Offset};
use sqlx::{PgPool, query_scalar};

use crate::{
    blackbox::{
        TestResult,
        records_stub::{RecordsStub, Tamper, cve_record},
        records_zip::delta,
    },
    enrichment_records::{recorded, served, snapshots_become},
    enrichment_updates::{count, freshness, reason_becomes},
};

const CVE_RECORDS: &str = "SELECT count(*) FROM enrichment.cve_records";
const CVE_SNAPSHOTS: &str = "SELECT count(*) FROM enrichment.snapshots WHERE source = 'cve_list'";
const CVE_ENTRIES: &str =
    "SELECT count(*) FROM evidence.ledger WHERE entry_type = 'enrichment.cve_list.activated'";

#[sqlx::test(migrations = false)]
async fn two_deltas_catch_up_in_order_and_a_bad_delta_writes_nothing(
    superuser: PgPool,
) -> TestResult {
    let stub = RecordsStub::start()?;
    let today: Date = Offset::UTC.to_datetime(Timestamp::now()).date();
    let yesterday = today.yesterday()?;
    let (two_ago, three_ago) = (yesterday.yesterday()?, yesterday.yesterday()?.yesterday()?);
    let (store, server, auditor) = served(&superuser, "cvecatchup", &stub, "fleet", false).await?;
    let mut sql = store.sql().await?;
    // A stored version three days old: its delta and the next are due.
    query_scalar::<_, i64>(
        "INSERT INTO enrichment.snapshots (source, version, published, retrieved_at, checksum, entries) \
         VALUES ('cve_list', $1, $1::date::timestamptz, now(), 'sha256:' || repeat('0', 64), 0) RETURNING id",
    )
    .bind(three_ago.to_string())
    .fetch_one(&mut sql)
    .await?;

    // Only yesterday's delta may be not published yet; an older 404 fails the check.
    let missing = format!("the end-of-day delta of {three_ago} is missing");
    assert!(
        reason_becomes(&server, &auditor, "cve_list", Some(&missing))?,
        "{}",
        server.log()
    );
    assert_eq!(freshness(&server, &auditor, "cve_list")?.0["stale"], true);

    stub.publish_delta(
        &three_ago.to_string(),
        delta(&[cve_record("CVE-2021-44228", "A record.", Some(9.8))])?,
    );
    stub.publish_delta(&two_ago.to_string(), delta(&[])?);
    assert!(
        snapshots_become(&mut sql, "cve_list", 3).await?,
        "{}",
        server.log()
    );
    let rows = recorded(&mut sql, "cve_list").await?;
    let applied: Vec<(String, i32, &str)> = rows
        .iter()
        .map(|(_, version, entries, payload, _)| {
            (
                version.clone(),
                *entries,
                payload["kind"].as_str().unwrap_or_default(),
            )
        })
        .collect();
    assert_eq!(
        applied,
        [
            (two_ago.to_string(), 1, "delta"),
            (yesterday.to_string(), 0, "delta")
        ]
    );
    assert!(
        reason_becomes(&server, &auditor, "cve_list", None)?,
        "yesterday's delta is not out yet: a success"
    );

    // A truncated delta for yesterday: refused whole, so nothing changes and the source is stale.
    let before = [
        count(&mut sql, CVE_RECORDS).await?,
        count(&mut sql, CVE_SNAPSHOTS).await?,
        count(&mut sql, CVE_ENTRIES).await?,
    ];
    assert_eq!(before, [1, 3, 2]);
    stub.tamper(Some(Tamper::Truncated));
    stub.publish_delta(
        &yesterday.to_string(),
        delta(&[cve_record("CVE-2026-0042", "Another.", None)])?,
    );
    assert!(
        reason_becomes(&server, &auditor, "cve_list", Some("not readable"))?,
        "{}",
        server.log()
    );
    let (entry, caveats) = freshness(&server, &auditor, "cve_list")?;
    assert_eq!(entry["stale"], true, "{entry}");
    let failed = "The last update of the CVE records (CVE List) failed, so descriptions and CVSS \
                  scores may be out of date.";
    assert_eq!(entry["caveat"], failed, "{entry}");
    assert!(caveats.iter().any(|caveat| caveat == failed), "{caveats:?}");
    let after = [
        count(&mut sql, CVE_RECORDS).await?,
        count(&mut sql, CVE_SNAPSHOTS).await?,
        count(&mut sql, CVE_ENTRIES).await?,
    ];
    assert_eq!(after, before);
    Ok(())
}

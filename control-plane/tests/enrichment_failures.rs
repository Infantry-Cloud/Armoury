//! Stories 4.3, 4.4 and 4.9 enrichment failures (`test-db` step, served binary, the KEV, EPSS and
//! end-of-life stub and the CVE List and OSV stub): a failed or invalid document keeps the previous
//! snapshot or records and is stale; air-gapped makes no request.

use std::time::Duration;

use crate::{
    blackbox::{
        TestResult, becomes_true,
        bundle::import::time,
        enrichment_stub::{EnrichmentStub, Tamper},
        findings::{Finding, checked, finding, grype_db},
        logged_line,
        posture::connection,
        records_stub::{self, RecordsStub, cve_record, osv_record},
        records_zip::baseline,
    },
    enrichment_records,
    enrichment_updates::{
        ENTRIES, count, freshness, publish_first, reason_becomes, served, snapshots_become,
    },
    feed_sources::connected_feed,
};
use sqlx::PgPool;

#[sqlx::test(migrations = false)]
async fn a_failed_or_invalid_fetch_keeps_the_previous_snapshot_and_is_stale(
    superuser: PgPool,
) -> TestResult {
    let stub = EnrichmentStub::start()?;
    publish_first(&stub);
    stub.publish_end_of_life(
        "2026-12-12T00:07:21+00:00",
        &[(
            "django",
            &["pkg:pypi/django"],
            &[("3.2", Some("2024-04-01"), true)],
        )],
    );
    let (store, server, auditor) = served(&superuser, "enrichrefused", &stub, false).await?;
    let mut sql = store.sql().await?;
    assert!(snapshots_become(&mut sql, 1, 1).await?, "{}", server.log());
    let end_of_life = "SELECT count(*) FROM enrichment.snapshots WHERE source = 'end_of_life'";
    assert!(
        becomes_true(Duration::from_secs(60), || Ok(connected_feed(
            &server,
            &auditor,
            "end_of_life"
        )?["versions"]
            .as_array()
            .is_some_and(|versions| versions.len() == 1)))?,
        "{}",
        server.log()
    );
    assert_eq!(count(&mut sql, end_of_life).await?, 1);

    let cases = [
        (
            Some(Tamper::CountMismatch),
            "kev",
            "count 3 is not its 2 entries",
        ),
        (Some(Tamper::Truncated), "epss", "does not gunzip"),
        (Some(Tamper::OutOfRange), "epss", "outside [0, 1]"),
    ];
    for (tamper, feed, reason) in cases {
        stub.tamper(tamper);
        assert!(
            reason_becomes(&server, &auditor, feed, Some(reason))?,
            "{reason}:\n{}",
            server.log()
        );
        let (entry, caveats) = freshness(&server, &auditor, feed)?;
        assert_eq!(entry["stale"], true, "{entry}");
        // Story 4.7: one plain caveat in the entry and the list; the reason only in the entry.
        let failed = if feed == "kev" {
            "The last update of the exploited list (KEV) failed, so Actively exploited may be out of date."
        } else {
            "The last update of the exploit prediction (EPSS) failed, so EPSS scores may be out of date."
        };
        assert_eq!(entry["caveat"], failed, "{entry}");
        assert!(caveats.iter().any(|caveat| caveat == failed), "{caveats:?}");
        assert!(
            caveats.iter().all(|caveat| !caveat.contains(reason)),
            "{caveats:?}"
        );
    }
    // End of life (Story 4.9): a schema 2.x document is refused whole; Settings → Sources says why.
    stub.tamper(Some(Tamper::SchemaTwo));
    assert!(
        feed_failure_becomes(&server, &auditor, "end_of_life", "is not 1.x")?,
        "{}",
        server.log()
    );
    stub.tamper(None);
    stub.fail(true);
    assert!(
        feed_failure_becomes(&server, &auditor, "end_of_life", "HTTP 500")?,
        "{}",
        server.log()
    );
    for feed in ["kev", "epss"] {
        assert!(
            reason_becomes(&server, &auditor, feed, Some("HTTP 500"))?,
            "{}",
            server.log()
        );
        // Story 4.7: Settings → Sources names the failure and its reason.
        let status = connected_feed(&server, &auditor, feed)?;
        let reason = status["last_failure"]["reason"]
            .as_str()
            .unwrap_or_default();
        assert!(reason.contains("HTTP 500"), "{status}");
    }
    // Never partially applied: the first snapshots and entries are all there is.
    assert_eq!(
        count(&mut sql, "SELECT count(*) FROM enrichment.snapshots").await?,
        3
    );
    assert_eq!(
        count(&mut sql, "SELECT count(*) FROM enrichment.end_of_life").await?,
        1
    );
    assert_eq!(
        count(&mut sql, "SELECT count(*) FROM enrichment.kev").await?,
        2
    );
    assert_eq!(
        count(&mut sql, "SELECT count(*) FROM enrichment.epss").await?,
        2
    );
    assert_eq!(count(&mut sql, ENTRIES).await?, 3);
    assert!(logged_line(
        &server,
        &["WARN", "the current one stays", "kev"]
    )?);

    // The source answers again: fresh, with no reason, and still no new snapshot.
    stub.fail(false);
    for feed in ["kev", "epss"] {
        assert!(
            reason_becomes(&server, &auditor, feed, None)?,
            "{}",
            server.log()
        );
        // The last failure stays after the success, which is newer.
        let status = connected_feed(&server, &auditor, feed)?;
        let reason = status["last_failure"]["reason"]
            .as_str()
            .unwrap_or_default();
        assert!(reason.contains("HTTP 500"), "{status}");
        let succeeded = time(&status["last_success"])?;
        assert!(succeeded > time(&status["last_failure"]["at"])?, "{status}");
    }
    assert_eq!(
        count(&mut sql, "SELECT count(*) FROM enrichment.snapshots").await?,
        3
    );
    Ok(())
}

/// Polls Settings → Sources until `feed`'s last failure holds `part`.
fn feed_failure_becomes(
    server: &crate::blackbox::Server,
    session: &str,
    feed: &str,
    part: &str,
) -> TestResult<bool> {
    becomes_true(Duration::from_secs(60), || {
        let status = connected_feed(server, session, feed)?;
        let reason = status["last_failure"]["reason"]
            .as_str()
            .unwrap_or_default();
        Ok(reason.contains(part))
    })
}

#[sqlx::test(migrations = false)]
async fn air_gapped_makes_no_enrichment_request(superuser: PgPool) -> TestResult {
    let stub = EnrichmentStub::start()?;
    publish_first(&stub);
    let (store, server, auditor) = served(&superuser, "enrichairgap", &stub, true).await?;
    assert!(logged_line(
        &server,
        &[
            "KEV, EPSS, CVE List, OSV and end-of-life enrichment configured",
            "true"
        ]
    )?);
    // Three intervals: a connected control plane would have checked each source by now.
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(
        stub.requests(),
        Vec::<String>::new(),
        "no request reaches KEV, EPSS or end of life"
    );
    for feed in ["kev", "epss"] {
        let (entry, _) = freshness(&server, &auditor, feed)?;
        assert_eq!(entry["stale"], true, "{entry}");
        assert!(
            entry.get("as_of").is_none() && entry.get("reason").is_none(),
            "{entry}"
        );
    }
    let mut sql = store.sql().await?;
    assert_eq!(
        count(&mut sql, "SELECT count(*) FROM enrichment.snapshots").await?,
        0
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_refused_cve_list_or_osv_check_writes_nothing_and_is_stale(
    superuser: PgPool,
) -> TestResult {
    let stub = RecordsStub::start()?;
    let today = jiff::tz::Offset::UTC
        .to_datetime(jiff::Timestamp::now())
        .date();
    let records = [cve_record("CVE-2026-0042", "A record.", Some(9.8))];
    // Far fewer records than a real baseline: refused whole.
    stub.publish_baseline(&today.to_string(), baseline(&records, 10)?);
    stub.publish_osv(
        osv_record("GO-2026-0001", "2026-12-08T08:00:00Z", &[], "Go."),
        &[],
    );
    // Before any check, so no valid record is ever fetched.
    stub.tamper(Some(records_stub::Tamper::BadModified));
    let (store, server, auditor) =
        enrichment_records::served(&superuser, "recordsrefused", &stub, "fleet", false).await?;
    let mut sql = store.sql().await?;
    let db = grype_db(&mut sql).await?;
    let a = "00000000-0000-7000-8000-00000000000a";
    connection(&mut sql, a, "https://registry-a.example", "status = 'ok'").await?;
    checked(&mut sql, &db, &[(1, a, false)]).await?;
    finding(&mut sql, 1, &Finding::new("GO-2026-0001", "high")).await?;

    let cases = [("cve_list", "fewer than 100000"), ("osv", "is not a time")];
    for (feed, reason) in cases {
        assert!(
            reason_becomes(&server, &auditor, feed, Some(reason))?,
            "{reason}:\n{}",
            server.log()
        );
    }
    stub.tamper(Some(records_stub::Tamper::Truncated));
    assert!(
        reason_becomes(&server, &auditor, "cve_list", Some("not readable"))?,
        "{}",
        server.log()
    );
    stub.fail(true);
    for feed in ["cve_list", "osv"] {
        assert!(
            reason_becomes(&server, &auditor, feed, Some("HTTP 500"))?,
            "{}",
            server.log()
        );
        let (entry, caveats) = freshness(&server, &auditor, feed)?;
        // OSV without a snapshot dates from its last successful check (the empty fleet at start).
        assert!(
            entry["stale"] == true && (feed == "osv" || entry.get("as_of").is_none()),
            "{entry}"
        );
        // Never loaded: a `feed_missing` gap's caveat; OSV, dated by its check, its failure.
        let caveat = if feed == "osv" {
            "The last update of the open source advisories (OSV) failed, so OSV advisories may be out of date."
        } else {
            "No CVE List records are present, so no finding shows its CNA description or CVSS. Its last update failed."
        };
        assert!(caveats.iter().any(|found| found == caveat), "{caveats:?}");
    }
    // Never partially applied: no snapshot, record or entry.
    for statement in [
        "SELECT count(*) FROM enrichment.snapshots",
        "SELECT count(*) FROM enrichment.cve_records",
        "SELECT count(*) FROM enrichment.osv_records",
        ENTRIES,
    ] {
        assert_eq!(count(&mut sql, statement).await?, 0, "{statement}");
    }
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn air_gapped_makes_no_cve_list_or_osv_request(superuser: PgPool) -> TestResult {
    let stub = RecordsStub::start()?;
    let (_store, server, auditor) =
        enrichment_records::served(&superuser, "recordsairgap", &stub, "full", true).await?;
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(stub.requests(), Vec::<String>::new(), "{}", server.log());
    for feed in ["cve_list", "osv"] {
        let (entry, caveats) = freshness(&server, &auditor, feed)?;
        assert!(
            entry["stale"] == true && entry.get("as_of").is_none(),
            "{entry}"
        );
        assert!(
            caveats.iter().any(|caveat| caveat.starts_with("No ")),
            "{caveats:?}"
        );
    }
    Ok(())
}

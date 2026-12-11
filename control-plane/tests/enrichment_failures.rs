//! Story 4.3 enrichment failures (`test-db` step, served binary, a KEV and EPSS stub): a failed or
//! invalid document keeps the previous snapshot and is stale; air-gapped makes no request.

use std::time::Duration;

use crate::{
    blackbox::{
        TestResult,
        enrichment_stub::{EnrichmentStub, Tamper},
        logged_line,
    },
    enrichment_updates::{
        ENTRIES, count, freshness, publish_first, reason_becomes, served, snapshots_become,
    },
};
use sqlx::PgPool;

#[sqlx::test(migrations = false)]
async fn a_failed_or_invalid_fetch_keeps_the_previous_snapshot_and_is_stale(
    superuser: PgPool,
) -> TestResult {
    let stub = EnrichmentStub::start()?;
    publish_first(&stub);
    let (store, server, auditor) = served(&superuser, "enrichrefused", &stub, false).await?;
    let mut sql = store.sql().await?;
    assert!(snapshots_become(&mut sql, 1, 1).await?, "{}", server.log());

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
        let version = if feed == "kev" {
            "2026.12.10"
        } else {
            "2026-12-11"
        };
        assert!(
            caveats.iter().any(|caveat| caveat.contains(reason)
                && caveat.ends_with(&format!("; {version} stays active."))),
            "{caveats:?}"
        );
    }
    stub.tamper(None);
    stub.fail(true);
    for feed in ["kev", "epss"] {
        assert!(
            reason_becomes(&server, &auditor, feed, Some("HTTP 500"))?,
            "{}",
            server.log()
        );
    }
    // Never partially applied: the first snapshots and entries are all there is.
    assert_eq!(
        count(&mut sql, "SELECT count(*) FROM enrichment.snapshots").await?,
        2
    );
    assert_eq!(
        count(&mut sql, "SELECT count(*) FROM enrichment.kev").await?,
        2
    );
    assert_eq!(
        count(&mut sql, "SELECT count(*) FROM enrichment.epss").await?,
        2
    );
    assert_eq!(count(&mut sql, ENTRIES).await?, 2);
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
    }
    assert_eq!(
        count(&mut sql, "SELECT count(*) FROM enrichment.snapshots").await?,
        2
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn air_gapped_makes_no_enrichment_request(superuser: PgPool) -> TestResult {
    let stub = EnrichmentStub::start()?;
    publish_first(&stub);
    let (store, server, auditor) = served(&superuser, "enrichairgap", &stub, true).await?;
    assert!(logged_line(
        &server,
        &["KEV and EPSS enrichment configured", "true"]
    )?);
    // Three intervals: a connected control plane would have checked each source by now.
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(
        stub.requests(),
        Vec::<String>::new(),
        "no request reaches KEV or EPSS"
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

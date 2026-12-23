//! Story 4.2 DB test (`test-db` step, served binary, a fake Grype): a newer DB supersedes a waiting
//! run, whose unscanned selection falls into the new one, and the backlog stays surfaced (AC 4).

use crate::blackbox::{
    TestResult,
    database::Store,
    findings::get,
    reeval::{V2, V3, fleet, full_run, run_becomes, run_row, scan_db, selected, sorted, version},
    scan::FakeGrype,
};
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test(migrations = false)]
async fn a_newer_db_supersedes_a_waiting_run(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "reevalcoalesce").await?;
    let grype = FakeGrype::new()?;
    let fleet = fleet(&mut store, &grype, [false, true, false]).await?;
    let mut sql = store.sql().await?;
    grype.slow(true)?;
    grype.listing.publish(V2.0, V2.1);
    let (v2, v3) = (version(V2), version(V3));
    assert!(
        run_becomes(&mut sql, &v2, "waiting").await?,
        "{}",
        fleet.server.log()
    );
    let auditor = store.session_for("auditor").await?;
    let posture = get(&fleet.server, "/api/v1/posture", &auditor)?;
    assert_eq!(
        posture["checking"]["active"],
        json!(true),
        "the backlog is surfaced"
    );
    assert_eq!(posture["checking"]["reevaluating"], json!(3));

    // V3 lands while V2's rescans still run.
    grype.listing.publish(V3.0, V3.1);
    assert!(
        run_becomes(&mut sql, &v2, "superseded").await?,
        "{}",
        fleet.server.log()
    );
    assert!(
        run_becomes(&mut sql, &v3, "waiting").await?,
        "{}",
        fleet.server.log()
    );
    assert_eq!(
        selected(&mut sql, &v3).await?,
        sorted(fleet.ids.to_vec()),
        "V2's unscanned selection falls into V3"
    );
    grype.slow(false)?;
    assert!(
        run_becomes(&mut sql, &v3, "evaluated").await?,
        "{}",
        fleet.server.log()
    );
    assert_eq!(run_row(&mut sql, &v3).await?, full_run());
    for id in &fleet.ids {
        assert_eq!(
            scan_db(&mut sql, id).await?,
            v3,
            "coalesced to the newest DB"
        );
    }
    Ok(())
}

//! Story 4.2 DB test (`test-db` step, served binary, a fake Grype): a newer DB supersedes a waiting
//! run, whose unscanned selection falls into the new one, and the backlog stays surfaced (AC 4).

use crate::blackbox::{
    TestResult,
    database::Store,
    findings::get,
    reeval::{DIFF, V2, V3, fleet, history, run_becomes, scan_db, selected, sorted, version},
    scan::FakeGrype,
};
use serde_json::json;
use sqlx::{PgPool, query_scalar};

#[sqlx::test(migrations = false)]
async fn a_newer_db_supersedes_a_waiting_run(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "reevalcoalesce").await?;
    let grype = FakeGrype::new()?;
    let fleet = fleet(&mut store, &grype, [false, true, false]).await?;
    let [a, b, c] = &fleet.ids;
    let mut sql = store.sql().await?;
    let c_history = history(&mut sql, c).await?;
    grype.slow(true)?;
    grype.diff(Some(DIFF))?;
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
    assert_eq!(posture["checking"]["reevaluating"], json!(2));

    // V3 lands while V2's rescans still run; its own delta names nothing.
    grype.diff(None)?;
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
    let expected = sorted(vec![a.clone(), b.clone()]);
    assert_eq!(
        selected(&mut sql, &v3).await?,
        expected,
        "V2's unscanned selection falls into V3"
    );
    grype.slow(false)?;
    assert!(
        run_becomes(&mut sql, &v3, "evaluated").await?,
        "{}",
        fleet.server.log()
    );
    let not_reevaluated: Option<i32> =
        query_scalar("SELECT not_reevaluated FROM reeval.runs WHERE version = $1")
            .bind(&v3)
            .fetch_one(&mut sql)
            .await?;
    assert_eq!(not_reevaluated, Some(0));
    for id in [a, b] {
        assert_eq!(
            scan_db(&mut sql, id).await?,
            v3,
            "coalesced to the newest DB"
        );
    }
    assert_eq!(
        history(&mut sql, c).await?,
        c_history,
        "C advances without a history version"
    );
    let effective: String =
        query_scalar("SELECT db_version FROM scan.evaluations WHERE artifact_id = $1::uuid")
            .bind(c)
            .fetch_one(&mut sql)
            .await?;
    assert_eq!(effective, v3);
    Ok(())
}

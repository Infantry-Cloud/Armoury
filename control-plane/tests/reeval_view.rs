//! Story 4.2 DB test (`test-db` step, rows written by SQL, no server): each branch of
//! `scan.evaluations`, the effective evaluation that posture, Software detail and Issues read.

use sqlx::{PgPool, query, query_as};

use crate::blackbox::{
    TestResult,
    database::Store,
    posture::{artifact, connection, sbom, scan},
};

const CONNECTION: &str = "00000000-0000-7000-8000-00000000c001";
const OLD: &str = "v6.1.10_2026-12-05T06:20:24Z";
const NEW: &str = "v6.1.10_2026-12-06T06:20:24Z";

fn id(n: u32) -> String {
    format!("00000000-0000-7000-8000-{n:012}")
}

#[sqlx::test(migrations = false)]
async fn each_scan_reads_its_own_or_the_runs_evaluation(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "reevalview").await?;
    let mut owner = store.database.owner().await?;
    for (version, built) in [(OLD, "2026-12-05T06:20:24Z"), (NEW, "2026-12-06T06:20:24Z")] {
        query(
            "INSERT INTO feeds.grype_databases (version, schema_version, built, source, activated_at) \
             VALUES ($1, 'v6.1.10', $2::timestamptz, 'test', now() - interval '1 hour')",
        )
        .bind(version)
        .bind(built)
        .execute(&mut owner)
        .await?;
    }
    let ok = "status = 'ok', last_success_at = now() - interval '10 minutes'";
    connection(&mut owner, CONNECTION, "https://registry.example", ok).await?;
    // Scans are 5 min old: 1 unaffected, 2 rescanned after the run started (an activation race),
    // 3 selected but its rescan failed, 4 rescanned on the run's DB.
    for (n, db) in [(1, OLD), (2, OLD), (3, OLD), (4, NEW)] {
        artifact(&mut owner, n, CONNECTION, None, false).await?;
        sbom(&mut owner, n, "done").await?;
        scan(&mut owner, n, "done", db).await?;
    }
    query("UPDATE scan.scans SET evaluated_at = now() - interval '90 seconds' WHERE artifact_id = $1::uuid")
        .bind(id(2))
        .execute(&mut owner)
        .await?;
    query(
        "INSERT INTO reeval.runs (version, previous_version, mode, selected, started_at, \
         finished_at, outcome, not_reevaluated) VALUES ($1, $2, 'delta', 2, \
         now() - interval '2 minutes', now() - interval '1 minute', 'evaluated', 1)",
    )
    .bind(NEW)
    .bind(OLD)
    .execute(&mut owner)
    .await?;
    for n in [3, 4] {
        query("INSERT INTO reeval.selected (version, artifact_id) VALUES ($1, $2::uuid)")
            .bind(NEW)
            .bind(id(n))
            .execute(&mut owner)
            .await?;
    }

    let rows: Vec<(String, String, bool)> = query_as(
        "SELECT e.artifact_id::text, e.db_version, e.evaluated_at = sc.evaluated_at \
         FROM scan.evaluations e JOIN scan.scans sc ON sc.artifact_id = e.artifact_id ORDER BY 1",
    )
    .fetch_all(&mut owner)
    .await?;
    assert_eq!(
        rows,
        [
            (id(1), NEW.to_owned(), false),
            (id(2), OLD.to_owned(), true),
            (id(3), OLD.to_owned(), true),
            (id(4), NEW.to_owned(), true),
        ],
        "1 reads the run; 2, 3 and 4 their own scan"
    );
    let unaffected: bool = sqlx::query_scalar(
        "SELECT e.evaluated_at = r.finished_at FROM scan.evaluations e \
         JOIN reeval.runs r ON r.version = $2 WHERE e.artifact_id = $1::uuid",
    )
    .bind(id(1))
    .bind(NEW)
    .fetch_one(&mut owner)
    .await?;
    assert!(
        unaffected,
        "the unaffected scan reads the run's finish time"
    );

    // Story 4.15: a full run speaks only for what it selected; the rest was out of scope.
    query("UPDATE reeval.runs SET mode = 'full', previous_version = NULL")
        .execute(&mut owner)
        .await?;
    let own: (String, bool) = query_as(
        "SELECT e.db_version, e.evaluated_at = sc.evaluated_at FROM scan.evaluations e \
         JOIN scan.scans sc ON sc.artifact_id = e.artifact_id WHERE e.artifact_id = $1::uuid",
    )
    .bind(id(1))
    .fetch_one(&mut owner)
    .await?;
    assert_eq!(own, (OLD.to_owned(), true), "1 keeps its own scan");
    Ok(())
}

//! Stories 4.13 and 4.14 tests (`test-db` step, served binary): a mode that returns on the same OSV
//! snapshot and a pass with older rules each get one new pass, the feeds name the instance's mode, and PyPI, Go and crates.io packages meet
//! their records through the database prefilter, with the OSV CVSS dated by its OSV snapshot.

use std::time::Duration;

use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, query, query_as, query_scalar};

use crate::{
    blackbox::{
        TestResult,
        database::Store,
        findings::{checked, get, grype_db},
        osv::{
            CONNECTION, GHSA, LIB, OSV_COUNT, PASSES, SEVERE, count_becomes, lib_on_artifact,
            osv_rows, passes,
        },
        posture::connection,
        records_stub::{RecordsStub, osv_record},
        software::{id, packages},
    },
    enrichment_records::served,
};

/// An OSV snapshot with `GHSA` (npm `lib` below 1.0.1), and finished passes of `(mode, rules)` in order.
pub async fn passed(sql: &mut PgConnection, runs: &[(&str, i32)]) -> TestResult {
    let snapshot: i64 = query_scalar(
        "INSERT INTO enrichment.snapshots (source, version, published, retrieved_at, checksum, \
         entries) VALUES ('osv', '2026-12-10T08:00:00Z', now(), now(), 'sha256:' || repeat('a', 64), \
         1) RETURNING id",
    )
    .fetch_one(&mut *sql)
    .await?;
    let affected = json!([{ "package": { "ecosystem": "npm", "name": "lib" },
        "ranges": [{ "type": "SEMVER", "events": [{ "introduced": "0" }, { "fixed": "1.0.1" }] }] }]);
    query(
        "INSERT INTO enrichment.osv_records (id, snapshot_id, keys, modified, severity, affected) \
         VALUES ($1, $2, ARRAY[$1], '2026-12-10T08:00:00Z', '[]', $3)",
    )
    .bind(GHSA)
    .bind(snapshot)
    .bind(affected)
    .execute(&mut *sql)
    .await?;
    for (mode, rules) in runs {
        query(
            "INSERT INTO scan.osv_runs (snapshot_id, mode, rules, started_at, finished_at, artifacts, \
             added, removed, not_evaluated) VALUES ($1, $2, $3, now(), now(), 1, 0, 0, 0)",
        )
        .bind(snapshot)
        .bind(mode)
        .bind(rules)
        .execute(&mut *sql)
        .await?;
    }
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_pass_with_older_rules_runs_again_once(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "osvolderrules").await?;
    let mut sql = store.sql().await?;
    lib_on_artifact(&mut sql).await?;
    passed(&mut sql, &[("fleet", 1)]).await?;
    // The older release stopped inside a pass: its row is not resumed with the newer rules.
    query(
        "INSERT INTO scan.osv_runs (snapshot_id, mode, started_at) \
         SELECT snapshot_id, mode, now() FROM scan.osv_runs",
    )
    .execute(&mut sql)
    .await?;
    store.settings.air_gapped = true;
    let env = &mut store.settings.serve_env;
    env.push(("ARMOURY_OSV_MODE", Some("fleet".to_owned())));
    env.push(("ARMOURY_REENUMERATE_INTERVAL", Some("20m".to_owned())));
    let server = store.settings.serve()?;
    assert!(
        count_becomes(&mut sql, PASSES, 1).await?,
        "{}",
        server.log()
    );
    let count: i64 = query_scalar(OSV_COUNT).fetch_one(&mut sql).await?;
    assert_eq!(count, 1, "the new pass makes the finding");
    let pass = passes(&mut sql).await?.pop().unwrap_or_default();
    assert_eq!(
        (&pass["mode"], &pass["rules"]),
        (&json!("fleet"), &json!(2))
    );
    // The next start looks at once, and the pass above is for the same snapshot, mode and rules.
    drop(server);
    let server = store.settings.serve()?;
    tokio::time::sleep(Duration::from_secs(3)).await;
    let runs: Vec<(i32, bool)> =
        query_as("SELECT rules, finished_at IS NOT NULL FROM scan.osv_runs ORDER BY id")
            .fetch_all(&mut sql)
            .await?;
    assert_eq!(runs, [(1, true), (1, false), (2, true)], "{}", server.log());
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_mode_that_returns_on_the_same_snapshot_gets_a_pass(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "osvmodereturns").await?;
    let mut sql = store.sql().await?;
    lib_on_artifact(&mut sql).await?;
    passed(&mut sql, &[("fleet", 2), ("ids", 2)]).await?;
    // Air-gapped, so only the follower runs: no fetch adds a snapshot.
    store.settings.air_gapped = true;
    let env = &mut store.settings.serve_env;
    env.push(("ARMOURY_OSV_MODE", Some("fleet".to_owned())));
    env.push(("ARMOURY_REENUMERATE_INTERVAL", Some("20m".to_owned())));
    let server = store.settings.serve()?;
    // The pass's entry commits after its artifacts, so wait for the entry.
    assert!(
        count_becomes(&mut sql, PASSES, 1).await?,
        "{}",
        server.log()
    );

    let count: i64 = query_scalar(OSV_COUNT).fetch_one(&mut sql).await?;
    assert_eq!(count, 1, "the returned mode makes its finding again");
    let pass = passes(&mut sql).await?.pop().unwrap_or_default();
    assert_eq!(
        (&pass["mode"], &pass["added"]),
        (&json!("fleet"), &json!(1))
    );
    let auditor = store.session_for("auditor").await?;
    let feeds = get(&server, "/api/v1/feeds", &auditor)?;
    assert_eq!(feeds["osv_mode"], "fleet");
    Ok(())
}

/// An OSV record of `name` in `ecosystem`, below `fixed`, with a CVSS 3.1 vector of 9.8.
fn record(id: &str, ecosystem: &str, name: &str, kind: &str, fixed: &str) -> Value {
    let mut record = osv_record(id, "2026-12-10T08:00:00Z", &[], "Breaks.");
    record["severity"] = json!([{ "type": "CVSS_V3", "score": SEVERE }]);
    record["affected"] = json!([{ "package": { "ecosystem": ecosystem, "name": name },
        "ranges": [{ "type": kind, "events": [{ "introduced": "0" }, { "fixed": fixed }] }] }]);
    record
}

#[sqlx::test(migrations = false)]
async fn pypi_go_and_crates_packages_meet_their_records(superuser: PgPool) -> TestResult {
    let stub = RecordsStub::start()?;
    let (store, server, auditor) =
        served(&superuser, "osvecosystems", &stub, "full", false).await?;
    let mut sql = store.sql().await?;
    let db = grype_db(&mut sql).await?;
    connection(
        &mut sql,
        CONNECTION,
        "https://registry-a.example",
        "status = 'ok', last_success_at = now()",
    )
    .await?;
    checked(&mut sql, &db, &[(1, CONNECTION, false)]).await?;
    packages(
        &mut sql,
        1,
        &[
            (
                "Zope.Interface",
                "5.0",
                "python",
                Some("pkg:pypi/Zope.Interface@5.0"),
            ),
            (
                "github.com/Foo/Bar",
                "v1.2.3",
                "go-module",
                Some("pkg:golang/github.com/Foo/Bar@v1.2.3"),
            ),
            (
                "serde_json",
                "1.0.0",
                "rust-crate",
                Some("pkg:cargo/serde_json@1.0.0"),
            ),
            ("lib", "1.0.0", "npm", Some(LIB)),
        ],
    )
    .await?;
    // Published after the software: a pass that finds no artifact ends the snapshot's evaluation.
    stub.publish_osv_together([
        record("PYSEC-2026-1", "PyPI", "zope_interface", "ECOSYSTEM", "5.1"),
        record(
            "GO-2026-0001",
            "Go",
            "github.com/Foo/Bar",
            "SEMVER",
            "1.2.4",
        ),
        record(
            "RUSTSEC-2026-0001",
            "crates.io",
            "serde_json",
            "SEMVER",
            "1.0.1",
        ),
    ]);
    assert!(
        count_becomes(&mut sql, OSV_COUNT, 3).await?,
        "{}",
        server.log()
    );

    let keys: Vec<String> = osv_rows(&mut sql)
        .await?
        .into_iter()
        .map(|row| row.0)
        .collect();
    assert_eq!(keys, ["GO-2026-0001", "PYSEC-2026-1", "RUSTSEC-2026-0001"]);
    // The OSV CVSS is dated by the OSV snapshot, never by the Grype DB.
    let osv_retrieved: String = query_scalar(
        "SELECT to_char(retrieved_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US') \
         FROM enrichment.snapshots WHERE source = 'osv' ORDER BY id DESC LIMIT 1",
    )
    .fetch_one(&mut sql)
    .await?;
    let list = get(
        &server,
        &format!("/api/v1/findings?artifact_id={}", id(1)),
        &auditor,
    )?;
    let items = list["items"].as_array().cloned().unwrap_or_default();
    let rust = items
        .iter()
        .find(|item| item["vulnerability_id"] == "RUSTSEC-2026-0001")
        .cloned()
        .unwrap_or_default();
    let cvss = &rust["details"]["cvss"][0];
    assert_eq!(
        (&cvss["source"], &rust["sources"]),
        (&json!("osv"), &json!(["osv"])),
        "{list}"
    );
    let at: jiff::Timestamp = cvss["retrieved_at"].as_str().unwrap_or_default().parse()?;
    let snapshot: jiff::Timestamp = format!("{osv_retrieved}Z").parse()?;
    assert_eq!(at.as_microsecond(), snapshot.as_microsecond(), "{cvss}");
    let (grype_at,): (i64,) = query_as(
        "SELECT floor(extract(epoch FROM activated_at) * 1000000)::bigint FROM feeds.grype_databases",
    )
    .fetch_one(&mut sql)
    .await?;
    assert_ne!(at.as_microsecond(), grype_at);
    Ok(())
}

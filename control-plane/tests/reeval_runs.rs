//! Story 4.2 DB tests (`test-db` step, served binary, a fake Grype and DB listing): a new DB
//! rescans only the software its delta names, a dropped finding is resolved by the new version,
//! and unaffected software reads the run without a history version.

use crate::blackbox::{
    TestResult,
    database::Store,
    findings::get,
    reeval::{DIFF, V2, findings, fleet, history, run_becomes, scan_db, selected, sorted, version},
    scan::{DB_BUILT, DB_VERSION, FakeGrype, SCAN_OUTPUT},
};
use serde_json::{Value, json};
use sqlx::{PgPool, query_as, query_scalar};

async fn evaluated_at(sql: &mut sqlx::PgConnection, id: &str) -> TestResult<jiff::Timestamp> {
    let micros: i64 = query_scalar(
        "SELECT floor(extract(epoch FROM evaluated_at) * 1000000)::bigint FROM scan.scans \
         WHERE artifact_id = $1::uuid",
    )
    .bind(id)
    .fetch_one(sql)
    .await?;
    Ok(jiff::Timestamp::from_microsecond(micros)?)
}

#[sqlx::test(migrations = false)]
async fn a_new_db_rescans_only_the_software_its_delta_names(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "reevaldelta").await?;
    let grype = FakeGrype::new()?;
    let fleet = fleet(&mut store, &grype, [false, true, false]).await?;
    let [a, b, c] = &fleet.ids;
    let mut sql = store.sql().await?;
    let b_before = (
        evaluated_at(&mut sql, b).await?,
        history(&mut sql, b).await?.1,
    );
    grype.diff(Some(DIFF))?;
    grype.listing.publish(V2.0, V2.1);
    let v2 = version(V2);
    assert!(
        run_becomes(&mut sql, &v2, "evaluated").await?,
        "{}",
        fleet.server.log()
    );

    // B's rescan finds the same issues: a new evaluation time, no finding version, no change entry.
    assert!(
        evaluated_at(&mut sql, b).await? > b_before.0,
        "B records its new evaluation"
    );
    assert_eq!(
        history(&mut sql, b).await?.1,
        b_before.1,
        "B's findings are unchanged"
    );
    let changes: i64 =
        query_scalar("SELECT count(*) FROM evidence.ledger WHERE entry_type = 'scan.reevaluated'")
            .fetch_one(&mut sql)
            .await?;
    assert_eq!(changes, 0, "an unchanged rescan writes no change entry");

    let run: (String, Option<String>, i32, Option<i32>, Option<String>) = query_as(
        "SELECT mode, previous_version, selected, not_reevaluated, diff_key FROM reeval.runs WHERE version = $1",
    )
    .bind(&v2)
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(
        (run.0.as_str(), run.1.as_deref(), run.2, run.3),
        ("delta", Some(DB_VERSION), 2, Some(0))
    );
    assert!(run.4.is_some(), "the diff output is stored");
    assert_eq!(
        selected(&mut sql, &v2).await?,
        sorted(vec![a.clone(), b.clone()])
    );
    // The diff writes to the DBs it opens (DW-179): the current DB, which is scanned again, goes as a copy.
    let feeds = fleet.server.feeds.join("grype");
    let calls = grype.calls();
    let diffs: Vec<_> = calls
        .iter()
        .filter(|call| call.starts_with("db diff -o json "))
        .collect();
    assert_eq!(diffs.len(), 1, "{calls:?}");
    let built = format!("diff-built {} {}", DB_BUILT, V2.1);
    assert!(calls.contains(&built), "previous, then current: {calls:?}");
    let paths: Vec<_> = diffs[0].split(' ').skip(4).collect();
    let previous = feeds.join(DB_VERSION).join("6");
    assert!(
        paths.len() == 2
            && paths[0] == previous.to_string_lossy()
            && paths[1].ends_with("/current")
            && !paths[1].starts_with(&*feeds.to_string_lossy()),
        "{paths:?}"
    );
    let live = std::fs::metadata(feeds.join(&v2).join("6").join("vulnerability.db"))?;
    assert_eq!(
        live.len(),
        0,
        "the diff left the current live DB as imported"
    );
    for (id, db) in [(a, &v2), (b, &v2), (c, &DB_VERSION.to_owned())] {
        assert_eq!(&scan_db(&mut sql, id).await?, db, "{id}");
    }
    // No image pulled, no SBOM made again: the rescans re-match the stored SBOMs.
    let (sboms, scans): (i64, i64) = query_as(
        "SELECT count(*) FILTER (WHERE entry_type = 'sbom.generated'), \
         count(*) FILTER (WHERE entry_type = 'scan.completed') FROM evidence.ledger",
    )
    .fetch_one(&mut sql)
    .await?;
    assert_eq!((sboms, scans), (3, 5));
    let entry: Value = query_scalar(
        "SELECT payload FROM evidence.ledger WHERE entry_type = 'reeval.fleet_evaluated' \
         AND subject = $1",
    )
    .bind(format!("grype_db:{v2}"))
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(
        entry["summary"],
        json!(format!("fleet evaluated against Grype DB {v2}"))
    );
    assert_eq!(
        (entry["mode"].clone(), entry["selected"].clone()),
        (json!("delta"), json!(2))
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_dropped_finding_is_resolved_by_the_new_version(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "reevalresolved").await?;
    let grype = FakeGrype::new()?;
    let fleet = fleet(&mut store, &grype, [false, true, false]).await?;
    let b = &fleet.ids[1];
    let mut sql = store.sql().await?;
    let before = findings(&mut sql, b).await?;
    // The new DB withdraws the first match, raises a severity and adds a record.
    let mut output: Value = serde_json::from_str(SCAN_OUTPUT)?;
    let matches = output["matches"].as_array_mut().ok_or("matches")?;
    matches.remove(0);
    let raised = matches.last_mut().ok_or("a match")?;
    raised["vulnerability"]["severity"] = json!("Critical");
    let mut new_record = raised.clone();
    new_record["vulnerability"]["id"] = json!("CVE-2099-0001");
    let raised_package = raised["artifact"]["id"].clone();
    let raised_id = raised["vulnerability"]["id"].clone();
    matches.push(new_record);
    grype.output(&output.to_string())?;
    grype.diff(Some(DIFF))?;
    grype.listing.publish(V2.0, V2.1);
    let v2 = version(V2);
    assert!(
        run_becomes(&mut sql, &v2, "evaluated").await?,
        "{}",
        fleet.server.log()
    );

    let after = findings(&mut sql, b).await?;
    let dropped: Vec<&(String, String)> =
        before.iter().filter(|key| !after.contains(key)).collect();
    assert_eq!(dropped.len(), 1, "{before:?} {after:?}");
    let (vulnerability, package) = dropped[0];
    let resolved: Vec<(String, String, String, String)> = query_as(
        "SELECT vulnerability_id, package_id, previous_version, resolved_by \
         FROM scan.resolved_findings WHERE artifact_id = $1::uuid",
    )
    .bind(b)
    .fetch_all(&mut sql)
    .await?;
    assert_eq!(
        resolved,
        [(
            vulnerability.clone(),
            package.clone(),
            DB_VERSION.to_owned(),
            v2.clone()
        )]
    );
    let entry: Value = query_scalar(
        "SELECT payload FROM evidence.ledger WHERE entry_type = 'scan.reevaluated' AND subject = $1",
    )
    .bind(format!("artifact:{b}"))
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(
        entry["resolved"],
        json!([{ "vulnerability_id": vulnerability, "package_id": package }])
    );
    assert_eq!(
        (entry["added"].clone(), entry["changed"].clone()),
        (
            json!([{ "vulnerability_id": "CVE-2099-0001", "package_id": raised_package }]),
            json!([{ "vulnerability_id": raised_id, "package_id": raised_package }])
        )
    );
    assert_eq!(
        (
            entry["previous_db_version"].clone(),
            entry["db_version"].clone()
        ),
        (json!(DB_VERSION), json!(v2))
    );
    let kept: i64 = query_scalar(
        "SELECT count(*) FROM scan.findings_history WHERE artifact_id = $1::uuid AND vulnerability_id = $2",
    )
    .bind(b)
    .bind(vulnerability)
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(kept, 1, "the dropped finding's last version is kept");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn unaffected_software_reads_the_run_without_a_history_version(
    superuser: PgPool,
) -> TestResult {
    let mut store = Store::create(&superuser, "reevalunaffected").await?;
    let grype = FakeGrype::new()?;
    // B and C have findings, but the delta names only A's source package.
    let fleet = fleet(&mut store, &grype, [false, true, true]).await?;
    let c = &fleet.ids[2];
    let mut sql = store.sql().await?;
    let history_before = history(&mut sql, c).await?;
    grype.diff(Some(
        r#"{"schema": "anchore.io/schema/grype/db-diff/json/0.6.0/results", "databases": {}, "packages": [{"ecosystem": "deb", "name": "openssl"}]}"#,
    ))?;
    grype.listing.publish(V2.0, V2.1);
    let v2 = version(V2);
    assert!(
        run_becomes(&mut sql, &v2, "evaluated").await?,
        "{}",
        fleet.server.log()
    );

    assert_eq!(selected(&mut sql, &v2).await?, [fleet.ids[0].clone()]);
    assert_eq!(
        history(&mut sql, c).await?,
        history_before,
        "no history version for C"
    );
    assert_eq!(
        scan_db(&mut sql, c).await?,
        DB_VERSION,
        "its scan row is unchanged"
    );
    let (db, at_matches): (String, bool) = query_as(
        "SELECT e.db_version, e.evaluated_at = r.finished_at FROM scan.evaluations e \
         JOIN reeval.runs r ON r.version = $2 WHERE e.artifact_id = $1::uuid",
    )
    .bind(c)
    .bind(&v2)
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(
        (db.as_str(), at_matches),
        (v2.as_str(), true),
        "C reads the run's version and time"
    );

    // Software detail and posture read the run: no stale "last evaluated" time.
    let finished: String = query_scalar(
        "SELECT to_char(finished_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS') FROM reeval.runs WHERE version = $1",
    )
    .bind(&v2)
    .fetch_one(&mut sql)
    .await?;
    let auditor = store.session_for("auditor").await?;
    let detail = get(&fleet.server, &format!("/api/v1/artifacts/{c}"), &auditor)?;
    let source = |answer: &Value, name: &str| {
        answer["provenance"]["sources"]
            .as_array()
            .and_then(|sources| {
                sources
                    .iter()
                    .find(|source| source["name"] == name)
                    .cloned()
            })
            .unwrap_or_default()
    };
    assert_eq!(
        source(&detail, "grype_db")["version"],
        json!(v2),
        "{detail}"
    );
    let checked = detail["last_checked_at"].as_str().unwrap_or_default();
    assert!(
        checked.starts_with(&finished),
        "{checked} is the run's {finished}"
    );
    let grype_at = source(&detail, "grype")["at"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert!(grype_at.starts_with(&finished), "{grype_at}");
    let posture = get(&fleet.server, "/api/v1/posture", &auditor)?;
    let db = source(&posture, "grype_db");
    assert_eq!(
        (db["version"].clone(), db["count"].clone()),
        (json!(v2), json!(3)),
        "{posture}"
    );
    let posture_at = source(&posture, "grype")["at"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert!(
        posture_at.starts_with(&finished),
        "posture: {posture_at} is the run's {finished}"
    );
    // Issues read the run's DB for C's findings: its retrieval time, not the old DB's.
    let activated: String = query_scalar(
        "SELECT to_char(activated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS') \
         FROM feeds.grype_databases WHERE version = $1",
    )
    .bind(&v2)
    .fetch_one(&mut sql)
    .await?;
    let issues = get(
        &fleet.server,
        &format!("/api/v1/findings?artifact_id={c}"),
        &auditor,
    )?;
    let retrieved = issues["items"][0]["sentence"]["retrieved_at"]
        .as_str()
        .unwrap_or_default();
    assert!(
        retrieved.starts_with(&activated),
        "{retrieved} is V2's {activated}: {issues}"
    );
    assert_eq!(posture["checking"]["active"], json!(false));
    Ok(())
}

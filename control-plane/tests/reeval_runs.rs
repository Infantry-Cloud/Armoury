//! Story 4.2 and 4.15 DB tests (`test-db` step, served binary, a fake Grype and DB listing): a new DB
//! rescans every stored SBOM in scope, a dropped finding is resolved by the new version, and software whose
//! issues stay the same reads the new DB without a new version of its findings.

use crate::blackbox::{
    TestResult,
    database::Store,
    findings::get,
    onboarding::{every_ten_seconds, removal_becomes},
    reeval::{
        V2, findings, fleet, full_run, history, run_becomes, run_row, scan_db, selected, sorted,
        version,
    },
    registry_image::Image,
    scan::{DB_VERSION, FakeGrype, SCAN_OUTPUT, completed_becomes},
};
use serde_json::{Value, json};
use sqlx::{PgPool, query_as, query_scalar};

#[sqlx::test(migrations = false)]
async fn a_new_db_rescans_every_stored_sbom(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "reevalevery").await?;
    let grype = FakeGrype::new()?;
    let fleet = fleet(&mut store, &grype, [false, true, false]).await?;
    let b = &fleet.ids[1];
    let mut sql = store.sql().await?;
    let b_findings = history(&mut sql, b).await?.1;
    grype.listing.publish(V2.0, V2.1);
    let v2 = version(V2);
    assert!(
        run_becomes(&mut sql, &v2, "evaluated").await?,
        "{}",
        fleet.server.log()
    );

    // The previous DB is on the disk, and the run does not use it.
    assert!(fleet.server.feeds.join("grype").join(DB_VERSION).is_dir());
    assert_eq!(run_row(&mut sql, &v2).await?, full_run());
    assert!(
        !grype.calls().iter().any(|call| call.starts_with("db diff")),
        "no DB comparison"
    );
    assert_eq!(selected(&mut sql, &v2).await?, sorted(fleet.ids.to_vec()));
    for id in &fleet.ids {
        assert_eq!(scan_db(&mut sql, id).await?, v2, "{id}");
    }

    // B's rescan finds the same issues: no finding version and no change entry.
    assert_eq!(
        history(&mut sql, b).await?.1,
        b_findings,
        "B's findings are unchanged"
    );
    // No image pulled, no SBOM made again: the rescans re-match the stored SBOMs.
    let (sboms, scans, changes): (i64, i64, i64) = query_as(
        "SELECT count(*) FILTER (WHERE entry_type = 'sbom.generated'), \
         count(*) FILTER (WHERE entry_type = 'scan.completed'), \
         count(*) FILTER (WHERE entry_type = 'scan.reevaluated') FROM evidence.ledger",
    )
    .fetch_one(&mut sql)
    .await?;
    assert_eq!((sboms, scans, changes), (3, 6, 0));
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
        (json!("full"), json!(3))
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn removed_software_is_rescanned_only_when_it_returns(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "reevalscope").await?;
    store.settings.serve_env.extend(every_ten_seconds());
    let grype = FakeGrype::new()?;
    let fleet = fleet(&mut store, &grype, [false, true, true]).await?;
    let [a, b, c] = &fleet.ids;
    let mut sql = store.sql().await?;
    fleet.registry.untag("team/c", "1");
    assert!(
        removal_becomes(&mut sql, c, true).await?,
        "{}",
        fleet.server.log()
    );
    grype.listing.publish(V2.0, V2.1);
    let v2 = version(V2);
    assert!(
        run_becomes(&mut sql, &v2, "evaluated").await?,
        "{}",
        fleet.server.log()
    );
    assert_eq!(
        selected(&mut sql, &v2).await?,
        sorted(vec![a.clone(), b.clone()]),
        "C is out of scope"
    );
    let effective: String =
        query_scalar("SELECT db_version FROM scan.evaluations WHERE artifact_id = $1::uuid")
            .bind(c)
            .fetch_one(&mut sql)
            .await?;
    assert_eq!(effective, DB_VERSION, "the run does not speak for C");

    // C comes back: it is scanned on the current DB at once, not at the next one.
    fleet.registry.image("team/c", "1", &Image::alpine("c"));
    assert!(
        completed_becomes(&mut sql, 6).await?,
        "{}",
        fleet.server.log()
    );
    assert_eq!(scan_db(&mut sql, c).await?, v2);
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
async fn unchanged_software_reads_the_new_db_without_new_finding_versions(
    superuser: PgPool,
) -> TestResult {
    let mut store = Store::create(&superuser, "reevalunchanged").await?;
    let grype = FakeGrype::new()?;
    let fleet = fleet(&mut store, &grype, [false, true, true]).await?;
    let c = &fleet.ids[2];
    let mut sql = store.sql().await?;
    let history_before = history(&mut sql, c).await?;
    grype.listing.publish(V2.0, V2.1);
    let v2 = version(V2);
    assert!(
        run_becomes(&mut sql, &v2, "evaluated").await?,
        "{}",
        fleet.server.log()
    );
    assert_eq!(
        history(&mut sql, c).await?,
        (history_before.0 + 1, history_before.1),
        "one version of C's scan and none of its findings"
    );

    // Software detail and posture read the rescan: no stale "last evaluated" time.
    let rescanned: String = query_scalar(
        "SELECT to_char(sc.evaluated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS') FROM scan.scans sc \
         JOIN reeval.runs r ON r.version = sc.db_version AND sc.evaluated_at >= r.started_at \
         WHERE sc.artifact_id = $1::uuid",
    )
    .bind(c)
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
        checked.starts_with(&rescanned),
        "{checked} is the rescan's {rescanned}"
    );
    let grype_at = source(&detail, "grype")["at"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert!(grype_at.starts_with(&rescanned), "{grype_at}");
    let posture = get(&fleet.server, "/api/v1/posture", &auditor)?;
    let db = source(&posture, "grype_db");
    assert_eq!(
        (db["version"].clone(), db["count"].clone()),
        (json!(v2), json!(3)),
        "{posture}"
    );
    // The newest of the three rescans, so not before C's.
    let posture_at = source(&posture, "grype")["at"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert!(posture_at >= rescanned, "{posture_at} from {rescanned}");
    // Issues show the new DB for C's findings: its retrieval time, not the old DB's.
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

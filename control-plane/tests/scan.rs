//! Story 2.4 scan tests (`test-db` step, served binary, a fake Syft and a fake Grype that prints a
//! real Grype 0.122.1 output): typed findings and `scan.completed`, determinism and a key change.
//! Failures are in `scan_failures.rs`; the DB fetch and air-gapped mode in `scan_feeds.rs`.

use crate::blackbox::{
    TestResult,
    database::Store,
    scan::{
        DB_VERSION, FakeGrype, SCAN_OUTPUT, completed_becomes, fake_syft, rescan, scan_becomes,
        served_with_sbom,
    },
};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, query_as, query_scalar};

/// Every stored column of the artifact's findings, ordered, `valid_from` included.
type Row = (
    String,
    String,
    Vec<String>,
    String,
    Option<String>,
    Option<String>,
    String,
    Option<String>,
    String,
    Vec<String>,
    String,
);

async fn findings(sql: &mut PgConnection, artifact: &str) -> TestResult<Vec<Row>> {
    Ok(query_as(
        "SELECT vulnerability_id, package_id, aliases, severity, severity_source, description, \
         package_name, purl, fix_state, fix_versions, valid_from::text FROM scan.findings \
         WHERE artifact_id = $1::uuid ORDER BY vulnerability_id, package_id",
    )
    .bind(artifact)
    .fetch_all(sql)
    .await?)
}

#[sqlx::test(migrations = false)]
async fn a_stored_sbom_gets_typed_findings_and_a_ledger_entry(superuser: PgPool) -> TestResult {
    // Every typed group shows: busybox's record becomes Negligible, grpc's Unknown with no related one.
    let mut output: Value = serde_json::from_str(SCAN_OUTPUT)?;
    for each in output["matches"]
        .as_array_mut()
        .ok_or("the fixture has no matches")?
    {
        match each["artifact"]["name"].as_str() {
            Some("busybox") => each["vulnerability"]["severity"] = json!("Negligible"),
            Some("google.golang.org/grpc") => each["vulnerability"]["severity"] = json!("Unknown"),
            _ => {}
        }
    }
    let output = serde_json::to_string(&output)?;
    let mut store = Store::create(&superuser, "scan").await?;
    let (grype, syft) = (FakeGrype::new()?, fake_syft()?);
    grype.output(&output)?;
    let (server, _registry, artifact) = served_with_sbom(&mut store, &grype, &syft, vec![]).await?;
    let mut sql = store.sql().await?;
    assert!(
        scan_becomes(&mut sql, &artifact, "done").await?,
        "{}",
        server.log()
    );

    let rows = findings(&mut sql, &artifact).await?;
    let typed: Vec<(&str, &str, Option<&str>)> = rows
        .iter()
        .map(|row| (row.0.as_str(), row.3.as_str(), row.4.as_deref()))
        .collect();
    assert_eq!(
        typed,
        [
            ("CVE-2023-44487", "high", Some("CVE-2023-44487")),
            ("CVE-2023-44487", "medium", Some("CVE-2023-44487")),
            ("CVE-2023-45288", "high", Some("CVE-2023-45288")),
            ("CVE-2025-60876", "negligible", Some("CVE-2025-60876")),
            ("GHSA-hrxh-6v49-42gf", "unrated", None),
        ]
    );
    let aliases: Vec<&[String]> = rows.iter().map(|row| row.2.as_slice()).collect();
    assert_eq!(aliases[1], ["CVE-2023-44487", "GHSA-qppj-fm5r-hxr3"]);
    assert_eq!(aliases[4], ["GHSA-hrxh-6v49-42gf"]);
    // The record's CVSS entry as stored: Grype names no source for it.
    let cvss: Option<String> = query_scalar(
        "SELECT cvss::text FROM scan.findings \
         WHERE artifact_id = $1::uuid AND vulnerability_id = 'GHSA-hrxh-6v49-42gf'",
    )
    .bind(&artifact)
    .fetch_one(&mut sql)
    .await?;
    let cvss: Value = serde_json::from_str(&cvss.ok_or("no CVSS stored")?)?;
    assert_eq!(
        cvss,
        json!([{
            "record": "GHSA-hrxh-6v49-42gf",
            "version": "4.0",
            "vector": "CVSS:4.0/AV:N/AC:L/AT:N/PR:N/UI:N/VC:N/VI:H/VA:H/SC:N/SI:N/SA:N",
            "base_score": 8.8
        }])
    );
    // An alias lookup finds the CVE-keyed finding by its GHSA ID.
    let by_alias: Vec<String> = query_scalar(
        "SELECT package_name FROM scan.findings WHERE aliases @> ARRAY['GHSA-qppj-fm5r-hxr3']",
    )
    .fetch_all(&mut sql)
    .await?;
    assert_eq!(by_alias, ["golang.org/x/net"]);

    // Each finding's last evaluation, Grype version and DB version are its scan row's.
    let (status, sbom_digest, grype_version, db_version, count, key, evaluated): (
        String,
        String,
        String,
        String,
        i32,
        String,
        bool,
    ) = query_as(
        "SELECT c.status, c.sbom_digest, c.grype_version, c.db_version, c.finding_count, \
         c.output_key, c.evaluated_at > now() - interval '5 minutes' FROM scan.scans c \
         JOIN inventory.sboms s ON s.artifact_id = c.artifact_id \
         WHERE c.artifact_id = $1::uuid AND c.sbom_digest = s.sbom_digest",
    )
    .bind(&artifact)
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(
        (
            status.as_str(),
            grype_version.as_str(),
            db_version.as_str(),
            count,
            evaluated
        ),
        ("done", "0.122.1", DB_VERSION, 5, true)
    );
    let objects = store.object_store.objects();
    let (_, stored) = objects
        .iter()
        .find(|(stored, _)| *stored == key)
        .ok_or_else(|| format!("no object {key}"))?;
    assert_eq!(
        stored.as_slice(),
        output.as_bytes(),
        "Grype's output, as it was"
    );

    let entries: Vec<(String, Value, Option<String>, Value, String)> = query_as(
        "SELECT subject, payload, payload_digest, tool_versions, actor FROM evidence.ledger \
         WHERE entry_type = 'scan.completed'",
    )
    .fetch_all(&mut sql)
    .await?;
    assert_eq!(entries.len(), 1, "{entries:?}");
    let (subject, payload, digest, tools, actor) = &entries[0];
    assert_eq!(subject, &format!("artifact:{artifact}"));
    assert_eq!(
        payload,
        &json!({ "artifact_id": artifact, "sbom_digest": sbom_digest, "db_version": DB_VERSION,
            "finding_count": 5, "output_key": key })
    );
    assert_eq!(digest.as_deref(), Some(key.replacen('/', ":", 1).as_str()));
    assert_eq!(
        tools,
        &json!({ "grype": "0.122.1", "grype_db": DB_VERSION })
    );
    assert_eq!(actor, "system:scan");

    // Grype got the one fixed call, on the SBOM in its run folder, which is gone after it.
    let scans: Vec<String> = grype
        .calls()
        .into_iter()
        .filter(|call| call.starts_with("sbom:"))
        .collect();
    assert_eq!(scans.len(), 1, "{scans:?}");
    let folder = server.temp.join("armoury-grype-");
    let expected = format!("{}", folder.display());
    assert!(
        scans[0].starts_with(&format!("sbom:{expected}"))
            && scans[0].ends_with("/sbom.json -o json --by-cve"),
        "{scans:?}"
    );
    let left: Vec<_> = std::fs::read_dir(&server.temp)?
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with("armoury-grype-")
        })
        .collect();
    assert!(left.is_empty(), "the run folder is removed");
    let database = server.feeds.join("grype").join(DB_VERSION);
    assert_eq!(
        grype.scan_env(),
        [format!("{} false", database.display())],
        "Grype got the current DB folder and no auto-update"
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn the_same_sbom_and_db_give_identical_findings(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "scantwice").await?;
    let (grype, syft) = (FakeGrype::new()?, fake_syft()?);
    let (server, _registry, artifact) = served_with_sbom(&mut store, &grype, &syft, vec![]).await?;
    let mut sql = store.sql().await?;
    assert!(completed_becomes(&mut sql, 1).await?, "{}", server.log());
    let first = findings(&mut sql, &artifact).await?;

    // The same matches in another order give the same findings.
    let mut output: Value = serde_json::from_str(SCAN_OUTPUT)?;
    output["matches"]
        .as_array_mut()
        .ok_or("the fixture has no matches")?
        .reverse();
    grype.output(&serde_json::to_string(&output)?)?;
    rescan(&mut sql, &artifact).await?;
    assert!(completed_becomes(&mut sql, 2).await?, "{}", server.log());
    let second = findings(&mut sql, &artifact).await?;
    assert_eq!(first.len(), 5);
    assert_eq!(second, first, "the same rows, with the same valid_from");
    let history: i64 = query_scalar("SELECT count(*) FROM scan.findings_history")
        .fetch_one(&mut sql)
        .await?;
    assert_eq!(history, 0, "an unchanged finding writes no history version");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_key_change_keeps_the_old_key_as_an_alias(superuser: PgPool) -> TestResult {
    // The first DB knows the x/net advisory only by its GHSA ID; a later one gives its CVE.
    let mut output: Value = serde_json::from_str(SCAN_OUTPUT)?;
    let matches = output["matches"]
        .as_array_mut()
        .ok_or("the fixture has no matches")?;
    matches.retain(|each| each["artifact"]["name"] == "golang.org/x/net");
    let later = serde_json::to_string(&output)?;
    output["matches"][0]["vulnerability"]["id"] = json!("GHSA-qppj-fm5r-hxr3");
    output["matches"][0]["relatedVulnerabilities"] = json!([]);
    let earlier = serde_json::to_string(&output)?;

    let mut store = Store::create(&superuser, "scankey").await?;
    let (grype, syft) = (FakeGrype::new()?, fake_syft()?);
    grype.output(&earlier)?;
    let (server, _registry, artifact) = served_with_sbom(&mut store, &grype, &syft, vec![]).await?;
    let mut sql = store.sql().await?;
    assert!(completed_becomes(&mut sql, 1).await?, "{}", server.log());
    grype.output(&later)?;
    rescan(&mut sql, &artifact).await?;
    assert!(completed_becomes(&mut sql, 2).await?, "{}", server.log());

    // A lookup by the old key finds the new row; the old row is closed in history.
    let found: Vec<(String, Vec<String>)> = query_as(
        "SELECT vulnerability_id, aliases FROM scan.findings \
         WHERE aliases @> ARRAY['GHSA-qppj-fm5r-hxr3']",
    )
    .fetch_all(&mut sql)
    .await?;
    assert_eq!(
        found,
        [(
            "CVE-2023-44487".to_owned(),
            vec![
                "CVE-2023-44487".to_owned(),
                "GHSA-qppj-fm5r-hxr3".to_owned()
            ]
        )]
    );
    let closed: Vec<(String, Vec<String>)> = query_as(
        "SELECT vulnerability_id, aliases FROM scan.findings_history WHERE artifact_id = $1::uuid",
    )
    .bind(&artifact)
    .fetch_all(&mut sql)
    .await?;
    assert_eq!(
        closed,
        [(
            "GHSA-qppj-fm5r-hxr3".to_owned(),
            vec!["GHSA-qppj-fm5r-hxr3".to_owned()]
        )]
    );
    Ok(())
}

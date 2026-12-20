//! Story 4.13 tests (`test-db` step, served binary, an OSV stub; a fake Grype and Syft for the rescan):
//! in `fleet` mode an OSV record that Grype misses is a finding with the source `osv`, a later Grype
//! match removes it while a record it does not match stays, and `ids` mode makes none.

use serde_json::{Value, json};
use sqlx::{PgPool, query, query_as, query_scalar};

use crate::{
    blackbox::{
        Server, TestResult,
        database::Store,
        findings::{Finding, finding, get},
        osv::{
            CVE, GHSA, LIB, OSV_COUNT, OsvRow, PASSES, SEVERE, count_becomes, ghsa,
            lib_on_artifact, osv_rows, passes,
        },
        records_stub::{RecordsStub, osv_record},
        sbom::FakeSyft,
        scan::{FakeGrype, SCAN_OUTPUT, rescan, scan_becomes, served_with_sbom},
        software::id,
    },
    enrichment_records::served,
};

const OTHER: &str = "pkg:npm/other@2.0.0";

fn lib_query() -> Value {
    json!({ "package": { "purl": LIB } })
}

/// `[key ID, sources]` of each issue on artifact `n`.
fn sources(server: &Server, session: &str, n: u32) -> TestResult<Vec<Value>> {
    let path = format!("/api/v1/findings?artifact_id={}", id(n));
    let list = get(server, &path, session)?;
    let items = list["items"].as_array().cloned().unwrap_or_default();
    Ok(items
        .iter()
        .map(|item| json!([item["vulnerability_id"], item["sources"]]))
        .collect())
}

#[sqlx::test(migrations = false)]
async fn fleet_mode_makes_a_finding_for_a_record_grype_misses(superuser: PgPool) -> TestResult {
    let stub = RecordsStub::start()?;
    let (store, server, auditor) =
        served(&superuser, "osvfleetfind", &stub, "fleet", false).await?;
    let mut sql = store.sql().await?;
    lib_on_artifact(&mut sql).await?;
    stub.publish_osv(ghsa("2026-12-10T08:00:00Z", None), &[lib_query()]);
    assert!(
        count_becomes(&mut sql, OSV_COUNT, 1).await?,
        "{}",
        server.log()
    );

    let expected: OsvRow = (
        CVE.to_owned(),
        vec![CVE.to_owned(), GHSA.to_owned()],
        "critical".to_owned(),
        Some(GHSA.to_owned()),
        "fixed".to_owned(),
        vec!["1.0.1".to_owned()],
    );
    assert_eq!(osv_rows(&mut sql).await?, vec![expected]);
    let (package_id, cvss): (String, Value) =
        query_as("SELECT package_id, cvss FROM scan.findings WHERE source = 'osv'")
            .fetch_one(&mut sql)
            .await?;
    assert_eq!(package_id, LIB);
    assert_eq!(cvss[0]["source"], "osv");
    assert_eq!(cvss[0]["vector"], SEVERE);
    assert_eq!(cvss[0]["base_score"], 9.8);
    // Issues and Software (the artifact's issues) show it with its source.
    assert_eq!(sources(&server, &auditor, 1)?, vec![json!([CVE, ["osv"]])]);
    let added: Value = query_scalar(
        "SELECT payload FROM evidence.ledger WHERE entry_type = 'scan.osv_evaluated' AND subject = $1",
    )
    .bind(format!("artifact:{}", id(1)))
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(added["mode"], "fleet");
    assert_eq!(
        added["added"],
        json!([{ "vulnerability_id": CVE, "package_id": LIB }])
    );
    assert_eq!(added["removed"], json!([]));
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn ids_mode_makes_no_osv_finding_and_the_feeds_say_so(superuser: PgPool) -> TestResult {
    let stub = RecordsStub::start()?;
    // Published first: `ids` mode asks each uncovered alias once in a process.
    stub.publish_osv(ghsa("2026-12-10T08:00:00Z", None), &[]);
    let (store, server, auditor) = served(&superuser, "osvidsmode", &stub, "ids", false).await?;
    let mut sql = store.sql().await?;
    // One commit, so no pass can run between the Grype finding and the old OSV finding.
    let mut fixture = sqlx::Connection::begin(&mut sql).await?;
    lib_on_artifact(&mut fixture).await?;
    // Grype found `GHSA` on another package, so `ids` mode fetches the record that holds `lib`.
    let other = Finding {
        name: "other",
        version: "2.0.0",
        purl: Some(OTHER),
        ..Finding::new(GHSA, "high")
    };
    finding(&mut fixture, 1, &other).await?;
    // An OSV finding left from an earlier `fleet` mode.
    query(
        "INSERT INTO scan.findings (artifact_id, package_id, vulnerability_id, aliases, severity, \
         package_name, package_version, package_type, purl, fix_state, fix_versions, source) \
         VALUES ($1::uuid, $2, $3, ARRAY[$3], 'unrated', 'lib', '1.0.0', 'npm', $2, 'unknown', '{}', 'osv')",
    )
    .bind(id(1))
    .bind(LIB)
    .bind(CVE)
    .execute(&mut *fixture)
    .await?;
    fixture.commit().await?;
    assert!(
        count_becomes(&mut sql, PASSES, 1).await?,
        "{}",
        server.log()
    );

    assert_eq!(
        osv_rows(&mut sql).await?,
        vec![],
        "no OSV finding; the old one is removed"
    );
    let pass = &passes(&mut sql).await?[0];
    assert_eq!(
        (&pass["mode"], &pass["artifacts"], &pass["removed"]),
        (&json!("ids"), &json!(1), &json!(1))
    );
    assert_eq!(
        sources(&server, &auditor, 1)?,
        vec![json!([GHSA, ["grype_db"]])]
    );
    let feeds = get(&server, "/api/v1/feeds", &auditor)?;
    assert_eq!(feeds["osv_mode"], "ids");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_grype_alias_of_the_record_keeps_one_finding(superuser: PgPool) -> TestResult {
    let stub = RecordsStub::start()?;
    stub.publish_osv(ghsa("2026-12-10T08:00:00Z", None), &[lib_query()]);
    // A record of `other` that Grype never matches: every scan in `fleet` mode keeps its finding.
    let mut kept = osv_record(
        "GHSA-oooo-tttt-hhhh",
        "2026-12-10T08:00:00Z",
        &[],
        "Other breaks.",
    );
    kept["affected"][0]["package"]["name"] = json!("other");
    kept["affected"][0]["ranges"][0]["events"][1]["fixed"] = json!("2.0.1");
    stub.publish_osv(kept, &[json!({ "package": { "purl": OTHER } })]);
    let mut store = Store::create(&superuser, "osvgrypealias").await?;
    let grype = FakeGrype::new()?;
    let mut output: Value = serde_json::from_str(SCAN_OUTPUT)?;
    let mut matched = output["matches"][0].clone();
    output["matches"] = json!([]);
    grype.output(&output.to_string())?;
    let sbom = json!({ "descriptor": { "name": "syft", "version": "1.57.2" }, "artifacts": [
        { "id": "lib-1", "name": "lib", "version": "1.0.0", "type": "npm", "purl": LIB },
        { "id": "other-1", "name": "other", "version": "2.0.0", "type": "npm", "purl": OTHER }] });
    let syft = FakeSyft::new(&format!("echo '{sbom}'"))?;
    let mut env: Vec<(&'static str, Option<String>)> = stub.env().into_iter().collect();
    env.push(("ARMOURY_OSV_MODE", Some("fleet".to_owned())));
    env.push(("ARMOURY_ENRICHMENT_UPDATE_INTERVAL", Some("1s".to_owned())));
    let (server, _registry, artifact) = served_with_sbom(&mut store, &grype, &syft, env).await?;
    let mut sql = store.sql().await?;
    let auditor = store.session_for("auditor").await?;
    assert!(
        scan_becomes(&mut sql, &artifact, "done").await?,
        "{}",
        server.log()
    );
    assert!(
        count_becomes(&mut sql, OSV_COUNT, 2).await?,
        "{}",
        server.log()
    );

    // Grype now matches the same package with an alias of the record: the rescan's transaction drops
    // the OSV finding, so the issue stays one finding.
    matched["vulnerability"]["id"] = json!(CVE);
    matched["relatedVulnerabilities"] = json!([{ "id": GHSA, "severity": "Critical" }]);
    matched["artifact"] =
        json!({ "id": "lib-1", "name": "lib", "version": "1.0.0", "type": "npm", "purl": LIB });
    output["matches"] = json!([matched]);
    grype.output(&output.to_string())?;
    rescan(&mut sql, &artifact).await?;
    assert!(
        count_becomes(&mut sql, OSV_COUNT, 1).await?,
        "{}",
        server.log()
    );
    let kept: Vec<String> = osv_rows(&mut sql)
        .await?
        .into_iter()
        .map(|row| row.0)
        .collect();
    assert_eq!(
        kept,
        ["GHSA-oooo-tttt-hhhh"],
        "the record Grype misses stays"
    );

    let grype_rows: Vec<(String, Vec<String>)> =
        query_as("SELECT vulnerability_id, aliases FROM scan.findings WHERE source = 'grype_db'")
            .fetch_all(&mut sql)
            .await?;
    assert_eq!(
        grype_rows,
        vec![(CVE.to_owned(), vec![CVE.to_owned(), GHSA.to_owned()])]
    );
    let list = get(
        &server,
        &format!("/api/v1/findings?artifact_id={artifact}"),
        &auditor,
    )?;
    let items = list["items"].as_array().cloned().unwrap_or_default();
    let found: Vec<Value> = items
        .iter()
        .map(|item| json!([item["vulnerability_id"], item["sources"]]))
        .collect();
    assert_eq!(
        found,
        [
            json!([CVE, ["grype_db"]]),
            json!(["GHSA-oooo-tttt-hhhh", ["osv"]])
        ],
        "{list}"
    );
    let evaluated: Vec<Value> = query_scalar(
        "SELECT payload FROM evidence.ledger WHERE entry_type = 'scan.osv_evaluated' \
         AND subject = $1 ORDER BY seq",
    )
    .bind(format!("artifact:{artifact}"))
    .fetch_all(&mut sql)
    .await?;
    let last = evaluated.last().cloned().unwrap_or_default();
    assert_eq!(
        (&last["mode"], &last["removed"]),
        (
            &json!("fleet"),
            &json!([{ "vulnerability_id": CVE, "package_id": LIB }])
        ),
        "{evaluated:?}"
    );
    Ok(())
}

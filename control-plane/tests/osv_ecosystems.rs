//! Story 4.14 tests (`test-db` step, served binary, an OSV stub, `full` mode): Maven, NuGet, RubyGems
//! and Packagist packages meet their records through the database prefilter, each finding with the
//! severity of its vector, its `database_specific` word or its `MAL-` ID.

use serde_json::{Value, json};
use sqlx::{PgPool, query_as};

use crate::{
    blackbox::{
        TestResult,
        findings::{checked, get, grype_db},
        osv::{CONNECTION, PASSES, SEVERE, count_becomes, osv_rows, passes},
        posture::connection,
        records_stub::{RecordsStub, osv_record},
        software::{id, packages},
    },
    enrichment_records::served,
};

const DRUPAL: &str = "Packagist:https://packages.drupal.org/8";

/// An OSV record of `name` in `ecosystem` below `fixed`, without a CVSS vector.
fn record(id: &str, ecosystem: &str, name: &str, fixed: &str) -> Value {
    let mut record = osv_record(id, "2026-12-10T08:00:00Z", &[], "Breaks.");
    record["severity"] = json!([]);
    record["affected"] = json!([{ "package": { "ecosystem": ecosystem, "name": name },
        "ranges": [{ "type": "ECOSYSTEM", "events": [{ "introduced": "0" }, { "fixed": fixed }] }] }]);
    record
}

fn with(mut record: Value, field: &str, value: Value) -> Value {
    record[field] = value;
    record
}

#[sqlx::test(migrations = false)]
async fn maven_nuget_rubygems_and_packagist_packages_meet_their_records(
    superuser: PgPool,
) -> TestResult {
    let stub = RecordsStub::start()?;
    let (store, server, auditor) =
        served(&superuser, "osvfourecosystems", &stub, "full", false).await?;
    let mut sql = store.sql().await?;
    let db = grype_db(&mut sql).await?;
    connection(
        &mut sql,
        CONNECTION,
        "https://registry-a.example",
        "status = 'ok', last_success_at = now()",
    )
    .await?;
    // One commit, so no pass can see the artifact without its packages.
    let mut fixture = sqlx::Connection::begin(&mut sql).await?;
    checked(&mut fixture, &db, &[(1, CONNECTION, false)]).await?;
    // Each ecosystem: a version that its record holds, then one that it does not hold or that does not parse.
    let held = [
        "pkg:maven/org.acme/core@2.0-rc1",
        "pkg:nuget/Acme.Lib@1.2.3.4",
        "pkg:gem/active_lib@1.0.0.rc1",
        "pkg:composer/Acme/Lib@v1.0.0-beta1",
        "pkg:composer/drupal/webform@5.10.0",
    ];
    let clear = [
        "pkg:maven/org.acme/core@2.0.Final",
        "pkg:nuget/Acme.Lib@1.2.3.5%2Bbuild",
        "pkg:gem/active_lib@1.0",
        "pkg:composer/Acme/Lib@1.0",
    ];
    let unparsed = [
        "pkg:maven/org.acme/core@latest",
        "pkg:nuget/Acme.Lib@1.2.3.4.5",
        "pkg:gem/active_lib@1.0.0-java",
        "pkg:composer/Acme/Lib@dev-main",
    ];
    for purl in held.iter().chain(&clear).chain(&unparsed) {
        let (name, version) = purl.rsplit_once('@').ok_or("a purl without a version")?;
        packages(&mut fixture, 1, &[(name, version, "any", Some(*purl))]).await?;
    }
    fixture.commit().await?;

    let word = |text: &str| json!({ "severity": text, "cwe_ids": ["CWE-1"] });
    stub.publish_osv_together([
        with(
            record("GHSA-mmmm-vvvv-nnnn", "Maven", "org.acme:core", "2.0"),
            "database_specific",
            word("MODERATE"),
        ),
        with(
            record("GHSA-nnnn-gggg-tttt", "NuGet", "acme.lib", "1.2.3.5"),
            "severity",
            json!([{ "type": "CVSS_V3", "score": SEVERE }]),
        ),
        record("MAL-2026-0001", "RubyGems", "active_lib", "1.0.0"),
        with(
            record("GHSA-pppp-hhhh-pppp", "Packagist", "acme/lib", "1.0.0"),
            "database_specific",
            word("LOW"),
        ),
        // No vector, word or `MAL-` ID; its `database_specific` has another shape.
        with(
            record("DRUPAL-CONTRIB-2026-001", DRUPAL, "drupal/webform", "6.0.0"),
            "database_specific",
            json!(["HIGH"]),
        ),
    ]);
    assert!(
        count_becomes(&mut sql, PASSES, 1).await?,
        "{}",
        server.log()
    );

    let rows: Vec<Value> = osv_rows(&mut sql)
        .await?
        .into_iter()
        .map(|(key, _, severity, source, _, fixed)| json!([key, severity, source, fixed]))
        .collect();
    let [maven, nuget, gem, composer, drupal] = [
        "GHSA-mmmm-vvvv-nnnn",
        "GHSA-nnnn-gggg-tttt",
        "MAL-2026-0001",
        "GHSA-pppp-hhhh-pppp",
        "DRUPAL-CONTRIB-2026-001",
    ];
    assert_eq!(
        rows,
        [
            json!([drupal, "unrated", null, ["6.0.0"]]),
            json!([maven, "medium", maven, ["2.0"]]),
            json!([nuget, "critical", nuget, ["1.2.3.5"]]),
            json!([composer, "low", composer, ["1.0.0"]]),
            json!([gem, "critical", gem, ["1.0.0"]]),
        ]
    );
    let found: Vec<(String, String)> = query_as(
        "SELECT vulnerability_id, package_id FROM scan.findings WHERE source = 'osv' ORDER BY 1",
    )
    .fetch_all(&mut sql)
    .await?;
    let on = |key: &str, purl: &str| (key.to_owned(), purl.to_owned());
    assert_eq!(
        found,
        [
            on(drupal, held[4]),
            on(maven, held[0]),
            on(nuget, held[1]),
            on(composer, held[3]),
            on(gem, held[2]),
        ]
    );
    let pass = passes(&mut sql).await?.pop().unwrap_or_default();
    assert_eq!(
        [&pass["added"], &pass["not_evaluated"], &pass["rules"]],
        [&json!(5), &json!(4), &json!(2)],
        "{pass}"
    );
    // The word reaches the technical details as an entry of its own type.
    let path = format!("/api/v1/findings?artifact_id={}", id(1));
    let list = get(&server, &path, &auditor)?;
    let items = list["items"].as_array().cloned().unwrap_or_default();
    let details = items
        .iter()
        .find(|item| item["vulnerability_id"] == maven)
        .map(|item| item["details"]["osv"]["severity"].clone());
    assert_eq!(
        details,
        Some(json!([{ "type": "database_specific", "score": "MODERATE" }])),
        "{list}"
    );
    Ok(())
}

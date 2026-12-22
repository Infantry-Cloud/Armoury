//! Story 4.13 by bundle (`test-db` step, served air-gapped binary, a bundle that the real `armoury
//! bundle create` makes; DW-194): an imported OSV snapshot makes findings and one recorded pass in
//! `fleet` mode, and the instance's own mode decides, never the bundle's. Story 4.14: a bundle gives a
//! stored `GHSA-` record its severity word once.

use serde_json::{Value, json};
use sqlx::{PgPool, query, query_scalar};

use crate::blackbox::{
    TestResult,
    bundle::{
        import::{Imports, assert_imported, import, manifest_of, trusting},
        sources::{SCOPE_RECORDS, npm_query},
    },
    database::Store,
    findings::get,
    osv::{
        CVE, GHSA, LIB, OSV_COUNT, OsvRow, PASSES, count_becomes, ghsa, lib_on_artifact, osv_rows,
        passes,
    },
    records_stub::osv_record,
    scan::FakeGrype,
    software::id,
};

#[sqlx::test(migrations = false)]
async fn an_imported_osv_snapshot_makes_findings_only_in_the_instances_own_mode(
    superuser: PgPool,
) -> TestResult {
    let imports = Imports::ready("importosv")?;
    let record = ghsa("2026-12-10T08:00:00Z", None);
    let records = &imports.operator.sources.records;
    records.publish_osv(record, &[npm_query()]);
    let bundle = imports.first()?;
    assert_eq!(manifest_of(&bundle)?["scope"]["osv_mode"], "fleet");
    let mut store = Store::create(&superuser, "importosv").await?;
    let mut sql = store.sql().await?;
    lib_on_artifact(&mut sql).await?;
    let grype = FakeGrype::new()?;
    trusting(&mut store, &grype, &imports)?;
    let mode = "ARMOURY_OSV_MODE";
    store
        .settings
        .serve_env
        .push((mode, Some("fleet".to_owned())));
    let server = store.settings.serve()?;
    let admin = store.session_as("admin", "ada").await?;
    assert_imported(
        &import(&server, &admin, &bundle)?,
        &bundle,
        ["activated"; 6],
    )?;
    assert!(
        count_becomes(&mut sql, PASSES, 1).await?,
        "{}",
        server.log()
    );

    // Each stub record names npm `lib` below 1.0.1, which the artifact holds; Grype found none of them.
    let rows = osv_rows(&mut sql).await?;
    let found: Vec<&str> = rows.iter().map(|row| row.0.as_str()).collect();
    let [alpine, _, paged, go] = SCOPE_RECORDS;
    assert_eq!(found, [alpine, "CVE-2026-0042", CVE, paged, go]);
    let expected: OsvRow = (
        CVE.to_owned(),
        vec![CVE.to_owned(), GHSA.to_owned()],
        "critical".to_owned(),
        Some(GHSA.to_owned()),
        "fixed".to_owned(),
        vec!["1.0.1".to_owned()],
    );
    assert!(rows.contains(&expected), "{rows:?}");
    let path = format!("/api/v1/findings?artifact_id={}", id(1));
    let list = get(&server, &path, &admin)?;
    let items = list["items"].as_array().cloned().unwrap_or_default();
    let shown: Vec<Value> = items
        .iter()
        .filter(|item| item["vulnerability_id"] == CVE)
        .map(|item| json!([item["package"]["purl"], item["sources"]]))
        .collect();
    assert_eq!(shown, [json!([LIB, ["osv"]])], "{list}");

    // The pass is of the one OSV snapshot, which the import activated.
    let snapshot: i64 = query_scalar("SELECT id FROM enrichment.snapshots WHERE source = 'osv'")
        .fetch_one(&mut sql)
        .await?;
    let pass = passes(&mut sql).await?.pop().unwrap_or_default();
    assert_eq!(
        [&pass["snapshot_id"], &pass["mode"], &pass["added"]],
        [&json!(snapshot), &json!("fleet"), &json!(5)],
        "{pass}"
    );

    // The same data in `ids` mode: a bundle made for `fleet` gives this instance no OSV finding.
    drop(server);
    let env = &mut store.settings.serve_env;
    env.retain(|(name, _)| *name != mode);
    env.push((mode, Some("ids".to_owned())));
    let server = store.settings.serve()?;
    assert!(
        count_becomes(&mut sql, PASSES, 2).await?,
        "{}",
        server.log()
    );
    let pass = passes(&mut sql).await?.pop().unwrap_or_default();
    assert_eq!(
        [&pass["snapshot_id"], &pass["mode"], &pass["removed"]],
        [&json!(snapshot), &json!("ids"), &json!(5)],
        "{pass}"
    );
    let left: i64 = query_scalar(OSV_COUNT).fetch_one(&mut sql).await?;
    assert_eq!(left, 0, "the instance's own mode decides");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_bundle_gives_a_stored_ghsa_record_its_severity_and_never_an_older_record(
    superuser: PgPool,
) -> TestResult {
    let imports = Imports::ready("importosvword")?;
    let mut record = ghsa("2026-12-10T08:00:00Z", None);
    record["severity"] = json!([]);
    record["database_specific"] = json!({ "severity": "HIGH" });
    let records = &imports.operator.sources.records;
    records.publish_osv(record, &[npm_query()]);
    // OSV has no word for this one, so it never makes the same bundle newer.
    let mut wordless = osv_record(
        "GHSA-wwww-wwww-wwww",
        "2026-12-10T08:00:00Z",
        &[],
        "No word.",
    );
    wordless["severity"] = json!([]);
    records.publish_osv(wordless, &[npm_query()]);
    let bundle = imports.first()?;
    let mut store = Store::create(&superuser, "importosvword").await?;
    let mut sql = store.sql().await?;
    let grype = FakeGrype::new()?;
    trusting(&mut store, &grype, &imports)?;
    let server = store.settings.serve()?;
    let admin = store.session_as("admin", "ada").await?;
    assert_imported(
        &import(&server, &admin, &bundle)?,
        &bundle,
        ["activated"; 6],
    )?;

    // As an earlier release stored it, without its severity; first a newer record than the bundle's.
    let stored = "UPDATE enrichment.osv_records SET severity = '[]', modified = $2::timestamptz WHERE id = $1";
    query(stored)
        .bind(GHSA)
        .bind("2026-12-10T08:00:01Z")
        .execute(&mut sql)
        .await?;
    let older = import(&server, &admin, &bundle)?;
    assert_eq!(older.status, 409, "{}", older.body);
    query(stored)
        .bind(GHSA)
        .bind("2026-12-10T08:00:00Z")
        .execute(&mut sql)
        .await?;
    let same = "unchanged";
    assert_imported(
        &import(&server, &admin, &bundle)?,
        &bundle,
        [same, same, same, same, "activated", same],
    )?;
    let severity: Value = query_scalar("SELECT severity FROM enrichment.osv_records WHERE id = $1")
        .bind(GHSA)
        .fetch_one(&mut sql)
        .await?;
    assert_eq!(
        severity,
        json!([{ "type": "database_specific", "score": "HIGH" }])
    );
    let again = import(&server, &admin, &bundle)?;
    assert_eq!(again.status, 409, "{}", again.body);
    Ok(())
}

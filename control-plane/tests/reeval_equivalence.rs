//! Story 4.2 AC 2 (`test-db` step, served binary, the pinned Grype; DW-144): on two real Grype DBs a week
//! apart, the findings after a delta re-evaluation are those of a full rescan. Each artifact holds one
//! real package, so no other key can select it; `fixtures/reeval-equivalence/prune.sql` made the DBs.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use sqlx::{PgConnection, PgPool, query_as, query_scalar};

use crate::blackbox::{
    TestResult,
    connections::body,
    database::Store,
    grype_listing::GrypeListing,
    reeval::{run_becomes, version},
    registry_image::Image,
    registry_stub::RegistryStub,
    sbom::{FakeSyft, real_binary},
    scan::{completed_becomes, rescan},
};

const A: (&str, &str) = ("v6.1.10", "2026-12-09T06:24:53Z");
const B: (&str, &str) = ("v6.1.10", "2026-12-16T06:19:50Z");
const DB_A: &[u8] = include_bytes!("fixtures/reeval-equivalence/a.tar.zst");
const DB_B: &[u8] = include_bytes!("fixtures/reeval-equivalence/b.tar.zst");
/// Syft documents by case, each with one package of a real image.
const SBOMS: &str = include_str!("fixtures/reeval-equivalence/sboms.json");
/// The cases without a change from A to B; every other case has one.
const SAME: [&str; 3] = ["same-apk", "same-java", "same-python"];

type Findings = BTreeMap<String, Vec<Value>>;

/// Each case's findings with every stored column except the row's version time.
async fn findings(sql: &mut PgConnection) -> TestResult<Findings> {
    let rows: Vec<(String, Value)> = query_as(
        "SELECT a.repository, coalesce(jsonb_agg(to_jsonb(f) - 'valid_from' - 'artifact_id' \
         ORDER BY f.vulnerability_id, f.package_id) FILTER (WHERE f.artifact_id IS NOT NULL), '[]') \
         FROM inventory.artifacts a LEFT JOIN scan.findings f ON f.artifact_id = a.id GROUP BY 1",
    )
    .fetch_all(sql)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(repository, found)| {
            let case = repository.trim_start_matches("team/").to_owned();
            (case, found.as_array().cloned().unwrap_or_default())
        })
        .collect())
}

/// The cases whose findings differ.
fn differing<'a>(left: &'a Findings, right: &Findings) -> BTreeSet<&'a str> {
    left.iter()
        .filter(|(case, found)| right.get(*case) != Some(found))
        .map(|(case, _)| case.as_str())
        .collect()
}

#[sqlx::test(migrations = false)]
async fn a_delta_and_a_full_rescan_store_the_same_findings(superuser: PgPool) -> TestResult {
    let sboms: BTreeMap<String, Value> = serde_json::from_str(SBOMS)?;
    let cases = i64::try_from(sboms.len())?;
    let mut store = Store::create(&superuser, "reevalequal").await?;
    let listing = GrypeListing::start()?;
    listing.publish_archive(A.0, A.1, DB_A.to_vec());
    let syft = FakeSyft::new("exit 1")?;
    let folder = syft.path.parent().ok_or("no folder")?.to_owned();
    let registry = RegistryStub::anonymous()?;
    let mut script = String::from("case \"$*\" in\n");
    for (case, sbom) in &sboms {
        let file = folder.join(format!("{case}.json"));
        std::fs::write(&file, sbom.to_string())?;
        script += &format!("*team/{case}@*) /bin/cat '{}' ;;\n", file.display());
        registry.image(&format!("team/{case}"), "1", &Image::alpine(case));
    }
    syft.replace(&format!("{script}*) exit 1 ;;\nesac"))?;
    let grype = real_binary("grype")?;
    store.settings.serve_env.extend([
        ("ARMOURY_TEST_SYFT", Some(syft.path.display().to_string())),
        ("ARMOURY_TEST_GRYPE", Some(grype.display().to_string())),
        ("ARMOURY_TEST_GRYPE_DB_LISTING", Some(listing.url())),
        ("ARMOURY_FEEDS_UPDATE_INTERVAL", Some("1s".to_owned())),
        ("ARMOURY_SCAN_WORKERS", Some("4".to_owned())),
    ]);
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let saved = body(&registry.url(), "anonymous", "catalog", &[], Value::Null);
    let connection = server.create_connection(&admin, &saved)?;
    server.wait_for_status(&admin, &connection, "ok")?;
    let mut sql = store.sql().await?;
    let scanned = completed_becomes(&mut sql, cases).await?;
    assert!(scanned, "{}", server.log());
    let on_a = findings(&mut sql).await?;

    listing.publish_archive(B.0, B.1, DB_B.to_vec());
    let b = version(B);
    let evaluated = run_becomes(&mut sql, &b, "evaluated").await?;
    assert!(evaluated, "{}", server.log());
    let mode: String = query_scalar("SELECT mode FROM reeval.runs WHERE version = $1")
        .bind(&b)
        .fetch_one(&mut sql)
        .await?;
    assert_eq!(mode, "delta");
    let selected: Vec<String> = query_scalar(
        "SELECT replace(a.repository, 'team/', '') FROM reeval.selected s \
         JOIN inventory.artifacts a ON a.id = s.artifact_id WHERE s.version = $1",
    )
    .bind(&b)
    .fetch_all(&mut sql)
    .await?;
    let selected: BTreeSet<&str> = selected.iter().map(String::as_str).collect();
    let after_delta = findings(&mut sql).await?;

    // The full rescan: every artifact again, on the same DB.
    let ids: Vec<String> = query_scalar("SELECT id::text FROM inventory.artifacts")
        .fetch_all(&mut sql)
        .await?;
    for id in &ids {
        rescan(&mut sql, id).await?;
    }
    let done = cases * 2 + i64::try_from(selected.len())?;
    let rescanned = completed_becomes(&mut sql, done).await?;
    assert!(rescanned, "{}", server.log());
    let on_b: i64 = query_scalar("SELECT count(*) FROM scan.scans WHERE db_version = $1")
        .bind(&b)
        .fetch_one(&mut sql)
        .await?;
    assert_eq!(on_b, cases, "every artifact is scanned on B");
    let after_full = findings(&mut sql).await?;

    assert_eq!(
        differing(&after_delta, &after_full),
        BTreeSet::new(),
        "the delta missed a change: selected {selected:?}"
    );
    // The fixture is not empty: each of the other cases changed, and the delta left out the unchanged.
    let expected: BTreeSet<&str> = sboms
        .keys()
        .map(String::as_str)
        .filter(|case| !SAME.contains(case))
        .collect();
    assert_eq!(differing(&on_a, &after_full), expected);
    assert_eq!(selected, expected, "the delta selects work, not the fleet");
    assert!(SAME.iter().all(|case| !after_full[*case].is_empty()));
    Ok(())
}

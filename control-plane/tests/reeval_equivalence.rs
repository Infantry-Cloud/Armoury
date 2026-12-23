//! Story 4.2 AC 2 as amended by Story 4.15 (`test-db` step, served binary, the pinned Grype; FR6): on two
//! real Grype DBs a week apart, the findings after a re-evaluation are those of one Grype run on each SBOM
//! with the new DB. Each artifact holds one real package; `fixtures/reeval-equivalence/prune.sql` made the DBs.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use sqlx::{PgConnection, PgPool, query_as};

use crate::blackbox::{
    Server, TestResult,
    connections::body,
    database::Store,
    grype_listing::GrypeListing,
    reeval::{run_becomes, run_row, version},
    registry_image::Image,
    registry_stub::RegistryStub,
    sbom::{FakeSyft, real_binary},
    scan::{completed, completed_becomes},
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

/// A control plane with the pinned Grype whose every artifact, one for each case, is scanned once.
struct Scanned {
    /// First: it must end before the drop of the store's database (DW-203).
    server: Server,
    store: Store,
    listing: GrypeListing,
    _registry: RegistryStub,
    _syft: FakeSyft,
}

/// Serves the cases on the DB `db` and waits for the first scan of each.
async fn scanned_on(
    superuser: &PgPool,
    label: &str,
    db: (&str, &str),
    archive: &[u8],
    sboms: &BTreeMap<String, Value>,
) -> TestResult<Scanned> {
    let mut store = Store::create(superuser, label).await?;
    let listing = GrypeListing::start()?;
    listing.publish_archive(db.0, db.1, archive.to_vec());
    let syft = FakeSyft::new("exit 1")?;
    let folder = syft.path.parent().ok_or("no folder")?.to_owned();
    let registry = RegistryStub::anonymous()?;
    let mut script = String::from("case \"$*\" in\n");
    for (case, sbom) in sboms {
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
    let scans = i64::try_from(sboms.len())?;
    let scanned = completed_becomes(&mut store.sql().await?, scans).await?;
    assert!(scanned, "{}", server.log());
    Ok(Scanned {
        server,
        store,
        listing,
        _registry: registry,
        _syft: syft,
    })
}

#[sqlx::test(migrations = false)]
async fn a_re_evaluation_stores_what_one_grype_run_on_each_sbom_gives(
    superuser: PgPool,
) -> TestResult {
    let sboms: BTreeMap<String, Value> = serde_json::from_str(SBOMS)?;
    let cases = i64::try_from(sboms.len())?;
    let fleet = scanned_on(&superuser, "reevalequal", A, DB_A, &sboms).await?;
    let mut sql = fleet.store.sql().await?;
    let on_a = findings(&mut sql).await?;
    fleet.listing.publish_archive(B.0, B.1, DB_B.to_vec());
    let b = version(B);
    let evaluated = run_becomes(&mut sql, &b, "evaluated").await?;
    assert!(evaluated, "{}", fleet.server.log());
    let (mode, _, selected, not_reevaluated, _) = run_row(&mut sql, &b).await?;
    assert_eq!(
        (mode.as_str(), i64::from(selected), not_reevaluated),
        ("full", cases, Some(0))
    );
    let after_run = findings(&mut sql).await?;

    // Another instance that never had A: one Grype run on each SBOM alone, on B.
    let alone = scanned_on(&superuser, "reevalalone", B, DB_B, &sboms).await?;
    let mut sql = alone.store.sql().await?;
    let once = findings(&mut sql).await?;
    assert_eq!(completed(&mut sql).await?, cases, "one run for each SBOM");
    assert_eq!(differing(&after_run, &once), BTreeSet::new());

    // The fixture is not empty: B changes each of the other cases, and these three keep their findings.
    let changed: BTreeSet<&str> = sboms
        .keys()
        .map(String::as_str)
        .filter(|case| !SAME.contains(case))
        .collect();
    assert_eq!(differing(&on_a, &once), changed);
    assert!(SAME.iter().all(|case| !once[*case].is_empty()));
    Ok(())
}

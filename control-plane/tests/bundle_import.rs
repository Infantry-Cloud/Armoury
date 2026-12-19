//! Story 4.6 import tests (`test-db` step, served air-gapped binary, a fake Grype, bundles that the real
//! `armoury bundle create` makes from stubs with the pinned cosign): an admin import verifies and
//! activates all six components in one transaction (AC 1; end of life, Story 4.9), and a newer bundle re-evaluates the fleet,
//! re-joins the enrichment and is in the ledger with its manifest digest (AC 2), and the same bundle
//! imports again once its Grype DB folder is gone, as after a Pod restart (DW-86).

use serde_json::{Value, json};
use sqlx::{PgPool, query_as, query_scalar};

use crate::blackbox::{
    TestResult,
    bundle::{
        effects::{entry, feed_state, freshness, kev_of},
        import::{
            Imports, NEWLY_EXPLOITED, assert_imported, import, manifest_digest, manifest_of, time,
            trusting,
        },
        sources::SCOPE_RECORDS,
    },
    database::Store,
    records_stub::BASELINE_MINIMUM,
    reeval::{DIFF, enumerated, fleet_syft, run_becomes, selected, sorted},
    scan::FakeGrype,
};

/// The online entry of each component and the import's own entry.
const ENTRY_TYPES: [&str; 7] = [
    "enrichment.cve_list.activated",
    "enrichment.end_of_life.activated",
    "enrichment.epss.activated",
    "enrichment.kev.activated",
    "enrichment.osv.activated",
    "feed.bundle.imported",
    "feed.grype_db.activated",
];

#[sqlx::test(migrations = false)]
async fn an_admin_import_activates_every_component_together(superuser: PgPool) -> TestResult {
    let imports = Imports::ready("importfirst")?;
    let first = imports.first()?;
    let mut store = Store::create(&superuser, "importfirst").await?;
    let grype = FakeGrype::new()?;
    trusting(&mut store, &grype, &imports)?;
    let server = store.settings.serve()?;
    let admin = store.session_as("admin", "ada").await?;
    let mut sql = store.sql().await?;

    let answer = assert_imported(&import(&server, &admin, &first)?, &first, ["activated"; 6])?;

    // Every component is active: the DB row and its folder, a snapshot of each source, the records.
    let state = feed_state(&mut sql, &server).await?;
    assert_eq!(state["grype"], json!([imports.first_db]), "{state}");
    assert_eq!(state["folders"], json!([imports.first_db]), "{state}");
    let sources: Vec<&str> = state["snapshots"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|snapshot| snapshot[0].as_str())
        .collect();
    assert_eq!(
        sources,
        ["kev", "epss", "cve_list", "osv", "end_of_life"],
        "{state}"
    );
    assert_eq!(
        (state["kev"].clone(), state["epss"].clone()),
        (json!(1), json!(1))
    );
    assert_eq!(state["end_of_life"], json!(2), "django's two cycles");
    let cve = state["cve"].as_u64().unwrap_or_default();
    assert!(cve >= BASELINE_MINIMUM as u64, "{state}");
    let osv: Vec<&str> = state["osv"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|record| record[0].as_str())
        .collect();
    assert_eq!(osv, SCOPE_RECORDS);
    assert_eq!(state["imports"], 1);

    // One step: the online entry of each component, the import entry and the rows of one transaction.
    let entries: Vec<(String, String)> = query_as(
        "SELECT entry_type, xmin::text FROM evidence.ledger \
         WHERE entry_type LIKE 'feed.%' OR entry_type LIKE 'enrichment.%' ORDER BY entry_type",
    )
    .fetch_all(&mut sql)
    .await?;
    let types: Vec<&str> = entries.iter().map(|(kind, _)| kind.as_str()).collect();
    assert_eq!(types, ENTRY_TYPES);
    let rows: Vec<String> = query_scalar(
        "SELECT xmin::text FROM feeds.grype_databases UNION ALL \
         SELECT xmin::text FROM enrichment.snapshots UNION ALL \
         SELECT xmin::text FROM feeds.bundle_imports",
    )
    .fetch_all(&mut sql)
    .await?;
    let transactions: std::collections::BTreeSet<&str> = entries
        .iter()
        .map(|(_, xmin)| xmin.as_str())
        .chain(rows.iter().map(String::as_str))
        .collect();
    assert_eq!(
        transactions.len(),
        1,
        "one transaction: {entries:?} {rows:?}"
    );

    // The import entry: the manifest digest, the admin, the bundle's facts and each outcome.
    let (subject, actor, payload): (String, String, String) = query_as(
        "SELECT subject, actor, payload::text FROM evidence.ledger \
         WHERE entry_type = 'feed.bundle.imported'",
    )
    .fetch_one(&mut sql)
    .await?;
    let payload: Value = serde_json::from_str(&payload)?;
    assert_eq!(subject, format!("feed_bundle:{}", manifest_digest(&first)?));
    assert_eq!(actor, "user:ada");
    let manifest = manifest_of(&first)?;
    assert_eq!(
        time(&payload["created_at"])?,
        time(&manifest["created_at"])?
    );
    assert_eq!(payload["created_by"], manifest["created_by"]);
    assert_eq!(payload["scope"], manifest["scope"]);
    assert_eq!(payload["components"], answer["components"], "{payload}");
    let imported_by: String = query_scalar("SELECT imported_by FROM feeds.bundle_imports")
        .fetch_one(&mut sql)
        .await?;
    assert_eq!(imported_by, "user:ada");

    // Posture: the bundle's age is its creation time, and nothing is stale.
    let freshness = freshness(&server, &admin)?;
    let bundle = entry(&freshness, "bundle")?;
    assert_eq!(time(&bundle["as_of"])?, time(&manifest["created_at"])?);
    assert_eq!(bundle["stale"], false, "{bundle}");
    for feed in ["vulnerability_db", "kev", "epss", "cve_list", "osv"] {
        assert_eq!(entry(&freshness, feed)?["stale"], false, "{freshness:?}");
    }
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_newer_bundle_re_evaluates_and_is_in_the_ledger(superuser: PgPool) -> TestResult {
    let imports = Imports::ready("importnewer")?;
    let first = imports.first()?;
    let mut store = Store::create(&superuser, "importnewer").await?;
    let grype = FakeGrype::new()?;
    let syft = fleet_syft(&mut store, &grype, [false, true, false])?;
    trusting(&mut store, &grype, &imports)?;
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    assert_imported(&import(&server, &admin, &first)?, &first, ["activated"; 6])?;
    let fleet = enumerated(&store, server, syft).await?;
    let [a, b, _] = &fleet.ids;
    let mut sql = store.sql().await?;
    let auditor = store.session_for("auditor").await?;
    assert!(
        !kev_of(&fleet.server, &auditor, NEWLY_EXPLOITED)?,
        "the first KEV does not list it"
    );

    grype.diff(Some(DIFF))?;
    let newer = imports.newer()?;
    let response = import(&fleet.server, &admin, &newer)?;
    assert_imported(&response, &newer, ["activated"; 6])?;

    // Story 4.2 as online: a run of the newer DB against the first one rescans what its delta names.
    assert!(
        run_becomes(&mut sql, &imports.newer_db, "evaluated").await?,
        "{}",
        fleet.server.log()
    );
    let previous: Option<String> =
        query_scalar("SELECT previous_version FROM reeval.runs WHERE version = $1")
            .bind(&imports.newer_db)
            .fetch_one(&mut sql)
            .await?;
    assert_eq!(previous.as_deref(), Some(imports.first_db.as_str()));
    assert_eq!(
        selected(&mut sql, &imports.newer_db).await?,
        sorted(vec![a.clone(), b.clone()])
    );

    // Story 4.3 as online: the open issue joins the newer KEV at read time.
    assert!(
        kev_of(&fleet.server, &auditor, NEWLY_EXPLOITED)?,
        "{}",
        fleet.server.log()
    );

    // Each import is in the ledger with its manifest digest; the newer DB has its online entry too.
    let subjects: Vec<String> = query_scalar(
        "SELECT subject FROM evidence.ledger WHERE entry_type = 'feed.bundle.imported' ORDER BY seq",
    )
    .fetch_all(&mut sql)
    .await?;
    let digests = [manifest_digest(&first)?, manifest_digest(&newer)?];
    assert_eq!(
        subjects,
        digests.map(|digest| format!("feed_bundle:{digest}"))
    );
    let activated: i64 = query_scalar(
        "SELECT count(*) FROM evidence.ledger \
         WHERE entry_type = 'feed.grype_db.activated' AND subject = 'grype_db:' || $1",
    )
    .bind(&imports.newer_db)
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(activated, 1);

    // Posture: the bundle's age is the newest import's creation time.
    let bundle = entry(&freshness(&fleet.server, &auditor)?, "bundle")?.clone();
    let created =
        |bundle: &std::path::Path| -> TestResult<_> { time(&manifest_of(bundle)?["created_at"]) };
    assert_eq!(time(&bundle["as_of"])?, created(&newer)?, "{bundle}");
    assert_ne!(created(&newer)?, created(&first)?);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn after_the_grype_folder_is_gone_the_same_bundle_imports_again_but_an_older_one_does_not(
    superuser: PgPool,
) -> TestResult {
    let imports = Imports::ready("importagain")?;
    let first = imports.first()?;
    // Made before the slow imports: `create` reads today's UTC date, which must still follow the stub's baseline.
    let newer = imports.newer_db_only()?;
    let mut store = Store::create(&superuser, "importagain").await?;
    let grype = FakeGrype::new()?;
    trusting(&mut store, &grype, &imports)?;
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let mut sql = store.sql().await?;
    assert_imported(&import(&server, &admin, &first)?, &first, ["activated"; 6])?;
    let before = feed_state(&mut sql, &server).await?;

    // A Pod restart empties the feeds emptyDir: the DB stays recorded without its folder.
    std::fs::remove_dir_all(server.feeds.join("grype").join(&imports.first_db))?;
    let unchanged = "unchanged";
    let outcomes = [
        "activated",
        unchanged,
        unchanged,
        unchanged,
        unchanged,
        unchanged,
    ];
    let again = assert_imported(&import(&server, &admin, &first)?, &first, outcomes)?;
    let payload: String = query_scalar(
        "SELECT payload::text FROM evidence.ledger \
         WHERE entry_type = 'feed.bundle.imported' ORDER BY seq DESC LIMIT 1",
    )
    .fetch_one(&mut sql)
    .await?;
    let payload: Value = serde_json::from_str(&payload)?;
    assert_eq!(payload["components"], again["components"], "{payload}");
    let after = feed_state(&mut sql, &server).await?;
    assert_eq!(after["folders"], json!([imports.first_db]), "{after}");
    for same in [
        "grype",
        "snapshots",
        "kev",
        "epss",
        "cve",
        "osv",
        "end_of_life",
    ] {
        assert_eq!(after[same], before[same], "{same}");
    }
    // Only the import entry is new: the DB's row and its online entry stay as they were.
    let mut entries = before["entries"].as_array().cloned().unwrap_or_default();
    entries.push(json!("feed.bundle.imported"));
    assert_eq!(after["entries"], json!(entries));
    assert_eq!(after["imports"], 2);

    // After a newer DB and a restart, the first bundle's DB is older than the newest recorded one.
    assert_imported(&import(&server, &admin, &newer)?, &newer, outcomes)?;
    std::fs::remove_dir_all(server.feeds.join("grype"))?;
    std::fs::create_dir(server.feeds.join("grype"))?;
    let older = import(&server, &admin, &first)?;
    assert_eq!(older.status, 409, "{}", older.body);
    assert_eq!(
        older.json()?["error"]["details"]["older"],
        json!(["grype_db"])
    );
    Ok(())
}

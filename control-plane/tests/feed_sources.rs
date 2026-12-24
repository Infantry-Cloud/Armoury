//! Story 4.7 DB tests (`test-db` step, served air-gapped binary, a fake Grype, real bundles):
//! Settings → Sources (`GET /api/v1/feeds`) lists each feed's newest versions, last success and
//! last failure (AC 3; end of life, Story 4.9), and a stale feed's one caveat is the same in its entry and the list (AC 1).

use serde_json::Value;
use sqlx::{PgPool, query};

use crate::blackbox::{
    Server, TestResult,
    bundle::{
        effects::entry,
        import::{
            Imports, assert_imported, broken, import, import_bytes, manifest_digest, manifest_of,
            time, trusting,
        },
    },
    checkpoints,
    database::Store,
    scan::FakeGrype,
};

const FEEDS: &str = "/api/v1/feeds";
const ORDER: [&str; 7] = [
    "vulnerability_db",
    "kev",
    "epss",
    "cve_list",
    "osv",
    "end_of_life",
    "bundle",
];

/// A served air-gapped store that trusts the operator key, with the bundle stale after 72 h.
pub(crate) async fn served(
    superuser: &PgPool,
    label: &str,
    imports: &Imports,
) -> TestResult<(Store, Server, FakeGrype)> {
    let mut store = Store::create(superuser, label).await?;
    let grype = FakeGrype::new()?;
    trusting(&mut store, &grype, imports)?;
    store
        .settings
        .serve_env
        .push(("ARMOURY_BUNDLE_STALE_AFTER", Some("72h".to_owned())));
    let server = store.settings.serve()?;
    // The start's checkpoint signs in a run folder of its own in the scratch dir: let it finish.
    checkpoints::started(&store, &server).await?;
    Ok((store, server, grype))
}

fn feeds(server: &Server, session: &str) -> TestResult<Value> {
    let response = server.with_session("GET", FEEDS, session)?;
    assert_eq!(response.status, 200, "{}", response.body);
    assert!(!response.body.contains("://"), "no URL: {}", response.body);
    response.json()
}

fn feed<'a>(answer: &'a Value, name: &str) -> TestResult<&'a Value> {
    let feeds = answer["feeds"].as_array().ok_or("no feeds")?;
    Ok(feeds
        .iter()
        .find(|feed| feed["feed"] == name)
        .ok_or_else(|| format!("no {name}: {answer}"))?)
}

/// Connected: the named feed of `GET /api/v1/feeds`, which has no bundle row.
pub fn connected_feed(server: &Server, session: &str, name: &str) -> TestResult<Value> {
    let answer = feeds(server, session)?;
    assert_eq!(answer["air_gapped"], false, "{answer}");
    assert!(feed(&answer, "bundle").is_err(), "no bundle row: {answer}");
    Ok(feed(&answer, name)?.clone())
}

#[sqlx::test(migrations = false)]
async fn every_feed_lists_its_versions_last_success_and_last_failure(
    superuser: PgPool,
) -> TestResult {
    let imports = Imports::ready("feedsources")?;
    let first = imports.first()?;
    let (store, server, _grype) = served(&superuser, "feedsources", &imports).await?;
    let auditor = store.session_for("auditor").await?;
    let admin = store.session_for("admin").await?;

    // Before any import: every feed in the strip's order, nothing stored, nothing since the start.
    let before = feeds(&server, &auditor)?;
    assert_eq!(before["air_gapped"], true);
    let names: Vec<&str> = (before["feeds"].as_array().into_iter().flatten())
        .filter_map(|feed| feed["feed"].as_str())
        .collect();
    assert_eq!(names, ORDER);
    for name in ORDER {
        let found = feed(&before, name)?;
        assert_eq!(found["versions"], serde_json::json!([]), "{found}");
        assert!(found.get("last_success").is_none() && found.get("last_failure").is_none());
    }

    // The import: one version per feed, the bundle by its manifest digest and creation time.
    assert_imported(&import(&server, &admin, &first)?, &first, ["activated"; 6])?;
    let imported = feeds(&server, &auditor)?;
    for name in ORDER {
        let versions = feed(&imported, name)?["versions"].as_array().cloned();
        assert_eq!(
            versions.map(|found| found.len()),
            Some(1),
            "{name}: {imported}"
        );
    }
    let bundle = feed(&imported, "bundle")?;
    assert_eq!(bundle["versions"][0]["version"], manifest_digest(&first)?);
    assert_eq!(
        time(&bundle["versions"][0]["as_of"])?,
        time(&manifest_of(&first)?["created_at"])?
    );
    assert!(bundle.get("last_success").is_some(), "{bundle}");
    assert!(bundle.get("last_failure").is_none(), "{bundle}");
    // Air-gapped, each feed's last success is the bundle's (R5).
    for name in &ORDER[..6] {
        assert_eq!(
            feed(&imported, name)?["last_success"],
            bundle["last_success"]
        );
    }

    // A rejected bundle: the failure and its reason, and the last success stays.
    let newer = imports.newer()?;
    let (what, tar, part) = broken(&newer)?.remove(0);
    assert_eq!(import_bytes(&server, &admin, &tar)?.status, 400, "{what}");
    let refused = feeds(&server, &auditor)?;
    for name in ORDER {
        let found = feed(&refused, name)?;
        let reason = found["last_failure"]["reason"].as_str().unwrap_or_default();
        assert!(reason.contains(part.as_str()), "{name}: {found}");
        assert!(found["last_failure"]["at"].is_string(), "{found}");
    }
    assert_eq!(
        feed(&refused, "bundle")?["last_success"],
        bundle["last_success"]
    );

    // A later intact import: each last failure stays, and every last success advances to it.
    assert_imported(&import(&server, &admin, &newer)?, &newer, ["activated"; 6])?;
    let recovered = feeds(&server, &auditor)?;
    let success = &feed(&recovered, "bundle")?["last_success"];
    assert!(
        time(success)? > time(&bundle["last_success"])?,
        "{recovered}"
    );
    for name in ORDER {
        let found = feed(&recovered, name)?;
        assert_eq!(
            found["last_failure"],
            feed(&refused, name)?["last_failure"],
            "{name}"
        );
        assert_eq!(&found["last_success"], success, "{name}");
    }

    // At most the 10 newest versions, newest first.
    let mut sql = store.sql().await?;
    for n in 1..=11 {
        query(
            "INSERT INTO enrichment.snapshots (source, version, published, retrieved_at, checksum, entries) \
             VALUES ('kev', $1, now(), now(), $2, 1)",
        )
        .bind(format!("extra-{n:02}"))
        .bind(format!("sha256:{n:064x}"))
        .execute(&mut sql)
        .await?;
    }
    let bounded = feeds(&server, &auditor)?;
    let versions: Vec<&str> = (feed(&bounded, "kev")?["versions"]
        .as_array()
        .into_iter()
        .flatten())
    .filter_map(|version| version["version"].as_str())
    .collect();
    let newest: Vec<String> = (2..=11).rev().map(|n| format!("extra-{n:02}")).collect();
    assert_eq!(versions, newest);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_stale_feed_caveat_is_the_same_in_freshness_and_caveats(superuser: PgPool) -> TestResult {
    let imports = Imports::ready("feedcaveat")?;
    let first = imports.first()?;
    let (store, server, _grype) = served(&superuser, "feedcaveat", &imports).await?;
    let auditor = store.session_for("auditor").await?;
    let admin = store.session_for("admin").await?;
    assert_imported(&import(&server, &admin, &first)?, &first, ["activated"; 6])?;
    let mut sql = store.sql().await?;

    // A fresh bundle with a KEV snapshot 4 days old: past the 72 h bundle setting (7 days by default).
    query("UPDATE enrichment.snapshots SET retrieved_at = now() - interval '4 days 1 minute' WHERE source = 'kev'")
        .execute(&mut sql)
        .await?;
    let kev = "The exploited list (KEV) is 4 days old, so Actively exploited may be out of date.";
    let (entries, caveats) = answer(&server, &auditor)?;
    assert_eq!(entry(&entries, "kev")?["caveat"], kev);
    assert_eq!(entry(&entries, "bundle")?["stale"], false);
    assert_eq!(
        caveats.iter().filter(|caveat| *caveat == kev).count(),
        1,
        "{caveats:?}"
    );

    // The bundle 4 days old too: its one caveat speaks for the feeds.
    query("UPDATE feeds.bundle_imports SET created_at = now() - interval '4 days 1 minute'")
        .execute(&mut sql)
        .await?;
    let bundle = "The offline update (feed bundle) is 4 days old, so findings and their details may be out of date.";
    let (entries, caveats) = answer(&server, &auditor)?;
    let written: Vec<&Value> = entries
        .iter()
        .filter(|found| found.get("caveat").is_some())
        .collect();
    assert_eq!(written.len(), 1, "{entries:?}");
    assert_eq!(entry(&entries, "bundle")?["caveat"], bundle);
    assert!(caveats.iter().any(|caveat| caveat == bundle), "{caveats:?}");
    assert!(!caveats.iter().any(|caveat| caveat == kev), "{caveats:?}");
    Ok(())
}

/// The posture's freshness entries and caveats, from one answer.
fn answer(server: &Server, session: &str) -> TestResult<(Vec<Value>, Vec<String>)> {
    let response = server.with_session("GET", "/api/v1/posture", session)?;
    assert_eq!(response.status, 200, "{}", response.body);
    let posture = response.json()?;
    let provenance = &posture["provenance"];
    let entries = provenance["freshness"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let caveats = (provenance["caveats"].as_array().into_iter().flatten())
        .filter_map(|caveat| caveat.as_str().map(str::to_owned))
        .collect();
    Ok((entries, caveats))
}

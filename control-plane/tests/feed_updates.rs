//! Story 4.1 DB tests (`test-db` step, served binary, a fake Grype and DB listing): the schedule
//! activates a newer DB and keeps the previous one, a DB recorded before Story 4.1 gets its checksum
//! once, and a DB that fails a check is never activated while posture and Software report the failure.

use std::time::Duration;

use crate::blackbox::{
    Server, TestResult, becomes_true,
    bundle::import::time,
    database::Store,
    findings::get,
    posture::{artifact, connection},
    scan::{DB_BUILT, DB_SCHEMA, DB_SOURCE, DB_VERSION, FakeGrype},
    software::id,
};
use serde_json::{Value, json};
use sqlx::{PgPool, query, query_as, query_scalar};

use crate::feed_sources::connected_feed;

/// Short enough that each step of a test sees the next update within seconds.
const INTERVAL: &str = "1s";
const WITHIN: Duration = Duration::from_secs(60);
const V2: (&str, &str) = ("v6.1.10", "2026-12-06T06:20:24Z");
const V3: (&str, &str) = ("v6.1.11", "2026-12-07T06:20:24Z");
const DB_FAILED: &str =
    "The last update of the vulnerability data (Grype DB) failed, so new findings may be missing.";

fn version((schema, built): (&str, &str)) -> String {
    format!("{schema}_{built}")
}

/// A served control plane with the fake Grype and its listing, updating every `INTERVAL`.
fn served(store: &mut Store, grype: &FakeGrype) -> TestResult<Server> {
    store.settings.serve_env.extend(grype.env());
    store
        .settings
        .serve_env
        .push(("ARMOURY_FEEDS_UPDATE_INTERVAL", Some(INTERVAL.to_owned())));
    store.settings.serve()
}

/// The folders in `<feeds>/grype`, sorted.
fn folders(server: &Server) -> TestResult<Vec<String>> {
    let mut names: Vec<String> = std::fs::read_dir(server.feeds.join("grype"))?
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    Ok(names)
}

fn is_dir(server: &Server, version: &str) -> bool {
    server.feeds.join("grype").join(version).is_dir()
}

/// The `vulnerability_db` freshness and the caveats of `GET /api/v1/posture`.
fn vulnerability_db(server: &Server, session: &str) -> TestResult<(Value, Vec<String>)> {
    let response = server.with_session("GET", "/api/v1/posture", session)?;
    assert_eq!(response.status, 200, "{}", response.body);
    let answer = response.json()?;
    let caveats = answer["provenance"]["caveats"]
        .as_array()
        .ok_or("no caveats")?
        .iter()
        .filter_map(|caveat| caveat.as_str().map(str::to_owned))
        .collect();
    Ok((answer["provenance"]["freshness"][0].clone(), caveats))
}

/// Polls the posture until the DB's failure reason contains `part`; None: until it has no reason.
fn reason_becomes(server: &Server, session: &str, part: Option<&str>) -> TestResult<bool> {
    becomes_true(WITHIN, || {
        let (feed, _) = vulnerability_db(server, session)?;
        Ok(match (part, feed["reason"].as_str()) {
            (Some(part), Some(reason)) => reason.contains(part),
            (None, None) => true,
            _ => false,
        })
    })
}

async fn recorded(store: &Store) -> TestResult<Vec<String>> {
    Ok(query_scalar(
        "SELECT version FROM feeds.grype_databases WHERE checksum IS NOT NULL ORDER BY version",
    )
    .fetch_all(&mut store.sql().await?)
    .await?)
}

#[sqlx::test(migrations = false)]
async fn the_schedule_activates_a_newer_db_and_keeps_the_previous(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "feedsschedule").await?;
    let grype = FakeGrype::new()?;
    let server = served(&mut store, &grype)?;
    let first = becomes_true(WITHIN, || Ok(is_dir(&server, DB_VERSION)))?;
    assert!(first, "no first DB:\n{}", server.log());

    grype.listing.publish(V2.0, V2.1);
    // The staging folder goes when the update returns, just after the rename (CI run 50873461477).
    let second = becomes_true(WITHIN, || {
        Ok(folders(&server)? == [DB_VERSION.to_owned(), version(V2)])
    })?;
    assert!(second, "{:?}:\n{}", folders(&server)?, server.log());

    // A third version: the oldest goes, the current and the previous stay.
    grype.listing.publish(V3.0, V3.1);
    let third = becomes_true(WITHIN, || {
        Ok(folders(&server)? == [version(V2), version(V3)])
    })?;
    assert!(third, "{:?}:\n{}", folders(&server)?, server.log());
    assert_eq!(
        recorded(&store).await?,
        [DB_VERSION.to_owned(), version(V2), version(V3)]
    );
    let entries: i64 = query_scalar(
        "SELECT count(*) FROM evidence.ledger WHERE entry_type = 'feed.grype_db.activated'",
    )
    .fetch_one(&mut store.sql().await?)
    .await?;
    assert_eq!(entries, 3, "one entry per activated version");

    // A listed DB that is not newer than the current one is never downloaded.
    let downloads = grype.listing.downloads();
    grype.listing.publish(DB_SCHEMA, DB_BUILT);
    let seen = grype.listing.requests().len();
    let read_again = becomes_true(WITHIN, || Ok(grype.listing.requests().len() >= seen + 2))?;
    assert!(read_again, "the listing is read each interval");
    assert_eq!(
        grype.listing.downloads(),
        downloads,
        "no download of an older DB"
    );
    assert_eq!(folders(&server)?, [version(V2), version(V3)]);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_db_recorded_before_story_4_1_gets_its_checksum_once(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "feedsbackfill").await?;
    let grype = FakeGrype::new()?;
    let checksum = grype.listing.publish(DB_SCHEMA, DB_BUILT);
    // As Story 2.4 recorded it: no checksum and no retrieval time.
    query(
        "INSERT INTO feeds.grype_databases (version, schema_version, built, source, activated_at) \
         VALUES ($1, $2, $3::timestamptz, $4, now())",
    )
    .bind(DB_VERSION)
    .bind(DB_SCHEMA)
    .bind(DB_BUILT)
    .bind(DB_SOURCE)
    .execute(&mut store.sql().await?)
    .await?;
    let server = served(&mut store, &grype)?;
    let first = becomes_true(WITHIN, || Ok(is_dir(&server, DB_VERSION)))?;
    assert!(first, "no DB:\n{}", server.log());
    let (stored, entries, same_time): (Option<String>, i64, Option<bool>) = query_as(
        "SELECT g.checksum, count(l.*), bool_and((l.payload->>'retrieved_at')::timestamptz = g.retrieved_at) \
         FROM feeds.grype_databases g LEFT JOIN evidence.ledger l \
         ON l.entry_type = 'feed.grype_db.activated' AND l.subject = 'grype_db:' || g.version \
         WHERE g.version = $1 GROUP BY g.checksum",
    )
    .bind(DB_VERSION)
    .fetch_one(&mut store.sql().await?)
    .await?;
    assert_eq!(stored, Some(checksum));
    assert_eq!(entries, 1, "one ledger entry for the backfill");
    assert_eq!(
        same_time,
        Some(true),
        "the entry and the row keep the same retrieved_at"
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_db_that_fails_validation_is_never_activated(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "feedsrefused").await?;
    let grype = FakeGrype::new()?;
    let server = served(&mut store, &grype)?;
    let auditor = store.session_for("auditor").await?;
    let first = becomes_true(WITHIN, || Ok(is_dir(&server, DB_VERSION)))?;
    assert!(first, "no first DB:\n{}", server.log());
    assert!(reason_becomes(&server, &auditor, None)?);

    // The archive's bytes differ from the listed checksum.
    grype.listing.tamper(true);
    grype.listing.publish(V2.0, V2.1);
    assert!(
        reason_becomes(&server, &auditor, Some("checksum"))?,
        "{}",
        server.log()
    );
    let (feed, caveats) = vulnerability_db(&server, &auditor)?;
    assert_eq!(feed["stale"], json!(true), "{feed}");
    // Story 4.7: one plain caveat, the same in the entry and the list; the reason stays in the entry.
    assert_eq!(feed["caveat"], json!(DB_FAILED), "{feed}");
    assert!(
        caveats.iter().any(|caveat| caveat == DB_FAILED),
        "{caveats:?}"
    );
    let software = "00000000-0000-7000-8000-00000000000a";
    let mut sql = store.sql().await?;
    connection(
        &mut sql,
        software,
        "https://registry.example",
        "status = 'ok'",
    )
    .await?;
    artifact(&mut sql, 1, software, None, false).await?;
    let detail = get(&server, &format!("/api/v1/artifacts/{}", id(1)), &auditor)?;
    let feed = &detail["provenance"]["freshness"][0];
    assert_eq!(feed["stale"], json!(true), "{feed}");
    let reason = feed["reason"].as_str().unwrap_or_default();
    assert!(reason.contains("checksum"), "{feed}");
    // Story 4.7: Settings → Sources names the DB's last failure and its reason.
    let status = connected_feed(&server, &auditor, "vulnerability_db")?;
    let reason = status["last_failure"]["reason"]
        .as_str()
        .unwrap_or_default();
    assert!(reason.contains("checksum"), "{status}");

    // Grype fails the import, then reports another DB than the listed one.
    grype.listing.tamper(false);
    grype.fail_import(true)?;
    assert!(reason_becomes(&server, &auditor, Some("unable to import"))?);
    // The other status first, so no update between the two steps can activate V2.
    let other =
        json!({ "schemaVersion": V2.0, "built": V3.1, "from": "manual import", "valid": true });
    grype.status(Some(&other.to_string()))?;
    grype.fail_import(false)?;
    assert!(reason_becomes(&server, &auditor, Some("not the listed"))?);
    assert!(
        !is_dir(&server, &version(V2)),
        "nothing partial is activated"
    );
    assert_eq!(recorded(&store).await?, [DB_VERSION], "nothing recorded");
    let no_staging = becomes_true(WITHIN, || {
        Ok(folders(&server)?
            .iter()
            .all(|name| !name.starts_with(".staging-")))
    })?;
    assert!(no_staging, "{:?}", folders(&server)?);

    // Once the DB passes, it is activated and the failure is cleared.
    grype.status(None)?;
    assert!(reason_becomes(&server, &auditor, None)?, "{}", server.log());
    assert!(is_dir(&server, &version(V2)));
    assert_eq!(
        recorded(&store).await?,
        [DB_VERSION.to_owned(), version(V2)]
    );
    // The last failure stays after the newer success.
    let status = connected_feed(&server, &auditor, "vulnerability_db")?;
    let reason = status["last_failure"]["reason"]
        .as_str()
        .unwrap_or_default();
    assert!(reason.contains("not the listed"), "{status}");
    let succeeded = time(&status["last_success"])?;
    assert!(succeeded > time(&status["last_failure"]["at"])?, "{status}");

    // A listing outage keeps the activated DB.
    grype.fail_update()?;
    assert!(reason_becomes(&server, &auditor, Some("503"))?);
    let (feed, caveats) = vulnerability_db(&server, &auditor)?;
    assert_eq!(feed["as_of"], json!(V2.1), "the activated DB stays: {feed}");
    assert!(
        caveats.iter().any(|caveat| caveat == DB_FAILED),
        "{caveats:?}"
    );

    // The listing answers again with V2, which is present: the failure is cleared, nothing changes.
    grype.allow_update()?;
    assert!(reason_becomes(&server, &auditor, None)?, "{}", server.log());
    assert_eq!(folders(&server)?, [DB_VERSION.to_owned(), version(V2)]);

    // A listing of another schema is refused before any download or staging folder.
    let downloads = grype.listing.downloads();
    grype.listing.publish("v7.0.0", V3.1);
    assert!(reason_becomes(&server, &auditor, Some("schema version"))?);
    assert_eq!(grype.listing.downloads(), downloads, "no download");
    assert_eq!(folders(&server)?, [DB_VERSION.to_owned(), version(V2)]);
    Ok(())
}

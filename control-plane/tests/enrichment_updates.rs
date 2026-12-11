//! Story 4.3 enrichment tests (`test-db` step, served binary, a KEV and EPSS stub): each new document
//! is a snapshot with its source, version and retrieval time and a ledger entry; an unchanged or older
//! one writes nothing. Its helpers serve `enrichment_failures` too.

use std::time::Duration;

use crate::blackbox::{
    Server, TestResult, becomes_true, database::Store, enrichment_stub::EnrichmentStub,
    findings::get, logged_line, onboarding::reenumerated_at_start,
};
use serde_json::Value;
use sqlx::{PgConnection, PgPool, query_as, query_scalar};

const WITHIN: Duration = Duration::from_secs(60);
const LOG4J: &str = "CVE-2021-44228";
const OTHER: &str = "CVE-2026-136858";

/// A served control plane that checks the stub every second; with an auditor session.
pub(crate) async fn served(
    superuser: &PgPool,
    label: &str,
    stub: &EnrichmentStub,
    air_gapped: bool,
) -> TestResult<(Store, Server, String)> {
    let mut store = Store::create(superuser, label).await?;
    store.settings.air_gapped = air_gapped;
    let env = &mut store.settings.serve_env;
    env.extend(stub.env());
    env.push(("ARMOURY_ENRICHMENT_UPDATE_INTERVAL", Some("1s".to_owned())));
    env.push(("ARMOURY_REENUMERATE_INTERVAL", Some("20m".to_owned())));
    let server = store.settings.serve()?;
    assert!(
        reenumerated_at_start(&mut store.sql().await?).await?,
        "{}",
        server.log()
    );
    let auditor = store.session_for("auditor").await?;
    Ok((store, server, auditor))
}

pub(crate) fn publish_first(stub: &EnrichmentStub) {
    stub.publish_kev(
        "2026.12.10",
        "2026-12-10T20:48:33.5411Z",
        &[(LOG4J, "2021-12-10"), (OTHER, "2026-12-09")],
    );
    stub.publish_epss(
        "2026-12-11",
        &[(LOG4J, "0.94358"), ("CVE-1999-0001", "0.03324")],
    );
}

/// The `feed` freshness entry of `GET /api/v1/posture`, and the caveats.
pub(crate) fn freshness(
    server: &Server,
    session: &str,
    feed: &str,
) -> TestResult<(Value, Vec<String>)> {
    let answer = get(server, "/api/v1/posture", session)?;
    let entry = answer["provenance"]["freshness"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|entry| entry["feed"] == feed)
        .cloned()
        .ok_or_else(|| format!("no {feed} freshness: {answer}"))?;
    let caveats = answer["provenance"]["caveats"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|caveat| caveat.as_str().map(str::to_owned))
        .collect();
    Ok((entry, caveats))
}

/// Polls the posture until `feed`'s reason contains `part`; None: until it is fresh with no reason.
pub(crate) fn reason_becomes(
    server: &Server,
    session: &str,
    feed: &str,
    part: Option<&str>,
) -> TestResult<bool> {
    becomes_true(WITHIN, || {
        let (entry, _) = freshness(server, session, feed)?;
        Ok(match (part, entry["reason"].as_str()) {
            (Some(part), Some(reason)) => reason.contains(part),
            (None, None) => entry["stale"] == false,
            _ => false,
        })
    })
}

pub(crate) async fn count(sql: &mut PgConnection, statement: &'static str) -> TestResult<i64> {
    Ok(query_scalar(statement).fetch_one(sql).await?)
}

/// Waits until each source has `snapshots` snapshots.
pub(crate) async fn snapshots_become(
    sql: &mut PgConnection,
    kev: i64,
    epss: i64,
) -> TestResult<bool> {
    let started = std::time::Instant::now();
    while started.elapsed() < WITHIN {
        let counts: (i64, i64) = query_as(
            "SELECT count(*) FILTER (WHERE source = 'kev'), count(*) FILTER (WHERE source = 'epss') \
             FROM enrichment.snapshots",
        )
        .fetch_one(&mut *sql)
        .await?;
        if counts == (kev, epss) {
            return Ok(true);
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    Ok(false)
}

/// A snapshot and its entry: source, version, published, entries, payload, actor, same time, same checksum.
type Recorded = (String, String, String, i32, Value, String, bool, bool);

pub(crate) const ENTRIES: &str =
    "SELECT count(*) FROM evidence.ledger WHERE entry_type LIKE 'enrichment.%'";

#[sqlx::test(migrations = false)]
async fn kev_and_epss_snapshots_are_stored_attributed_and_ledgered(
    superuser: PgPool,
) -> TestResult {
    let stub = EnrichmentStub::start()?;
    publish_first(&stub);
    let (store, server, auditor) = served(&superuser, "enrichstored", &stub, false).await?;
    let mut sql = store.sql().await?;
    assert!(snapshots_become(&mut sql, 1, 1).await?, "{}", server.log());

    // Each row and its entry agree on the source's version, publication, checksum and retrieval.
    let rows: Vec<Recorded> = query_as(
        "SELECT s.source, s.version, to_char(s.published AT TIME ZONE 'UTC', \
         'YYYY-MM-DD\"T\"HH24:MI:SS.FF4'), s.entries, l.payload, l.actor, \
         (l.payload->>'retrieved_at')::timestamptz = s.retrieved_at, \
         l.payload->>'checksum' = s.checksum AND s.checksum ~ '^sha256:[0-9a-f]{64}$' \
         FROM enrichment.snapshots s JOIN evidence.ledger l \
         ON l.entry_type = 'enrichment.' || s.source || '.activated' \
         AND l.subject = 'enrichment_snapshot:' || s.id ORDER BY s.source DESC",
    )
    .fetch_all(&mut sql)
    .await?;
    let [kev, epss] = rows.as_slice() else {
        return Err(format!("one entry per snapshot: {rows:?}").into());
    };
    assert_eq!(
        (kev.0.as_str(), kev.1.as_str(), kev.2.as_str(), kev.3),
        ("kev", "2026.12.10", "2026-12-10T20:48:33.5411", 2)
    );
    assert_eq!(
        (epss.0.as_str(), epss.1.as_str(), epss.3),
        ("epss", "2026-12-11", 2)
    );
    for row in &rows {
        assert_eq!(row.5, "system:enrichment");
        assert!(
            row.6 && row.7,
            "the entry keeps the row's time and checksum: {row:?}"
        );
        assert_eq!(row.4["entries"], 2);
    }
    assert_eq!(
        kev.4["url"],
        stub.env()[0].1.clone().unwrap_or_default().as_str()
    );
    assert_eq!(
        epss.4["url"],
        stub.epss_url("2026-12-11"),
        "the dated file after the redirect"
    );
    assert_eq!(epss.4["model_version"], "v2026.06.15");
    assert_eq!(
        (&kev.4["version"], &kev.4["published"]),
        (&"2026.12.10".into(), &"2026-12-10T20:48:33.5411Z".into())
    );
    assert_eq!(
        (&epss.4["version"], &epss.4["published"]),
        (&"2026-12-11".into(), &"2026-12-11T12:00:20Z".into())
    );
    let value: String = query_scalar("SELECT value::text FROM enrichment.epss WHERE cve_id = $1")
        .bind(LOG4J)
        .fetch_one(&mut sql)
        .await?;
    assert_eq!(value, "0.94358", "the raw value, exactly");
    let (entry, _) = freshness(&server, &auditor, "kev")?;
    assert_eq!(entry["stale"], false, "{entry}");

    // Unchanged documents: each source is checked again, and nothing is written.
    let seen = stub.requests().len();
    assert!(becomes_true(WITHIN, || Ok(
        stub.requests().len() >= seen + 6
    ))?);
    assert!(logged_line(
        &server,
        &["enrichment snapshot is current", "epss"]
    )?);
    assert_eq!(
        count(&mut sql, "SELECT count(*) FROM enrichment.snapshots").await?,
        2
    );
    assert_eq!(count(&mut sql, ENTRIES).await?, 2);
    // The later checks of the unchanged document advance the freshness past its retrieval.
    let (entry, _) = freshness(&server, &auditor, "kev")?;
    let checked_later: bool = query_scalar(
        "SELECT $1::timestamptz > retrieved_at + interval '1 second' FROM enrichment.snapshots WHERE source = 'kev'",
    )
    .bind(entry["as_of"].as_str().unwrap_or_default())
    .fetch_one(&mut sql)
    .await?;
    assert!(checked_later, "{entry}");

    // A new catalogue: a second KEV snapshot, and only its entries stay.
    stub.publish_kev(
        "2026.12.11",
        "2026-12-11T20:00:00Z",
        &[(LOG4J, "2021-12-10")],
    );
    assert!(snapshots_become(&mut sql, 2, 1).await?, "{}", server.log());
    let kept: Vec<(String, String)> = query_as(
        "SELECT k.cve_id, s.version FROM enrichment.kev k \
         JOIN enrichment.snapshots s ON s.id = k.snapshot_id",
    )
    .fetch_all(&mut sql)
    .await?;
    assert_eq!(kept, [(LOG4J.to_owned(), "2026.12.11".to_owned())]);
    assert_eq!(count(&mut sql, ENTRIES).await?, 3);
    let answer = get(&server, "/api/v1/posture", &auditor)?;
    let sources: Vec<(String, String)> = answer["provenance"]["sources"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|source| source["name"] == "kev" || source["name"] == "epss")
        .map(|source| (source["name"].to_string(), source["version"].to_string()))
        .collect();
    assert_eq!(
        sources,
        [
            ("\"kev\"".to_owned(), "\"2026.12.11\"".to_owned()),
            ("\"epss\"".to_owned(), "\"2026-12-11\"".to_owned())
        ]
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn an_older_document_never_replaces_the_current_snapshot(superuser: PgPool) -> TestResult {
    let stub = EnrichmentStub::start()?;
    publish_first(&stub);
    let (store, server, auditor) = served(&superuser, "enricholder", &stub, false).await?;
    let mut sql = store.sql().await?;
    assert!(snapshots_become(&mut sql, 1, 1).await?, "{}", server.log());
    stub.publish_kev(
        "2026.12.11",
        "2026-12-11T20:00:00Z",
        &[(OTHER, "2026-12-09")],
    );
    assert!(snapshots_become(&mut sql, 2, 1).await?, "{}", server.log());

    // The first catalogue again (already stored), then one never seen but older than the current.
    publish_first(&stub);
    assert!(logged_line(&server, &["not newer", "kev", "2026.12.10"])?);
    stub.publish_kev(
        "2026.12.09",
        "2026-12-09T20:00:00Z",
        &[(LOG4J, "2021-12-10")],
    );
    assert!(logged_line(&server, &["not newer", "kev", "2026.12.09"])?);
    let kept: Vec<(String, String)> = query_as(
        "SELECT k.cve_id, s.version FROM enrichment.kev k \
         JOIN enrichment.snapshots s ON s.id = k.snapshot_id",
    )
    .fetch_all(&mut sql)
    .await?;
    assert_eq!(kept, [(OTHER.to_owned(), "2026.12.11".to_owned())]);
    assert_eq!(
        count(
            &mut sql,
            "SELECT count(*) FROM enrichment.snapshots WHERE source = 'kev'"
        )
        .await?,
        2
    );
    assert_eq!(count(&mut sql, ENTRIES).await?, 3);
    let (entry, _) = freshness(&server, &auditor, "kev")?;
    assert!(
        entry["stale"] == false && entry.get("reason").is_none(),
        "{entry}"
    );
    Ok(())
}

//! Story 4.4 CVE List tests (`test-db` step, served binary, a CVE List and OSV stub): a baseline, then
//! each published end-of-day delta, is one snapshot with its ledger entry; a correction supersedes the
//! stored record and its history keeps the earlier version. Its helpers serve `enrichment_osv` too.

use std::time::Duration;

use jiff::{Timestamp, civil::Date, tz::Offset};
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, PgPool, query_as, query_scalar};

use crate::{
    blackbox::{
        Server, TestResult, becomes_true,
        database::Store,
        onboarding::reenumerated_at_start,
        records_stub::{BASELINE_MINIMUM, RecordsStub, cve_record},
        records_zip::{baseline, delta},
    },
    enrichment_updates::freshness,
};

pub(crate) const WITHIN: Duration = Duration::from_secs(120);
const LOG4J: &str = "CVE-2021-44228";
const OTHER: &str = "CVE-2026-0042";

/// A served control plane that checks the stub every second in `osv_mode`; with an auditor session.
pub(crate) async fn served(
    superuser: &PgPool,
    label: &str,
    stub: &RecordsStub,
    osv_mode: &str,
    air_gapped: bool,
) -> TestResult<(Store, Server, String)> {
    let mode = [("ARMOURY_OSV_MODE", Some(osv_mode.to_owned()))];
    served_with(superuser, label, stub, &mode, air_gapped).await
}

/// As `served`, with the OSV settings of `osv_env` only (none: the binary's defaults).
pub(crate) async fn served_with(
    superuser: &PgPool,
    label: &str,
    stub: &RecordsStub,
    osv_env: &[(&'static str, Option<String>)],
    air_gapped: bool,
) -> TestResult<(Store, Server, String)> {
    let mut store = Store::create(superuser, label).await?;
    store.settings.air_gapped = air_gapped;
    let env = &mut store.settings.serve_env;
    env.extend(stub.env());
    env.extend(osv_env.iter().cloned());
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

/// Today and yesterday (UTC), as release tags name them.
fn days() -> TestResult<(String, String)> {
    let today: Date = Offset::UTC.to_datetime(Timestamp::now()).date();
    Ok((today.to_string(), today.yesterday()?.to_string()))
}

/// Waits until `source` has `count` snapshots.
pub(crate) async fn snapshots_become(
    sql: &mut PgConnection,
    source: &str,
    count: i64,
) -> TestResult<bool> {
    let started = std::time::Instant::now();
    while started.elapsed() < WITHIN {
        let found: i64 =
            query_scalar("SELECT count(*) FROM enrichment.snapshots WHERE source = $1")
                .bind(source)
                .fetch_one(&mut *sql)
                .await?;
        if found == count {
            return Ok(true);
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    Ok(false)
}

/// Each snapshot of `source` with its entry: id, version, entries, payload, and whether the entry
/// keeps the row's retrieval time and checksum.
pub(crate) async fn recorded(
    sql: &mut PgConnection,
    source: &str,
) -> TestResult<Vec<(i64, String, i32, Value, bool)>> {
    Ok(query_as(
        "SELECT s.id, s.version, s.entries, l.payload, \
         (l.payload->>'retrieved_at')::timestamptz = s.retrieved_at \
         AND l.payload->>'checksum' = s.checksum AND l.actor = 'system:enrichment' \
         FROM enrichment.snapshots s JOIN evidence.ledger l \
         ON l.entry_type = 'enrichment.' || s.source || '.activated' \
         AND l.subject = 'enrichment_snapshot:' || s.id WHERE s.source = $1 ORDER BY s.id",
    )
    .bind(source)
    .fetch_all(sql)
    .await?)
}

#[sqlx::test(migrations = false)]
async fn a_cve_baseline_then_daily_deltas_are_stored_attributed_and_ledgered(
    superuser: PgPool,
) -> TestResult {
    let stub = RecordsStub::start()?;
    let (today, yesterday) = days()?;
    let description = "Apache Log4j2 JNDI features do not protect. More.";
    let bytes = baseline(
        &[cve_record(LOG4J, description, Some(10.0))],
        BASELINE_MINIMUM,
    )?;
    let checksum = format!("sha256:{}", hex::encode(Sha256::digest(&bytes)));
    // DW-178: yesterday's `_0000Z` release lacks its baseline; its `_0100Z` release holds it.
    let later = format!("cve_{yesterday}_0100Z");
    stub.publish_baseline_in(&later, &yesterday, bytes);
    let (store, server, auditor) = served(&superuser, "cvebaseline", &stub, "fleet", false).await?;
    let mut sql = store.sql().await?;
    assert!(
        snapshots_become(&mut sql, "cve_list", 1).await?,
        "{}",
        server.log()
    );

    // Today's baseline is not out yet (404), so yesterday's; its delta is not out either: a success.
    let requests = stub.requests();
    let asked = |part: &str| requests.iter().position(|request| request.contains(part));
    let today_first = asked(&format!("cve_{today}_0000Z"));
    let midnight_release = asked(&format!("cve_{yesterday}_0000Z"));
    assert!(today_first.is_some() && today_first < midnight_release);
    assert!(midnight_release < asked(&later), "{requests:?}");
    let delta_asked = format!("cve_{yesterday}_at_end_of_day");
    assert!(becomes_true(WITHIN, || Ok(stub
        .requests()
        .iter()
        .any(|request| request.contains(&delta_asked))))?);
    let (entry, _) = freshness(&server, &auditor, "cve_list")?;
    assert!(
        entry["stale"] == false && entry.get("reason").is_none(),
        "{entry}"
    );

    let rows = recorded(&mut sql, "cve_list").await?;
    let [(first, version, entries, payload, same)] = rows.as_slice() else {
        return Err(format!("one baseline snapshot: {rows:?}").into());
    };
    assert_eq!(
        (version, *entries),
        (&yesterday, BASELINE_MINIMUM as i32 + 1)
    );
    assert!(same, "{payload}");
    assert_eq!(payload["kind"], "baseline");
    assert_eq!(
        payload["url"],
        stub.baseline_url_in(&later, &yesterday).as_str()
    );
    assert_eq!(payload["checksum"], checksum.as_str());
    assert_eq!(
        payload["published"],
        format!("{yesterday}T00:00:00Z").as_str()
    );
    let (state, assigner, text, score, snapshot): (String, String, String, f64, i64) = query_as(
        "SELECT state, assigner, description, (cvss->0->>'base_score')::float8, snapshot_id \
         FROM enrichment.cve_records WHERE cve_id = $1",
    )
    .bind(LOG4J)
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(
        (
            state.as_str(),
            assigner.as_str(),
            text.as_str(),
            score,
            snapshot
        ),
        ("PUBLISHED", "testcna", description, 10.0, *first)
    );

    // The delta of yesterday is published: the version moves to today, with its own snapshot.
    stub.publish_delta(
        &yesterday,
        delta(&[cve_record(OTHER, "A new record.", None)])?,
    );
    assert!(
        snapshots_become(&mut sql, "cve_list", 2).await?,
        "{}",
        server.log()
    );
    let rows = recorded(&mut sql, "cve_list").await?;
    let (second, version, entries, payload, same) = &rows[1];
    assert_eq!(
        (version, *entries, &payload["kind"]),
        (&today, 1, &"delta".into())
    );
    assert!(same, "{payload}");
    let owners: Vec<(String, i64)> =
        query_as("SELECT cve_id, snapshot_id FROM enrichment.cve_records WHERE state = 'PUBLISHED' ORDER BY 1")
            .fetch_all(&mut sql)
            .await?;
    assert_eq!(
        owners,
        [(LOG4J.to_owned(), *first), (OTHER.to_owned(), *second)]
    );
    let answer = crate::blackbox::findings::get(&server, "/api/v1/posture", &auditor)?;
    let source = answer["provenance"]["sources"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|source| source["name"] == "cve_list")
        .cloned()
        .ok_or("no cve_list source")?;
    assert_eq!(source["version"], today.as_str(), "{source}");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_corrected_record_supersedes_and_keeps_its_history(superuser: PgPool) -> TestResult {
    let stub = RecordsStub::start()?;
    let (today, yesterday) = days()?;
    let text = "Apache Log4j2 JNDI features do not protect.";
    stub.publish_baseline(
        &yesterday,
        baseline(&[cve_record(LOG4J, text, Some(10.0))], BASELINE_MINIMUM)?,
    );
    // The CNA corrects its CVSS in yesterday's delta: one check applies both, in order.
    stub.publish_delta(&yesterday, delta(&[cve_record(LOG4J, text, Some(9.0))])?);
    let (store, server, _) = served(&superuser, "cvecorrect", &stub, "fleet", false).await?;
    let mut sql = store.sql().await?;
    assert!(
        snapshots_become(&mut sql, "cve_list", 2).await?,
        "{}",
        server.log()
    );
    let rows = recorded(&mut sql, "cve_list").await?;
    let versions: Vec<&str> = rows.iter().map(|row| row.1.as_str()).collect();
    assert_eq!(versions, [yesterday.as_str(), today.as_str()]);
    let (baseline_id, delta_id) = (rows[0].0, rows[1].0);

    let current: (f64, i64) = query_as(
        "SELECT (cvss->0->>'base_score')::float8, snapshot_id FROM enrichment.cve_records WHERE cve_id = $1",
    )
    .bind(LOG4J)
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(current, (9.0, delta_id), "the correction supersedes");
    let history: Vec<(String, f64, i64)> = query_as(
        "SELECT cve_id, (cvss->0->>'base_score')::float8, snapshot_id FROM enrichment.cve_records_history",
    )
    .fetch_all(&mut sql)
    .await?;
    assert_eq!(
        history,
        [(LOG4J.to_owned(), 10.0, baseline_id)],
        "the earlier version stays explainable from its snapshot; unchanged records write none"
    );
    Ok(())
}

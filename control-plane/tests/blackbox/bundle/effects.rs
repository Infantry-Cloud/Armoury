//! What a Story 4.6 import leaves behind: the feed state it writes, the posture's freshness entries
//! with their failure reasons, and the KEV join of an open issue.

use serde_json::{Value, json};
use sqlx::{PgConnection, query_scalar};

use super::{import::MARKED, listed};
use crate::blackbox::{Server, TestResult};

/// Everything an import writes: the Grype rows and folders, the snapshots, the KEV and EPSS entries,
/// the CVE and OSV records, the end-of-life cycles, the feed entries of the ledger and the import rows.
pub async fn feed_state(sql: &mut PgConnection, server: &Server) -> TestResult<Value> {
    let text: String = query_scalar(
        "SELECT json_build_object( \
         'grype', (SELECT coalesce(json_agg(version ORDER BY version), '[]') FROM feeds.grype_databases), \
         'snapshots', (SELECT coalesce(json_agg(json_build_array(source, version) ORDER BY id), '[]') \
           FROM enrichment.snapshots), \
         'kev', (SELECT count(*) FROM enrichment.kev), \
         'epss', (SELECT count(*) FROM enrichment.epss), \
         'cve', (SELECT count(*) FROM enrichment.cve_records), \
         'end_of_life', (SELECT count(*) FROM enrichment.end_of_life), \
         'osv', (SELECT coalesce(json_agg(json_build_array(id, modified) ORDER BY id), '[]') \
           FROM enrichment.osv_records), \
         'entries', (SELECT coalesce(json_agg(entry_type ORDER BY seq), '[]') FROM evidence.ledger \
           WHERE entry_type LIKE 'feed.%' OR entry_type LIKE 'enrichment.%'), \
         'imports', (SELECT count(*) FROM feeds.bundle_imports))::text",
    )
    .fetch_one(sql)
    .await?;
    let mut state: Value = serde_json::from_str(&text)?;
    let grype = server.feeds.join("grype");
    let folders = if grype.is_dir() {
        listed(&grype)?
    } else {
        Vec::new()
    };
    state["folders"] = json!(folders);
    Ok(state)
}

/// The posture's freshness entries, for `session`.
pub fn freshness(server: &Server, session: &str) -> TestResult<Vec<Value>> {
    let response = server.with_session("GET", "/api/v1/posture", session)?;
    assert_eq!(response.status, 200, "{}", response.body);
    let posture = response.json()?;
    let freshness = posture["provenance"]["freshness"].as_array().cloned();
    Ok(freshness.ok_or_else(|| format!("no freshness: {posture}"))?)
}

/// The freshness entry of `feed`; an error when there is none.
pub fn entry<'a>(freshness: &'a [Value], feed: &str) -> TestResult<&'a Value> {
    freshness
        .iter()
        .find(|entry| entry["feed"] == feed)
        .ok_or_else(|| format!("no freshness entry {feed}: {freshness:?}").into())
}

/// Asserts that each feed of `MARKED` is stale with a reason that holds `part`.
pub fn assert_marked(freshness: &[Value], part: &str, what: &str) -> TestResult {
    for feed in MARKED {
        let found = entry(freshness, feed)?;
        let reason = found["reason"].as_str().unwrap_or_default();
        assert_eq!(found["stale"], true, "{what}: {found}");
        assert!(
            !reason.is_empty() && reason.contains(part),
            "{what}: {feed} gives the reason ({part:?}): {found}"
        );
    }
    Ok(())
}

/// Asserts that no feed of `MARKED` has a failure reason.
pub fn assert_no_failure(freshness: &[Value], what: &str) -> TestResult {
    for feed in MARKED {
        let found = entry(freshness, feed)?;
        assert!(found.get("reason").is_none(), "{what}: {found}");
    }
    Ok(())
}

/// Whether the open issue `id` is on the KEV, from the findings list of `session`.
pub fn kev_of(server: &Server, session: &str, id: &str) -> TestResult<bool> {
    let response = server.with_session("GET", "/api/v1/findings?limit=100", session)?;
    assert_eq!(response.status, 200, "{}", response.body);
    let list = response.json()?;
    let item = list["items"]
        .as_array()
        .and_then(|items| items.iter().find(|item| item["vulnerability_id"] == id))
        .ok_or_else(|| format!("no issue {id}: {list}"))?;
    item["kev"]
        .as_bool()
        .ok_or_else(|| format!("{id} has no kev: {item}").into())
}

//! Story 2.9 posture tests (`test-db` step, served binary, rows written as the owner): the answer
//! counts each in-scope artifact in one state, names its gaps and sources, and leaves out removed
//! artifacts and those of a deleted connection (DW-92); an air-gapped server, read by an auditor.
//! NOTE: the 20 min interval keeps a second tick away, so no enumeration touches the rows.

use crate::blackbox::{
    Server, TestResult, checkpoints,
    database::Store,
    onboarding::reenumerated_at_start,
    posture::{artifact, assert_ago, connection, jobs, sbom, scan, timestamp},
};
use jiff::SignedDuration;
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, query, query_scalar};

const POSTURE: &str = "/api/v1/posture";
const A: &str = "00000000-0000-7000-8000-00000000000a";
const B: &str = "00000000-0000-7000-8000-00000000000b";
const DELETED: &str = "00000000-0000-7000-8000-00000000000d";
const COSIGN: &str = "application/vnd.dev.cosign.simplesigning.v1+json";
const HELM: &str = "application/vnd.cncf.helm.config.v1+json";
const NOTARY: &str = "application/vnd.cncf.notary.signature";
const EMPTY: &str = "application/vnd.oci.empty.v1+json";

fn posture(server: &Server, session: &str) -> TestResult<Value> {
    let response = server.with_session("GET", POSTURE, session)?;
    assert_eq!(response.status, 200, "{}", response.body);
    response.json()
}

fn gap(kind: &str, count: u64, url: &str, in_source: u64) -> Value {
    json!({ "kind": kind, "count": count,
            "source": { "url": url, "count": in_source,
                        "connection_id": if url.contains("-a.") { A } else { B } } })
}

/// Air-gapped before the first import: the one never-loaded feed named.
fn bundle_missing() -> Value {
    json!({ "kind": "feed_missing", "count": 0, "feed": "bundle" })
}

/// The gaps without the unreachable `since`, which the caller checks by age.
fn gaps_and_since(answer: &Value) -> (Value, Value) {
    let mut gaps = answer["gaps"].clone();
    let mut since = Value::Null;
    for gap in gaps.as_array_mut().into_iter().flatten() {
        if let Some(found) = gap.as_object_mut().and_then(|gap| gap.remove("since")) {
            since = found;
        }
    }
    (gaps, since)
}

/// A: 2 checked; failed SBOM and scan; a scan without a DB; waiting with no SBOM and with no scan;
/// 7 unsupported of 4 types; 1 removed. B (failing): 4 waiting, 1 removed. One deleted connection.
async fn fleet(owner: &mut PgConnection, db: &str) -> TestResult {
    let a = |n, media_type| (n, A, media_type, false);
    let mut artifacts = vec![
        (8, A, None, true),
        (24, B, None, true),
        (30, DELETED, None, false),
    ];
    artifacts.extend((1..=7).map(|n| a(n, None)));
    for (n, media_type) in [
        (9, COSIGN),
        (10, COSIGN),
        (11, COSIGN),
        (12, HELM),
        (13, HELM),
    ] {
        artifacts.push(a(n, Some(media_type)));
    }
    artifacts.extend([a(14, Some(NOTARY)), a(15, Some(EMPTY))]);
    artifacts.extend((20..=23).map(|n| (n, B, None, false)));
    for (n, connection, media_type, removed) in artifacts {
        artifact(owner, n, connection, media_type, removed).await?;
    }
    for (n, status) in [
        (1, "done"),
        (2, "done"),
        (3, "sbom_failed"),
        (4, "done"),
        (5, "done"),
    ]
    .into_iter()
    .chain([(7, "done"), (8, "done"), (30, "done")])
    .chain((9..=15).map(|n| (n, "unsupported")))
    {
        sbom(owner, n, status).await?;
    }
    for (n, status) in [
        (1, "done"),
        (2, "done"),
        (4, "scan_failed"),
        (5, "no_database"),
        (8, "done"),
        (30, "done"),
    ] {
        scan(owner, n, status, db).await?;
    }
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn the_posture_counts_states_gaps_and_sources(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "posture").await?;
    store.settings.air_gapped = true;
    store
        .settings
        .serve_env
        .push(("ARMOURY_REENUMERATE_INTERVAL", Some("20m".to_owned())));
    let server = store.settings.serve()?;
    let mut sql = store.sql().await?;
    assert!(reenumerated_at_start(&mut sql).await?, "{}", server.log());
    // The checkpoint job runs air-gapped too (Story 4.11): the key entry and the first checkpoint.
    checkpoints::started(&store, &server).await?;
    let auditor = store.session_for("auditor").await?;

    // An empty instance: nothing in scope, and no DB is stale with no age; air-gapped, no enrichment
    // snapshot either (Stories 4.3, 4.4) and no imported bundle (Story 4.6).
    let empty = posture(&server, &auditor)?;
    assert_eq!(empty["connections"], 0);
    // Story 4.7: before the first import one `feed_missing` gap names the bundle, for every feed.
    assert_eq!(empty["gaps"], json!([bundle_missing()]));
    assert_eq!(empty["checking"], json!({ "active": false }));
    assert_eq!(empty["provenance"]["coverage"]["in_scope"], 0);
    assert_eq!(
        empty["provenance"]["freshness"],
        json!([{ "feed": "vulnerability_db", "stale": true }, { "feed": "sbom_index", "stale": false },
            { "feed": "kev", "stale": true }, { "feed": "epss", "stale": true },
            { "feed": "cve_list", "stale": true }, { "feed": "osv", "stale": true },
            { "feed": "bundle", "stale": true }])
    );
    let caveats = empty["provenance"]["caveats"].to_string();
    assert!(caveats.contains("import a feed bundle"), "{caveats}");

    // Two days old: fresh while air-gapped (7 days). Its row first; its folder comes later.
    let built = jiff::Timestamp::now() - SignedDuration::from_hours(48);
    let db = format!("v6.1.10_{}", built.strftime("%Y-%m-%dT%H:%M:%SZ"));
    let mut owner = store.database.owner().await?;
    query(
        "INSERT INTO feeds.grype_databases (version, schema_version, built, source, activated_at) \
         VALUES ($1, 'v6.1.10', $2::timestamptz, 'bundle', now() - interval '1 hour')",
    )
    .bind(&db)
    .bind(built.to_string())
    .execute(&mut owner)
    .await?;
    let ok = "status = 'ok', last_success_at = now() - interval '10 minutes'";
    connection(&mut owner, A, "https://registry-a.example", ok).await?;
    let failing = "status = 'failing', last_success_at = now() - interval '2 hours', \
        last_error_code = 'unreachable', last_error_message = 'test', last_error_at = now() - interval '1 hour'";
    connection(&mut owner, B, "https://registry-b.example", failing).await?;
    connection(
        &mut owner,
        DELETED,
        "https://deleted.example",
        "status = 'ok', last_success_at = now()",
    )
    .await?;
    fleet(&mut owner, &db).await?;
    query("DELETE FROM inventory.connections WHERE id = $1::uuid")
        .bind(DELETED)
        .execute(&mut owner)
        .await?;
    let orphan: i64 =
        query_scalar("SELECT count(*) FROM inventory.artifacts WHERE connection_id IS NULL")
            .fetch_one(&mut sql)
            .await?;
    assert_eq!(
        orphan, 1,
        "the deleted connection's artifact stays, without a connection"
    );
    // sbom: 2 left at 3 per 15 min is 600 s; scan: 1 + 2 SBOMs left at 3 per 15 min is 900 s.
    for (kind, state, count) in [
        ("inventory.sbom", "available", 2),
        ("inventory.sbom", "completed", 3),
        ("scan.artifact", "available", 1),
        ("scan.artifact", "completed", 3),
    ] {
        jobs(&mut sql, kind, state, count).await?;
    }

    // No current DB (no folder): the scan without a DB is a no_database gap, and the DB is stale.
    let before = posture(&server, &auditor)?;
    assert_eq!(before["provenance"]["coverage"]["no_database"], 1);
    assert_eq!(before["provenance"]["coverage"]["waiting"], 6);
    let (gaps, _) = gaps_and_since(&before);
    assert_eq!(
        gaps[3],
        gap("no_database", 1, "https://registry-a.example", 1)
    );
    assert_eq!(
        before["provenance"]["freshness"][0],
        json!({ "feed": "vulnerability_db", "stale": true })
    );
    let caveats = before["provenance"]["caveats"].to_string();
    assert!(
        caveats.contains("1 artifacts are not scanned: no vulnerability database"),
        "{caveats}"
    );
    assert!(
        caveats.contains("No feed bundle has been imported"),
        "{caveats}"
    );

    // With the folder the DB is current: that scan only waits its turn.
    std::fs::create_dir_all(server.feeds.join("grype").join(&db))?;
    let answer = posture(&server, &auditor)?;
    assert_eq!(answer["connections"], 2);
    assert_eq!(
        answer["provenance"]["coverage"],
        json!({ "in_scope": 18, "sbomd": 5, "scanned": 2, "failed": 2, "unsupported": 7,
                "no_database": 0, "waiting": 7 })
    );
    let estimate = answer["checking"]["estimate_seconds"]
        .as_i64()
        .ok_or("no estimate")?;
    assert!((899..=901).contains(&estimate), "{}", answer["checking"]);
    assert_eq!(answer["checking"]["active"], true);
    let (gaps, since) = gaps_and_since(&answer);
    let mut unsupported = gap("unsupported", 7, "https://registry-a.example", 7);
    unsupported["media_types"] = json!([COSIGN, HELM, NOTARY]);
    assert_eq!(
        gaps,
        json!([
            gap("waiting", 7, "https://registry-b.example", 4),
            gap("failed", 2, "https://registry-a.example", 2),
            unsupported,
            bundle_missing(),
            gap("unreachable", 4, "https://registry-b.example", 4),
        ])
    );
    let sources: Vec<(&str, &str, u64, Option<bool>)> = answer["provenance"]["sources"]
        .as_array()
        .ok_or("no sources")?
        .iter()
        .map(|source| {
            (
                source["name"].as_str().unwrap_or_default(),
                source["version"].as_str().unwrap_or_default(),
                source["count"].as_u64().unwrap_or_default(),
                source["current"].as_bool(),
            )
        })
        .collect();
    assert_eq!(
        sources,
        [
            ("grype", "0.122.1", 2, None),
            ("grype_db", db.as_str(), 2, Some(true)),
            ("syft", "1.57.2", 2, None),
        ]
    );

    // Each time by its age from the answer; the DB by its activation.
    let as_of = timestamp(&answer["as_of"])?;
    let minutes = |n| SignedDuration::from_mins(n);
    assert_ago(
        as_of,
        &answer["last_checked_at"],
        minutes(5),
        "last checked",
    )?;
    assert_ago(as_of, &since, minutes(60), "unreachable since")?;
    let source_at = |index: usize| &answer["provenance"]["sources"][index]["at"];
    assert_ago(as_of, source_at(0), minutes(5), "grype")?;
    assert_ago(as_of, source_at(2), minutes(6), "syft")?;
    let activated: i64 = query_scalar(
        "SELECT floor(extract(epoch FROM activated_at) * 1000000)::bigint \
         FROM feeds.grype_databases WHERE version = $1",
    )
    .bind(&db)
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(timestamp(source_at(1))?.as_microsecond(), activated);

    // The DB is fresh while air-gapped; B's last success 2 h ago is past 4 intervals of 20 min.
    let freshness = &answer["provenance"]["freshness"];
    assert_eq!(freshness[0]["stale"], false, "{freshness}");
    assert_eq!(freshness[1]["stale"], true, "{freshness}");
    assert_ago(as_of, &freshness[1]["as_of"], minutes(120), "packages")?;
    let caveats = answer["provenance"]["caveats"]
        .as_array()
        .ok_or("no caveats")?;
    assert_eq!(
        caveats.len(),
        6,
        "one per gap (the bundle's for the missing feeds) and the stale packages: {caveats:?}"
    );
    Ok(())
}

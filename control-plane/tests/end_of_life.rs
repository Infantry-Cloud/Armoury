//! Story 4.9 end-of-life tests (`test-db` step, served binary, the enrichment stub, rows written by
//! SQL): a snapshot is stored attributed and ledgered, packages join it at read time by exact purl,
//! a new one re-joins without a scan, and it makes no issue; air-gapped, the detail judges it by age
//! only; dates stay far from today (DW-163).

use serde_json::{Value, json};
use sqlx::{PgPool, query, query_as, query_scalar};

use crate::{
    blackbox::{
        TestResult, becomes_true,
        bundle::import::{Imports, assert_imported, broken, import, import_bytes},
        end_of_life::{
            FIRST, FIRST_VERSION, NEWER, NEWER_VERSION, detail, detail_of, first, fleet, freshness,
            jobs, joined, newer, snapshots, snapshots_become, source, status_of, without_sbom,
        },
        enrichment_stub::EnrichmentStub,
        feed_archives::sha256_hex,
        findings::{Finding, finding, get},
        logged_line,
    },
    enrichment_updates::{count, served},
    feed_sources::served as air_gapped,
};

const WITHIN: std::time::Duration = std::time::Duration::from_secs(60);

#[sqlx::test(migrations = false)]
async fn a_snapshot_is_stored_attributed_and_ledgered(superuser: PgPool) -> TestResult {
    let stub = EnrichmentStub::start()?;
    stub.publish_end_of_life(FIRST, &first());
    let (store, server, auditor) = served(&superuser, "eolstored", &stub, false).await?;
    let mut sql = store.sql().await?;
    assert!(snapshots_become(&mut sql, 1).await?, "{}", server.log());

    // The row and its entry: `generated_at` as the version, the checksum of the bytes as served.
    type Row = (i64, String, String, String, i32, Value, String, bool);
    let (snapshot, version, published, checksum, entries, payload, actor, same_time): Row =
        query_as(
            "SELECT s.id, s.version, to_char(s.published AT TIME ZONE 'UTC', \
             'YYYY-MM-DD\"T\"HH24:MI:SS'), s.checksum, s.entries, l.payload, l.actor, \
             (l.payload->>'retrieved_at')::timestamptz = s.retrieved_at \
             FROM enrichment.snapshots s JOIN evidence.ledger l \
             ON l.entry_type = 'enrichment.end_of_life.activated' \
             AND l.subject = 'enrichment_snapshot:' || s.id WHERE s.source = 'end_of_life'",
        )
        .fetch_one(&mut sql)
        .await?;
    assert_eq!(
        (version.as_str(), published.as_str()),
        (FIRST_VERSION, "2026-12-12T00:07:21")
    );
    let served = format!("sha256:{}", sha256_hex(&stub.end_of_life_bytes()));
    assert_eq!(checksum, served);
    // django's two cycles under its one covered purl (not the GitHub one), python's and perl's one.
    assert_eq!(entries, 4);
    assert_eq!(actor, "system:enrichment");
    assert!(same_time, "{payload}");
    assert_eq!(
        (
            &payload["version"],
            &payload["checksum"],
            &payload["entries"]
        ),
        (&json!(FIRST_VERSION), &json!(served), &json!(4))
    );
    assert_eq!(payload["url"], stub.env()[2].1.clone().unwrap_or_default());
    type Cycle = (String, String, String, Option<String>, bool);
    let rows: Vec<Cycle> = query_as(
        "SELECT purl, product, cycle, eol_from::text, is_eol FROM enrichment.end_of_life \
         WHERE snapshot_id = $1 ORDER BY purl, cycle",
    )
    .bind(snapshot)
    .fetch_all(&mut sql)
    .await?;
    let row = |purl: &str, product: &str, cycle: &str, from: Option<&str>, past| -> Cycle {
        let owned = str::to_owned;
        (
            owned(purl),
            owned(product),
            owned(cycle),
            from.map(owned),
            past,
        )
    };
    let django = "pkg:pypi/django";
    assert_eq!(
        rows,
        [
            row("pkg:deb/debian/perl-base", "perl", "5.30", None, true),
            row("pkg:deb/debian/python3.11", "python", "3.11", None, false),
            row(django, "django", "3.2", Some("2024-04-01"), true),
            row(django, "django", "5.2", Some("2031-10-31"), false),
        ]
    );

    // Settings → Sources lists it with its version.
    let feeds = get(&server, "/api/v1/feeds", &auditor)?;
    let listed = (feeds["feeds"].as_array().into_iter().flatten())
        .find(|feed| feed["feed"] == "end_of_life")
        .cloned()
        .ok_or_else(|| format!("no end_of_life: {feeds}"))?;
    assert_eq!(listed["versions"][0]["version"], FIRST_VERSION, "{listed}");

    // An older document is not newer: nothing written, the current snapshot stays.
    stub.publish_end_of_life("2026-12-10T00:07:21+00:00", &newer());
    assert!(logged_line(
        &server,
        &["not newer", "end_of_life", "2026-12-10T00:07:21Z"]
    )?);
    assert_eq!(snapshots(&mut sql).await?, 1);

    // A newer one replaces the cycles, with its own entry.
    stub.publish_end_of_life(NEWER, &newer());
    assert!(snapshots_become(&mut sql, 2).await?, "{}", server.log());
    let kept: Vec<String> = query_scalar(
        "SELECT DISTINCT s.version FROM enrichment.end_of_life e \
         JOIN enrichment.snapshots s ON s.id = e.snapshot_id",
    )
    .fetch_all(&mut sql)
    .await?;
    assert_eq!(kept, [NEWER_VERSION]);
    let entries = "SELECT count(*) FROM evidence.ledger \
         WHERE entry_type = 'enrichment.end_of_life.activated'";
    assert_eq!(count(&mut sql, entries).await?, 2);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_new_snapshot_rejoins_every_package_without_a_scan(superuser: PgPool) -> TestResult {
    let stub = EnrichmentStub::start()?;
    let (store, server, auditor) = served(&superuser, "eolrejoin", &stub, false).await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql).await?;

    // No snapshot: every package is unknown, no counts, and the feed is stale with no caveat.
    let before = joined(&server, &auditor)?;
    let unknown = json!({ "status": "unknown" });
    assert!(before.iter().all(|(_, eol)| *eol == unknown), "{before:?}");
    let answer = detail(&server, &auditor)?;
    assert!(
        answer["packages"].get("past_end_of_life").is_none(),
        "{answer}"
    );
    let entry = freshness(&answer)?;
    assert!(
        entry["stale"] == true && entry.get("caveat").is_none(),
        "{entry}"
    );

    stub.publish_end_of_life(FIRST, &first());
    assert!(snapshots_become(&mut sql, 1).await?, "{}", server.log());
    let queued = jobs(&mut sql).await?;
    let packages = joined(&server, &auditor)?;
    assert_eq!(status_of(&packages, "django 3.2.25")["status"], "past");
    assert_eq!(status_of(&packages, "django 5.2.1")["status"], "supported");
    // Not covered, or a near name: unknown with its source, never supported.
    for name in ["djangoo 3.2", "busybox 1.36"] {
        let found = status_of(&packages, name);
        assert_eq!(
            (&found["status"], &found["version"]),
            (&json!("unknown"), &json!(FIRST_VERSION)),
            "{name}"
        );
        assert!(found["retrieved_at"].is_string() && found.get("release").is_none());
    }

    // A new snapshot changes the answer at read time: no SBOM or scan job runs.
    stub.publish_end_of_life(NEWER, &newer());
    assert!(snapshots_become(&mut sql, 2).await?, "{}", server.log());
    let django = status_of(&joined(&server, &auditor)?, "django 5.2.1");
    assert_eq!(
        (&django["status"], &django["date"], &django["version"]),
        (&json!("past"), &json!("2025-01-31"), &json!(NEWER_VERSION))
    );
    assert_eq!(jobs(&mut sql).await?, queued, "no job was enqueued");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn the_detail_and_packages_carry_status_date_source_and_provenance(
    superuser: PgPool,
) -> TestResult {
    let stub = EnrichmentStub::start()?;
    stub.publish_end_of_life(FIRST, &first());
    let (store, server, auditor) = served(&superuser, "eoldetail", &stub, false).await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql).await?;
    assert!(snapshots_become(&mut sql, 1).await?, "{}", server.log());
    let retrieved: String = query_scalar(
        "SELECT to_char(retrieved_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS') \
         FROM enrichment.snapshots WHERE source = 'end_of_life'",
    )
    .fetch_one(&mut sql)
    .await?;
    let at_retrieval = |value: &Value| value.as_str().is_some_and(|at| at.starts_with(&retrieved));

    let packages = joined(&server, &auditor)?;
    let past = status_of(&packages, "django 3.2.25");
    assert_eq!(
        (&past["status"], &past["date"], &past["release"]),
        (&json!("past"), &json!("2024-04-01"), &json!("django 3.2"))
    );
    assert_eq!(past["version"], FIRST_VERSION);
    assert!(at_retrieval(&past["retrieved_at"]), "{past}");
    let supported = status_of(&packages, "django 5.2.1");
    assert_eq!(
        (
            &supported["status"],
            &supported["date"],
            &supported["release"]
        ),
        (
            &json!("supported"),
            &json!("2031-10-31"),
            &json!("django 5.2")
        )
    );
    // A cycle with no date announced is supported, with no date.
    let python = status_of(&packages, "python3.11 3.11.2-6");
    assert_eq!(
        (&python["status"], &python["release"]),
        (&json!("supported"), &json!("python 3.11"))
    );
    assert!(python.get("date").is_none(), "{python}");
    // A cycle at its end of life with no date is past, with no date.
    let perl = status_of(&packages, "perl-base 5.30.0-9");
    assert_eq!(
        (&perl["status"], &perl["release"]),
        (&json!("past"), &json!("perl 5.30"))
    );
    assert!(perl.get("date").is_none(), "{perl}");

    // The cell's counts over the distinct packages (django 3.2.25 has a twin row), the source and
    // its fresh entry.
    let answer = detail(&server, &auditor)?;
    assert_eq!(
        answer["packages"],
        json!({ "count": 6, "past_end_of_life": 2, "no_end_of_life_data": 2 })
    );
    let listed = source(&answer)?;
    assert_eq!(
        (&listed["version"], &listed["count"]),
        (&json!(FIRST_VERSION), &json!(1))
    );
    assert!(at_retrieval(&listed["at"]), "{listed}");
    assert_eq!(freshness(&answer)?["stale"], false);

    // No SBOM yet: the source with no package, and no end-of-life counts.
    without_sbom(&mut sql).await?;
    let unscanned = detail_of(&server, &auditor, 2)?;
    assert_eq!(source(&unscanned)?["count"], 0, "{unscanned}");
    let counts = &unscanned["packages"];
    assert!(
        counts.get("past_end_of_life").is_none() && counts.get("no_end_of_life_data").is_none(),
        "{unscanned}"
    );

    // Stale and loaded: a failed update gives one scoped caveat, in the entry and the list.
    stub.fail(true);
    let caveat = "The last update of the end-of-life data (endoflife.date) failed, so \
                  end-of-life dates may be out of date.";
    assert!(
        becomes_true(WITHIN, || {
            let answer = detail(&server, &auditor)?;
            let entry = freshness(&answer)?;
            let caveats = answer["provenance"]["caveats"].as_array().cloned();
            let listed = caveats
                .unwrap_or_default()
                .iter()
                .any(|found| found == caveat);
            Ok(entry["stale"] == true && entry["caveat"] == caveat && listed)
        })?,
        "{}",
        server.log()
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn end_of_life_makes_no_issue_and_no_needs_attention(superuser: PgPool) -> TestResult {
    let stub = EnrichmentStub::start()?;
    let (store, server, auditor) = served(&superuser, "eolnoissue", &stub, false).await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql).await?;
    finding(&mut sql, 1, &Finding::new("CVE-2026-0001", "high")).await?;
    let issues = || -> TestResult<Value> {
        let findings = get(&server, "/api/v1/findings", &auditor)?;
        Ok(json!([
            findings["page"]["total"],
            findings["page"]["counts"]
        ]))
    };
    let before = issues()?;
    let posture_before = get(&server, "/api/v1/posture", &auditor)?;

    stub.publish_end_of_life(FIRST, &first());
    assert!(snapshots_become(&mut sql, 1).await?, "{}", server.log());
    let packages = joined(&server, &auditor)?;
    assert_eq!(status_of(&packages, "django 3.2.25")["status"], "past");

    // The same issues, counts and gaps; the posture names no end-of-life source or feed (D6).
    assert_eq!(issues()?, before);
    let posture = get(&server, "/api/v1/posture", &auditor)?;
    assert_eq!(posture["gaps"], posture_before["gaps"]);
    for (part, field) in [("sources", "name"), ("freshness", "feed")] {
        let named = (posture["provenance"][part].as_array().into_iter().flatten())
            .any(|entry| entry[field] == "end_of_life");
        assert!(!named, "{part}: {posture}");
    }
    let findings = "SELECT count(*) FROM scan.findings";
    assert_eq!(count(&mut sql, findings).await?, 1);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn air_gapped_the_detail_judges_end_of_life_by_age_only(superuser: PgPool) -> TestResult {
    let imports = Imports::ready("eolairgap")?;
    let first = imports.first()?;
    let (store, server, _grype) = air_gapped(&superuser, "eolairgap", &imports).await?;
    let auditor = store.session_for("auditor").await?;
    let admin = store.session_for("admin").await?;
    assert_imported(&import(&server, &admin, &first)?, &first, ["activated"; 6])?;
    let mut sql = store.sql().await?;
    fleet(&mut sql).await?;

    // A snapshot 4 days old: past the 72 h bundle setting, though the import succeeded since.
    query(
        "UPDATE enrichment.snapshots SET retrieved_at = now() - interval '4 days 1 minute' \
         WHERE source = 'end_of_life'",
    )
    .execute(&mut sql)
    .await?;
    let aged = "The end-of-life data (endoflife.date) is 4 days old, so end-of-life dates may be \
                out of date.";
    let failed = "The last update of the end-of-life data (endoflife.date) failed, so end-of-life \
                  dates may be out of date.";
    let caveats_of = |answer: &Value| -> Vec<Value> {
        answer["provenance"]["caveats"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    };
    let answer = detail(&server, &auditor)?;
    let entry = freshness(&answer)?;
    assert_eq!(
        (&entry["stale"], &entry["caveat"]),
        (&json!(true), &json!(aged)),
        "{entry}"
    );
    let caveats = caveats_of(&answer);
    assert_eq!(
        caveats.iter().filter(|found| **found == aged).count(),
        1,
        "{caveats:?}"
    );

    // A refused import is the bundle entry's to report: the detail writes no update failure.
    let (what, tar, _) = broken(&imports.newer()?)?.remove(0);
    assert_eq!(import_bytes(&server, &admin, &tar)?.status, 400, "{what}");
    let answer = detail(&server, &auditor)?;
    let entry = freshness(&answer)?;
    assert!(
        entry.get("reason").is_none() && entry["caveat"] == aged,
        "{entry}"
    );
    let caveats = caveats_of(&answer);
    assert!(!caveats.iter().any(|found| found == failed), "{caveats:?}");
    Ok(())
}

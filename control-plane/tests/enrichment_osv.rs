//! Story 4.4 OSV tests (`test-db` step, served binary, a CVE List and OSV stub): fleet-scoped checks
//! ask for the stored SBOMs' packages and the findings' uncovered aliases, a full mirror stores every
//! record, and only a changed `modified` writes a snapshot.

use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, query_as, query_scalar};

use crate::{
    blackbox::{
        TestResult, becomes_true,
        findings::{Finding, checked, finding, grype_db},
        posture::connection,
        records_stub::{RecordsStub, osv_record},
        software::packages,
    },
    enrichment_records::{WITHIN, recorded, served, snapshots_become},
};

pub(crate) const A: &str = "00000000-0000-7000-8000-00000000000a";
/// The finding alias of a removed artifact: out of scope, never asked.
pub(crate) const REMOVED_ALIAS: &str = "CVE-2026-0999";

async fn osv_keys(sql: &mut PgConnection) -> TestResult<Vec<(String, Vec<String>)>> {
    Ok(
        query_as("SELECT id, keys FROM enrichment.osv_records ORDER BY id")
            .fetch_all(sql)
            .await?,
    )
}

/// Artifact 1 with npm `lib` 1.0.0 (qualifiers on its purl), Alpine `musl`, a generic package and a
/// malformed purl, and the findings `GO-2026-0001` and `CVE-2026-0404`; artifact 2, removed, with its
/// own package and finding. The scope test of Story 4.5 uses it too.
pub(crate) async fn fleet(sql: &mut PgConnection) -> TestResult {
    let db = grype_db(sql).await?;
    connection(
        sql,
        A,
        "https://registry-a.example",
        "status = 'ok', last_success_at = now()",
    )
    .await?;
    checked(sql, &db, &[(1, A, false), (2, A, true)]).await?;
    packages(
        sql,
        1,
        &[
            ("lib", "1.0.0", "npm", Some("pkg:npm/lib@1.0.0?arch=x#sub")),
            (
                "musl",
                "1.2.4-r2",
                "apk",
                Some("pkg:apk/alpine/musl@1.2.4-r2?arch=x86_64&distro=alpine-3.19.1"),
            ),
            ("thing", "1", "generic", Some("pkg:generic/thing@1")),
            ("bad", "1", "npm", Some("pkg:npm/b%zzad@1")),
        ],
    )
    .await?;
    for id in ["GO-2026-0001", "CVE-2026-0404"] {
        finding(sql, 1, &Finding::new(id, "high")).await?;
    }
    packages(
        sql,
        2,
        &[("gone", "9.9.9", "npm", Some("pkg:npm/gone@9.9.9"))],
    )
    .await?;
    finding(sql, 2, &Finding::new(REMOVED_ALIAS, "high")).await?;
    Ok(())
}

fn npm_query() -> Value {
    json!({ "package": { "purl": "pkg:npm/lib@1.0.0" } })
}

#[sqlx::test(migrations = false)]
async fn osv_fleet_scope_asks_for_sbom_packages_and_finding_aliases(
    superuser: PgPool,
) -> TestResult {
    let stub = RecordsStub::start()?;
    let alpine = json!({ "package": { "name": "musl", "ecosystem": "Alpine:v3.19" }, "version": "1.2.4-r2" });
    stub.publish_osv(
        osv_record(
            "GHSA-aaaa-bbbb-cccc",
            "2026-12-10T08:00:00Z",
            &["CVE-2026-0042"],
            "First.",
        ),
        &[npm_query()],
    );
    stub.publish_osv(
        osv_record("ALPINE-CVE-2026-0007", "2026-12-09T08:00:00Z", &[], "Musl."),
        std::slice::from_ref(&alpine),
    );
    stub.publish_osv(
        osv_record("GO-2026-0001", "2026-12-08T08:00:00Z", &[], "Go."),
        &[],
    );
    stub.publish_osv_on_second_page(
        osv_record("GHSA-pppp-qqqq-rrrr", "2026-12-07T08:00:00Z", &[], "Paged."),
        &npm_query(),
    );
    let (store, server, _) = served(&superuser, "osvfleet", &stub, "fleet", false).await?;
    let mut sql = store.sql().await?;
    // A check reads the packages and the aliases apart: one that straddles the commit must fail, not
    // write half the fleet. A querybatch shows a check that began after it; the one before has ended.
    stub.fail(true);
    let mut transaction = sqlx::Connection::begin(&mut sql).await?;
    fleet(&mut transaction).await?;
    transaction.commit().await?;
    assert!(becomes_true(WITHIN, || Ok(stub
        .requests()
        .iter()
        .any(|request| request.ends_with("/querybatch"))))?);
    let failed = stub.requests().len();
    stub.fail(false);
    assert!(
        snapshots_become(&mut sql, "osv", 1).await?,
        "{}",
        server.log()
    );

    // The packages without qualifiers, Alpine by release, a type OSV may not map, the second page
    // by its token; never a malformed purl or a removed artifact's package.
    let queries = stub.queries();
    let mut paged = npm_query();
    paged["page_token"] = json!("page-2");
    let generic = json!({ "package": { "purl": "pkg:generic/thing@1" } });
    for asked in [&npm_query(), &alpine, &generic, &paged] {
        assert!(queries.contains(asked), "{asked} in {queries:?}");
    }
    assert!(
        !queries.iter().any(|query| {
            let text = query.to_string();
            text.contains("%zz") || text.contains("gone")
        }),
        "{queries:?}"
    );
    let rows = recorded(&mut sql, "osv").await?;
    let (_, version, entries, payload, same) = &rows[0];
    assert_eq!((version.as_str(), *entries), ("2026-12-10T08:00:00Z", 4));
    assert!(*same && payload["mode"] == "fleet", "{payload}");
    let keys = osv_keys(&mut sql).await?;
    let ids: Vec<&str> = keys.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "ALPINE-CVE-2026-0007",
            "GHSA-aaaa-bbbb-cccc",
            "GHSA-pppp-qqqq-rrrr",
            "GO-2026-0001"
        ]
    );
    assert_eq!(keys[1].1, ["CVE-2026-0042", "GHSA-aaaa-bbbb-cccc"]);

    // Later checks: no GET for an unchanged record, and a 404 alias is asked once.
    let batches = |stub: &RecordsStub| {
        stub.requests()
            .iter()
            .filter(|r| r.ends_with("/querybatch"))
            .count()
    };
    let seen = batches(&stub);
    assert!(becomes_true(WITHIN, || Ok(batches(&stub) >= seen + 3))?);
    let gets = |id: &str| {
        stub.requests()
            .iter()
            .skip(failed)
            .filter(|r| r.ends_with(&format!("/v1/vulns/{id}")))
            .count()
    };
    assert_eq!(
        (
            gets("CVE-2026-0404"),
            gets("GHSA-aaaa-bbbb-cccc"),
            gets(REMOVED_ALIAS)
        ),
        (1, 1, 0)
    );
    assert_eq!(recorded(&mut sql, "osv").await?.len(), 1);

    // A correction: a later `modified` is fetched and supersedes; the history keeps the first.
    stub.publish_osv(
        osv_record(
            "GHSA-aaaa-bbbb-cccc",
            "2026-12-11T09:00:00Z",
            &["CVE-2026-0042"],
            "Corrected.",
        ),
        &[],
    );
    assert!(
        snapshots_become(&mut sql, "osv", 2).await?,
        "{}",
        server.log()
    );
    let rows = recorded(&mut sql, "osv").await?;
    assert_eq!((rows[1].1.as_str(), rows[1].2), ("2026-12-11T09:00:00Z", 1));
    let history: Vec<(String, i64)> =
        query_as("SELECT summary, snapshot_id FROM enrichment.osv_records_history")
            .fetch_all(&mut sql)
            .await?;
    assert_eq!(history, [("First.".to_owned(), rows[0].0)]);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn osv_full_mirror_stores_every_record(superuser: PgPool) -> TestResult {
    let stub = RecordsStub::start()?;
    stub.publish_osv(
        osv_record(
            "GHSA-aaaa-bbbb-cccc",
            "2026-12-10T08:00:00Z",
            &["CVE-2026-0042"],
            "A.",
        ),
        &[],
    );
    stub.publish_osv(
        osv_record("PYSEC-2026-1", "2026-12-09T08:00:00Z", &[], "B."),
        &[],
    );
    let (store, server, _) = served(&superuser, "osvfull", &stub, "full", false).await?;
    let mut sql = store.sql().await?;
    assert!(
        snapshots_become(&mut sql, "osv", 1).await?,
        "{}",
        server.log()
    );
    let rows = recorded(&mut sql, "osv").await?;
    let (_, version, entries, payload, same) = &rows[0];
    assert_eq!((version.as_str(), *entries), ("2026-12-10T08:00:00Z", 2));
    assert!(*same && payload["mode"] == "full", "{payload}");
    assert_eq!(
        payload["url"],
        stub.env()[2].1.clone().unwrap_or_default().as_str()
    );

    // Only the record whose `modified` changed is written; an unchanged mirror writes nothing.
    stub.publish_osv(
        osv_record("PYSEC-2026-1", "2026-12-11T08:00:00Z", &[], "B2."),
        &[],
    );
    assert!(
        snapshots_become(&mut sql, "osv", 2).await?,
        "{}",
        server.log()
    );
    let downloads = |stub: &RecordsStub| {
        stub.requests()
            .iter()
            .filter(|r| r.ends_with("/all.zip"))
            .count()
    };
    let seen = downloads(&stub);
    assert!(becomes_true(WITHIN, || Ok(downloads(&stub) >= seen + 2))?);
    let rows = recorded(&mut sql, "osv").await?;
    assert_eq!(rows.len(), 2);
    assert_eq!((rows[1].1.as_str(), rows[1].2), ("2026-12-11T08:00:00Z", 1));
    let owner: i64 = query_scalar(
        "SELECT snapshot_id FROM enrichment.osv_records WHERE id = 'GHSA-aaaa-bbbb-cccc'",
    )
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(owner, rows[0].0);
    assert!(
        stub.queries().is_empty(),
        "the full mirror never queries the API"
    );
    Ok(())
}

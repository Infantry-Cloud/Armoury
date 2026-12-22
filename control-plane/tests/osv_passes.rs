//! Stories 4.13 and 4.14 pass tests (`test-db` step, served binary, an OSV stub, `full` mode): a new OSV snapshot
//! is one recorded pass within a tick of its activation, and a withdrawn record removes its finding.

use serde_json::json;
use sqlx::{PgPool, query_as};

use crate::{
    blackbox::{
        TestResult,
        findings::checked,
        osv::{
            CONNECTION, LIB, OSV_COUNT, PASSES, count_becomes, ghsa, lib_on_artifact, osv_rows,
            passes,
        },
        records_stub::{RecordsStub, osv_record},
        software::{id, packages},
    },
    enrichment_records::served,
};

#[sqlx::test(migrations = false)]
async fn a_withdrawn_record_removes_its_finding(superuser: PgPool) -> TestResult {
    let stub = RecordsStub::start()?;
    let (store, server, _) = served(&superuser, "osvwithdrawn", &stub, "full", false).await?;
    let mut sql = store.sql().await?;
    lib_on_artifact(&mut sql).await?;
    stub.publish_osv(ghsa("2026-12-10T08:00:00Z", None), &[]);
    assert!(
        count_becomes(&mut sql, OSV_COUNT, 1).await?,
        "{}",
        server.log()
    );

    stub.publish_osv(
        ghsa("2026-12-11T08:00:00Z", Some("2026-12-11T08:00:00Z")),
        &[],
    );
    assert!(
        count_becomes(&mut sql, OSV_COUNT, 0).await?,
        "{}",
        server.log()
    );
    assert!(
        count_becomes(&mut sql, PASSES, 2).await?,
        "{}",
        server.log()
    );
    let last = passes(&mut sql).await?.pop().unwrap_or_default();
    assert_eq!(
        (&last["mode"], &last["removed"]),
        (&json!("full"), &json!(1))
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_new_osv_snapshot_is_evaluated_and_recorded(superuser: PgPool) -> TestResult {
    let stub = RecordsStub::start()?;
    let (store, server, _) = served(&superuser, "osvsnapshotpass", &stub, "full", false).await?;
    let mut sql = store.sql().await?;
    let db = lib_on_artifact(&mut sql).await?;
    // Removed software with the same package is out of scope: not evaluated, not counted.
    checked(&mut sql, &db, &[(2, CONNECTION, true)]).await?;
    packages(&mut sql, 2, &[("lib", "1.0.0", "npm", Some(LIB))]).await?;
    packages(
        &mut sql,
        1,
        &[
            (
                "core",
                "latest",
                "java-archive",
                Some("pkg:maven/org.acme/core@latest"),
            ),
            (
                "openssl",
                "3.0.11-1",
                "deb",
                Some("pkg:deb/debian/openssl@3.0.11-1?distro=debian-12"),
            ),
        ],
    )
    .await?;
    let mut maven = osv_record("GHSA-mmmm-aaaa-vvvv", "2026-12-10T08:00:00Z", &[], "Maven.");
    maven["affected"][0]["package"] = json!({ "ecosystem": "Maven", "name": "org.acme:core" });
    let mut debian = osv_record("DEBIAN-CVE-2026-0009", "2026-12-10T08:00:00Z", &[], "Deb.");
    debian["affected"][0]["package"] = json!({ "ecosystem": "Debian:12", "name": "openssl" });
    debian["affected"][0]["ranges"] = json!([{ "type": "ECOSYSTEM",
        "events": [{ "introduced": "0" }, { "fixed": "3.0.14-1" }] }]);
    stub.publish_osv_together([maven, debian, ghsa("2026-12-10T08:00:00Z", None)]);
    assert!(
        count_becomes(&mut sql, PASSES, 1).await?,
        "{}",
        server.log()
    );

    let pass = &passes(&mut sql).await?[0];
    let (snapshot, version, activated_us): (i64, String, i64) = query_as(
        "SELECT s.id, s.version, floor(extract(epoch FROM l.recorded_at) * 1000000)::bigint \
         FROM enrichment.snapshots s JOIN evidence.ledger l ON l.entry_type = 'enrichment.osv.activated' \
         AND l.subject = 'enrichment_snapshot:' || s.id WHERE s.source = 'osv' ORDER BY s.id DESC LIMIT 1",
    )
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(
        (&pass["snapshot_id"], &pass["version"], &pass["mode"]),
        (&json!(snapshot), &json!(version), &json!("full"))
    );
    let stored: i64 = sqlx::query_scalar("SELECT count(*) FROM enrichment.osv_records")
        .fetch_one(&mut sql)
        .await?;
    assert_eq!(stored, 3, "npm, Maven and Debian");
    // A version that does not parse is counted, never guessed; a distribution package is not evaluated and not counted.
    assert_eq!(
        (
            &pass["artifacts"],
            &pass["added"],
            &pass["removed"],
            &pass["not_evaluated"],
            &pass["rules"]
        ),
        (&json!(1), &json!(1), &json!(0), &json!(1), &json!(2))
    );
    let at = |field: &str| -> TestResult<i64> {
        let text = pass[field].as_str().unwrap_or_default();
        Ok(text.parse::<jiff::Timestamp>()?.as_microsecond())
    };
    let (started, finished) = (at("started_at")?, at("finished_at")?);
    assert!(activated_us <= started && started <= finished, "{pass}");
    assert!(
        finished - activated_us < 3_600_000_000,
        "within the one-hour bound (NFR5): {pass}"
    );
    let run: (i64, String, i32, i32) = query_as(
        "SELECT snapshot_id, mode, artifacts, not_evaluated FROM scan.osv_runs WHERE finished_at IS NOT NULL",
    )
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(run, (snapshot, "full".to_owned(), 1, 1));
    let on: Vec<String> =
        sqlx::query_scalar("SELECT artifact_id::text FROM scan.findings WHERE source = 'osv'")
            .fetch_all(&mut sql)
            .await?;
    assert_eq!(on, [id(1)], "only the artifact in scope");
    assert_eq!(osv_rows(&mut sql).await?.len(), 1);
    Ok(())
}

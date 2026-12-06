//! Story 2.6 onboarding tests (`test-db` step, served binary with a 10 s re-enumeration interval,
//! the feed stub, fake Syft and Grype): a version published to an npm or PyPI feed is found, SBOM'd
//! and scanned without a trigger, one test per connector type (FR9).

mod blackbox;

use blackbox::{
    TestResult,
    database::Store,
    feed_archives::wheel,
    feed_stub::FeedStub,
    feeds::{feed, sbomd_and_scanned, served},
    onboarding::{artifact_appears, every_ten_seconds},
    scan::{FakeGrype, fake_syft},
};
use serde_json::Value;
use sqlx::{PgPool, query_scalar};

/// A feed with one version, then a second published after the first run: only re-enumeration
/// can find it, and it is SBOM'd and scanned with no trigger.
async fn a_published_version_is_found(
    superuser: PgPool,
    label: &str,
    publish: impl Fn(&FeedStub, &str) -> TestResult<String>,
    kind: &str,
    url: impl Fn(&FeedStub) -> String,
    entries: &[&str],
) -> TestResult {
    let mut store = Store::create(&superuser, label).await?;
    let (grype, syft) = (FakeGrype::new()?, fake_syft()?);
    let server = served(&mut store, &syft.path, &grype, every_ten_seconds())?;
    let admin = store.session_for("admin").await?;
    let stub = FeedStub::start(None)?;
    let first = publish(&stub, "1.0.0")?;
    let id = server.create_connection(&admin, &feed(kind, &url(&stub), entries, Value::Null))?;
    server.wait_for_status(&admin, &id, "ok")?;
    let mut sql = store.sql().await?;
    let first = artifact_appears(&mut sql, &first).await?;
    sbomd_and_scanned(&mut sql, &server, &first).await?;

    let published = publish(&stub, "1.1.0")?;
    let second = artifact_appears(&mut sql, &published).await?;
    sbomd_and_scanned(&mut sql, &server, &second).await?;
    let discovered: Value = query_scalar(
        "SELECT payload FROM evidence.ledger WHERE entry_type = 'artifact.discovered' \
         AND subject = 'artifact:' || $1",
    )
    .bind(&second)
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(discovered["ecosystem"], kind);
    assert_eq!(discovered["version"], "1.1.0");
    let runs: i64 = query_scalar(
        "SELECT count(*) FROM river.river_job WHERE kind = 'inventory.enumerate' \
         AND state = 'completed'",
    )
    .fetch_one(&mut sql)
    .await?;
    assert!(runs >= 2, "a re-enumeration found it");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_published_npm_version_is_found_sbomd_and_scanned_without_a_trigger(
    superuser: PgPool,
) -> TestResult {
    a_published_version_is_found(
        superuser,
        "feednpmnew",
        |stub, version| stub.publish_npm("@team/app", version),
        "npm",
        FeedStub::npm_url,
        &["@team/"],
    )
    .await
}

#[sqlx::test(migrations = false)]
async fn a_published_pypi_version_is_found_sbomd_and_scanned_without_a_trigger(
    superuser: PgPool,
) -> TestResult {
    a_published_version_is_found(
        superuser,
        "feedpypinew",
        |stub, version| Ok(stub.publish_pypi("six", wheel("six", version)?)),
        "pypi",
        FeedStub::pypi_url,
        &["six"],
    )
    .await
}

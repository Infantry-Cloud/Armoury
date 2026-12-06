//! Story 2.6 feed run tests (`test-db` step, served binary, the feed stub, fake Syft and Grype): an
//! archive that does not match its checksum fails its SBOM without Syft, an archive on the feed's
//! own origin gets the Basic credentials, and a listed package missing in a run marks nothing.

mod blackbox;

use blackbox::{
    TestResult,
    connections::basic,
    database::Store,
    feed_stub::FeedStub,
    feeds::{feed, served},
    onboarding::{artifact_appears, entries, every_ten_seconds, is_removed},
    sbom::{FakeSyft, sbom_becomes},
    scan::{FakeGrype, fake_syft},
    secret,
};
use serde_json::Value;
use sqlx::{PgPool, query_scalar};

const SBOM: &str = r#"{"descriptor": {"name": "syft", "version": "1.57.2"}, "artifacts": []}"#;

#[sqlx::test(migrations = false)]
async fn an_archive_that_does_not_match_its_checksum_is_not_sbomd(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "feedtamper").await?;
    let syft = FakeSyft::new(&format!(r#"echo "$*" >> "${{0%/*}}/calls"; echo '{SBOM}'"#))?;
    let grype = FakeGrype::new()?;
    let server = served(&mut store, &syft.path, &grype, Vec::new())?;
    let admin = store.session_for("admin").await?;
    let stub = FeedStub::start(None)?;
    let digest = stub.publish_npm("left-pad", "1.3.0")?;
    stub.tamper();
    let id = server.create_connection(
        &admin,
        &feed("npm", &stub.npm_url(), &["left-pad"], Value::Null),
    )?;
    server.wait_for_status(&admin, &id, "ok")?;
    let mut sql = store.sql().await?;
    let artifact = artifact_appears(&mut sql, &digest).await?;
    assert!(
        sbom_becomes(&mut sql, &artifact, "sbom_failed").await?,
        "{}",
        server.log()
    );
    let reason: Option<String> =
        query_scalar("SELECT failure_reason FROM inventory.sboms WHERE artifact_id = $1::uuid")
            .bind(&artifact)
            .fetch_one(&mut sql)
            .await?;
    let reason = reason.unwrap_or_default();
    assert!(reason.contains("does not match"), "{reason}");
    let calls = std::fs::read_to_string(syft.path.with_file_name("calls")).unwrap_or_default();
    assert_eq!(calls, "", "Syft is not run");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn an_archive_on_the_feeds_origin_gets_its_credentials(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "feedsame").await?;
    let (grype, syft) = (FakeGrype::new()?, fake_syft()?);
    let server = served(&mut store, &syft.path, &grype, Vec::new())?;
    let admin = store.session_for("admin").await?;
    let password = secret();
    let stub = FeedStub::start(Some(("reader", &password)))?;
    stub.archives_on_feed();
    let digest = stub.publish_npm("left-pad", "1.3.0")?;
    let body = feed(
        "npm",
        &stub.npm_url(),
        &["left-pad"],
        basic("reader", &password),
    );
    let id = server.create_connection(&admin, &body)?;
    server.wait_for_status(&admin, &id, "ok")?;
    let mut sql = store.sql().await?;
    let artifact = artifact_appears(&mut sql, &digest).await?;
    assert!(
        sbom_becomes(&mut sql, &artifact, "done").await?,
        "{}",
        server.log()
    );
    let requests = stub.requests();
    let archives: Vec<_> = requests
        .iter()
        .filter(|logged| logged.target.starts_with("/tarballs/"))
        .collect();
    assert!(
        !archives.is_empty()
            && archives
                .iter()
                .all(|logged| logged.origin == "feed" && logged.authorized),
        "{requests:?}"
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_feed_run_that_ends_missing_marks_nothing(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "feedmissing").await?;
    let (grype, syft) = (FakeGrype::new()?, fake_syft()?);
    let server = served(&mut store, &syft.path, &grype, every_ten_seconds())?;
    let admin = store.session_for("admin").await?;
    let stub = FeedStub::start(None)?;
    let digest = stub.publish_npm("left-pad", "1.3.0")?;
    // The test reads only the first name, so the save passes; the run finds no `gone`.
    let body = feed("npm", &stub.npm_url(), &["left-pad", "gone"], Value::Null);
    let id = server.create_connection(&admin, &body)?;
    let failing = server.wait_for_status(&admin, &id, "failing")?;
    assert_eq!(failing["last_error"]["code"], "not_found", "{failing}");
    let message = failing["last_error"]["message"]
        .as_str()
        .unwrap_or_default();
    assert!(message.contains("gone"), "{message}");
    let mut sql = store.sql().await?;
    let artifact = artifact_appears(&mut sql, &digest).await?;
    assert!(!is_removed(&mut sql, &artifact).await?, "{}", server.log());
    assert_eq!(entries(&mut sql, "artifact.removed", &artifact).await?, 0);
    Ok(())
}

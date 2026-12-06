//! Story 2.5 onboarding tests (`test-db` step, served binary with a 10 s re-enumeration interval, a
//! stub registry, fake Syft and Grype): a pushed image is found, SBOM'd and scanned without a
//! trigger, and a digest that leaves the registry is marked removed with its history and evidence.

mod blackbox;

use blackbox::{
    TestResult,
    connections::{body, job_waits, run_jobs_now},
    database::Store,
    onboarding::{
        NOTICED_WITHIN, artifact_appears, count, entries, every_ten_seconds, is_removed,
        more_enumerations, removal_becomes,
    },
    registry_image::Image,
    registry_stub::{Fault, RegistryStub, digest},
    sbom::{FakeSyft, run_sbom_jobs_now, sbom_becomes, sbom_job_waits},
    scan::{FakeGrype, fake_syft, scan_becomes, served_with_sbom},
};
use serde_json::{Value, json};
use sqlx::{PgPool, query_as, query_scalar};

#[sqlx::test(migrations = false)]
async fn a_pushed_image_is_found_sbomd_and_scanned_without_a_trigger(
    superuser: PgPool,
) -> TestResult {
    let mut store = Store::create(&superuser, "onboard").await?;
    let (grype, syft) = (FakeGrype::new()?, fake_syft()?);
    let (server, registry, first) =
        served_with_sbom(&mut store, &grype, &syft, every_ten_seconds()).await?;
    let mut sql = store.sql().await?;

    // Pushed after the connection's own enumeration: only the re-enumeration can find it.
    let pushed = Image::alpine("pushed");
    registry.image("team/app", "2", &pushed);
    let second = artifact_appears(&mut sql, &pushed.digest).await?;
    for artifact in [&first, &second] {
        assert!(
            sbom_becomes(&mut sql, artifact, "done").await?,
            "{}",
            server.log()
        );
        assert!(
            scan_becomes(&mut sql, artifact, "done").await?,
            "{}",
            server.log()
        );
        let statement = "SELECT count(*) FROM scan.findings WHERE artifact_id = $1::uuid";
        assert_eq!(count(&mut sql, statement, artifact).await?, 5);
    }

    // Later runs find both again and add nothing: one discovery and one SBOM per artifact.
    more_enumerations(&mut sql, 3).await?;
    for artifact in [&first, &second] {
        assert_eq!(entries(&mut sql, "artifact.discovered", artifact).await?, 1);
        assert_eq!(entries(&mut sql, "sbom.generated", artifact).await?, 1);
    }
    let history = "SELECT count(*) FROM inventory.artifacts_history WHERE id = $1::uuid";
    assert_eq!(
        count(&mut sql, history, &first).await?,
        0,
        "no version for a seen artifact"
    );
    let periodic: Vec<(String, i16)> = query_as(
        "SELECT DISTINCT queue, max_attempts FROM river.river_job \
         WHERE kind = 'inventory.reenumerate' AND state = 'completed'",
    )
    .fetch_all(&mut sql)
    .await?;
    assert_eq!(
        periodic,
        [("inventory".to_owned(), 1)],
        "one attempt: the next tick is the retry"
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_removed_digest_is_marked_and_keeps_its_history_and_evidence(
    superuser: PgPool,
) -> TestResult {
    let mut store = Store::create(&superuser, "untag").await?;
    let (grype, syft) = (FakeGrype::new()?, fake_syft()?);
    let (server, registry, first) =
        served_with_sbom(&mut store, &grype, &syft, every_ten_seconds()).await?;
    let mut sql = store.sql().await?;
    assert!(
        scan_becomes(&mut sql, &first, "done").await?,
        "{}",
        server.log()
    );
    let other = Image::alpine("other");
    registry.image("team/app", "2", &other);
    let second = artifact_appears(&mut sql, &other.digest).await?;

    // The repository still answers with an image, without the first digest.
    registry.untag("team/app", "1");
    assert!(
        removal_becomes(&mut sql, &first, true).await?,
        "{}",
        server.log()
    );
    assert!(!is_removed(&mut sql, &second).await?);
    let (connection, digest): (String, String) =
        query_as("SELECT connection_id::text, digest FROM inventory.artifacts WHERE id = $1::uuid")
            .bind(&first)
            .fetch_one(&mut sql)
            .await?;
    let removed: Vec<(Value, String)> = query_as(
        "SELECT payload, actor FROM evidence.ledger WHERE entry_type = 'artifact.removed' \
         AND subject = 'artifact:' || $1",
    )
    .bind(&first)
    .fetch_all(&mut sql)
    .await?;
    let payload = json!({ "id": first, "connection_id": connection, "artifact_type": "image",
        "repository": "team/app", "digest": digest, "ecosystem": null, "version": null });
    assert_eq!(removed, [(payload, "system:inventory".to_owned())]);

    // History keeps the present version; the SBOM, scan, findings and ledger stay.
    let present = "SELECT count(*) FROM inventory.artifacts_history WHERE id = $1::uuid \
         AND removed_at IS NULL";
    assert_eq!(count(&mut sql, present, &first).await?, 1);
    for (statement, expected) in [
        (
            "SELECT count(*) FROM inventory.sboms WHERE artifact_id = $1::uuid AND status = 'done'",
            1,
        ),
        (
            "SELECT count(*) FROM scan.scans WHERE artifact_id = $1::uuid AND status = 'done'",
            1,
        ),
        (
            "SELECT count(*) FROM scan.findings WHERE artifact_id = $1::uuid",
            5,
        ),
        (
            "SELECT count(*) FROM evidence.ledger WHERE subject = 'artifact:' || $1 \
          AND entry_type IN ('artifact.discovered', 'sbom.generated', 'scan.completed')",
            3,
        ),
    ] {
        assert_eq!(
            count(&mut sql, statement, &first).await?,
            expected,
            "{statement}"
        );
    }
    let admin = store.session_for("admin").await?;
    assert_eq!(server.connection(&admin, &connection)?["images_found"], 1);

    // Later runs mark it once only.
    more_enumerations(&mut sql, 2).await?;
    assert_eq!(entries(&mut sql, "artifact.removed", &first).await?, 1);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_deleted_repository_is_marked_at_the_end_of_the_run(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "unlist").await?;
    store.settings.serve_env.extend(every_ten_seconds());
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let registry = RegistryStub::anonymous()?;
    // Two catalog pages: `team/` sorts after the 150 empty names, onto the second page.
    registry.empty_repositories((0..150).map(|n| format!("empty/{n:03}")));
    registry.repository("team/app", &[("1", digest('a'))]);
    registry.repository("team/old", &[("1", digest('b'))]);
    let saved = body(&registry.url(), "anonymous", "catalog", &[], Value::Null);
    let id = server.create_connection(&admin, &saved)?;
    server.wait_for_status(&admin, &id, "ok")?;
    let mut sql = store.sql().await?;
    let (kept, old) = (
        artifact_appears(&mut sql, &digest('a')).await?,
        artifact_appears(&mut sql, &digest('b')).await?,
    );

    // A run that fails on its second page marks nothing, also after the repository is gone.
    registry.fail_after(1, Fault::Unreachable);
    assert!(job_waits(&mut sql, 1).await?, "{}", server.log());
    registry.remove_repository("team/old");
    run_jobs_now(&mut sql).await?;
    assert!(job_waits(&mut sql, 2).await?, "{}", server.log());
    assert!(
        !is_removed(&mut sql, &old).await?,
        "a failed run marks nothing"
    );

    // The run resumes and reaches its last page: the repository it did not see is removed.
    registry.recover();
    run_jobs_now(&mut sql).await?;
    assert!(
        removal_becomes(&mut sql, &old, true).await?,
        "{}",
        server.log()
    );
    assert!(!is_removed(&mut sql, &kept).await?);
    assert_eq!(entries(&mut sql, "artifact.removed", &old).await?, 1);
    assert_eq!(server.connection(&admin, &id)?["images_found"], 1);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_returned_digest_is_present_again(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "return").await?;
    store.settings.serve_env.extend(every_ten_seconds());
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let registry = RegistryStub::anonymous()?;
    registry.repository("team/app", &[("1", digest('a')), ("2", digest('b'))]);
    let saved = body(&registry.url(), "anonymous", "catalog", &[], Value::Null);
    let id = server.create_connection(&admin, &saved)?;
    server.wait_for_status(&admin, &id, "ok")?;
    let mut sql = store.sql().await?;
    let artifact = artifact_appears(&mut sql, &digest('b')).await?;

    registry.untag("team/app", "2");
    assert!(
        removal_becomes(&mut sql, &artifact, true).await?,
        "{}",
        server.log()
    );
    registry.repository("team/app", &[("1", digest('a')), ("2", digest('b'))]);
    assert!(
        removal_becomes(&mut sql, &artifact, false).await?,
        "{}",
        server.log()
    );
    assert_eq!(
        entries(&mut sql, "artifact.discovered", &artifact).await?,
        2
    );
    assert_eq!(entries(&mut sql, "artifact.removed", &artifact).await?, 1);
    let versions = "SELECT count(*) FROM inventory.artifacts_history WHERE id = $1::uuid";
    assert_eq!(
        count(&mut sql, versions, &artifact).await?,
        2,
        "present, then removed"
    );
    assert_eq!(server.connection(&admin, &id)?["images_found"], 2);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn the_sbom_job_of_a_removed_artifact_ends_without_syft(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "sbomgone").await?;
    let syft =
        FakeSyft::new(r#"echo "$*" >> "${0%/*}/calls"; echo "[0001] ERROR pull" >&2; exit 1"#)?;
    let calls = || std::fs::read_to_string(syft.path.with_file_name("calls")).unwrap_or_default();
    let program = syft.path.display().to_string();
    store.settings.serve_env.extend(every_ten_seconds());
    store
        .settings
        .serve_env
        .push(("ARMOURY_TEST_SYFT", Some(program)));
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let registry = RegistryStub::anonymous()?;
    registry.image("team/app", "1", &Image::alpine("gone"));
    let saved = body(&registry.url(), "anonymous", "catalog", &[], Value::Null);
    let id = server.create_connection(&admin, &saved)?;
    server.wait_for_status(&admin, &id, "ok")?;
    let mut sql = store.sql().await?;
    let artifact = artifact_appears(&mut sql, &Image::alpine("gone").digest).await?;
    assert!(
        sbom_job_waits(&mut sql, &artifact, 1).await?.is_some(),
        "{}",
        server.log()
    );
    assert_eq!(calls().lines().count(), 1);
    let failure = "SELECT failure_reason || failed_at::text FROM inventory.sboms \
         WHERE artifact_id = $1::uuid";
    let before: String = query_scalar(failure)
        .bind(&artifact)
        .fetch_one(&mut sql)
        .await?;

    registry.untag("team/app", "1");
    assert!(
        removal_becomes(&mut sql, &artifact, true).await?,
        "{}",
        server.log()
    );
    run_sbom_jobs_now(&mut sql).await?;
    let completed = "SELECT count(*) FROM river.river_job WHERE kind = 'inventory.sbom' \
         AND args->>'artifact_id' = $1 AND state = 'completed'";
    let started = std::time::Instant::now();
    while count(&mut sql, completed, &artifact).await? == 0 {
        assert!(started.elapsed() < NOTICED_WITHIN, "{}", server.log());
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    }
    assert_eq!(calls().lines().count(), 1, "Syft did not run again");
    let after: String = query_scalar(failure)
        .bind(&artifact)
        .fetch_one(&mut sql)
        .await?;
    assert_eq!(after, before, "no new failure");
    Ok(())
}

//! Story 2.3 Syft runs (`test-db` step, served binary, a stub registry with real images and the S3
//! stub): the worker bound, a Syft that never ends (the timeout setting), the image's way of
//! finding Syft on PATH, and an object store outage.

use std::time::Duration;

use crate::blackbox::{
    Server, Settings, TestResult,
    connections::body,
    database::Store,
    registry_image::Image,
    registry_stub::RegistryStub,
    s3_stub::S3Stub,
    sbom::{
        ATTEMPT_RUNS_WITHIN, FakeSyft, only_artifact, run_sbom_jobs_now, sbom_becomes,
        sbom_job_waits, syft_binary,
    },
};
use serde_json::Value;
use sqlx::{PgPool, query_scalar};

/// A served control plane with `env`, and an anonymous connection to a stub with `images` tags.
async fn served(
    superuser: &PgPool,
    label: &str,
    env: Vec<(&'static str, Option<String>)>,
    images: usize,
) -> TestResult<(Store, Server, RegistryStub)> {
    let mut store = Store::create(superuser, label).await?;
    store.settings.serve_env.extend(env);
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let registry = RegistryStub::anonymous()?;
    for tag in 1..=images {
        registry.image(
            "team/app",
            &tag.to_string(),
            &Image::alpine(&format!("{label}{tag}")),
        );
    }
    let saved = body(&registry.url(), "anonymous", "catalog", &[], Value::Null);
    let id = server.create_connection(&admin, &saved)?;
    server.wait_for_status(&admin, &id, "ok")?;
    Ok((store, server, registry))
}

#[sqlx::test(migrations = false)]
async fn one_worker_runs_one_syft_at_a_time(superuser: PgPool) -> TestResult {
    // The fake holds a lock folder for a second around the real Syft; a second run at once fails.
    let fake = FakeSyft::new("exit 1")?;
    let folder = fake
        .path
        .parent()
        .ok_or("the fake Syft has no folder")?
        .to_path_buf();
    let (lock, overlap) = (folder.join("lock"), folder.join("overlap"));
    fake.replace(&format!(
        "if ! /bin/mkdir '{lock}' 2>/dev/null; then : > '{overlap}'; exit 9; fi\n\
         /bin/sleep 1\n'{syft}' \"$@\"; status=$?\n/bin/rmdir '{lock}'\nexit $status",
        lock = lock.display(),
        overlap = overlap.display(),
        syft = syft_binary()?.display(),
    ))?;
    let env = vec![
        ("ARMOURY_SBOM_WORKERS", Some("1".to_owned())),
        ("ARMOURY_TEST_SYFT", Some(fake.path.display().to_string())),
    ];
    let (store, server, _registry) = served(&superuser, "sbomone", env, 2).await?;
    let mut sql = store.sql().await?;
    let artifacts: Vec<String> = query_scalar("SELECT id::text FROM inventory.artifacts")
        .fetch_all(&mut sql)
        .await?;
    assert_eq!(artifacts.len(), 2, "{artifacts:?}");
    for artifact in &artifacts {
        assert!(
            sbom_becomes(&mut sql, artifact, "done").await?,
            "{}",
            server.log()
        );
    }
    assert!(!overlap.exists(), "two Syft runs overlapped with 1 worker");
    Ok(())
}

/// `armoury serve` with `variable` set to `value` exits by itself and names the variable.
fn refuses_to_start(variable: &'static str, value: &str) -> TestResult {
    let object_store = S3Stub::start(true)?;
    let mut settings = Settings::without_database(&object_store.endpoint())?;
    settings.serve_env.push((variable, Some(value.to_owned())));
    let run = settings.serve_to_exit(Duration::from_secs(20))?;
    assert_ne!(run.code, Some(0), "{variable}={value}: {}", run.output);
    assert!(
        run.output.contains(variable),
        "the message names the variable:\n{}",
        run.output
    );
    Ok(())
}

#[test]
fn zero_sbom_workers_refuse_to_start() -> TestResult {
    refuses_to_start("ARMOURY_SBOM_WORKERS", "0")
}

#[test]
fn a_zero_or_unreadable_sbom_timeout_refuses_to_start() -> TestResult {
    for value in ["0", "0m", "soon", "20"] {
        refuses_to_start("ARMOURY_SBOM_TIMEOUT", value)?;
    }
    Ok(())
}

/// Notes its process ID beside the script, then never ends; `exec`, so the ID is the hung process.
const NEVER_ENDS: &str = r#"echo $$ > "${0%/*}/pid"
exec /bin/sleep 300"#;

#[sqlx::test(migrations = false)]
async fn a_syft_that_never_ends_is_killed_marked_sbom_failed_and_retried(
    superuser: PgPool,
) -> TestResult {
    let fake = FakeSyft::new(NEVER_ENDS)?;
    let env = vec![
        ("ARMOURY_SBOM_TIMEOUT", Some("3s".to_owned())),
        ("ARMOURY_TEST_SYFT", Some(fake.path.display().to_string())),
    ];
    let (store, server, _registry) = served(&superuser, "sbomhung", env, 1).await?;
    let mut sql = store.sql().await?;
    let artifact = only_artifact(&mut sql).await?;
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
    assert_eq!(reason, "Syft timed out after 3 s and was killed");

    // Retried after the first backoff of 1 min, plus at most the attempt's own run.
    let wait = sbom_job_waits(&mut sql, &artifact, 1)
        .await?
        .ok_or_else(|| format!("the job does not wait for a retry:\n{}", server.log()))?;
    assert!(
        (60.0 - 0.001..=60.0 + ATTEMPT_RUNS_WITHIN).contains(&wait),
        "1 min: {wait}"
    );
    let entries: i64 =
        query_scalar("SELECT count(*) FROM evidence.ledger WHERE entry_type = 'sbom.generated'")
            .fetch_one(&mut sql)
            .await?;
    assert_eq!(entries, 0, "a killed run records no SBOM");

    // The process itself is gone, not only its job: signal 0 finds no process with its ID.
    let pid = std::fs::read_to_string(fake.path.with_file_name("pid"))?;
    let pid: u32 = pid.trim().parse()?;
    let alive = std::process::Command::new("/bin/sh")
        .args(["-c", &format!("kill -0 {pid} 2>/dev/null")])
        .status()?
        .success();
    assert!(!alive, "the hung Syft (process {pid}) still runs");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn syft_on_path_makes_the_sbom(superuser: PgPool) -> TestResult {
    // As in the image: no test setting, Syft found on the control plane's own PATH.
    let syft = syft_binary()?;
    let folder = syft.parent().ok_or("Syft has no folder")?;
    let env = vec![
        ("ARMOURY_TEST_SYFT", None),
        ("PATH", Some(folder.display().to_string())),
    ];
    let (store, server, _registry) = served(&superuser, "sbompath", env, 1).await?;
    let mut sql = store.sql().await?;
    let artifact = only_artifact(&mut sql).await?;
    assert!(
        sbom_becomes(&mut sql, &artifact, "done").await?,
        "{}",
        server.log()
    );
    assert!(
        !server.log().contains("ARMOURY_TEST_SYFT"),
        "no test-only warning"
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn an_object_store_outage_marks_sbom_failed_until_it_recovers(
    superuser: PgPool,
) -> TestResult {
    let syft = syft_binary()?.display().to_string();
    let mut store = Store::create(&superuser, "sbomstore").await?;
    store
        .settings
        .serve_env
        .push(("ARMOURY_TEST_SYFT", Some(syft)));
    store.object_store.set_bucket_exists(false);
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let registry = RegistryStub::anonymous()?;
    registry.image("team/app", "1", &Image::alpine("sbomstore"));
    let saved = body(&registry.url(), "anonymous", "catalog", &[], Value::Null);
    let id = server.create_connection(&admin, &saved)?;
    server.wait_for_status(&admin, &id, "ok")?;

    let mut sql = store.sql().await?;
    let artifact = only_artifact(&mut sql).await?;
    assert!(
        sbom_becomes(&mut sql, &artifact, "sbom_failed").await?,
        "{}",
        server.log()
    );
    let reason: String =
        query_scalar("SELECT failure_reason FROM inventory.sboms WHERE artifact_id = $1::uuid")
            .bind(&artifact)
            .fetch_one(&mut sql)
            .await?;
    assert!(
        reason.starts_with("the object store did not store the SBOM: "),
        "{reason}"
    );
    let generated = "SELECT count(*) FROM evidence.ledger WHERE entry_type = 'sbom.generated'";
    let entries: i64 = query_scalar(generated).fetch_one(&mut sql).await?;
    assert_eq!(entries, 0, "no ledger entry without a stored SBOM");

    assert!(sbom_job_waits(&mut sql, &artifact, 1).await?.is_some());
    store.object_store.set_bucket_exists(true);
    run_sbom_jobs_now(&mut sql).await?;
    assert!(
        sbom_becomes(&mut sql, &artifact, "done").await?,
        "{}",
        server.log()
    );
    let entries: i64 = query_scalar(generated).fetch_one(&mut sql).await?;
    assert_eq!(entries, 1);
    Ok(())
}

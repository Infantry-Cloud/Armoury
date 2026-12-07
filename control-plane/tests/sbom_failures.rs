//! Story 2.3 SBOM failures (`test-db` step, served binary, a stub registry with a real image and a
//! fake Syft script): a failure marks the artifact `sbom_failed` with a redacted reason and retries
//! with backoff, a later success clears it, and a deleted connection ends the job.

mod blackbox;

use blackbox::{
    Server, TestResult, assert_log_holds_none,
    connections::{CONNECTIONS, basic, body},
    database::Store,
    registry_image::Image,
    registry_stub::{Auth, RegistryStub},
    sbom::{
        ATTEMPT_RUNS_WITHIN, FakeSyft, only_artifact, run_sbom_jobs_now, sbom_becomes,
        sbom_job_waits, syft_binary,
    },
    secret,
};
use serde_json::Value;
use sqlx::{PgConnection, PgPool, query_as, query_scalar};

/// Echoes the password that Syft gets in its environment, as a registry error might, with Syft's
/// elapsed-seconds prefix and the run folder; notes the run folder beside the script.
const ECHO_AND_FAIL: &str = r#"echo "$HOME" >> "${0%/*}/homes"
echo "[0001] ERROR GET manifest: 401 for reader:$SYFT_REGISTRY_AUTH_PASSWORD in $HOME (args: $*)" >&2; exit 1"#;

/// A served control plane whose Syft is `fake`, with one enumerated image behind Basic credentials.
async fn failing_setup(
    superuser: &PgPool,
    label: &str,
    fake: &FakeSyft,
    password: &str,
) -> TestResult<(Store, Server, String, String, RegistryStub)> {
    let mut store = Store::create(superuser, label).await?;
    let program = fake.path.display().to_string();
    store
        .settings
        .serve_env
        .push(("ARMOURY_TEST_SYFT", Some(program)));
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let registry = RegistryStub::start(Auth::Bearer, "reader", password)?;
    registry.image("team/app", "1", &Image::alpine(label));
    let saved = body(
        &registry.url(),
        "basic",
        "catalog",
        &[],
        basic("reader", password),
    );
    let id = server.create_connection(&admin, &saved)?;
    server.wait_for_status(&admin, &id, "ok")?;
    Ok((store, server, admin, id, registry))
}

async fn reason(sql: &mut PgConnection, artifact: &str) -> TestResult<Option<String>> {
    Ok(
        query_scalar("SELECT failure_reason FROM inventory.sboms WHERE artifact_id = $1::uuid")
            .bind(artifact)
            .fetch_one(sql)
            .await?,
    )
}

#[sqlx::test(migrations = false)]
async fn a_failing_syft_marks_sbom_failed_and_retries(superuser: PgPool) -> TestResult {
    let password = secret();
    let fake = FakeSyft::new(ECHO_AND_FAIL)?;
    let (store, server, ..) = failing_setup(&superuser, "sbomfail", &fake, &password).await?;
    let mut sql = store.sql().await?;
    let artifact = only_artifact(&mut sql).await?;
    assert!(
        sbom_becomes(&mut sql, &artifact, "sbom_failed").await?,
        "{}",
        server.log()
    );

    let shown = reason(&mut sql, &artifact).await?.unwrap_or_default();
    assert!(shown.starts_with("Syft exited with status 1: "), "{shown}");
    assert!(
        shown.contains("401 for reader:[redacted]"),
        "the echoed password is redacted: {shown}"
    );
    assert!(
        shown.ends_with("-o syft-json)\n"),
        "argv, without --platform for a single image: {shown}"
    );
    assert!(
        shown.contains("ERROR GET manifest") && !shown.contains("[0001]"),
        "{shown}"
    );
    assert!(shown.contains(" in <run folder> "), "{shown}");
    assert!(!shown.contains(&password), "the reason holds the password");

    // Retries at 1 min, then 2 min; the artifact and its gap stay.
    let mut waits = Vec::new();
    for attempt in 1..=2 {
        let wait = sbom_job_waits(&mut sql, &artifact, attempt).await?;
        waits.push(
            wait.ok_or_else(|| format!("attempt {attempt} does not wait:\n{}", server.log()))?,
        );
        run_sbom_jobs_now(&mut sql).await?;
    }
    // At least the backoff (microsecond timestamps), at most the backoff and one attempt's run.
    let within =
        |wait: f64, backoff: f64| (backoff - 0.001..=backoff + ATTEMPT_RUNS_WITHIN).contains(&wait);
    assert!(
        within(waits[0], 60.0) && within(waits[1], 120.0),
        "1 min, then 2 min: {waits:?}"
    );
    assert!(sbom_job_waits(&mut sql, &artifact, 3).await?.is_some());
    // The same failure gives the same reason on every attempt, so no history version.
    let history: i64 =
        query_scalar("SELECT count(*) FROM inventory.sboms_history WHERE artifact_id = $1::uuid")
            .bind(&artifact)
            .fetch_one(&mut sql)
            .await?;
    assert_eq!(history, 0, "three same failures write no history");
    let errors: String = query_scalar(
        "SELECT coalesce(errors::text, '') FROM river.river_job WHERE kind = 'inventory.sbom'",
    )
    .fetch_one(&mut sql)
    .await?;
    assert!(errors.contains("[redacted]"), "{errors}");
    assert!(
        !errors.contains(&password),
        "River's stored errors hold the password"
    );
    assert_eq!(
        only_artifact(&mut sql).await?,
        artifact,
        "the artifact is kept"
    );
    let failed: i64 = query_scalar(
        "SELECT count(*) FROM inventory.sboms WHERE artifact_id = $1::uuid AND status = 'sbom_failed'",
    )
    .bind(&artifact)
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(failed, 1, "still visible as a coverage gap");
    let entries: i64 =
        query_scalar("SELECT count(*) FROM evidence.ledger WHERE entry_type = 'sbom.generated'")
            .fetch_one(&mut sql)
            .await?;
    assert_eq!(entries, 0);
    assert_log_holds_none(&server, &[&password], "failing SBOM");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_later_success_clears_sbom_failed(superuser: PgPool) -> TestResult {
    let password = secret();
    let fake = FakeSyft::new(ECHO_AND_FAIL)?;
    let (store, server, ..) = failing_setup(&superuser, "sbomlater", &fake, &password).await?;
    let mut sql = store.sql().await?;
    let artifact = only_artifact(&mut sql).await?;
    assert!(
        sbom_becomes(&mut sql, &artifact, "sbom_failed").await?,
        "{}",
        server.log()
    );
    assert!(sbom_job_waits(&mut sql, &artifact, 1).await?.is_some());

    let syft = syft_binary()?;
    fake.replace(&format!(
        "echo \"$HOME\" >> \"${{0%/*}}/homes\"\nexec '{}' \"$@\"",
        syft.display()
    ))?;
    run_sbom_jobs_now(&mut sql).await?;
    assert!(
        sbom_becomes(&mut sql, &artifact, "done").await?,
        "{}",
        server.log()
    );
    assert_eq!(
        reason(&mut sql, &artifact).await?,
        None,
        "the reason is cleared"
    );
    let failed_at: Option<String> =
        query_scalar("SELECT failed_at::text FROM inventory.sboms WHERE artifact_id = $1::uuid")
            .bind(&artifact)
            .fetch_one(&mut sql)
            .await?;
    assert_eq!(failed_at, None);
    let entries: i64 =
        query_scalar("SELECT count(*) FROM evidence.ledger WHERE entry_type = 'sbom.generated'")
            .fetch_one(&mut sql)
            .await?;
    assert_eq!(entries, 1);
    // The history keeps the failure that came before.
    let history: Vec<(String,)> = query_as(
        "SELECT status FROM inventory.sboms_history WHERE artifact_id = $1::uuid ORDER BY valid_to",
    )
    .bind(&artifact)
    .fetch_all(&mut sql)
    .await?;
    assert_eq!(history, [("sbom_failed".to_owned(),)]);

    // Each run had its own folder in the server's TMPDIR, removed after the failure and the success.
    let homes = std::fs::read_to_string(fake.path.with_file_name("homes"))?;
    let homes: Vec<&str> = homes.lines().collect();
    assert!(homes.len() >= 2, "a failed and a successful run: {homes:?}");
    for home in homes {
        let folder = std::path::Path::new(home);
        assert!(folder.starts_with(&server.temp), "{home}");
        assert!(!folder.exists(), "the run folder {home} is left");
    }
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_deleted_connection_ends_the_job_with_its_reason(superuser: PgPool) -> TestResult {
    let password = secret();
    let fake = FakeSyft::new(ECHO_AND_FAIL)?;
    let (store, server, admin, id, _registry) =
        failing_setup(&superuser, "sbomgone", &fake, &password).await?;
    let mut sql = store.sql().await?;
    let artifact = only_artifact(&mut sql).await?;
    assert!(
        sbom_job_waits(&mut sql, &artifact, 1).await?.is_some(),
        "{}",
        server.log()
    );

    let response = server.json_call(
        &admin,
        "DELETE",
        &format!("{CONNECTIONS}/{id}"),
        &Value::Null,
    )?;
    assert_eq!(response.status, 204, "{}", response.body);
    run_sbom_jobs_now(&mut sql).await?;
    let mut state = String::new();
    for _ in 0..120 {
        state =
            query_scalar("SELECT state::text FROM river.river_job WHERE kind = 'inventory.sbom'")
                .fetch_one(&mut sql)
                .await?;
        if state == "completed" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    }
    assert_eq!(state, "completed", "no retry without a connection");
    assert_eq!(
        reason(&mut sql, &artifact).await?.as_deref(),
        Some("connection deleted")
    );
    assert_eq!(
        only_artifact(&mut sql).await?,
        artifact,
        "the artifact is kept"
    );
    Ok(())
}

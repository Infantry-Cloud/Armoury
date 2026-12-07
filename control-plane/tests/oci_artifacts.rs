//! Story 2.8 OCI artifact tests (`test-db` step, served binary, the registry stub): artifacts beyond
//! images are recorded with their media type, a model is SBOM'd by the pinned Syft and scanned, and
//! a type Syft cannot catalogue is an `unsupported` gap without a retry.

mod blackbox;

use blackbox::{
    Server, TestResult, assert_log_holds_none,
    connections::{CONNECTIONS, basic, body},
    database::Store,
    registry_image::{HELM_CONFIG, Image, MODEL, MODEL_CONFIG, SIGNATURE_LAYER},
    registry_stub::{Auth, RegistryStub},
    sbom::{FakeSyft, open_sbom_jobs, sbom_becomes, syft_binary},
    scan::{FakeGrype, scan_becomes},
    secret,
};
use serde_json::Value;
use sqlx::{PgConnection, PgPool, query, query_as, query_scalar};

const IMAGE_CONFIG: &str = "application/vnd.oci.image.config.v1+json";
const SPDX: &str = "application/spdx+json";

/// The artifact of `digest`: its ID, type and media type.
async fn artifact(
    sql: &mut PgConnection,
    digest: &str,
) -> TestResult<(String, String, Option<String>)> {
    Ok(query_as(
        "SELECT id::text, artifact_type, media_type FROM inventory.artifacts WHERE digest = $1",
    )
    .bind(digest)
    .fetch_one(sql)
    .await?)
}

/// How often enumeration or a job read the manifest of `digest` (`GET`, not the tag `HEAD`).
fn manifest_reads(registry: &RegistryStub, digest: &str) -> usize {
    let read = format!("/manifests/{digest}");
    registry
        .requests()
        .iter()
        .filter(|line| line.starts_with("GET ") && line.ends_with(&read))
        .count()
}

/// Saves the connection again, so it enumerates once more, and waits for that run.
async fn enumerate_again(server: &Server, admin: &str, id: &str, saved: &Value) -> TestResult {
    let response = server.json_call(admin, "PUT", &format!("{CONNECTIONS}/{id}"), saved)?;
    assert_eq!(response.status, 200, "{}", response.body);
    server.wait_for_status(admin, id, "ok")?;
    Ok(())
}

/// Waits until no SBOM job is open, so the next run could enqueue again (jobs are unique while open).
async fn sbom_jobs_finalised(sql: &mut PgConnection) -> TestResult {
    for _ in 0..120 {
        if open_sbom_jobs(sql).await?.is_empty() {
            return Ok(());
        }
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    }
    Err(format!("SBOM jobs still open: {:?}", open_sbom_jobs(sql).await?).into())
}

/// The cosign tag of the artifact that `subject` signs or refers to.
fn cosign_tag(subject: &Image, suffix: &str) -> String {
    format!("{}{suffix}", subject.digest.replacen(':', "-", 1))
}

#[sqlx::test(migrations = false)]
async fn non_image_artifacts_are_recorded_with_their_media_type(superuser: PgPool) -> TestResult {
    // No Syft: the image's SBOM fails and retries, which this test does not look at.
    let store = Store::create(&superuser, "ociartifacts").await?;
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let password = secret();
    let registry = RegistryStub::start(Auth::Bearer, "reader", &password)?;
    let image = Image::alpine("oci");
    let signature = Image::signature(&image);
    let referrers = Image::referrers(SPDX, &[&signature]);
    let chart = Image::helm_chart("demo");
    registry.image("team/app", "1", &image);
    registry.image("team/app", &cosign_tag(&image, ".sig"), &signature);
    registry.image("team/app", &cosign_tag(&image, ""), &referrers);
    registry.image("charts/demo", "1.0.0", &chart);
    let saved = body(
        &registry.url(),
        "basic",
        "catalog",
        &[],
        basic("reader", &password),
    );
    let id = server.create_connection(&admin, &saved)?;
    server.wait_for_status(&admin, &id, "ok")?;

    // AC 1: through the one connection, each is recorded as what its manifest says it is.
    let mut sql = store.sql().await?;
    let expected = [
        (&image, "image", IMAGE_CONFIG),
        (&signature, "oci_artifact", SIGNATURE_LAYER),
        (&referrers, "oci_artifact", SPDX),
        (&chart, "oci_artifact", HELM_CONFIG),
    ];
    for (each, artifact_type, media_type) in expected {
        let (id, found_type, found_media) = artifact(&mut sql, &each.digest).await?;
        assert_eq!(
            (found_type.as_str(), found_media.as_deref()),
            (artifact_type, Some(media_type)),
            "{}",
            each.digest
        );
        let payload: Value = query_scalar(
            "SELECT payload FROM evidence.ledger WHERE entry_type = 'artifact.discovered' \
             AND subject = 'artifact:' || $1",
        )
        .bind(&id)
        .fetch_one(&mut sql)
        .await?;
        assert_eq!(payload["artifact_type"], artifact_type);
        assert_eq!(payload["media_type"], media_type);
    }
    for each in [&signature, &referrers, &chart] {
        assert_eq!(manifest_reads(&registry, &each.digest), 1, "one GET each");
    }

    // A chart recorded before 2.8 (an image without a media type, its SBOM failed) is read once
    // more and reclassified in place; the known digests are not read again.
    let (chart_id, ..) = artifact(&mut sql, &chart.digest).await?;
    assert!(sbom_becomes(&mut sql, &chart_id, "unsupported").await?);
    // Its job is finalised first, so the next run may enqueue another (unique while open).
    let mut waited = 0;
    while open_sbom_jobs(&mut sql).await?.contains(&chart_id) {
        assert!(waited < 120, "the chart's SBOM job did not finalise");
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        waited += 1;
    }
    query(
        "UPDATE inventory.artifacts SET artifact_type = 'image', media_type = NULL \
         WHERE id = $1::uuid",
    )
    .bind(&chart_id)
    .execute(&mut sql)
    .await?;
    query(
        "UPDATE inventory.sboms SET status = 'sbom_failed', failure_reason = 'Syft exited with \
         status 1', failed_at = now() WHERE artifact_id = $1::uuid",
    )
    .bind(&chart_id)
    .execute(&mut sql)
    .await?;
    enumerate_again(&server, &admin, &id, &saved).await?;
    let (_, chart_type, chart_media) = artifact(&mut sql, &chart.digest).await?;
    assert_eq!(
        (chart_type.as_str(), chart_media.as_deref()),
        ("oci_artifact", Some(HELM_CONFIG))
    );
    assert_eq!(manifest_reads(&registry, &chart.digest), 2);
    for each in [&signature, &referrers] {
        assert_eq!(manifest_reads(&registry, &each.digest), 1, "known: no GET");
    }
    assert!(
        sbom_becomes(&mut sql, &chart_id, "unsupported").await?,
        "{}",
        server.log()
    );
    let discovered: i64 = query_scalar(
        "SELECT count(*) FROM evidence.ledger WHERE entry_type = 'artifact.discovered'",
    )
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(discovered, 4, "a reclassification is no new discovery");
    assert_log_holds_none(&server, &[&password], "OCI artifact enumeration");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_model_is_pulled_sbomd_and_scanned(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "ocimodel").await?;
    let grype = FakeGrype::new()?;
    store.settings.serve_env.extend([
        (
            "ARMOURY_TEST_SYFT",
            Some(syft_binary()?.display().to_string()),
        ),
        (
            "ARMOURY_TEST_GRYPE",
            Some(grype.program().display().to_string()),
        ),
    ]);
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let password = secret();
    let registry = RegistryStub::start(Auth::Bearer, "reader", &password)?;
    let model = Image::model();
    registry.image("ai/tiny", "latest", &model);
    let saved = body(
        &registry.url(),
        "basic",
        "catalog",
        &[],
        basic("reader", &password),
    );
    let id = server.create_connection(&admin, &saved)?;
    server.wait_for_status(&admin, &id, "ok")?;

    // AC 2: Syft pulls it with the connection's credentials (`--from oci-model`), then Grype scans.
    let mut sql = store.sql().await?;
    let (artifact_id, artifact_type, media_type) = artifact(&mut sql, &model.digest).await?;
    assert_eq!(
        (artifact_type.as_str(), media_type.as_deref()),
        ("oci_artifact", Some(MODEL_CONFIG))
    );
    assert!(
        sbom_becomes(&mut sql, &artifact_id, "done").await?,
        "no SBOM:\n{}",
        server.log()
    );
    let packages: Vec<(String, String, String)> = query_as(
        "SELECT name, version, package_type FROM inventory.sbom_packages \
         WHERE artifact_id = $1::uuid",
    )
    .bind(&artifact_id)
    .fetch_all(&mut sql)
    .await?;
    let (name, version) = MODEL;
    assert_eq!(
        packages,
        [(name.to_owned(), version.to_owned(), "model".to_owned())]
    );
    let weights = model.blobs.keys().map(|digest| format!("/blobs/{digest}"));
    let requests = registry.requests();
    for blob in weights {
        assert!(
            requests.iter().any(|line| line.contains(&blob)),
            "Syft pulled {blob}: {requests:?}"
        );
    }
    assert!(
        scan_becomes(&mut sql, &artifact_id, "done").await?,
        "{}",
        server.log()
    );
    assert_log_holds_none(&server, &[&password], "model SBOM");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn an_uncatalogued_type_is_unsupported_not_skipped(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "ociunsupported").await?;
    let syft = FakeSyft::new(r#"echo "$*" >> "${0%/*}/calls"; exit 1"#)?;
    store
        .settings
        .serve_env
        .push(("ARMOURY_TEST_SYFT", Some(syft.path.display().to_string())));
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let registry = RegistryStub::anonymous()?;
    let signature = Image::signature(&Image::alpine("unsigned"));
    let chart = Image::helm_chart("gap");
    registry.image("team/app", "sig", &signature);
    registry.image("charts/gap", "1.0.0", &chart);
    let saved = body(&registry.url(), "anonymous", "catalog", &[], Value::Null);
    let id = server.create_connection(&admin, &saved)?;
    server.wait_for_status(&admin, &id, "ok")?;

    // AC 3: each is a visible gap with its media type, not skipped and not clean.
    let mut sql = store.sql().await?;
    for (each, media_type) in [(&signature, SIGNATURE_LAYER), (&chart, HELM_CONFIG)] {
        let (artifact_id, ..) = artifact(&mut sql, &each.digest).await?;
        assert!(
            sbom_becomes(&mut sql, &artifact_id, "unsupported").await?,
            "{}",
            server.log()
        );
        let (reason, scans): (Option<String>, i64) = query_as(
            "SELECT s.failure_reason, (SELECT count(*) FROM scan.scans c \
             WHERE c.artifact_id = s.artifact_id) FROM inventory.sboms s \
             WHERE s.artifact_id = $1::uuid",
        )
        .bind(&artifact_id)
        .fetch_one(&mut sql)
        .await?;
        let reason = reason.unwrap_or_default();
        assert!(reason.contains(media_type), "{reason}");
        assert_eq!(scans, 0, "never shown as scanned");
    }
    let calls = syft.path.with_file_name("calls");
    assert!(!calls.exists(), "Syft never ran");
    let requests = registry.requests();
    assert!(
        !requests.iter().any(|line| line.contains("/blobs/")),
        "no blob pull: {requests:?}"
    );

    // A second run, after their jobs are finalised, enqueues no job for them: no retry.
    sbom_jobs_finalised(&mut sql).await?;
    enumerate_again(&server, &admin, &id, &saved).await?;
    assert_eq!(open_sbom_jobs(&mut sql).await?, Vec::<String>::new());
    let jobs: i64 =
        query_scalar("SELECT count(*) FROM river.river_job WHERE kind = 'inventory.sbom'")
            .fetch_one(&mut sql)
            .await?;
    assert_eq!(jobs, 2, "one job each, in the first run only");
    Ok(())
}

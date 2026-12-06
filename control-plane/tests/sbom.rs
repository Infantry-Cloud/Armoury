//! Story 2.3 SBOM tests (`test-db` step, served binary, a stub registry with a real image, the
//! pinned Syft and the S3 stub): an image gets its SBOM, packages and ledger entry, and enumeration
//! enqueues one SBOM job per image without a `done` SBOM. Failures are in `sbom_failures.rs`.

mod blackbox;

use blackbox::{
    TestResult, assert_log_holds_none,
    connections::{CONNECTIONS, basic, body},
    database::Store,
    registry_image::{Image, PACKAGE, sha256},
    registry_stub::{Auth, RegistryStub, digest},
    sbom::{only_artifact, open_sbom_jobs, pinned_syft, sbom_becomes, sbom_job_waits, syft_binary},
    secret,
};
use serde_json::{Value, json};
use sqlx::{PgPool, query, query_as, query_scalar};

#[sqlx::test(migrations = false)]
async fn an_image_gets_an_sbom_from_the_pinned_syft(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "sbom").await?;
    let syft = syft_binary()?.display().to_string();
    store
        .settings
        .serve_env
        .push(("ARMOURY_TEST_SYFT", Some(syft)));
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let password = secret();
    let registry = RegistryStub::start(Auth::Bearer, "reader", &password)?;
    let image = Image::alpine("sbom");
    registry.image("team/app", "1", &image);

    let saved = body(
        &registry.url(),
        "basic",
        "catalog",
        &[],
        basic("reader", &password),
    );
    let id = server.create_connection(&admin, &saved)?;
    server.wait_for_status(&admin, &id, "ok")?;
    let mut sql = store.sql().await?;
    let artifact = only_artifact(&mut sql).await?;
    assert!(
        sbom_becomes(&mut sql, &artifact, "done").await?,
        "no SBOM:\n{}",
        server.log()
    );

    // The SBOM is Syft's own output, stored under its digest, with the Syft version it names.
    let pinned = pinned_syft()?;
    let (key, sbom_digest, version, count): (String, String, String, i32) = query_as(
        "SELECT object_key, sbom_digest, syft_version, package_count FROM inventory.sboms \
         WHERE artifact_id = $1::uuid",
    )
    .bind(&artifact)
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(version, pinned, "the pinned Syft made it");
    assert_eq!(count, 1);
    let objects = store.object_store.objects();
    let (stored_key, bytes) = objects
        .iter()
        .find(|(stored, _)| *stored == key)
        .ok_or_else(|| format!("no object {key}: {:?}", store.object_store.object_calls()))?;
    assert_eq!(
        *stored_key,
        sha256(bytes).replacen(':', "/", 1),
        "keyed by its digest"
    );
    assert_eq!(sbom_digest, sha256(bytes));
    let document: Value = serde_json::from_slice(bytes)?;
    assert_eq!(document["descriptor"]["version"], pinned.as_str());
    let source = document["source"]["metadata"]["manifestDigest"].as_str();
    assert_eq!(
        source,
        Some(image.digest.as_str()),
        "the SBOM is of this image"
    );

    // Syft pulled the layer from the connection's registry, with its credentials.
    let layer = image.blobs.keys().map(|digest| format!("/blobs/{digest}"));
    let requests = registry.requests();
    for blob in layer {
        assert!(
            requests.iter().any(|line| line.contains(&blob)),
            "{requests:?}"
        );
    }

    // AC 2: the packages are indexed, and the ledger records digest, SBOM hash and Syft version.
    let packages: Vec<(String, String, String, Option<String>)> = query_as(
        "SELECT name, version, package_type, purl FROM inventory.sbom_packages \
         WHERE artifact_id = $1::uuid",
    )
    .bind(&artifact)
    .fetch_all(&mut sql)
    .await?;
    let (name, package_version) = PACKAGE;
    assert_eq!(packages.len(), 1, "{packages:?}");
    let (found, found_version, package_type, purl) = &packages[0];
    assert_eq!(
        (
            found.as_str(),
            found_version.as_str(),
            package_type.as_str()
        ),
        (name, package_version, "apk")
    );
    let purl = purl.as_deref().unwrap_or_default();
    assert!(
        purl.starts_with(&format!("pkg:apk/alpine/{name}@{package_version}")),
        "{purl}"
    );
    let entries: Vec<(String, Value, Option<String>, Value, String)> = query_as(
        "SELECT subject, payload, payload_digest, tool_versions, actor FROM evidence.ledger \
         WHERE entry_type = 'sbom.generated'",
    )
    .fetch_all(&mut sql)
    .await?;
    assert_eq!(entries.len(), 1, "{entries:?}");
    let (subject, payload, payload_digest, tools, actor) = &entries[0];
    assert_eq!(subject, &format!("artifact:{artifact}"));
    assert_eq!(payload_digest.as_deref(), Some(sbom_digest.as_str()));
    assert_eq!(tools, &json!({ "syft": pinned }));
    assert_eq!(actor, "system:inventory");
    assert_eq!(
        payload,
        &json!({ "artifact_id": artifact, "digest": image.digest, "object_key": key, "package_count": 1,
            "caveats": [] })
    );
    assert_log_holds_none(&server, &[&password], "SBOM generation");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn enumeration_enqueues_one_sbom_job_per_image_without_one(superuser: PgPool) -> TestResult {
    // No Syft (`ARMOURY_TEST_SYFT` unset, no PATH): every SBOM job fails and waits for its retry.
    let store = Store::create(&superuser, "sbomjobs").await?;
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let registry = RegistryStub::anonymous()?;
    registry.repository("team/app", &[("1", digest('a')), ("2", digest('b'))]);
    let saved = body(&registry.url(), "anonymous", "catalog", &[], Value::Null);
    let id = server.create_connection(&admin, &saved)?;
    server.wait_for_status(&admin, &id, "ok")?;

    let mut sql = store.sql().await?;
    let ids: Vec<(String, String)> =
        query_as("SELECT digest, id::text FROM inventory.artifacts ORDER BY digest")
            .fetch_all(&mut sql)
            .await?;
    let [(_, done), (_, without)] = ids.as_slice() else {
        return Err(format!("two artifacts expected: {ids:?}").into());
    };
    let mut both = vec![done.clone(), without.clone()];
    both.sort();
    assert_eq!(
        open_sbom_jobs(&mut sql).await?,
        both,
        "one job per new image"
    );
    let queues: Vec<(String, i16)> =
        query_as("SELECT queue, max_attempts FROM river.river_job WHERE kind = 'inventory.sbom'")
            .fetch_all(&mut sql)
            .await?;
    assert_eq!(queues, vec![("sbom".to_owned(), i16::MAX); 2]);
    for artifact in &both {
        let wait = sbom_job_waits(&mut sql, artifact, 1).await?;
        assert!(
            wait.is_some(),
            "without Syft the job fails and waits:\n{}",
            server.log()
        );
    }

    // The first image's SBOM is done; the second's row and job are gone, as for an artifact from
    // before this story.
    query("UPDATE river.river_job SET state = 'cancelled', finalized_at = now() WHERE kind = 'inventory.sbom'")
        .execute(&mut sql)
        .await?;
    query("DELETE FROM inventory.sboms WHERE artifact_id = $1::uuid")
        .bind(without)
        .execute(&mut sql)
        .await?;
    let sum = format!("sha256:{}", "c".repeat(64));
    let updated = query(
        "UPDATE inventory.sboms SET status = 'done', object_key = $2, sbom_digest = $3, \
         syft_version = '1.57.2', package_count = 0, generated_at = now(), failure_reason = NULL, \
         failed_at = NULL WHERE artifact_id = $1::uuid",
    )
    .bind(done)
    .bind(sum.replacen(':', "/", 1))
    .bind(&sum)
    .execute(&mut sql)
    .await?;
    assert_eq!(
        updated.rows_affected(),
        1,
        "the failed SBOM row is done now"
    );

    // Two re-enumerations: one job for the image without an SBOM, none for the done one.
    for _ in 0..2 {
        let response = server.json_call(&admin, "PUT", &format!("{CONNECTIONS}/{id}"), &saved)?;
        assert_eq!(response.status, 200, "{}", response.body);
        server.wait_for_status(&admin, &id, "ok")?;
        assert_eq!(
            open_sbom_jobs(&mut sql).await?,
            std::slice::from_ref(without)
        );
    }
    let total: i64 =
        query_scalar("SELECT count(*) FROM river.river_job WHERE kind = 'inventory.sbom'")
            .fetch_one(&mut sql)
            .await?;
    assert_eq!(
        total, 3,
        "two cancelled, one enqueued once (unique while not finalised)"
    );
    Ok(())
}

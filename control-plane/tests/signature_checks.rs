//! Story 4.10 (AC 3; FR32) signature checks (`test-db` step, served binary, the registry stub, the
//! real cosign): the discovery of an artifact and each policy change check its signature and append
//! the result to the ledger; a policy change makes no SBOM and no scan.

use crate::blackbox::{
    TestResult, assert_log_holds_none,
    posture::{artifact as stored_artifact, connection, timestamp},
    registry_image::Image,
    registry_stub::{Auth, TOKEN},
    sbom::sbom_becomes,
    signatures::{
        Recorded, artifact_of, assert_checked, checks, checks_of,
        fleet::Fleet,
        jobs::jobs_finalised,
        key_signer, pinned_cosign, policy_changes,
        signer::{Form, Signer, signature_tags},
    },
    software,
};
use jiff::Timestamp;
use serde_json::Value;
use sqlx::{PgConnection, PgPool, query, query_scalar};

async fn count(sql: &mut PgConnection, statement: &'static str) -> TestResult<i64> {
    Ok(query_scalar(statement).fetch_one(sql).await?)
}

/// What an SBOM or a scan leaves behind: its jobs and its ledger entries.
async fn sbom_and_scan_work(sql: &mut PgConnection) -> TestResult<[i64; 3]> {
    Ok([
        count(sql, "SELECT count(*) FROM river.river_job WHERE kind = 'inventory.sbom'").await?,
        count(sql, "SELECT count(*) FROM river.river_job WHERE kind = 'scan.artifact'").await?,
        count(sql, "SELECT count(*) FROM evidence.ledger WHERE entry_type IN ('sbom.generated', 'scan.completed', 'artifact.discovered')").await?,
    ])
}

#[sqlx::test(migrations = false)]
async fn discovery_checks_with_cosign_and_ledgers_the_result(superuser: PgPool) -> TestResult {
    let started = Timestamp::now();
    let fleet = Fleet::start(&superuser, "sigdiscovery", Auth::Bearer, Vec::new()).await?;
    let signer = Signer::generate("discovery")?;
    let policy = fleet
        .server
        .set_policy(&fleet.admin, &[key_signer(&signer.public_pem()?)])?;
    assert_eq!(policy["version"], 1, "{policy}");
    let (bundled, legacy) = (Image::alpine("bundled"), Image::alpine("legacy"));
    let (unsigned, chart) = (Image::alpine("unsigned"), Image::helm_chart("unsigned"));
    fleet.registry.image("team/app", "1", &bundled);
    fleet.registry.image("team/app", "2", &legacy);
    fleet.registry.image("team/app", "3", &unsigned);
    fleet.registry.image("charts/demo", "1.0.0", &chart);
    // Signed before the discovery, in each form that cosign writes to a registry (O9).
    let credentials = fleet.credentials();
    signer.sign(
        &fleet.registry,
        credentials,
        "team/app",
        &bundled.digest,
        Form::Bundle,
    )?;
    signer.sign(
        &fleet.registry,
        credentials,
        "team/app",
        &legacy.digest,
        Form::Legacy,
    )?;
    fleet.connect()?;
    let mut sql = fleet.store.sql().await?;
    let fingerprint = signer.fingerprint()?;

    // AC 3: each signed digest is verified with the registry's own signatures, and the result with
    // its signer, policy version, cosign version and check time is in the detail and the ledger.
    for image in [&bundled, &legacy] {
        let artifact = artifact_of(&mut sql, &image.digest).await?;
        let seen = fleet
            .server
            .signature_becomes(&fleet.auditor, &artifact, "verified")?;
        assert_checked(&seen, "verified", Some(&fingerprint), 1, started)?;
        assert!(seen["reason"].is_null(), "{seen}");
        let entries = checks_of(&mut sql, &artifact).await?;
        let [entry] = entries.as_slice() else {
            return Err(format!("one check of {artifact}: {entries:?}").into());
        };
        assert_eq!(entry.payload["state"], "verified", "{entry:?}");
        assert_eq!(entry.payload["signer"], fingerprint.as_str(), "{entry:?}");
        assert_eq!(entry.payload["policy_version"], 1, "{entry:?}");
        // The entry holds the check time and the reason that the detail shows, not the append time.
        let at = timestamp(&entry.payload["checked_at"])?;
        assert_eq!(at, timestamp(&seen["checked_at"])?, "{entry:?}");
        assert_eq!(entry.payload.get("reason"), Some(&Value::Null), "{entry:?}");
        let cosign = entry.tool_versions["cosign"]
            .as_str()
            .ok_or("no cosign tool version")?;
        assert_eq!(
            cosign.trim_start_matches('v'),
            pinned_cosign()?,
            "{entry:?}"
        );
    }

    // An image and an OCI artifact without a signature say so; they are checked, not skipped.
    for image in [&unsigned, &chart] {
        let artifact = artifact_of(&mut sql, &image.digest).await?;
        let seen = fleet
            .server
            .signature_becomes(&fleet.auditor, &artifact, "not_signed")?;
        assert_checked(&seen, "not_signed", None, 1, started)?;
        let entries = checks_of(&mut sql, &artifact).await?;
        assert_eq!(entries.len(), 1, "{entries:?}");
        assert_eq!(entries[0].payload["state"], "not_signed", "{entries:?}");
    }

    // O10: the signature manifests themselves are artifacts that are not checked.
    let mut signatures = signature_tags(&fleet.registry, "team/app", &bundled.digest);
    signatures.extend(signature_tags(&fleet.registry, "team/app", &legacy.digest));
    assert_eq!(
        signatures.len(),
        2,
        "a referrers index and a .sig tag: {signatures:?}"
    );
    for (tag, digest) in signatures {
        let artifact = artifact_of(&mut sql, &digest).await?;
        jobs_finalised(&mut sql, &artifact).await?;
        let seen = fleet.server.signature(&fleet.auditor, &artifact)?;
        assert_eq!(seen["state"], "not_checked", "{tag}: {seen}");
        assert_eq!(checks_of(&mut sql, &artifact).await?.len(), 0, "{tag}");
    }
    assert_eq!(
        checks(&mut sql).await?.len(),
        4,
        "one entry for each checked artifact"
    );
    assert_log_holds_none(&fleet.server, &[&fleet.password, TOKEN], "signature checks");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_policy_change_rechecks_without_an_sbom_job(superuser: PgPool) -> TestResult {
    let started = Timestamp::now();
    let fleet = Fleet::start(&superuser, "sigrecheck", Auth::Anonymous, Vec::new()).await?;
    let (signer, other) = (
        Signer::generate("recheck")?,
        Signer::generate("recheck-other")?,
    );
    let (signed, unsigned) = (Image::alpine("signed"), Image::alpine("unsigned"));
    fleet.registry.image("team/app", "1", &signed);
    fleet.registry.image("team/app", "2", &unsigned);
    signer.sign(
        &fleet.registry,
        None,
        "team/app",
        &signed.digest,
        Form::Bundle,
    )?;
    let connection_id = fleet.connect()?;
    let mut sql = fleet.store.sql().await?;
    let signed = artifact_of(&mut sql, &signed.digest).await?;
    let unsigned = artifact_of(&mut sql, &unsigned.digest).await?;
    // A package-feed version, which is out of scope (O10): written by SQL, as no feed serves it.
    connection(
        &mut sql,
        "00000000-0000-7000-8000-0000000000fe",
        "https://feed.example",
        "status = 'ok', last_success_at = now()",
    )
    .await?;
    stored_artifact(
        &mut sql,
        7,
        "00000000-0000-7000-8000-0000000000fe",
        None,
        false,
    )
    .await?;
    query("UPDATE inventory.artifacts SET artifact_type = 'package', ecosystem = 'npm', version = '2.0.0' WHERE id = $1::uuid")
        .bind(software::id(7))
        .execute(&mut sql)
        .await?;
    for artifact in [&signed, &unsigned] {
        assert!(
            sbom_becomes(&mut sql, artifact, "done").await?,
            "{}",
            fleet.server.log()
        );
        jobs_finalised(&mut sql, artifact).await?;
    }

    // PROC2: with no trusted signer nothing is checked, and the detail says so.
    for artifact in [&signed, &unsigned] {
        let seen = fleet.server.signature(&fleet.auditor, artifact)?;
        assert_eq!(seen["state"], "no_policy", "{seen}");
    }
    assert_eq!(checks(&mut sql).await?.len(), 0);
    let before = sbom_and_scan_work(&mut sql).await?;

    // AC 3: each policy version checks every artifact in scope again.
    let key = key_signer(&signer.public_pem()?);
    fleet
        .server
        .set_policy(&fleet.admin, std::slice::from_ref(&key))?;
    let fingerprint = signer.fingerprint()?;
    let seen = fleet
        .server
        .checked_under(&fleet.auditor, &signed, "verified", 1)?;
    assert_checked(&seen, "verified", Some(&fingerprint), 1, started)?;
    let first_check = timestamp(&seen["checked_at"])?;
    fleet
        .server
        .checked_under(&fleet.auditor, &unsigned, "not_signed", 1)?;
    let changed = Timestamp::now();
    fleet
        .server
        .set_policy(&fleet.admin, &[key, key_signer(&other.public_pem()?)])?;
    let seen = fleet
        .server
        .checked_under(&fleet.auditor, &signed, "verified", 2)?;
    assert_checked(&seen, "verified", Some(&fingerprint), 2, changed)?;
    // The re-check has its own time: both times are the database's, so they compare exactly.
    assert!(timestamp(&seen["checked_at"])? > first_check, "{seen}");
    fleet
        .server
        .checked_under(&fleet.auditor, &unsigned, "not_signed", 2)?;
    let versions = |entries: Vec<Recorded>| -> Vec<Value> {
        entries
            .into_iter()
            .map(|entry| entry.payload["policy_version"].clone())
            .collect()
    };
    assert_eq!(versions(checks_of(&mut sql, &signed).await?), [1, 2]);
    assert_eq!(versions(checks_of(&mut sql, &unsigned).await?), [1, 2]);
    assert_eq!(policy_changes(&mut sql).await?.len(), 2);

    // The package is not checked, and never reads "No".
    let package = software::id(7);
    let seen = fleet.server.signature(&fleet.auditor, &package)?;
    assert_eq!(seen["state"], "not_checked", "{seen}");
    assert_eq!(checks_of(&mut sql, &package).await?.len(), 0);

    // No SBOM and no scan from a policy change: the same jobs and entries as before it.
    for artifact in [&signed, &unsigned] {
        jobs_finalised(&mut sql, artifact).await?;
    }
    assert_eq!(sbom_and_scan_work(&mut sql).await?, before);
    // A new enumeration of known digests checks nothing again.
    fleet.enumerate_again(&connection_id)?;
    for artifact in [&signed, &unsigned] {
        jobs_finalised(&mut sql, artifact).await?;
    }
    assert_eq!(checks(&mut sql).await?.len(), 4);

    // A digest that left the registry is not checked by a policy change; discovery checks it when
    // it returns, under the policy of that time (it never stays "Not checked yet").
    fleet.registry.untag("team/app", "2");
    fleet.enumerate_again(&connection_id)?;
    fleet
        .server
        .set_policy(&fleet.admin, &[key_signer(&signer.public_pem()?)])?;
    fleet
        .server
        .checked_under(&fleet.auditor, &signed, "verified", 3)?;
    jobs_finalised(&mut sql, &unsigned).await?;
    assert_eq!(versions(checks_of(&mut sql, &unsigned).await?), [1, 2]);
    let returned = Image::alpine("unsigned");
    assert_eq!(artifact_of(&mut sql, &returned.digest).await?, unsigned);
    fleet.registry.image("team/app", "2", &returned);
    fleet.enumerate_again(&connection_id)?;
    fleet
        .server
        .checked_under(&fleet.auditor, &unsigned, "not_signed", 3)?;
    assert_eq!(versions(checks_of(&mut sql, &unsigned).await?), [1, 2, 3]);
    Ok(())
}

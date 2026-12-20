//! Story 4.10 (AC 6; FR32) signatures that must not verify (`test-db` step, served binary, the
//! registry stub, the real cosign): a signature of another digest, a signature by a key that the
//! policy no longer holds, and a keyless signature whose identity the policy does not name. Each
//! test also shows the same signature as `verified` under the policy that trusts it.

use crate::blackbox::{
    TestResult,
    findings::get,
    registry_image::Image,
    registry_stub::Auth,
    scan::scan_becomes,
    signatures::{
        artifact_of, checks_of,
        fleet::Fleet,
        key_signer,
        keyless::{self, Podinfo},
        keyless_signer,
        signer::{Form, Signer, copy_signatures},
    },
};
use serde_json::Value;
use sqlx::PgPool;

/// The states of an artifact's ledgered checks, oldest first.
async fn states(sql: &mut sqlx::PgConnection, artifact: &str) -> TestResult<Vec<Value>> {
    let entries = checks_of(sql, artifact).await?;
    Ok(entries
        .into_iter()
        .map(|entry| entry.payload["state"].clone())
        .collect())
}

/// What the issue lists count: the fleet's finding page, and the artifact's own issues and state.
fn issues(fleet: &Fleet, artifact: &str) -> TestResult<[Value; 3]> {
    let fleet_wide = get(&fleet.server, "/api/v1/findings", &fleet.auditor)?;
    let detail = get(
        &fleet.server,
        &format!("/api/v1/artifacts/{artifact}"),
        &fleet.auditor,
    )?;
    Ok([
        fleet_wide["page"].clone(),
        detail["issues"].clone(),
        detail["state"].clone(),
    ])
}

#[sqlx::test(migrations = false)]
async fn a_tampered_image_is_not_verified(superuser: PgPool) -> TestResult {
    let fleet = Fleet::start(&superuser, "sigtampered", Auth::Anonymous, Vec::new()).await?;
    let signer = Signer::generate("tampered")?;
    fleet
        .server
        .set_policy(&fleet.admin, &[key_signer(&signer.public_pem()?)])?;
    let mut sql = fleet.store.sql().await?;
    // The registry serves the signature of one digest as the signature of another, in each form.
    let mut pairs = Vec::new();
    for (form, name) in [(Form::Bundle, "bundle"), (Form::Legacy, "legacy")] {
        let signed = Image::alpine(&format!("signed-{name}"));
        let swapped = Image::alpine(&format!("swapped-{name}"));
        fleet
            .registry
            .image("team/app", &format!("{name}-signed"), &signed);
        fleet
            .registry
            .image("team/app", &format!("{name}-swapped"), &swapped);
        signer.sign(&fleet.registry, None, "team/app", &signed.digest, form)?;
        copy_signatures(&fleet.registry, "team/app", &signed.digest, &swapped.digest)?;
        pairs.push((form, signed, swapped));
    }
    fleet.connect()?;
    let fingerprint = signer.fingerprint()?;
    for (form, signed, swapped) in &pairs {
        // The control: the trusted key verifies the digest that it signed.
        let signed = artifact_of(&mut sql, &signed.digest).await?;
        let seen = fleet
            .server
            .checked_under(&fleet.auditor, &signed, "verified", 1)?;
        assert_eq!(seen["signer"], fingerprint.as_str(), "{form:?}: {seen}");
        // AC 6: the same signature on another digest is a signature, but no trusted signer's.
        let swapped = artifact_of(&mut sql, &swapped.digest).await?;
        let seen = fleet
            .server
            .checked_under(&fleet.auditor, &swapped, "untrusted", 1)?;
        assert!(seen["signer"].is_null(), "{form:?}: {seen}");
        assert_eq!(states(&mut sql, &swapped).await?, ["untrusted"], "{form:?}");
    }
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_removed_key_is_not_verified(superuser: PgPool) -> TestResult {
    let fleet = Fleet::start(&superuser, "sigremoved", Auth::Anonymous, Vec::new()).await?;
    let (removed, kept) = (Signer::generate("removed")?, Signer::generate("kept")?);
    let image = Image::alpine("removed");
    fleet.registry.image("team/app", "1", &image);
    removed.sign(
        &fleet.registry,
        None,
        "team/app",
        &image.digest,
        Form::Bundle,
    )?;
    let both = [
        key_signer(&removed.public_pem()?),
        key_signer(&kept.public_pem()?),
    ];
    fleet.server.set_policy(&fleet.admin, &both)?;
    fleet.connect()?;
    let mut sql = fleet.store.sql().await?;
    let artifact = artifact_of(&mut sql, &image.digest).await?;
    let seen = fleet
        .server
        .checked_under(&fleet.auditor, &artifact, "verified", 1)?;
    assert_eq!(seen["signer"], removed.fingerprint()?.as_str(), "{seen}");
    assert!(
        scan_becomes(&mut sql, &artifact, "done").await?,
        "{}",
        fleet.server.log()
    );
    let issues_before = issues(&fleet, &artifact)?;

    // AC 6: the policy drops the key; the signature is still there, but nobody trusted made it.
    fleet.server.set_policy(&fleet.admin, &both[1..])?;
    let seen = fleet
        .server
        .checked_under(&fleet.auditor, &artifact, "untrusted", 2)?;
    assert!(seen["signer"].is_null(), "{seen}");
    assert_eq!(
        states(&mut sql, &artifact).await?,
        ["verified", "untrusted"]
    );
    // A signature result is shown only: it is no issue and changes no count (O13).
    assert_eq!(issues(&fleet, &artifact)?, issues_before);

    // With no signer at all nothing is checked: the result is not kept as if it were current.
    fleet.server.set_policy(&fleet.admin, &[])?;
    let seen = fleet
        .server
        .signature_becomes(&fleet.auditor, &artifact, "no_policy")?;
    assert!(seen["signer"].is_null(), "{seen}");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_keyless_identity_that_does_not_match_is_not_verified(superuser: PgPool) -> TestResult {
    let fleet = Fleet::start(&superuser, "sigkeyless", Auth::Bearer, Vec::new()).await?;
    let podinfo = Podinfo::load()?;
    podinfo.serve(&fleet.registry);
    let other_tag = keyless::SUBJECT.replace("7.0.0", "6.9.9");
    fleet
        .server
        .set_policy(&fleet.admin, &[keyless_signer(keyless::ISSUER, &other_tag)])?;
    fleet.connect()?;
    let mut sql = fleet.store.sql().await?;
    let artifact = artifact_of(&mut sql, &podinfo.image.digest).await?;

    // AC 6: a real keyless signature, but the certificate names another subject.
    let seen = fleet
        .server
        .checked_under(&fleet.auditor, &artifact, "untrusted", 1)?;
    assert!(seen["signer"].is_null(), "{seen}");

    // The control: the exact issuer and subject verify, offline, and name the signer.
    let trusted = keyless_signer(keyless::ISSUER, keyless::SUBJECT);
    fleet
        .server
        .set_policy(&fleet.admin, std::slice::from_ref(&trusted))?;
    let seen = fleet
        .server
        .checked_under(&fleet.auditor, &artifact, "verified", 2)?;
    let signer = format!("{} ({})", keyless::SUBJECT, keyless::ISSUER);
    assert_eq!(seen["signer"], signer.as_str(), "{seen}");

    // Another issuer, a pattern instead of the exact subject, and a key signer: each `untrusted`.
    let key = Signer::generate("keyless-key")?;
    let mismatches = [
        keyless_signer("https://accounts.google.com", keyless::SUBJECT),
        keyless_signer(keyless::ISSUER, ".*"),
        keyless_signer(keyless::ISSUER, &keyless::SUBJECT.replace("7.0.0", ".*")),
        key_signer(&key.public_pem()?),
    ];
    for (version, signer) in (3..).zip(&mismatches) {
        fleet
            .server
            .set_policy(&fleet.admin, std::slice::from_ref(signer))?;
        let seen = fleet
            .server
            .checked_under(&fleet.auditor, &artifact, "untrusted", version)?;
        assert!(seen["signer"].is_null(), "{signer}: {seen}");
    }
    let expected = [
        "untrusted",
        "verified",
        "untrusted",
        "untrusted",
        "untrusted",
        "untrusted",
    ];
    assert_eq!(states(&mut sql, &artifact).await?, expected);
    Ok(())
}

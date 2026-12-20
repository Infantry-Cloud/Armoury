//! Story 4.10 (AC 2) the Helm list over time (`test-db` step, served binary): a Helm list is a
//! read-only policy, and a changed list is a new version that checks again. A list that Helm stops
//! setting is withdrawn by an empty version, so its signers are no longer trusted and admins edit
//! the policy; a list set again makes the panel read-only again. A start also removes the cosign
//! run folders that a killed check left.

use std::time::Duration;

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::blackbox::{
    TestResult, becomes_true,
    bundle::Workspace,
    registry_image::Image,
    registry_stub::Auth,
    signatures::{
        TRUSTED_SIGNERS, artifact_of,
        fleet::Fleet,
        helm_key, helm_signers, key_signer, policy_changes, policy_versions,
        signer::{Form, Signer},
    },
};

#[sqlx::test(migrations = false)]
async fn a_withdrawn_helm_list_trusts_nobody(superuser: PgPool) -> TestResult {
    let signer = Signer::generate("withdrawn")?;
    let work = Workspace::create("sigwithdrawn")?;
    let temp = work.folder("tmp")?;
    let env = vec![
        helm_signers(&[helm_key(&signer.public_pem()?)]),
        ("TMPDIR", Some(temp.display().to_string())),
    ];
    let mut fleet = Fleet::start(&superuser, "sigwithdrawn", Auth::Anonymous, env).await?;
    let image = Image::alpine("withdrawn");
    fleet.registry.image("team/app", "1", &image);
    signer.sign(
        &fleet.registry,
        None,
        "team/app",
        &image.digest,
        Form::Bundle,
    )?;
    fleet.connect()?;
    let mut sql = fleet.store.sql().await?;
    let artifact = artifact_of(&mut sql, &image.digest).await?;
    fleet
        .server
        .checked_under(&fleet.auditor, &artifact, "verified", 1)?;

    // A killed check leaves its run folder with the registry credentials in its Docker config.
    let left = temp.join("armoury-cosign-left");
    std::fs::create_dir_all(&left)?;
    std::fs::write(left.join("config.json"), "{}")?;

    // Helm stops setting the list: version 2 has no signer, in the ledger, and nothing is trusted.
    // The start writes it in the background, so a database outage never holds the start.
    fleet.restart(vec![(TRUSTED_SIGNERS, None)])?;
    let swept = becomes_true(Duration::from_secs(10), || Ok(!left.exists()))?;
    assert!(swept, "the start left a cosign run folder in {temp:?}");
    let policy = fleet.server.policy_becomes(&fleet.auditor, 2)?;
    assert_eq!(
        (&policy["version"], &policy["source"], &policy["signers"]),
        (&json!(2), &json!("settings"), &json!([])),
        "{policy}"
    );
    assert_eq!(policy_changes(&mut sql).await?.len(), 2);
    fleet
        .server
        .signature_becomes(&fleet.auditor, &artifact, "no_policy")?;

    // Admins edit it now, and a start without the list writes nothing.
    let key = key_signer(&signer.public_pem()?);
    let saved = fleet
        .server
        .put_policy(&fleet.admin, 2, std::slice::from_ref(&key))?;
    assert_eq!(saved.status, 200, "{}", saved.body);
    fleet
        .server
        .checked_under(&fleet.auditor, &artifact, "verified", 3)?;
    fleet.restart(Vec::new())?;
    assert_eq!(fleet.server.policy(&fleet.auditor)?["version"], 3);
    assert_eq!(policy_changes(&mut sql).await?.len(), 3);

    // The same signers set in Helm again are a new Helm version, and the panel is read-only.
    fleet.restart(vec![helm_signers(&[helm_key(&signer.public_pem()?)])])?;
    let policy = fleet.server.policy_becomes(&fleet.auditor, 4)?;
    assert_eq!(
        (&policy["version"], &policy["source"]),
        (&json!(4), &json!("helm")),
        "{policy}"
    );
    let refused = fleet.server.put_policy(&fleet.admin, 4, &[])?;
    assert_eq!(refused.status, 409, "{}", refused.body);
    assert_eq!(refused.error()?.0, "policy_from_helm", "{}", refused.body);
    // The start without the list wrote nothing, also after its background sync: four changes, and
    // version 4 is the list that Helm set, not an empty one.
    assert_eq!(policy_changes(&mut sql).await?.len(), 4);
    assert_eq!(
        policy["signers"].as_array().map(Vec::len),
        Some(1),
        "{policy}"
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_helm_policy_is_read_only(superuser: PgPool) -> TestResult {
    let (trusted, other) = (
        Signer::generate("helm-trusted")?,
        Signer::generate("helm-other")?,
    );
    // The Helm list trusts another key than the one that signed the image.
    let env = vec![helm_signers(&[helm_key(&other.public_pem()?)])];
    let mut fleet = Fleet::start(&superuser, "sighelm", Auth::Anonymous, env).await?;
    let image = Image::alpine("helm");
    fleet.registry.image("team/app", "1", &image);
    trusted.sign(
        &fleet.registry,
        None,
        "team/app",
        &image.digest,
        Form::Bundle,
    )?;
    fleet.connect()?;
    let mut sql = fleet.store.sql().await?;
    let artifact = artifact_of(&mut sql, &image.digest).await?;

    // The Helm list is the policy: version 1 at the first start, in the ledger.
    let policy = fleet.server.policy_becomes(&fleet.auditor, 1)?;
    assert_eq!(
        (&policy["version"], &policy["source"]),
        (&json!(1), &json!("helm")),
        "{policy}"
    );
    assert_eq!(
        policy["signers"][0]["fingerprint"],
        other.fingerprint()?.as_str(),
        "{policy}"
    );
    assert_eq!(
        policy["signers"].as_array().map(Vec::len),
        Some(1),
        "{policy}"
    );
    assert_eq!(
        policy_versions(&mut sql).await?,
        [(1, "helm".to_owned(), 1)]
    );
    let changes = policy_changes(&mut sql).await?;
    let [change] = changes.as_slice() else {
        return Err(format!("one ledger entry: {changes:?}").into());
    };
    // No user changed it: the entry names Helm as its source.
    assert_eq!(change.payload["source"], "helm", "{change:?}");
    assert_eq!(
        change.payload.get("changed_by"),
        Some(&Value::Null),
        "{change:?}"
    );
    fleet
        .server
        .checked_under(&fleet.auditor, &artifact, "untrusted", 1)?;

    // Nobody changes it in the panel, an admin included.
    let key = key_signer(&trusted.public_pem()?);
    for (session, status, code) in [
        (&fleet.admin, 409, "policy_from_helm"),
        (&fleet.analyst, 403, "forbidden"),
    ] {
        let refused = fleet
            .server
            .put_policy(session, 1, std::slice::from_ref(&key))?;
        assert_eq!(refused.status, status, "{}", refused.body);
        assert_eq!(refused.error()?.0, code, "{}", refused.body);
    }
    assert_eq!(fleet.server.policy(&fleet.admin)?, policy);

    // A start with the same list is no new version.
    fleet.restart(Vec::new())?;
    assert_eq!(fleet.server.policy(&fleet.auditor)?["version"], 1);
    assert_eq!(policy_changes(&mut sql).await?.len(), 1);

    // A changed list at a start is version 2, and every artifact in scope is checked again.
    let both = [
        helm_key(&other.public_pem()?),
        helm_key(&trusted.public_pem()?),
    ];
    fleet.restart(vec![helm_signers(&both)])?;
    let policy = fleet.server.policy_becomes(&fleet.auditor, 2)?;
    assert_eq!(
        (&policy["version"], &policy["source"]),
        (&json!(2), &json!("helm")),
        "{policy}"
    );
    let seen = fleet
        .server
        .checked_under(&fleet.auditor, &artifact, "verified", 2)?;
    assert_eq!(seen["signer"], trusted.fingerprint()?.as_str(), "{seen}");
    assert_eq!(
        policy_versions(&mut sql).await?,
        [(1, "helm".to_owned(), 1), (2, "helm".to_owned(), 2)]
    );
    assert_eq!(policy_changes(&mut sql).await?.len(), 2);
    Ok(())
}

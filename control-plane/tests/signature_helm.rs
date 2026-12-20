//! Story 4.10 (AC 2; DW-185 review) the Helm list over time (`test-db` step, served binary): a list
//! that Helm stops setting is withdrawn by an empty version, so its signers are no longer trusted
//! and admins edit the policy; a list set again makes the panel read-only again.

use serde_json::json;
use sqlx::PgPool;

use crate::blackbox::{
    TestResult,
    registry_image::Image,
    registry_stub::Auth,
    signatures::{
        TRUSTED_SIGNERS, artifact_of,
        fleet::Fleet,
        helm_key, helm_signers, key_signer, policy_changes,
        signer::{Form, Signer},
    },
};

#[sqlx::test(migrations = false)]
async fn a_withdrawn_helm_list_trusts_nobody(superuser: PgPool) -> TestResult {
    let signer = Signer::generate("withdrawn")?;
    let env = vec![helm_signers(&[helm_key(&signer.public_pem()?)])];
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

    // Helm stops setting the list: version 2 has no signer, in the ledger, and nothing is trusted.
    // The start writes it in the background, so a database outage never holds the start.
    fleet.restart(vec![(TRUSTED_SIGNERS, None)])?;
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
    Ok(())
}

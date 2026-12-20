//! Story 4.10 (AC 2; PROC2, UX-DR31) the signature policy (`test-db` step, served binary): none by
//! default, so nothing is checked; an admin changes it, and each change is a new version in the
//! ledger. The Helm list is in `signature_helm.rs`.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::blackbox::{
    TestResult,
    bundle::Workspace,
    posture::timestamp,
    registry_image::Image,
    registry_stub::Auth,
    sbom::sbom_becomes,
    signatures::{
        POLICY, artifact_of, checks,
        fleet::Fleet,
        jobs::jobs_finalised,
        key_signer, keyless_signer, policy_changes, policy_versions,
        signer::{Form, Signer, signature_tags},
        watch::WatchedCosign,
    },
};

const ISSUER: &str = "https://token.actions.githubusercontent.com";
const SUBJECT: &str = "https://github.com/acme/app/.github/workflows/release.yml@refs/tags/v1";

#[sqlx::test(migrations = false)]
async fn a_default_install_has_no_policy_and_checks_nothing(superuser: PgPool) -> TestResult {
    let work = Workspace::create("signopolicy")?;
    let cosign = WatchedCosign::create(&work)?;
    let fleet = Fleet::start(
        &superuser,
        "signopolicy",
        Auth::Anonymous,
        vec![cosign.env()],
    )
    .await?;
    // PROC2: no trusted signer unless an admin sets one.
    let policy = fleet.server.policy(&fleet.auditor)?;
    assert_eq!(policy["version"], 0, "{policy}");
    assert_eq!(policy["source"], "settings", "{policy}");
    assert_eq!(policy["signers"], json!([]), "{policy}");
    assert!(
        policy["changed_at"].is_null() && policy["changed_by"].is_null(),
        "{policy}"
    );

    // An image with a real signature: without a policy it is still not checked.
    let signer = Signer::generate("nopolicy")?;
    let image = Image::alpine("nopolicy");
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
    assert!(
        sbom_becomes(&mut sql, &artifact, "done").await?,
        "{}",
        fleet.server.log()
    );
    jobs_finalised(&mut sql, &artifact).await?;
    // The detail says that nothing is checked: not "No signature found" and not "Not checked yet".
    let seen = fleet.server.signature(&fleet.auditor, &artifact)?;
    assert_eq!(seen["state"], "no_policy", "{seen}");
    // O10 before the policy: a signature manifest is a type that is never checked, with or without signers.
    let tags = signature_tags(&fleet.registry, "team/app", &image.digest);
    let [(tag, digest)] = tags.as_slice() else {
        return Err(format!("the bundle has one referrers tag: {tags:?}").into());
    };
    let manifest = artifact_of(&mut sql, digest).await?;
    jobs_finalised(&mut sql, &manifest).await?;
    let seen = fleet.server.signature(&fleet.auditor, &manifest)?;
    assert_eq!(seen["state"], "not_checked", "{tag}: {seen}");
    assert_eq!(
        cosign.verifications()?.len(),
        0,
        "cosign verified without a policy"
    );
    assert_eq!(checks(&mut sql).await?.len(), 0);
    assert_eq!(policy_changes(&mut sql).await?.len(), 0);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_policy_change_is_a_ledgered_version_and_needs_admin(superuser: PgPool) -> TestResult {
    let started = jiff::Timestamp::now() - std::time::Duration::from_secs(60);
    let fleet = Fleet::start(&superuser, "sigpolicy", Auth::Anonymous, Vec::new()).await?;
    let (server, admin) = (&fleet.server, fleet.admin.as_str());
    let (first, second) = (
        Signer::generate("policy-first")?,
        Signer::generate("policy-second")?,
    );
    let key = key_signer(&first.public_pem()?);
    let mut sql = fleet.store.sql().await?;

    // Every role reads the policy; nobody reads or writes it without a session.
    for session in [&fleet.auditor, &fleet.analyst, &fleet.admin] {
        assert_eq!(server.policy(session)?["version"], 0);
    }
    server
        .request("GET", POLICY)?
        .assert_unauthenticated("GET without a session")?;
    let body = json!({ "version": 0, "signers": [key] }).to_string();
    let json = [("Content-Type", "application/json")];
    server
        .send("PUT", POLICY, &json, &body)?
        .assert_unauthenticated("PUT without a session")?;
    // AC 2: only an admin changes it.
    for session in [&fleet.analyst, &fleet.auditor] {
        let refused = server.put_policy(session, 0, std::slice::from_ref(&key))?;
        assert_eq!(refused.status, 403, "{}", refused.body);
    }
    assert_eq!(server.policy(admin)?["version"], 0);
    assert_eq!(policy_changes(&mut sql).await?.len(), 0);

    // An admin adds a public key: version 1, with the key's fingerprint, who and when.
    let added = server.put_policy(admin, 0, std::slice::from_ref(&key))?;
    assert_eq!(added.status, 200, "{}", added.body);
    let policy = server.policy(&fleet.auditor)?;
    assert_eq!(added.json()?, policy, "the answer is the new policy");
    assert_eq!(
        (&policy["version"], &policy["source"]),
        (&json!(1), &json!("settings")),
        "{policy}"
    );
    let signers = policy["signers"].as_array().ok_or("no signers")?;
    let [signer] = signers.as_slice() else {
        return Err(format!("one signer: {policy}").into());
    };
    assert_eq!(signer["kind"], "key", "{policy}");
    assert_eq!(
        signer["fingerprint"],
        first.fingerprint()?.as_str(),
        "{policy}"
    );
    let shown = signer["public_key"].as_str().ok_or("no public_key")?;
    assert_eq!(shown.trim(), first.public_pem()?.trim(), "{policy}");
    assert!(timestamp(&policy["changed_at"])? >= started, "{policy}");
    assert_eq!(policy["changed_by"], "admin-user", "{policy}");
    let changes = policy_changes(&mut sql).await?;
    let [change] = changes.as_slice() else {
        return Err(format!("one ledger entry: {changes:?}").into());
    };
    assert_eq!(change.actor, "user:test#admin", "{change:?}");
    assert_eq!(change.payload["version"], 1, "{change:?}");
    assert_eq!(change.payload["source"], "settings", "{change:?}");
    assert_eq!(change.payload["changed_by"], "admin-user", "{change:?}");
    assert!(
        change.payload.to_string().contains(&first.fingerprint()?),
        "{change:?}"
    );

    // A version that is not the current one is refused: another admin changed the policy first.
    let stale = server.put_policy(admin, 0, &[key_signer(&second.public_pem()?)])?;
    assert_eq!(stale.status, 409, "{}", stale.body);
    assert_eq!(stale.error()?.0, "policy_changed", "{}", stale.body);
    // A version that does not exist yet is not the current one either.
    let ahead = server.put_policy(admin, 2, &[key_signer(&second.public_pem()?)])?;
    assert_eq!(ahead.status, 409, "{}", ahead.body);
    assert_eq!(ahead.error()?.0, "policy_changed", "{}", ahead.body);
    // The same signers again write nothing.
    let same = server.put_policy(admin, 1, std::slice::from_ref(&key))?;
    assert_eq!(same.status, 200, "{}", same.body);
    assert_eq!(same.json()?["version"], 1, "{}", same.body);
    assert_eq!(policy_changes(&mut sql).await?.len(), 1);

    // A keyless signer beside the key is version 2; removing both is version 3.
    let keyless = keyless_signer(ISSUER, SUBJECT);
    let both = server.put_policy(admin, 1, &[key, keyless])?;
    assert_eq!(both.status, 200, "{}", both.body);
    let policy = both.json()?;
    assert_eq!(policy["version"], 2, "{policy}");
    assert_eq!(
        policy["signers"][0]["fingerprint"],
        first.fingerprint()?.as_str(),
        "{policy}"
    );
    let second_signer = &policy["signers"][1];
    assert_eq!(second_signer["kind"], "keyless", "{policy}");
    assert_eq!(
        (&second_signer["issuer"], &second_signer["subject"]),
        (&json!(ISSUER), &json!(SUBJECT))
    );
    assert!(second_signer["public_key"].is_null(), "{policy}");
    let none = server.put_policy(admin, 2, &[])?;
    assert_eq!(none.status, 200, "{}", none.body);
    assert_eq!(none.json()?["signers"], json!([]), "{}", none.body);
    assert_eq!(server.policy(&fleet.analyst)?["version"], 3);

    // Each version stays, with its full signer list, and each change is one ledger entry.
    let settings = |version, signers| (version, "settings".to_owned(), signers);
    assert_eq!(
        policy_versions(&mut sql).await?,
        [settings(1, 1), settings(2, 2), settings(3, 0)]
    );
    let recorded: Vec<Value> = policy_changes(&mut sql)
        .await?
        .into_iter()
        .map(|entry| entry.payload["version"].clone())
        .collect();
    assert_eq!(recorded, [1, 2, 3]);
    Ok(())
}

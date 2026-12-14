//! Story 4.11 secrecy test (`test-db` step; AC 3): the private signing key and its password never
//! reach the database, an API response, a log line, a cosign argument or the object store.

use serde_json::json;
use sqlx::PgPool;

use crate::blackbox::{
    TestResult, assert_log_holds_none,
    bundle::Workspace,
    checkpoints::{
        HEALTH, INTERVAL, VERIFICATION,
        key::{COSIGN, REFUSAL, SigningKey, WrappedCosign},
        outside,
        signer::Signer,
    },
    evidence::{Entry, append},
    evidence_search::tables_holding,
};

#[sqlx::test(migrations = false)]
async fn the_private_key_never_reaches_the_database_the_api_or_the_logs(
    superuser: PgPool,
) -> TestResult {
    for layout in ["chart", "operator"] {
        let work = Workspace::create(layout)?;
        let cosign = WrappedCosign::create(&work)?;
        let key = if layout == "chart" {
            SigningKey::generated(&work, "signing")?
        } else {
            SigningKey::operator(&work, "signing")?
        };
        // A short interval: the served process meets the failed signature too, not only the command.
        let settings = [
            (COSIGN, cosign.path.display().to_string()),
            (INTERVAL, "2s".to_owned()),
        ];
        let signer = Signer::start_with(&superuser, layout, work, key, &settings).await?;
        assert_eq!(signer.sealed(1).await?.len(), 1, "{layout}");
        signer.seal(1, 2).await?;
        // A failed signature is reported too: its messages are part of the search.
        cosign.refuse_signing(true)?;
        let mut app = signer.store.database.application().await?;
        append(&mut app, &Entry::fact("fact:unsigned", json!({}))).await?;
        let failed = signer.checkpoint()?;
        assert!(
            failed.refused_with(&[REFUSAL]),
            "{layout}: {:?}:\n{}",
            failed.code,
            failed.output
        );
        let warning = signer.checkpoint_warning_becomes(true)?.unwrap_or_default();
        assert!(warning.contains(REFUSAL), "{layout}: {warning}");

        // The key lines of the mounted Secret, its password, and each password that cosign got.
        let passwords = cosign.passwords()?;
        assert!(
            !passwords.is_empty(),
            "{layout}: cosign got the key password in its environment"
        );
        let secrets: Vec<&str> = signer
            .key
            .secrets
            .iter()
            .chain(&passwords)
            .map(String::as_str)
            .collect();
        let mut answers = String::new();
        for path in [VERIFICATION, HEALTH, "/api/v1/instance", "/api/v1/posture"] {
            let response = signer.server.with_session("GET", path, &signer.auditor)?;
            assert_eq!(response.status, 200, "{layout}: {path}: {}", response.body);
            answers.push_str(&response.body);
        }
        // Only the health report words the refusal, and the served process logged its own attempt.
        assert!(answers.contains(REFUSAL), "{layout}: {answers}");
        let logged = signer.server.log().contains(REFUSAL);
        assert!(logged, "{layout}: the log holds the failed attempt");
        let arguments = cosign.arguments()?;
        let signs = arguments.lines().any(|line| line.starts_with("sign-blob "));
        assert!(
            signs,
            "{layout}: the control plane signs with this cosign: {arguments}"
        );
        let objects = outside(&signer.store.object_store);
        // The messages name the position of a value, so a failure prints no secret.
        let mut sql = signer.store.sql().await?;
        assert_eq!(
            tables_holding(&mut sql, &secrets).await?,
            Vec::new(),
            "{layout}: (table, position of the value) in the database"
        );
        for (position, secret) in secrets.iter().enumerate() {
            for (place, text) in [
                ("an API response", &answers),
                ("the command output", &failed.output),
                ("a cosign argument", &arguments),
            ] {
                assert!(
                    !text.contains(secret),
                    "{layout}: value {position} is in {place}"
                );
            }
            let stored = objects
                .iter()
                .any(|(_, bytes)| String::from_utf8_lossy(bytes).contains(secret));
            assert!(!stored, "{layout}: value {position} is in the object store");
        }
        assert_log_holds_none(&signer.server, &secrets, layout);

        // The search finds what the ledger holds: a line of the public key.
        let public = signer.key.public_pem()?;
        let line = public.lines().nth(1).unwrap_or_default();
        assert!(line.len() > 40, "{layout}: a public key line: {public}");
        let holding = tables_holding(&mut sql, &[line]).await?;
        assert!(
            holding
                .iter()
                .any(|(table, _)| table.starts_with("evidence.ledger")),
            "{layout}: the ledger holds the public key: {holding:?}"
        );
    }
    Ok(())
}

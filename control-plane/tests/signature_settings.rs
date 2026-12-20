//! Story 4.10 signature settings (no database): a Helm signer list that is not valid, or a trusted
//! root that is no Sigstore trusted root, refuses the start and names its variable.

use std::time::Duration;

use crate::blackbox::{
    Settings, TestResult,
    s3_stub::S3Stub,
    signatures::{TRUSTED_ROOT, TRUSTED_SIGNERS},
};

#[test]
fn a_bad_signature_setting_refuses_to_start() -> TestResult {
    let object_store = S3Stub::start(true)?;
    for (variable, value) in [
        (TRUSTED_SIGNERS, r#"[{"kind":"x509"}]"#),
        (
            TRUSTED_SIGNERS,
            r#"[{"kind":"keyless","issuer":"https://x","subject":" "}]"#,
        ),
        (
            TRUSTED_SIGNERS,
            r#"[{"kind":"key","publicKey":"not a key"}]"#,
        ),
        (TRUSTED_ROOT, "not json"),
        (TRUSTED_ROOT, r#"{"tlogs":[]}"#),
    ] {
        let mut settings = Settings::without_database(&object_store.endpoint())?;
        settings.serve_env.push((variable, Some(value.to_owned())));
        let run = settings.serve_to_exit(Duration::from_secs(20))?;
        assert_ne!(run.code, Some(0), "{variable}={value}: {}", run.output);
        assert!(
            run.output.contains(variable),
            "{variable}={value}: the message names the variable:\n{}",
            run.output
        );
    }
    Ok(())
}

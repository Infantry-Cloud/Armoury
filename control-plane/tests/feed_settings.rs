//! Story 4.1 feeds settings (no database): a zero DB update interval refuses the start; Story 4.3:
//! so does a zero enrichment interval.

use std::time::Duration;

use crate::blackbox::{Settings, TestResult, s3_stub::S3Stub};

#[test]
fn a_zero_update_interval_refuses_to_start() -> TestResult {
    let object_store = S3Stub::start(true)?;
    for (variable, value) in [
        ("ARMOURY_FEEDS_UPDATE_INTERVAL", "0s"),
        ("ARMOURY_ENRICHMENT_UPDATE_INTERVAL", "0s"),
        // Story 4.4: only `fleet` or `full`.
        ("ARMOURY_OSV_MODE", "mirror"),
    ] {
        let mut settings = Settings::without_database(&object_store.endpoint())?;
        settings.serve_env.push((variable, Some(value.to_owned())));
        let run = settings.serve_to_exit(Duration::from_secs(20))?;
        assert_ne!(run.code, Some(0), "{}", run.output);
        assert!(
            run.output.contains(variable),
            "the message names the variable:\n{}",
            run.output
        );
    }
    Ok(())
}

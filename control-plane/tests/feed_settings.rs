//! Story 4.1 feeds settings (no database): a zero DB update interval refuses the start.

use std::time::Duration;

use crate::blackbox::{Settings, TestResult, s3_stub::S3Stub};

#[test]
fn a_zero_update_interval_refuses_to_start() -> TestResult {
    let object_store = S3Stub::start(true)?;
    let mut settings = Settings::without_database(&object_store.endpoint())?;
    settings
        .serve_env
        .push(("ARMOURY_FEEDS_UPDATE_INTERVAL", Some("0s".to_owned())));
    let run = settings.serve_to_exit(Duration::from_secs(20))?;
    assert_ne!(run.code, Some(0), "{}", run.output);
    assert!(
        run.output.contains("ARMOURY_FEEDS_UPDATE_INTERVAL"),
        "the message names the variable:\n{}",
        run.output
    );
    Ok(())
}

//! Story 4.1 feeds settings (no database): a zero DB update interval refuses the start; Story 4.3:
//! so does a zero enrichment interval; Story 4.12: an OSV exclusion entry that is no purl prefix;
//! Story 4.7: a zero or unitless stale threshold.

use std::time::Duration;

use crate::blackbox::{Settings, TestResult, s3_stub::S3Stub};

#[test]
fn a_bad_setting_refuses_to_start() -> TestResult {
    let object_store = S3Stub::start(true)?;
    for (variable, value) in [
        ("ARMOURY_FEEDS_UPDATE_INTERVAL", "0s"),
        ("ARMOURY_ENRICHMENT_UPDATE_INTERVAL", "0s"),
        // Story 4.4: only `fleet` or `full`; Story 4.12: or `ids`.
        ("ARMOURY_OSV_MODE", "mirror"),
        // Story 4.12: a JSON list of purl prefixes only; the refusal names the bad entry.
        ("ARMOURY_OSV_EXCLUDE", r#"["pkg:npm/ok/", "npm/@acme/"]"#),
        ("ARMOURY_OSV_EXCLUDE", r#"["pkg:/x"]"#),
        ("ARMOURY_OSV_EXCLUDE", r#"["pkg:npm"]"#),
        ("ARMOURY_OSV_EXCLUDE", "pkg:npm/@acme/"),
        // Story 4.7: like the other interval settings.
        ("ARMOURY_STALE_AFTER_KEV", "0h"),
        ("ARMOURY_BUNDLE_STALE_AFTER", "7"),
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
        if let Some(entry) = ["npm/@acme/", "pkg:/x", "pkg:npm"]
            .into_iter()
            .find(|entry| value.contains(&format!("\"{entry}\"")))
        {
            let named = run.output.contains(&format!("{entry:?}"));
            assert!(named, "the message names {entry}:\n{}", run.output);
        }
    }
    Ok(())
}

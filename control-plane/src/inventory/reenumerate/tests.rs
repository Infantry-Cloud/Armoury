//! Unit tests of the re-enumeration: its interval setting and its insert options.

use super::*;

#[test]
fn the_interval_defaults_to_15_min_and_refuses_zero() {
    assert_eq!(interval(None), Ok(Duration::from_secs(15 * 60)));
    assert_eq!(interval(Some("30s")), Ok(Duration::from_secs(30)));
    assert_eq!(interval(Some("15m")), Ok(Duration::from_secs(15 * 60)));
    assert_eq!(interval(Some("1h")), Ok(Duration::from_secs(60 * 60)));
    for refused in ["0", "0m", "", "soon", "-5m", "1d", "15"] {
        let error = interval(Some(refused)).expect_err(refused);
        assert!(error.contains(INTERVAL_SETTING), "{error}");
    }
    assert!(periodic_job(Duration::from_secs(2)).is_ok());
}

#[test]
fn the_job_is_unique_on_the_inventory_queue() {
    let options = Reenumerate::default_insert_opts();
    assert_eq!(options.queue(), Some(crate::inventory::QUEUE));
    let unique = options.unique().unwrap();
    let states = unique.by_state().unwrap();
    for state in [
        riverqueue::JobState::Available,
        riverqueue::JobState::Pending,
        riverqueue::JobState::Running,
        riverqueue::JobState::Retryable,
        riverqueue::JobState::Scheduled,
    ] {
        assert!(states.contains(&state), "{state:?}");
    }
    assert!(!states.contains(&riverqueue::JobState::Completed));
    assert_eq!(options.max_attempts(), Some(1));
    assert_eq!(Reenumerate::KIND, "inventory.reenumerate");
}

//! Unit tests of the enumeration job: its backoff and its insert options.

use super::*;

#[test]
fn backoff_doubles_from_one_minute_to_one_hour() {
    let minutes: Vec<u64> = (1..=9).map(|n| backoff(n).as_secs() / 60).collect();
    assert_eq!(minutes, [1, 2, 4, 8, 16, 32, 60, 60, 60]);
    assert_eq!(
        backoff(0),
        FIRST_RETRY,
        "a first attempt waits the first delay"
    );
    assert_eq!(backoff(i32::MAX), LONGEST_RETRY);
}

#[test]
fn the_insert_options_pin_queue_uniqueness_and_attempts() {
    let options = Enumerate::default_insert_opts();
    assert_eq!(options.max_attempts(), Some(i32::from(i16::MAX)));
    assert_eq!(options.queue(), Some(QUEUE));
    let unique = options.unique().unwrap();
    assert!(unique.by_args());
    assert!(
        !unique
            .by_state()
            .unwrap()
            .contains(&riverqueue::JobState::Completed)
    );
}

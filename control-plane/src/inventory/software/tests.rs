//! Unit tests of Software: the cursors, the step of the open jobs and the source host.

use armoury_httpapi::models::ArtifactStep;
use uuid::Uuid;

use super::{
    After, decode, encode,
    row::{host, step},
    store::{Job, SBOM_JOB, SCAN_JOB},
};

fn job(kind: &str, state: &str) -> Job {
    Job {
        artifact_id: Uuid::nil().to_string(),
        kind: kind.to_owned(),
        state: state.to_owned(),
        attempt: 1,
        scheduled_us: 0,
        last_error: None,
        errored_at: None,
    }
}

#[test]
fn a_cursor_reads_back_and_anything_else_is_refused() {
    let after = After {
        deployed: true,
        name: "payments-api".to_owned(),
        version: "3.4.1".to_owned(),
        id: Uuid::now_v7(),
    };
    let cursor = encode(&after).unwrap();
    assert_eq!(decode::<After>(&cursor), Ok(after));
    for bad in ["", "not a cursor", "W10", "eyJuYW1lIjoxfQ"] {
        assert!(decode::<After>(bad).is_err(), "{bad}");
    }
}

#[test]
fn the_step_is_a_running_sbom_then_a_running_scan_then_waiting() {
    let steps = |jobs: &[Job]| step(&jobs.iter().collect::<Vec<_>>(), false);
    assert_eq!(
        steps(&[job(SCAN_JOB, "running"), job(SBOM_JOB, "running")]),
        Some(ArtifactStep::ReadingPackages)
    );
    assert_eq!(
        steps(&[job(SCAN_JOB, "running"), job(SBOM_JOB, "available")]),
        Some(ArtifactStep::CheckingIssues)
    );
    for waiting in ["available", "pending", "scheduled"] {
        assert_eq!(
            steps(&[job(SCAN_JOB, waiting)]),
            Some(ArtifactStep::Waiting)
        );
    }
    assert_eq!(
        steps(&[job(SBOM_JOB, "retryable")]),
        None,
        "a retry is a failure, not a step"
    );
    assert_eq!(steps(&[]), None);
    let rechecked = [job(SBOM_JOB, "retryable")];
    assert_eq!(
        step(&rechecked.iter().collect::<Vec<_>>(), true),
        Some(ArtifactStep::Waiting),
        "a checked artifact's failed recheck waits its retry"
    );
}

#[test]
fn the_host_keeps_its_port() {
    assert_eq!(host("https://ghcr.io/team"), "ghcr.io");
    assert_eq!(host("http://127.0.0.1:5000"), "127.0.0.1:5000");
    assert_eq!(host("not a url"), "not a url");
}

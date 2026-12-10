//! Story 3.4 (AC 1): under `auto` the long-poll try follows a gRPC try that could not connect or
//! failed early; a 409 is `Replaced` (which `run` waits the longest retry after), every other answer
//! fails the session, so the next one starts from a new list. Also the time a try counts as healthy,
//! and the request timeout above the port's deadline.

use std::time::Duration;

use super::{
    Ended, HEALTHY, failures_after, healthy_for, poll,
    transport::{Tried, falls_back},
};
use crate::{identity::Transport, watch::Running};

#[test]
fn auto_falls_back_after_an_unhealthy_grpc_try() {
    assert_eq!(HEALTHY, Duration::from_secs(60), "the Selection decision");
    let early = HEALTHY - Duration::from_millis(1);
    let unconnected = || Tried::NotConnected("connecting: no h2".to_owned(), Running::default());
    let failed = || Tried::Ended(Ended::Failed("broke".to_owned()));
    assert!(falls_back(Transport::Auto, &unconnected(), Duration::ZERO));
    assert!(
        falls_back(Transport::Auto, &failed(), early),
        "a stream that failed early"
    );
    assert!(
        !falls_back(Transport::Auto, &failed(), HEALTHY),
        "a healthy one backs off"
    );
    for ended in [Ended::Renewed, Ended::Replaced] {
        assert!(!falls_back(
            Transport::Auto,
            &Tried::Ended(ended),
            Duration::ZERO
        ));
    }
    assert!(
        !falls_back(Transport::Grpc, &unconnected(), Duration::ZERO),
        "forced gRPC"
    );
}

#[test]
fn a_long_poll_409_is_replaced_and_every_other_answer_fails_the_session() {
    assert!(matches!(poll::refused(409), Ended::Replaced));
    for status in [412, 403, 500, 503] {
        assert!(
            matches!(poll::refused(status), Ended::Failed(_)),
            "{status}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn a_try_without_a_stored_report_is_never_healthy() {
    assert_eq!(healthy_for(None), Duration::ZERO);
    assert_eq!(failures_after(3, healthy_for(None)), 4, "the backoff grows");
    let since = tokio::time::Instant::now();
    tokio::time::advance(HEALTHY).await;
    assert_eq!(failures_after(3, healthy_for(Some(since))), 1);
}

#[test]
fn a_long_poll_request_outlasts_the_ports_90_s_deadline() {
    // So the agent reads the port's 408, not its own timeout.
    assert!(poll::REQUEST_TIMEOUT > Duration::from_secs(90));
}

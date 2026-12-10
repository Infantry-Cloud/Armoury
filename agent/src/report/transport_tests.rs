//! Story 3.4 (AC 1): under `auto` the long-poll try follows a gRPC try that could not connect or
//! failed early; a 409 is `Replaced` (which `run` waits the longest retry after), every other answer
//! fails the session, so the next one starts from a new list.

use std::time::Duration;

use super::{
    Ended, HEALTHY, poll,
    transport::{Tried, falls_back},
};
use crate::{identity::Transport, watch::Running};

#[test]
fn auto_falls_back_after_an_unhealthy_grpc_try() {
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

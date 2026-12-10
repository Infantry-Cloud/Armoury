//! AC 1: where HTTP/2 cannot pass, the agent falls back to HTTPS long-poll on the same port with the
//! same client certificate, and sends the same snapshot, deltas and heartbeats.

use std::{sync::Arc, time::Duration};

use agent_proto::v1::report::Kind;

/// Twice the first plain backoff (at most 5 s), so a relist and reconnect after it still land inside.
const QUIET: Duration = Duration::from_secs(10);

use crate::{
    ADDRESS, TOKEN, TRANSPORT, TestResult,
    agent::Agent,
    kube::{Kube, pod},
    or_log,
    pki::{Ca, Pair},
    port::{Event, Options, Port, Reported, pod_names},
};

/// An agent's stored identity, a cluster that runs the pod `web`, and the agent port.
struct Network {
    kube: Kube,
    port: Port,
    identity: Pair,
    address: String,
}

/// `drop_h2`: each connection whose ClientHello offers `h2` is dropped, as by a proxy that blocks HTTP/2.
async fn enrolled(drop_h2: bool) -> TestResult<Network> {
    let agents = Arc::new(Ca::new("Armoury agent CA")?);
    let kube = Kube::start(&[pod("web")]).await?;
    let identity = agents.leaf("agent-1")?;
    kube.store_identity(&identity, &agents.der);
    let options = Options {
        drop_h2,
        ..Options::built_in(&agents)?
    };
    let port = Port::start(options).await?;
    let address = port.addr.to_string();
    Ok(Network {
        kube,
        port,
        identity,
        address,
    })
}

fn snapshot(event: &Event) -> Option<Reported> {
    match event {
        Event::Report(reported) if matches!(reported.kind, Kind::Snapshot(_)) => {
            Some(reported.clone())
        }
        _ => None,
    }
}

/// The pod names of a snapshot or of a delta's upserts; a heartbeat has none.
fn pods(reported: &Reported) -> Vec<&str> {
    match &reported.kind {
        Kind::Snapshot(snapshot) => pod_names(&snapshot.pods),
        Kind::Delta(delta) => pod_names(&delta.upserted),
        Kind::Heartbeat(_) => Vec::new(),
    }
}

#[tokio::test]
async fn with_h2_blocked_auto_sends_the_snapshot_and_deltas_over_long_poll() -> TestResult {
    let mut network = enrolled(true).await?;
    // No transport setting: `auto` is the default.
    let agent = Agent::start(&network.kube, &[(ADDRESS, &network.address)])?;

    let first = network.port.report("the snapshot over long-poll").await;
    let first = or_log(first, &agent)?;
    assert!(
        matches!(first.kind, Kind::Snapshot(_)),
        "a snapshot first: {first:?}"
    );
    assert_eq!(pods(&first), ["web"]);
    assert_eq!(first.session, "", "the snapshot opens a session");
    assert!(
        first.certificate_der == network.identity.certificate_der,
        "the fallback presents the same client certificate"
    );
    // gRPC was tried first and dropped; the fallback's ClientHello offers `http/1.1` only.
    let hellos: Vec<(Vec<String>, bool)> = (network.port.history.iter())
        .filter_map(|event| match event {
            Event::Hello { alpn, dropped } => Some((alpn.clone(), *dropped)),
            _ => None,
        })
        .collect();
    assert_eq!(
        hellos.first(),
        Some(&(vec!["h2".to_owned()], true)),
        "gRPC first: {hellos:?}"
    );
    assert_eq!(
        hellos.last(),
        Some(&(vec!["http/1.1".to_owned()], false)),
        "then long-poll without h2: {hellos:?}"
    );

    // The heartbeat and a delta follow in the session of the answer.
    let beat = or_log(network.port.report("the first heartbeat").await, &agent)?;
    assert!(matches!(beat.kind, Kind::Heartbeat(_)), "{beat:?}");
    assert_eq!(beat.session, "session-1");
    network.kube.add_pod(pod("cache"));
    let change = or_log(network.port.report("the delta").await, &agent)?;
    let Kind::Delta(delta) = &change.kind else {
        return Err(format!("a delta after the pod started: {change:?}").into());
    };
    assert_eq!(pod_names(&delta.upserted), ["cache"]);
    assert_eq!(delta.removed_pod_uids, Vec::<String>::new());
    assert_eq!(change.session, "session-1");
    assert!(change.certificate_der == network.identity.certificate_der);
    Ok(())
}

#[tokio::test]
async fn with_h2_blocked_a_new_agent_enrols_and_reports_over_long_poll() -> TestResult {
    // First contact in that network: no stored identity, only the token.
    let agents = Arc::new(Ca::new("Armoury agent CA")?);
    let kube = Kube::start(&[pod("web")]).await?;
    let options = Options {
        drop_h2: true,
        ..Options::built_in(&agents)?
    };
    let mut port = Port::start(options).await?;
    let address = format!("localhost:{}", port.addr.port());
    let token = agents.token();
    let agent = Agent::start(&kube, &[(ADDRESS, &address), (TOKEN, &token)])?;

    // The port drops each ClientHello with `h2`, so an enrolment that arrives offered none.
    let enrolled = |event: &Event| match event {
        Event::Enrolled { token } => Some(token.clone()),
        _ => None,
    };
    let sent = port.next("the enrolment", enrolled);
    assert_eq!(or_log(sent.await, &agent)?, token);
    let first = or_log(port.report("the snapshot over long-poll").await, &agent)?;
    assert!(matches!(first.kind, Kind::Snapshot(_)), "{first:?}");
    assert_eq!(pods(&first), ["web"]);
    Ok(())
}

#[tokio::test]
async fn a_lost_session_starts_again_from_a_new_list() -> TestResult {
    let mut network = enrolled(false).await?;
    let settings = [
        (ADDRESS, network.address.as_str()),
        (TRANSPORT, "long-poll"),
    ];
    let agent = Agent::start(&network.kube, &settings)?;
    let first = or_log(network.port.report("the snapshot").await, &agent)?;
    assert_eq!((pods(&first), first.session.as_str()), (vec!["web"], ""));
    let beat = or_log(network.port.report("the first heartbeat").await, &agent)?;
    assert!(matches!(beat.kind, Kind::Heartbeat(_)), "{beat:?}");
    let lists = network.kube.pod_lists();

    // The control plane forgot the session (a restart): the next report, a delta, gets 412.
    network.port.fail_next_report(412);
    network.kube.add_pod(pod("cache"));
    let refused = or_log(network.port.report("the refused delta").await, &agent)?;
    assert!(matches!(refused.kind, Kind::Delta(_)), "{refused:?}");
    assert_eq!(refused.session, "session-1");

    // No resend: a new session opens with a snapshot of a new pod list, which holds the new pod.
    let again = network.port.report("a new snapshot after the 412").await;
    let again = or_log(again, &agent)?;
    assert!(matches!(again.kind, Kind::Snapshot(_)), "{again:?}");
    assert_eq!(again.session, "", "a new session, not the lost one");
    assert_eq!(pods(&again), ["cache", "web"]);
    assert!(
        network.kube.pod_lists() > lists,
        "the snapshot comes from a new pod list"
    );
    let next = or_log(network.port.report("after the new snapshot").await, &agent)?;
    assert!(
        matches!(next.kind, Kind::Heartbeat(_)),
        "the refused delta is not sent again: {next:?}"
    );
    assert_eq!(next.session, "session-2");
    Ok(())
}

#[tokio::test]
async fn forced_transports_never_switch() -> TestResult {
    // `long-poll`: no gRPC try, though this port would read its ClientHello.
    let mut network = enrolled(false).await?;
    let settings = [
        (ADDRESS, network.address.as_str()),
        (TRANSPORT, "long-poll"),
    ];
    let agent = Agent::start(&network.kube, &settings)?;
    let first = network.port.next("the snapshot over long-poll", snapshot);
    or_log(first.await, &agent)?;
    let seen = &network.port.history;
    assert!(
        !seen.iter().any(Event::offers_h2),
        "long-poll only: {seen:?}"
    );
    drop(agent);

    // `grpc`: with HTTP/2 blocked the agent tries gRPC again after its backoff and never falls back.
    let mut network = enrolled(true).await?;
    let settings = [(ADDRESS, network.address.as_str()), (TRANSPORT, "grpc")];
    let agent = Agent::start(&network.kube, &settings)?;
    for attempt in ["the first gRPC try", "the gRPC try after the backoff"] {
        let tried = (network.port).next(attempt, |event| event.offers_h2().then_some(()));
        or_log(tried.await, &agent)?;
    }
    let seen = &network.port.history;
    assert!(seen.iter().all(Event::offers_h2), "gRPC only: {seen:?}");
    Ok(())
}

#[tokio::test]
async fn a_replaced_session_waits_the_longest_retry() -> TestResult {
    let mut network = enrolled(false).await?;
    let settings = [
        (ADDRESS, network.address.as_str()),
        (TRANSPORT, "long-poll"),
    ];
    let agent = Agent::start(&network.kube, &settings)?;
    or_log(network.port.report("the snapshot").await, &agent)?;
    let beat = or_log(network.port.report("the first heartbeat").await, &agent)?;
    assert!(matches!(beat.kind, Kind::Heartbeat(_)), "{beat:?}");

    // A newer stream of the cluster replaced the session: another agent holds this identity.
    network.port.fail_next_report(409);
    network.kube.add_pod(pod("cache"));
    let refused = or_log(network.port.report("the refused delta").await, &agent)?;
    assert!(matches!(refused.kind, Kind::Delta(_)), "{refused:?}");
    let error = agent.logged_error().await?;
    assert!(
        error.contains("only one agent may run per cluster")
            && error.contains(r#""retry_in_s":300"#),
        "{error}"
    );
    // Not the plain backoff and not at once: the wait is `LONGEST_RETRY`.
    let quiet = tokio::time::timeout(QUIET, network.port.report("a new session"));
    if let Ok(next) = quiet.await {
        return Err(format!(
            "a report within {QUIET:?} of the 409: {next:?}\n{}",
            agent.log()
        )
        .into());
    }
    Ok(())
}

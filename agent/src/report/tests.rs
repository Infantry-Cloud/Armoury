//! Story 3.2 (AC 2, AC 3): each stream sends a snapshot first, then deltas and a heartbeat every 30 s.

use std::{collections::BTreeMap, sync::Arc, time::Duration};

use agent_proto::v1::{Container, PodContainers, Report, report::Kind};
use tokio::sync::{mpsc, watch};

use super::*;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

pub(super) fn pod(uid: &str, image: &str) -> PodContainers {
    PodContainers {
        pod_uid: uid.to_owned(),
        namespace: "shop".to_owned(),
        pod: uid.to_owned(),
        workload_kind: "Pod".to_owned(),
        workload_name: uid.to_owned(),
        containers: vec![Container {
            name: "app".to_owned(),
            image: image.to_owned(),
            unresolved: true,
            ..Default::default()
        }],
        ..Default::default()
    }
}

pub(super) fn set(pods: &[PodContainers]) -> Option<Running> {
    Some(Arc::new(
        pods.iter()
            .map(|pod| (pod.pod_uid.clone(), pod.clone()))
            .collect::<BTreeMap<_, _>>(),
    ))
}

fn kind(report: Option<Report>) -> Option<Kind> {
    report.and_then(|report| report.kind)
}

#[tokio::test(start_paused = true)]
async fn heartbeats_are_due_every_30_seconds() {
    assert_eq!(HEARTBEAT, Duration::from_secs(30));
    let (_running_sender, mut running) = watch::channel(set(&[pod("a", "web:1")]));
    let (sender, mut reports) = mpsc::channel(8);
    let session = tokio::spawn(async move { session(sender, &mut running).await });

    assert!(
        matches!(kind(reports.recv().await), Some(Kind::Snapshot(snapshot)) if snapshot.pods.len() == 1),
        "a snapshot first"
    );
    let started = tokio::time::Instant::now();
    for beat in 0..3 {
        assert!(matches!(
            kind(reports.recv().await),
            Some(Kind::Heartbeat(_))
        ));
        assert_eq!(started.elapsed(), HEARTBEAT * beat, "heartbeat {beat}");
    }
    session.abort();
}

#[tokio::test(start_paused = true)]
async fn a_change_is_sent_as_a_delta_and_a_closed_stream_ends_the_session() {
    let (running_sender, mut running) = watch::channel(set(&[pod("a", "web:1"), pod("b", "db:1")]));
    let (sender, mut reports) = mpsc::channel(8);
    let session = tokio::spawn(async move { session(sender, &mut running).await });
    assert!(matches!(
        kind(reports.recv().await),
        Some(Kind::Snapshot(_))
    ));
    assert!(matches!(
        kind(reports.recv().await),
        Some(Kind::Heartbeat(_))
    ));

    running_sender.send_replace(set(&[pod("a", "web:2"), pod("c", "cache:1")]));
    let Some(Kind::Delta(delta)) = kind(reports.recv().await) else {
        panic!("a delta after the change");
    };
    let upserted: Vec<(&str, &str)> = delta
        .upserted
        .iter()
        .map(|pod| (pod.pod_uid.as_str(), pod.containers[0].image.as_str()))
        .collect();
    assert_eq!(upserted, [("a", "web:2"), ("c", "cache:1")]);
    assert_eq!(delta.removed_pod_uids, ["b"]);

    // The same set again is no change, so nothing is sent before the next heartbeat.
    running_sender.send_replace(set(&[pod("a", "web:2"), pod("c", "cache:1")]));
    assert!(matches!(
        kind(reports.recv().await),
        Some(Kind::Heartbeat(_))
    ));

    drop(reports);
    tokio::time::advance(HEARTBEAT).await;
    assert!(
        session.await.is_ok(),
        "the session ends when the stream closes"
    );
}

#[test]
fn the_backoff_doubles_up_to_five_minutes() {
    assert_eq!(backoff(1), Duration::from_secs(5));
    assert_eq!(backoff(2), Duration::from_secs(10));
    assert_eq!(backoff(30), Duration::from_secs(300));
}

#[tokio::test]
async fn a_new_identity_ends_the_stream_and_a_stopped_identity_task_fails_it() -> TestResult {
    let (sender, mut identity) = watch::channel(None::<Identity>);
    let ended = tokio::spawn(async move {
        until_ended(
            std::future::pending(),
            std::future::pending(),
            &mut identity,
        )
        .await
    });
    sender.send_replace(None);
    assert!(matches!(ended.await?, Ended::Renewed), "a renewal reopens");

    let (sender, mut identity) = watch::channel(None::<Identity>);
    drop(sender);
    let ended = until_ended(
        std::future::pending(),
        std::future::pending(),
        &mut identity,
    )
    .await;
    assert!(matches!(ended, Ended::Failed(_)));
    Ok(())
}

/// An identity that `channel::connect` accepts, so a reporter that runs dials its address.
pub(super) fn dialable() -> Result<Identity, rcgen::Error> {
    let key = rcgen::KeyPair::generate()?;
    let certificate =
        rcgen::CertificateParams::new(vec!["agent.test".to_owned()])?.self_signed(&key)?;
    Ok(Identity {
        key_der: key.serialize_der(),
        certificate_der: certificate.der().to_vec(),
        ca_der: certificate.der().to_vec(),
        token_sha256: None,
    })
}

/// Whether `run` dials `within`, with the identity task alive or stopped.
async fn dials(identity_task_alive: bool, within: Duration) -> TestResult<bool> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?.to_string();
    let (identity_sender, identity) = watch::channel(Some(dialable()?));
    let kept = identity_task_alive.then_some(identity_sender);
    let (_running_sender, running) = watch::channel(set(&[pod("a", "web:1")]));
    let reporter = tokio::spawn(run(address, identity, running));
    let dialled = tokio::time::timeout(within, listener.accept()).await;
    reporter.abort();
    drop(kept);
    Ok(dialled.is_ok())
}

#[tokio::test]
async fn a_stopped_identity_task_opens_no_stream() -> TestResult {
    assert!(
        dials(true, Duration::from_secs(10)).await?,
        "the control: a live identity task dials"
    );
    assert!(
        !dials(false, Duration::from_millis(500)).await?,
        "no stream after the identity task stopped"
    );
    Ok(())
}

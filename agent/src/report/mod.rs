//! The agent's report stream (Story 3.2): outbound mTLS gRPC to the agent port, or HTTPS long-poll
//! where HTTP/2 cannot pass (Story 3.4). Each stream sends a snapshot of a new pod list first
//! (Story 3.3), then deltas and a heartbeat every 30 s; a renewed identity opens a new stream at
//! once, a failed one after a jittered backoff.

mod channel;
mod poll;
mod transport;

use std::{collections::BTreeMap, error::Error as _, time::Duration};

use agent_proto::v1::{Delta, Heartbeat, PodContainers, Report, Snapshot, report::Kind};
use tokio::sync::{mpsc, oneshot, watch};

pub use transport::Dial;

use crate::{
    identity::Identity,
    watch::{Relist, Running},
};

/// The heartbeat interval; the control plane checks the certificate again at each one.
pub const HEARTBEAT: Duration = Duration::from_secs(30);
/// Plain backoff after a failed stream: 5 s, doubled, at most 5 min; each wait is jittered.
const FIRST_RETRY: Duration = Duration::from_secs(5);
const LONGEST_RETRY: Duration = Duration::from_secs(5 * 60);
/// A stream that stayed up this long was healthy, so the next failure backs off from the start.
const HEALTHY: Duration = Duration::from_secs(2 * 30);

/// Why a stream ended; every end opens a new stream.
#[derive(Debug)]
enum Ended {
    /// A new identity: reconnect at once with it.
    Renewed,
    /// The connection or the control plane ended the stream.
    Failed(String),
    /// A newer stream of the same cluster replaced this one (`ABORTED`): another agent holds this
    /// identity, so wait the longest retry instead of taking the stream back at once.
    Replaced,
}

/// Reports for ever once there is an identity and a first list of the running pods.
pub async fn run(
    dial: Dial,
    mut identity: watch::Receiver<Option<Identity>>,
    mut running: watch::Receiver<Option<Running>>,
    relists: mpsc::Sender<Relist>,
) {
    let mut failures = 0;
    loop {
        // A closed channel without a value means the agent waits for an admin; it never reports.
        if identity.wait_for(Option::is_some).await.is_err()
            || running.wait_for(Option::is_some).await.is_err()
        {
            std::future::pending::<()>().await;
        }
        // The identity task ended (a refused renewal): only an admin and a restart help now.
        if identity.has_changed().is_err() {
            tracing::info!("the identity task stopped; no report stream opens until an admin acts");
            std::future::pending::<()>().await;
        }
        let current = identity.borrow_and_update().clone();
        let Some(current) = current else { continue };
        let (ended, healthy_since) =
            stream(&dial, &current, &mut identity, &mut running, &relists).await;
        match ended {
            Ended::Renewed => {
                tracing::info!("the agent identity was renewed; a new report stream opens");
                failures = 0;
            }
            Ended::Replaced => {
                tracing::error!(
                    retry_in_s = LONGEST_RETRY.as_secs(),
                    "another agent reports for this cluster with the same identity; only one agent may run per cluster"
                );
                tokio::time::sleep(LONGEST_RETRY).await;
            }
            Ended::Failed(reason) => {
                failures = failures_after(failures, healthy_for(healthy_since));
                let wait = backoff(failures);
                tracing::warn!(%reason, retry_in_s = wait.as_secs(), "the report stream ended; trying again");
                tokio::time::sleep(wait).await;
            }
        }
    }
}

/// One stream with `current`: the new list, then the transport's session, until either side ends it.
async fn stream(
    dial: &Dial,
    current: &Identity,
    identity: &mut watch::Receiver<Option<Identity>>,
    running: &mut watch::Receiver<Option<Running>>,
    relists: &mpsc::Sender<Relist>,
) -> (Ended, Option<tokio::time::Instant>) {
    // The list comes before the connection, so no server limit runs while a large cluster lists.
    let Some(listed) = relisted(running, relists).await else {
        return (
            Ended::Failed("the running set is no longer watched".to_owned()),
            None,
        );
    };
    transport::stream(dial, current, identity, running, relists, listed).await
}

impl From<tonic::Status> for Ended {
    fn from(status: tonic::Status) -> Self {
        if status.code() == tonic::Code::Aborted {
            return Self::Replaced;
        }
        let reason = format!("{}: {}", status.code(), status.message());
        Self::Failed(channel::with_causes(reason, status.source()))
    }
}

/// Runs one stream's `call` and `session` until either ends or the identity changes.
async fn until_ended<E>(
    call: impl Future<Output = Result<(), E>>,
    session: impl Future<Output = ()>,
    identity: &mut watch::Receiver<Option<Identity>>,
) -> Ended
where
    Ended: From<E>,
{
    let mut call = std::pin::pin!(call);
    tokio::select! {
        answer = &mut call => match answer {
            Ok(()) => Ended::Failed("the control plane closed the stream".to_owned()),
            Err(error) => error.into(),
        },
        () = session => match call.await {
            Ok(()) => Ended::Failed("the running set is no longer watched".to_owned()),
            Err(error) => error.into(),
        },
        changed = identity.changed() => match changed {
            Ok(()) => Ended::Renewed,
            Err(_) => Ended::Failed("the identity task stopped".to_owned()),
        },
    }
}

/// Asks the watch task for a new pod list and returns it once it is published; `None` when the
/// watch task stopped. No agent-side buffer: a snapshot never comes from the set held before.
pub async fn relisted(
    running: &mut watch::Receiver<Option<Running>>,
    relists: &mpsc::Sender<Relist>,
) -> Option<Running> {
    let (answer, listed) = oneshot::channel();
    relists.send(answer).await.ok()?;
    listed.await.ok()?;
    Some(running.borrow_and_update().clone().unwrap_or_default())
}

/// Sends `listed` as the snapshot first, then a delta at each change and a heartbeat every
/// `HEARTBEAT`; returns when the stream closes or the running set is no longer watched.
pub async fn session(
    reports: mpsc::Sender<Report>,
    running: &mut watch::Receiver<Option<Running>>,
    listed: Running,
) {
    let mut sent = listed;
    let snapshot = Kind::Snapshot(Snapshot {
        pods: sent.values().cloned().collect(),
        ..Default::default()
    });
    if send(&reports, snapshot).await.is_err() {
        return;
    }
    let mut heartbeat = tokio::time::interval(HEARTBEAT);
    loop {
        let kind = tokio::select! {
            _ = heartbeat.tick() => Kind::Heartbeat(Heartbeat::default()),
            changed = running.changed() => {
                if changed.is_err() {
                    return;
                }
                let now = running.borrow_and_update().clone().unwrap_or_default();
                let delta = delta(&sent, &now);
                sent = now;
                match delta {
                    Some(delta) => Kind::Delta(delta),
                    None => continue,
                }
            }
        };
        if send(&reports, kind).await.is_err() {
            return;
        }
    }
}

async fn send(reports: &mpsc::Sender<Report>, kind: Kind) -> Result<(), ()> {
    let report = Report {
        kind: Some(kind),
        ..Default::default()
    };
    reports.send(report).await.map_err(|_| ())
}

/// What changed from `sent` to `now`; `None` when nothing did.
/// ponytail: a full comparison per change, O(pods); the watch channel coalesces bursts.
pub fn delta(
    sent: &BTreeMap<String, PodContainers>,
    now: &BTreeMap<String, PodContainers>,
) -> Option<Delta> {
    let upserted: Vec<PodContainers> = now
        .iter()
        .filter(|(uid, pod)| sent.get(*uid) != Some(*pod))
        .map(|(_, pod)| pod.clone())
        .collect();
    let removed_pod_uids: Vec<String> = sent
        .keys()
        .filter(|uid| !now.contains_key(*uid))
        .cloned()
        .collect();
    (!upserted.is_empty() || !removed_pod_uids.is_empty()).then(|| Delta {
        upserted,
        removed_pod_uids,
        ..Default::default()
    })
}

/// How long a try counted as healthy: a try without a start (no stored report) never did.
fn healthy_for(since: Option<tokio::time::Instant>) -> Duration {
    since.map_or(Duration::ZERO, |since| since.elapsed())
}

/// The failure count after a stream that lasted `lasted`: a healthy one starts the count again.
fn failures_after(failures: u32, lasted: Duration) -> u32 {
    if lasted >= HEALTHY {
        1
    } else {
        failures.saturating_add(1)
    }
}

/// The plain wait after the `failures`-th failure.
fn plain_backoff(failures: u32) -> Duration {
    let doublings = failures.saturating_sub(1).min(6);
    (FIRST_RETRY * 2_u32.pow(doublings)).min(LONGEST_RETRY)
}

/// "Equal jitter": half the plain wait, plus a part of the other half chosen by `random`.
fn jittered(plain: Duration, random: u64) -> Duration {
    let half = plain / 2;
    let spread = u64::try_from(half.as_millis()).unwrap_or(u64::MAX);
    half + Duration::from_millis(random % spread.saturating_add(1))
}

/// The jittered wait after the `failures`-th failure, so agents that broke together spread out.
fn backoff(failures: u32) -> Duration {
    let plain = plain_backoff(failures);
    // Without randomness the wait is the plain one: never shorter, only not spread.
    getrandom::u64().map_or(plain, |random| jittered(plain, random))
}

#[cfg(test)]
mod fallback_tests;
#[cfg(test)]
mod renewal_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod transport_tests;

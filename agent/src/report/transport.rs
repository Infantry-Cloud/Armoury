//! The transport of each report stream (Story 3.4): the gRPC stream, the HTTPS long-poll session, or
//! under `auto` gRPC first and long-poll at once when gRPC cannot connect or fails before `HEALTHY`.
//! Both send the reports of one `session`.
//! ponytail: a working long-poll session stays until it fails; upgrade path: end it after a period so
//! the next reconnect tries gRPC again.

use agent_proto::{port::REPORT_LIMIT, v1::agent_reports_client::AgentReportsClient};
use tokio::{
    sync::{mpsc, watch},
    time::{Duration, Instant},
};
use tokio_stream::wrappers::ReceiverStream;

use super::{Ended, HEALTHY, channel, poll::Poller, relisted, session, until_ended};
use crate::{
    identity::{Egress, Identity, Transport},
    watch::{Relist, Running},
};

/// Where and how the agent reports: the agent port, `agent.transport` and the egress settings.
#[derive(Clone, Debug)]
pub struct Dial {
    pub address: String,
    pub transport: Transport,
    pub egress: Egress,
}

/// How a gRPC try ended: before a connection (the list is still unsent), or after its stream.
pub(super) enum Tried {
    NotConnected(String, Running),
    Ended(Ended),
}

/// Under `auto`, true when the long-poll try follows the gRPC try `tried` that lasted `lasted`.
pub(super) fn falls_back(transport: Transport, tried: &Tried, lasted: Duration) -> bool {
    transport == Transport::Auto
        && match tried {
            Tried::NotConnected(..) => true,
            Tried::Ended(Ended::Failed(_)) => lasted < HEALTHY,
            Tried::Ended(Ended::Renewed | Ended::Replaced) => false,
        }
}

/// One stream with `current` on the transport of `dial`, from the new list `listed`, and the time from
/// which it counts as healthy: the start of the gRPC try, or the long-poll session's first stored report.
pub(super) async fn stream(
    dial: &Dial,
    current: &Identity,
    identity: &mut watch::Receiver<Option<Identity>>,
    running: &mut watch::Receiver<Option<Running>>,
    relists: &mpsc::Sender<Relist>,
    listed: Running,
) -> (Ended, Option<Instant>) {
    if dial.transport == Transport::LongPoll {
        return long_poll(dial, current, identity, running, listed).await;
    }
    let opened = Instant::now();
    let tried = grpc(dial, current, identity, running, listed).await;
    if !falls_back(dial.transport, &tried, opened.elapsed()) {
        return match tried {
            Tried::NotConnected(reason, _) => (Ended::Failed(reason), None),
            Tried::Ended(ended) => (ended, Some(opened)),
        };
    }
    let listed = match tried {
        Tried::NotConnected(reason, listed) => {
            tracing::info!(%reason, "gRPC cannot connect; reporting over HTTPS long-poll");
            listed
        }
        // The gRPC session sent this list already: the long-poll session starts from a new one.
        Tried::Ended(ended) => {
            tracing::info!(
                ?ended,
                "the gRPC stream failed early; reporting over HTTPS long-poll"
            );
            let Some(listed) = relisted(running, relists).await else {
                let ended = Ended::Failed("the running set is no longer watched".to_owned());
                return (ended, None);
            };
            listed
        }
    };
    long_poll(dial, current, identity, running, listed).await
}

async fn grpc(
    dial: &Dial,
    current: &Identity,
    identity: &mut watch::Receiver<Option<Identity>>,
    running: &mut watch::Receiver<Option<Running>>,
    listed: Running,
) -> Tried {
    let channel = match channel::connect(&dial.address, current, &dial.egress).await {
        Ok(channel) => channel,
        Err(error) => return Tried::NotConnected(format!("connecting: {error}"), listed),
    };
    let mut client = AgentReportsClient::new(channel).max_encoding_message_size(REPORT_LIMIT);
    let (sender, receiver) = mpsc::channel(4);
    let call = async move { client.report(ReceiverStream::new(receiver)).await.map(drop) };
    Tried::Ended(until_ended(call, session(sender, running, listed), identity).await)
}

async fn long_poll(
    dial: &Dial,
    current: &Identity,
    identity: &mut watch::Receiver<Option<Identity>>,
    running: &mut watch::Receiver<Option<Running>>,
    listed: Running,
) -> (Ended, Option<Instant>) {
    let poller = match Poller::new(&dial.address, current, &dial.egress) {
        Ok(poller) => poller,
        Err(error) => return (Ended::Failed(format!("long-poll: {error}")), None),
    };
    let (sender, receiver) = mpsc::channel(4);
    // A try that never stored a report is not healthy, however long its requests waited.
    let mut stored = None;
    let ended = until_ended(
        poller.reports(receiver, &mut stored),
        session(sender, running, listed),
        identity,
    )
    .await;
    (ended, stored)
}

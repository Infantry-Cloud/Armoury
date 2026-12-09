//! The pod watcher loop (Story 3.3): a relist request starts a new pod watcher and is answered once
//! its full list is published, so each report stream starts from a new list. Owner stores stay.

use std::collections::BTreeMap;

use futures::{StreamExt, TryStreamExt};
use k8s_openapi::api::core::v1::Pod;
use kube::{
    Api,
    runtime::{WatchStreamExt, watcher},
};
use tokio::sync::{mpsc, oneshot, watch};

use super::{Owners, Running, apply};

/// One relist request: answered after the new list is on the running channel.
pub type Relist = oneshot::Sender<()>;

/// Watches `pods` for ever and publishes the running set; a request on `relists` lists again.
pub(super) async fn pods(
    pods: Api<Pod>,
    owners: Owners,
    running: watch::Sender<Option<Running>>,
    mut relists: mpsc::Receiver<Relist>,
) {
    let start = || {
        watcher(pods.clone(), watcher::Config::default())
            .default_backoff()
            .boxed()
    };
    let mut events = start();
    let mut listing = BTreeMap::new();
    let mut waiting: Vec<Relist> = Vec::new();
    let mut asking = true;
    loop {
        tokio::select! {
            asked = relists.recv(), if asking => match asked {
                Some(answer) => {
                    tracing::info!("a new report stream asked for a new pod list");
                    waiting.push(answer);
                    // The old stream drops here, so its next events cannot follow the new list.
                    events = start();
                }
                None => asking = false,
            },
            next = events.try_next() => {
                let event = match next {
                    Ok(Some(event)) => event,
                    Ok(None) => return,
                    Err(error) => {
                        tracing::warn!(%error, "the pod watcher failed; it lists again");
                        continue;
                    }
                };
                let listed = matches!(event, watcher::Event::InitDone);
                apply(&event, &owners, &mut listing, &running);
                if listed {
                    for answer in waiting.drain(..) {
                        let _ = answer.send(());
                    }
                }
            }
        }
    }
}

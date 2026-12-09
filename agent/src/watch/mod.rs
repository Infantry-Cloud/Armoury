//! The agent's cluster reads (Story 3.2): reflectors on ReplicaSets and Jobs resolve owner chains,
//! and a Pod watcher keeps the set of running containers. Only `list` and `watch` are used.

mod scope;

use std::{collections::BTreeMap, sync::Arc};

use agent_proto::v1::{Container, PodContainers};
use futures::{StreamExt, TryStreamExt};
use k8s_openapi::{
    api::{apps::v1::ReplicaSet, batch::v1::Job, core::v1::Pod},
    apimachinery::pkg::apis::meta::v1::{ObjectMeta, OwnerReference},
};
use kube::{
    Api, Resource, ResourceExt,
    runtime::{
        WatchStreamExt,
        reflector::{self, ObjectRef, Store},
        watcher,
    },
};
use tokio::sync::watch;

use scope::api;
pub use scope::namespace_from_env;

/// The running pods by UID; `None` on the channel until the first full list.
pub type Running = Arc<BTreeMap<String, PodContainers>>;

/// The owner stores that turn a pod's direct owner into its workload.
#[derive(Clone)]
pub struct Owners {
    replica_sets: Store<ReplicaSet>,
    jobs: Store<Job>,
}

impl Owners {
    pub fn new(replica_sets: Store<ReplicaSet>, jobs: Store<Job>) -> Self {
        Self { replica_sets, jobs }
    }

    /// `Deployment` above a ReplicaSet, `CronJob` above a Job, else the direct owner; a bare pod is
    /// its own workload. An owner not in its store yet gives the direct owner.
    pub fn workload(&self, pod: &Pod) -> (String, String) {
        let namespace = pod.namespace().unwrap_or_default();
        let Some(owner) = controller(pod.owner_references()) else {
            return ("Pod".to_owned(), pod.name_any());
        };
        // The group counts too: another group's `Job` (Volcano) must not take a `batch/v1` Job's owner.
        let above = match (owner.api_version.as_str(), owner.kind.as_str()) {
            ("apps/v1", "ReplicaSet") => self
                .replica_sets
                .get(&ObjectRef::new(&owner.name).within(&namespace))
                .and_then(|set| controller(set.owner_references()).cloned()),
            ("batch/v1", "Job") => self
                .jobs
                .get(&ObjectRef::new(&owner.name).within(&namespace))
                .and_then(|job| controller(job.owner_references()).cloned()),
            _ => None,
        };
        let top = above.as_ref().unwrap_or(owner);
        (top.kind.clone(), top.name.clone())
    }
}

/// The managing owner; the first owner when none is marked as the controller.
fn controller(owners: &[OwnerReference]) -> Option<&OwnerReference> {
    owners
        .iter()
        .find(|owner| owner.controller == Some(true))
        .or_else(|| owners.first())
}

/// The pod's running containers at its workload; `None` when none runs.
pub fn running(pod: &Pod, owners: &Owners) -> Option<PodContainers> {
    let uid = pod.uid()?;
    // Init containers count too: a native sidecar (`restartPolicy: Always`) runs for the pod's life.
    let spec_images: BTreeMap<&str, &str> = pod
        .spec
        .iter()
        .flat_map(|spec| {
            let regular = (spec.containers.iter())
                .chain(spec.init_containers.iter().flatten())
                .map(|container| (container.name.as_str(), container.image.as_deref()));
            let ephemeral = (spec.ephemeral_containers.iter().flatten())
                .map(|container| (container.name.as_str(), container.image.as_deref()));
            regular.chain(ephemeral)
        })
        .filter_map(|(name, image)| Some((name, image?)))
        .collect();
    let containers: Vec<Container> = pod
        .status
        .iter()
        .flat_map(|status| {
            [
                &status.container_statuses,
                &status.init_container_statuses,
                &status.ephemeral_container_statuses,
            ]
        })
        .flatten()
        .flatten()
        .filter(|status| {
            status
                .state
                .as_ref()
                .is_some_and(|state| state.running.is_some())
        })
        .map(|status| {
            let digest = digest(&status.image_id);
            Container {
                name: status.name.clone(),
                // The reference as the pod spec names it; the runtime's form when the spec has none.
                image: spec_images
                    .get(status.name.as_str())
                    .map_or_else(|| status.image.clone(), |image| (*image).to_owned()),
                unresolved: digest.is_none(),
                digest: digest.unwrap_or_default(),
                ..Default::default()
            }
        })
        .collect();
    if containers.is_empty() {
        return None;
    }
    let (workload_kind, workload_name) = owners.workload(pod);
    Some(PodContainers {
        pod_uid: uid,
        namespace: pod.namespace().unwrap_or_default(),
        pod: pod.name_any(),
        workload_kind,
        workload_name,
        containers,
        ..Default::default()
    })
}

/// The digest in an `imageID` such as `registry/repo@sha256:<hex>`; a bare image ID is no digest.
pub fn digest(image_id: &str) -> Option<String> {
    let (_, digest) = image_id.rsplit_once('@')?;
    let hex = digest.strip_prefix("sha256:")?;
    let valid = hex.len() == 64 && hex.bytes().all(|byte| byte.is_ascii_hexdigit());
    valid.then(|| digest.to_ascii_lowercase())
}

/// Watches ReplicaSets and Jobs first, then Pods (in `namespace`, or all), and publishes the
/// running set at each full list and each change. Runs for ever; the watchers retry with backoff.
pub async fn run(
    client: kube::Client,
    namespace: Option<String>,
    running: watch::Sender<Option<Running>>,
) {
    let namespace = namespace.as_deref();
    // The stores keep only the metadata that owner resolution reads, so a large cluster fits.
    let (replica_sets, writer) = reflector::store();
    tokio::spawn(reflect::<ReplicaSet>(
        api(client.clone(), namespace),
        writer,
        |set| {
            (set.spec, set.status) = (None, None);
            slim(&mut set.metadata);
        },
    ));
    let (jobs, writer) = reflector::store();
    tokio::spawn(reflect::<Job>(
        api(client.clone(), namespace),
        writer,
        |job| {
            (job.spec, job.status) = (None, None);
            slim(&mut job.metadata);
        },
    ));
    // The owner stores sync first, so the first snapshot has the full chain.
    if replica_sets.wait_until_ready().await.is_err() || jobs.wait_until_ready().await.is_err() {
        tracing::error!("an owner watcher stopped before its first list");
        return;
    }
    let owners = Owners::new(replica_sets, jobs);
    let pods: Api<Pod> = api(client, namespace);
    let mut events = watcher(pods, watcher::Config::default())
        .default_backoff()
        .boxed();
    let mut listing = BTreeMap::new();
    loop {
        let event = match events.try_next().await {
            Ok(Some(event)) => event,
            Ok(None) => return,
            Err(error) => {
                tracing::warn!(%error, "the pod watcher failed; it lists again");
                continue;
            }
        };
        apply(&event, &owners, &mut listing, &running);
    }
}

/// One pod event: a full list is collected and published at its end; a change is published at once.
fn apply(
    event: &watcher::Event<Pod>,
    owners: &Owners,
    listing: &mut BTreeMap<String, PodContainers>,
    running: &watch::Sender<Option<Running>>,
) {
    match event {
        watcher::Event::Init => listing.clear(),
        watcher::Event::InitApply(pod) => {
            if let Some(found) = self::running(pod, owners) {
                listing.insert(found.pod_uid.clone(), found);
            }
        }
        watcher::Event::InitDone => {
            tracing::info!(pods = listing.len(), "running pods listed");
            running.send_replace(Some(Arc::new(std::mem::take(listing))));
        }
        watcher::Event::Apply(pod) => {
            let found = self::running(pod, owners);
            running.send_if_modified(|current| change(current, pod, found));
        }
        watcher::Event::Delete(pod) => {
            running.send_if_modified(|current| change(current, pod, None));
        }
    }
}

/// Sets or removes the pod's entry; true when the set changed.
fn change(current: &mut Option<Running>, pod: &Pod, found: Option<PodContainers>) -> bool {
    let (Some(set), Some(uid)) = (current.as_mut(), pod.uid()) else {
        return false;
    };
    if set.get(&uid) == found.as_ref() {
        return false;
    }
    // ponytail: the reporter holds a clone, so this copies the set, O(pods) per pod change;
    // upgrade path: send the changed pod on a channel and keep the map in the reporter.
    let set = Arc::make_mut(set);
    match found {
        Some(found) => set.insert(uid, found),
        None => set.remove(&uid),
    };
    true
}

/// Keeps the name, namespace and owners that owner resolution reads, and the UID and resource
/// version that identify the object; drops labels, annotations and managed fields.
fn slim(metadata: &mut ObjectMeta) {
    *metadata = ObjectMeta {
        name: metadata.name.take(),
        namespace: metadata.namespace.take(),
        uid: metadata.uid.take(),
        resource_version: metadata.resource_version.take(),
        owner_references: metadata.owner_references.take(),
        ..ObjectMeta::default()
    };
}

/// Keeps one owner store current, for ever, with each object cut down by `strip`.
async fn reflect<K>(api: Api<K>, writer: reflector::store::Writer<K>, strip: fn(&mut K))
where
    K: Resource + Clone + std::fmt::Debug + serde::de::DeserializeOwned + Send + Sync + 'static,
    K::DynamicType: Default + Eq + std::hash::Hash + Clone,
{
    let stream = watcher(api, watcher::Config::default())
        .default_backoff()
        .modify(strip)
        .reflect(writer)
        .applied_objects();
    let mut stream = std::pin::pin!(stream);
    while let Some(result) = stream.next().await {
        if let Err(error) = result {
            tracing::warn!(%error, kind = %K::kind(&K::DynamicType::default()), "an owner watcher failed; it lists again");
        }
    }
}

#[cfg(test)]
mod change_tests;
#[cfg(test)]
mod list_tests;
#[cfg(test)]
mod tests;

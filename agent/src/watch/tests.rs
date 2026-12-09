//! Story 3.2 (AC 2, AC 7): owner chains and digests, and the objects that the watch tests share.

use k8s_openapi::api::{apps::v1::ReplicaSet, batch::v1::Job, core::v1::Pod};
use kube::runtime::{reflector, watcher};
use serde_json::{Value, json};

use super::*;

pub(super) const HEX: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

pub(super) type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The managing owner `kind`/`name`, with the group version of that kind.
pub(super) fn owner(kind: &str, name: &str) -> Value {
    let api_version = match kind {
        "ReplicaSet" | "Deployment" | "StatefulSet" => "apps/v1",
        "Job" | "CronJob" => "batch/v1",
        _ => "v1",
    };
    owner_in(api_version, kind, name)
}

fn owner_in(api_version: &str, kind: &str, name: &str) -> Value {
    json!({"apiVersion": api_version, "kind": kind, "name": name, "uid": format!("uid-{name}"), "controller": true})
}

/// An owner reference with the given `controller` flag (`None`: no flag).
fn flagged(kind: &str, name: &str, controller: Option<bool>) -> Value {
    let mut reference = owner(kind, name);
    match (controller, reference.as_object_mut()) {
        (None, Some(fields)) => _ = fields.remove("controller"),
        _ => reference["controller"] = json!(controller),
    }
    reference
}

pub(super) fn object(kind: &str, name: &str, owners: &[Value]) -> Value {
    json!({
        "metadata": {"name": name, "namespace": "shop", "uid": format!("uid-{name}"), "ownerReferences": owners},
        "kind": kind,
    })
}

/// A pod with one container per `(name, imageID, running)`.
pub(super) fn pod(name: &str, owners: &[Value], containers: &[(&str, &str, bool)]) -> Value {
    let mut pod = object("Pod", name, owners);
    pod["spec"] = json!({"containers": containers.iter().map(|(name, _, _)| json!({
        "name": name, "image": format!("registry.example/{name}:1"),
    })).collect::<Vec<_>>()});
    pod["status"] = json!({"containerStatuses": containers.iter().map(|(name, image_id, running)| json!({
        "name": name,
        "image": format!("registry.example/{name}:1"),
        "imageID": image_id,
        "ready": running,
        "restartCount": 0,
        "state": if *running { json!({"running": {}}) } else { json!({"waiting": {"reason": "ContainerCreating"}}) },
    })).collect::<Vec<_>>()});
    pod
}

pub(super) fn owners() -> Result<Owners, serde_json::Error> {
    let (replica_sets, mut writer) = reflector::store::<ReplicaSet>();
    let set: ReplicaSet = serde_json::from_value(object(
        "ReplicaSet",
        "web-7d9f",
        &[owner("Deployment", "web")],
    ))?;
    writer.apply_watcher_event(&watcher::Event::Apply(set));
    let (jobs, mut writer) = reflector::store::<Job>();
    let job: Job =
        serde_json::from_value(object("Job", "report-28911", &[owner("CronJob", "report")]))?;
    writer.apply_watcher_event(&watcher::Event::Apply(job));
    Ok(Owners::new(replica_sets, jobs))
}

#[test]
fn owners_resolve_to_their_workload() -> TestResult {
    let owners = owners()?;
    let digest = format!("registry.example/app@sha256:{HEX}");
    let running = [("app", digest.as_str(), true)];
    for (owned_by, workload) in [
        (vec![owner("ReplicaSet", "web-7d9f")], ("Deployment", "web")),
        (vec![owner("Job", "report-28911")], ("CronJob", "report")),
        (vec![], ("Pod", "the-pod")),
        // Not in the store yet: the direct owner.
        (
            vec![owner("ReplicaSet", "api-55c")],
            ("ReplicaSet", "api-55c"),
        ),
        (
            vec![owner("StatefulSet", "cache")],
            ("StatefulSet", "cache"),
        ),
        // The controller decides, not the order of the owners, whether the other is marked or not.
        (
            vec![
                flagged("StatefulSet", "cache", Some(false)),
                owner("ReplicaSet", "web-7d9f"),
            ],
            ("Deployment", "web"),
        ),
        (
            vec![
                flagged("StatefulSet", "cache", None),
                owner("ReplicaSet", "web-7d9f"),
            ],
            ("Deployment", "web"),
        ),
        // Without a controller, the first owner manages the pod.
        (
            vec![flagged("Job", "report-28911", None)],
            ("CronJob", "report"),
        ),
        (
            vec![
                flagged("Job", "report-28911", None),
                flagged("StatefulSet", "cache", None),
            ],
            ("CronJob", "report"),
        ),
        // A `Job` of another API group with the name of a stored `batch/v1` Job: its direct owner.
        (
            vec![owner_in("batch.volcano.sh/v1alpha1", "Job", "report-28911")],
            ("Job", "report-28911"),
        ),
    ] {
        let owned: Pod = serde_json::from_value(pod("the-pod", &owned_by, &running))?;
        let found = super::running(&owned, &owners).ok_or("a running pod")?;
        assert_eq!(
            (found.workload_kind.as_str(), found.workload_name.as_str()),
            workload,
            "{owned_by:?}"
        );
        assert_eq!(
            (found.namespace.as_str(), found.pod.as_str()),
            ("shop", "the-pod")
        );
    }
    Ok(())
}

#[test]
fn a_container_without_a_digest_is_unresolved() -> TestResult {
    let owners = owners()?;
    let resolved = format!("docker-pullable://registry.example/app@sha256:{HEX}");
    let bare_id = format!("sha256:{HEX}");
    let mixed: Pod = serde_json::from_value(pod(
        "mixed",
        &[],
        &[
            ("app", &resolved, true),
            ("bare", &bare_id, true),
            ("empty", "", true),
            ("waiting", &resolved, false),
        ],
    ))?;
    let found = super::running(&mixed, &owners).ok_or("a running pod")?;
    let shown: Vec<(&str, &str, &str, bool)> = found
        .containers
        .iter()
        .map(|c| {
            (
                c.name.as_str(),
                c.image.as_str(),
                c.digest.as_str(),
                c.unresolved,
            )
        })
        .collect();
    let digest = format!("sha256:{HEX}");
    assert_eq!(
        shown,
        [
            ("app", "registry.example/app:1", digest.as_str(), false),
            ("bare", "registry.example/bare:1", "", true),
            ("empty", "registry.example/empty:1", "", true),
        ],
        "a waiting container is not running; no running container is dropped"
    );
    let idle: Pod = serde_json::from_value(pod("idle", &[], &[("app", &resolved, false)]))?;
    assert_eq!(
        super::running(&idle, &owners),
        None,
        "a pod with nothing running"
    );
    Ok(())
}

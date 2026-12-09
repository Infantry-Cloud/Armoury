//! Story 3.2 (AC 2, AC 7): owner chains, digests and the first list, against a mocked kube API.

use std::time::Duration;

use k8s_openapi::api::{apps::v1::ReplicaSet, batch::v1::Job, core::v1::Pod};
use kube::runtime::{reflector, watcher};
use serde_json::{Value, json};

use super::*;

pub(super) const HEX: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

pub(super) type TestResult = Result<(), Box<dyn std::error::Error>>;

fn owner(kind: &str, name: &str) -> Value {
    json!({"apiVersion": "v1", "kind": kind, "name": name, "uid": format!("uid-{name}"), "controller": true})
}

fn object(kind: &str, name: &str, owners: &[Value]) -> Value {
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

/// A list answer of `kind` with `items`.
fn list(kind: &str, items: Vec<Value>) -> Vec<u8> {
    json!({"apiVersion": "v1", "kind": kind, "metadata": {"resourceVersion": "1"}, "items": items})
        .to_string()
        .into_bytes()
}

#[tokio::test]
async fn a_mocked_api_lists_the_running_containers() -> TestResult {
    let digest = format!("registry.example/app@sha256:{HEX}");
    let pods = vec![
        pod(
            "web-7d9f-abcde",
            &[owner("ReplicaSet", "web-7d9f")],
            &[("app", &digest, true)],
        ),
        pod(
            "report-28911-xyz",
            &[owner("Job", "report-28911")],
            &[("run", "", true)],
        ),
        pod("pending", &[], &[("app", &digest, false)]),
    ];
    let (replica_set, job) = (
        object("ReplicaSet", "web-7d9f", &[owner("Deployment", "web")]),
        object("Job", "report-28911", &[owner("CronJob", "report")]),
    );
    let service = tower::service_fn(move |request: http::Request<kube::client::Body>| {
        let (path, query) = (
            request.uri().path().to_owned(),
            request.uri().query().unwrap_or_default().to_owned(),
        );
        let answer = match path.as_str() {
            "/apis/apps/v1/namespaces/shop/replicasets" => {
                Some(list("ReplicaSetList", vec![replica_set.clone()]))
            }
            "/apis/batch/v1/namespaces/shop/jobs" => Some(list("JobList", vec![job.clone()])),
            "/api/v1/namespaces/shop/pods" => Some(list("PodList", pods.clone())),
            _ => None,
        };
        let method = request.method().clone();
        async move {
            // A watch never answers, so the watchers sit still after their first list.
            if query.contains("watch=true") {
                std::future::pending::<()>().await;
            }
            assert_eq!(method, http::Method::GET, "the agent only reads");
            let body = answer.ok_or_else(|| format!("unexpected request {path}"))?;
            http::Response::builder()
                .header("content-type", "application/json")
                .body(kube::client::Body::from(body))
                .map_err(|error| error.to_string())
        }
    });
    let client = kube::Client::new(service, "shop");
    let (sender, mut receiver) = tokio::sync::watch::channel(None);
    let task = tokio::spawn(run(client, Some("shop".to_owned()), sender));
    let listed =
        tokio::time::timeout(Duration::from_secs(10), receiver.wait_for(Option::is_some)).await;
    let running = listed??.clone().ok_or("a first list")?;
    task.abort();
    let shown: Vec<(String, String, String, bool)> = running
        .values()
        .flat_map(|pod| {
            pod.containers.iter().map(|container| {
                (
                    format!("{}/{}", pod.namespace, pod.pod),
                    format!("{}/{}", pod.workload_kind, pod.workload_name),
                    container.name.clone(),
                    container.unresolved,
                )
            })
        })
        .collect();
    let line = |place: &str, workload: &str, name: &str, unresolved| {
        (
            place.to_owned(),
            workload.to_owned(),
            name.to_owned(),
            unresolved,
        )
    };
    assert_eq!(
        shown,
        [
            line("shop/report-28911-xyz", "CronJob/report", "run", true),
            line("shop/web-7d9f-abcde", "Deployment/web", "app", false),
        ]
    );
    Ok(())
}

//! Story 3.2 (AC 2): sidecar and debug containers, and pod changes after the first list.

use std::collections::BTreeMap;

use k8s_openapi::api::core::v1::Pod;
use kube::runtime::watcher;
use serde_json::json;
use tokio::sync::watch;

use agent_proto::v1::PodContainers;

use super::{
    Running, apply,
    tests::{HEX, TestResult, owners, pod},
};

#[test]
fn a_running_sidecar_or_debug_container_is_reported() -> TestResult {
    let digest = format!("registry.example/x@sha256:{HEX}");
    let mut sidecar = pod("meshed", &[], &[("app", &digest, true)]);
    let state = |running: bool| {
        if running {
            json!({"running": {}})
        } else {
            json!({"terminated": {"exitCode": 0}})
        }
    };
    let status = |name: &str, running: bool| json!({"name": name, "image": "", "imageID": digest, "ready": running, "restartCount": 0, "state": state(running)});
    sidecar["spec"]["initContainers"] = json!([{"name": "setup", "image": "registry.example/setup:1"}, {"name": "proxy", "image": "registry.example/proxy:1", "restartPolicy": "Always"}]);
    sidecar["spec"]["ephemeralContainers"] =
        json!([{"name": "debug", "image": "registry.example/debug:1"}]);
    sidecar["status"]["initContainerStatuses"] =
        json!([status("setup", false), status("proxy", true)]);
    sidecar["status"]["ephemeralContainerStatuses"] = json!([status("debug", true)]);
    let found =
        super::running(&serde_json::from_value(sidecar)?, &owners()?).ok_or("a running pod")?;
    let shown: Vec<(&str, &str)> = (found.containers.iter())
        .map(|c| (c.name.as_str(), c.image.as_str()))
        .collect();
    assert_eq!(
        shown,
        [
            ("app", "registry.example/app:1"),
            ("proxy", "registry.example/proxy:1"),
            ("debug", "registry.example/debug:1")
        ],
        "a finished init container is not running"
    );
    Ok(())
}

/// The pods of a published set, each as `uid: container@digest ...`.
fn pods(set: Option<Running>) -> Option<Vec<String>> {
    let line = |(uid, pod): (&String, &PodContainers)| {
        let containers: Vec<String> = (pod.containers.iter())
            .map(|c| format!("{}@{}", c.name, c.digest))
            .collect();
        format!("{uid}: {}", containers.join(" "))
    };
    set.map(|set| set.iter().map(line).collect())
}

#[test]
fn a_change_after_the_first_list_updates_the_running_set() -> TestResult {
    let (owners, digest) = (owners()?, format!("registry.example/x@sha256:{HEX}"));
    let moved_hex = "f".repeat(64);
    let moved = format!("registry.example/x@sha256:{moved_hex}");
    let pod_with =
        |name: &str, containers: &[(&str, &str, bool)]| -> Result<Pod, serde_json::Error> {
            serde_json::from_value(pod(name, &[], containers))
        };
    let pod_of = |name: &str, running: bool| pod_with(name, &[("app", digest.as_str(), running)]);
    let (sender, mut published) = watch::channel(None);
    let mut listing = BTreeMap::new();
    let mut publish = |event: watcher::Event<Pod>| -> Option<Running> {
        apply(&event, &owners, &mut listing, &sender);
        let changed = published.has_changed().unwrap_or(false);
        changed
            .then(|| published.borrow_and_update().clone())
            .flatten()
    };
    let uids = |set: Option<Running>| set.map(|set| set.keys().cloned().collect::<Vec<_>>());
    assert_eq!(
        uids(publish(watcher::Event::Apply(pod_of("early", true)?))),
        None,
        "nothing before the first list"
    );
    publish(watcher::Event::Init);
    assert_eq!(
        uids(publish(watcher::Event::InitApply(pod_of("a", true)?))),
        None,
        "a list publishes at its end"
    );
    assert_eq!(
        uids(publish(watcher::Event::InitDone)),
        Some(vec!["uid-a".to_owned()])
    );
    assert_eq!(
        uids(publish(watcher::Event::Apply(pod_of("b", true)?))),
        Some(vec!["uid-a".to_owned(), "uid-b".to_owned()])
    );
    assert_eq!(
        uids(publish(watcher::Event::Apply(pod_of("b", true)?))),
        None,
        "the same pod again is no change"
    );
    // A listed pod whose containers change: a new digest, then a second container.
    let (old, new) = (
        format!("app@sha256:{HEX}"),
        format!("app@sha256:{moved_hex}"),
    );
    let rolled = pod_with("b", &[("app", moved.as_str(), true)])?;
    assert_eq!(
        pods(publish(watcher::Event::Apply(rolled))),
        Some(vec![format!("uid-a: {old}"), format!("uid-b: {new}")]),
        "the same pod on a new digest is a change"
    );
    let grown = pod_with(
        "b",
        &[("app", moved.as_str(), true), ("log", moved.as_str(), true)],
    )?;
    assert_eq!(
        pods(publish(watcher::Event::Apply(grown))),
        Some(vec![
            format!("uid-a: {old}"),
            format!("uid-b: {new} log@sha256:{moved_hex}")
        ]),
        "a second container is a change"
    );
    // A list again (after a watch failure) replaces the set: b is gone, with no delete event.
    publish(watcher::Event::Init);
    assert_eq!(
        uids(publish(watcher::Event::InitApply(pod_of("a", true)?))),
        None
    );
    assert_eq!(
        uids(publish(watcher::Event::InitDone)),
        Some(vec!["uid-a".to_owned()]),
        "only the pods of the new list remain"
    );
    assert_eq!(
        uids(publish(watcher::Event::Apply(pod_of("b", true)?))),
        Some(vec!["uid-a".to_owned(), "uid-b".to_owned()])
    );
    assert_eq!(
        uids(publish(watcher::Event::Apply(pod_of("a", false)?))),
        Some(vec!["uid-b".to_owned()]),
        "nothing runs in a"
    );
    assert_eq!(
        uids(publish(watcher::Event::Delete(pod_of("b", true)?))),
        Some(vec![])
    );
    Ok(())
}

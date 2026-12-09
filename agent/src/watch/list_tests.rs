//! Story 3.2 (AC 2, AC 7): the first list against a mocked kube API, in namespace scope and in
//! cluster scope.

use std::time::Duration;

use serde_json::{Value, json};

use super::{
    run,
    tests::{HEX, TestResult, object, owner, pod},
};

/// A list answer of `kind` with `items`.
pub(super) fn list(kind: &str, items: Vec<Value>) -> Vec<u8> {
    json!({"apiVersion": "v1", "kind": kind, "metadata": {"resourceVersion": "1"}, "items": items})
        .to_string()
        .into_bytes()
}

/// One running container as `(namespace/pod, kind/workload, container, unresolved)`.
type Line = (String, String, String, bool);

fn line(place: &str, workload: &str, name: &str, unresolved: bool) -> Line {
    (
        place.to_owned(),
        workload.to_owned(),
        name.to_owned(),
        unresolved,
    )
}

/// The first running set that `run` publishes in `namespace` (`None`: the cluster), against an API
/// that answers each path of `lists` and nothing else.
async fn first_list(
    namespace: Option<&str>,
    lists: Vec<(&'static str, Vec<u8>)>,
) -> Result<Vec<Line>, Box<dyn std::error::Error>> {
    let service = tower::service_fn(move |request: http::Request<kube::client::Body>| {
        let (path, query) = (
            request.uri().path().to_owned(),
            request.uri().query().unwrap_or_default().to_owned(),
        );
        let answer = (lists.iter())
            .find(|(listed, _)| *listed == path)
            .map(|(_, answer)| answer.clone());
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
    let (_relists, asked) = tokio::sync::mpsc::channel(1);
    let task = tokio::spawn(run(client, namespace.map(str::to_owned), sender, asked));
    let listed =
        tokio::time::timeout(Duration::from_secs(10), receiver.wait_for(Option::is_some)).await;
    let running = listed??.clone().ok_or("a first list")?;
    task.abort();
    let shown = running.values().flat_map(|pod| {
        pod.containers.iter().map(|container| {
            (
                format!("{}/{}", pod.namespace, pod.pod),
                format!("{}/{}", pod.workload_kind, pod.workload_name),
                container.name.clone(),
                container.unresolved,
            )
        })
    });
    Ok(shown.collect())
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
    let lists = vec![
        (
            "/apis/apps/v1/namespaces/shop/replicasets",
            list("ReplicaSetList", vec![replica_set]),
        ),
        (
            "/apis/batch/v1/namespaces/shop/jobs",
            list("JobList", vec![job]),
        ),
        ("/api/v1/namespaces/shop/pods", list("PodList", pods)),
    ];
    assert_eq!(
        first_list(Some("shop"), lists).await?,
        [
            line("shop/report-28911-xyz", "CronJob/report", "run", true),
            line("shop/web-7d9f-abcde", "Deployment/web", "app", false),
        ]
    );
    Ok(())
}

#[tokio::test]
async fn cluster_scope_resolves_each_pod_to_the_workload_of_its_own_namespace() -> TestResult {
    let digest = format!("registry.example/app@sha256:{HEX}");
    let within = |namespace: &str, mut object: Value| {
        object["metadata"]["namespace"] = json!(namespace);
        object
    };
    let web = |name: &str| {
        pod(
            name,
            &[owner("ReplicaSet", "web-7d9f")],
            &[("app", &digest, true)],
        )
    };
    // One ReplicaSet name in two namespaces, under two Deployments.
    let set =
        |deployment: &str| object("ReplicaSet", "web-7d9f", &[owner("Deployment", deployment)]);
    let lists = vec![
        (
            "/api/v1/pods",
            list(
                "PodList",
                vec![web("web-shop"), within("bank", web("web-bank"))],
            ),
        ),
        (
            "/apis/apps/v1/replicasets",
            list(
                "ReplicaSetList",
                vec![set("shop-web"), within("bank", set("bank-web"))],
            ),
        ),
        ("/apis/batch/v1/jobs", list("JobList", vec![])),
    ];
    assert_eq!(
        first_list(None, lists).await?,
        [
            line("bank/web-bank", "Deployment/bank-web", "app", false),
            line("shop/web-shop", "Deployment/shop-web", "app", false),
        ]
    );
    Ok(())
}

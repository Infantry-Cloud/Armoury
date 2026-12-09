//! Story 3.3 (AC 1): a relist request lists the pods again against a mocked kube API, and its answer
//! comes only after the new list is on the running channel.

use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use tokio::sync::{mpsc, oneshot, watch};

use super::{
    list_tests::list,
    run,
    tests::{HEX, TestResult, pod},
};

const WITHIN: Duration = Duration::from_secs(10);

/// The pod names of a published running set, sorted.
fn names(running: Option<&super::Running>) -> Vec<String> {
    running
        .map(|set| set.values().map(|pod| pod.pod.clone()).collect())
        .unwrap_or_default()
}

#[tokio::test]
async fn a_relist_publishes_a_new_list_that_no_watch_event_announced() -> TestResult {
    let digest = format!("registry.example/app@sha256:{HEX}");
    let running_pod = |name: &str| pod(name, &[], &[("app", &digest, true)]);
    let lists = [
        list("PodList", vec![running_pod("before")]),
        list("PodList", vec![running_pod("after"), running_pod("new")]),
    ];
    let pod_lists = Arc::new(AtomicUsize::new(0));
    let counted = pod_lists.clone();
    let service = tower::service_fn(move |request: http::Request<kube::client::Body>| {
        let (path, query) = (
            request.uri().path().to_owned(),
            request.uri().query().unwrap_or_default().to_owned(),
        );
        let answer = match path.as_str() {
            "/api/v1/namespaces/shop/pods" if !query.contains("watch=true") => {
                let index = counted.fetch_add(1, Ordering::SeqCst).min(1);
                Some(lists[index].clone())
            }
            "/apis/apps/v1/namespaces/shop/replicasets" => Some(list("ReplicaSetList", vec![])),
            "/apis/batch/v1/namespaces/shop/jobs" => Some(list("JobList", vec![])),
            _ => None,
        };
        async move {
            // No watch ever answers: the only way to see the change is a new list.
            if query.contains("watch=true") {
                std::future::pending::<()>().await;
            }
            let body = answer.ok_or_else(|| format!("unexpected request {path}"))?;
            http::Response::builder()
                .header("content-type", "application/json")
                .body(kube::client::Body::from(body))
                .map_err(|error| error.to_string())
        }
    });
    let client = kube::Client::new(service, "shop");
    let (sender, mut receiver) = watch::channel(None);
    let (relists, asked) = mpsc::channel(1);
    let task = tokio::spawn(run(client, Some("shop".to_owned()), sender, asked));

    tokio::time::timeout(WITHIN, receiver.wait_for(Option::is_some)).await??;
    assert_eq!(names(receiver.borrow_and_update().as_ref()), ["before"]);
    assert_eq!(pod_lists.load(Ordering::SeqCst), 1, "one list so far");

    let (answer, listed) = oneshot::channel();
    relists.send(answer).await?;
    tokio::time::timeout(WITHIN, listed).await??;
    assert_eq!(
        pod_lists.load(Ordering::SeqCst),
        2,
        "the relist lists again"
    );
    assert_eq!(
        names(receiver.borrow_and_update().as_ref()),
        ["after", "new"],
        "the new list is published before the answer"
    );
    task.abort();
    Ok(())
}

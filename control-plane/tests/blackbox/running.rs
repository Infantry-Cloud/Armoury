//! Story 3.2 helpers: the `Report` messages (read from `agent.proto` at run time) and the
//! cluster's running inventory as `listClusterContainers` shows it.

use std::time::Duration;

use prost::Message;
use prost_reflect::DynamicMessage;
use serde_json::{Value, json};

use super::{
    Server, TestResult,
    agent_messages::descriptor,
    agent_stream::WITHIN,
    clusters::{Agent, CLUSTERS, Plane},
};

/// A `Report` from its JSON form; an unknown field is an error, so a renamed field fails here.
pub fn encode_report(report: &Value) -> TestResult<Vec<u8>> {
    let message = DynamicMessage::deserialize(descriptor("Report")?, report.clone())
        .map_err(|error| format!("Report {report}: {error}"))?;
    Ok(message.encode_to_vec())
}

/// A running container with its digest, or without one (`unresolved`).
pub fn container(name: &str, image: &str, digest: Option<&str>) -> Value {
    json!({
        "name": name,
        "image": image,
        "digest": digest.unwrap_or_default(),
        "unresolved": digest.is_none(),
    })
}

/// A pod and its running containers, with the workload that its owner chain resolved to.
pub fn pod(
    uid: &str,
    namespace: &str,
    name: &str,
    workload: (&str, &str),
    containers: &[Value],
) -> Value {
    json!({
        "pod_uid": uid,
        "namespace": namespace,
        "pod": name,
        "workload_kind": workload.0,
        "workload_name": workload.1,
        "containers": containers,
    })
}

/// A one-container pod `uid` of the Deployment `uid` in `shop`, running `image` at the digest of `seed`.
pub fn deployment_pod(uid: &str, image: &str, seed: &str) -> Value {
    let digest = digest_of(seed);
    pod(
        uid,
        "shop",
        uid,
        ("Deployment", uid),
        &[container("app", image, Some(&digest))],
    )
}

/// A snapshot of the one pod `name` of the Deployment `name`.
pub fn one_deployment(name: &str) -> Value {
    snapshot(&[deployment_pod(name, "registry.example/web:1", name)])
}

/// A snapshot of `count` pods, each within the limits of a stored text: only their number sets its size.
/// `uid` names each pod's UID from its index; one UID for all stores one row (the last one wins).
pub fn many_pods(count: usize, uid: fn(usize) -> String) -> Value {
    let image = format!("registry.example/{}:1", "a".repeat(4_000));
    let containers = [container("main", &image, Some(&digest_of("many")))];
    let each = |index| {
        let name = format!("many-{index}");
        pod(&uid(index), "default", &name, ("Pod", "many"), &containers)
    };
    snapshot(&(0..count).map(each).collect::<Vec<Value>>())
}

pub fn snapshot(pods: &[Value]) -> Value {
    json!({ "snapshot": { "pods": pods } })
}

pub fn delta(upserted: &[Value], removed_pod_uids: &[&str]) -> Value {
    json!({ "delta": { "upserted": upserted, "removed_pod_uids": removed_pod_uids } })
}

pub fn heartbeat() -> Value {
    json!({ "heartbeat": {} })
}

/// A digest of the form the agent reads from `imageID`.
pub fn digest_of(seed: &str) -> String {
    use sha2::{Digest, Sha256};
    format!("sha256:{}", hex::encode(Sha256::digest(seed.as_bytes())))
}

/// `listClusterContainers`: every page of the cluster's running rows.
#[derive(Debug)]
pub struct Inventory {
    pub rows: Vec<Value>,
    pub last_heartbeat_at: Value,
    pub stale_as_of: Value,
}

impl Inventory {
    /// Each row as `namespace/pod/container workload_kind/workload_name image digest unresolved`, sorted.
    pub fn lines(&self) -> Vec<String> {
        let mut lines: Vec<String> = self.rows.iter().map(line).collect();
        lines.sort();
        lines
    }
}

pub fn line(row: &Value) -> String {
    let text = |field: &str| row[field].as_str().unwrap_or("<none>").to_owned();
    format!(
        "{}/{}/{} {}/{} {} {} {}",
        text("namespace"),
        text("pod"),
        text("container"),
        text("workload_kind"),
        text("workload_name"),
        text("image"),
        text("digest"),
        row["unresolved"]
    )
}

/// The expected rows as `Inventory::lines` gives them: place, workload, image and digest (none: unresolved).
pub fn expected_lines(expected: &[(&str, &str, &str, Option<&str>)]) -> Vec<String> {
    let mut lines: Vec<String> = expected
        .iter()
        .map(|(place, workload, image, digest)| {
            let (digest, unresolved) = match digest {
                Some(digest) => (*digest, false),
                None => ("<none>", true),
            };
            format!("{place} {workload} {image} {digest} {unresolved}")
        })
        .collect();
    lines.sort();
    lines
}

/// The rows a page that `Server::running` asks for: small, so each test reads several pages.
const PAGE: usize = 2;

impl Server {
    /// `GET /api/v1/clusters/{id}/containers` with `PAGE` rows a page, following `page.next_cursor`.
    pub fn running(
        &self,
        cookie: &str,
        id: &str,
        namespace: Option<&str>,
    ) -> TestResult<Inventory> {
        let mut rows = Vec::new();
        let mut cursor: Option<String> = None;
        for _ in 0..50 {
            let mut path = format!("{CLUSTERS}/{id}/containers?limit={PAGE}");
            if let Some(namespace) = namespace {
                path.push_str(&format!("&namespace={namespace}"));
            }
            if let Some(cursor) = &cursor {
                path.push_str(&format!("&cursor={cursor}"));
            }
            let response = self.json_call(cookie, "GET", &path, &Value::Null)?;
            if response.status != 200 {
                return Err(format!("GET {path}: {} {}", response.status, response.body).into());
            }
            let page = response.json()?;
            let items = page["items"]
                .as_array()
                .ok_or_else(|| format!("GET {path}: no items in {page}"))?;
            if items.len() > PAGE {
                return Err(
                    format!("GET {path}: {} rows above the limit {PAGE}", items.len()).into(),
                );
            }
            rows.extend(items.iter().cloned());
            cursor = page["page"]["next_cursor"].as_str().map(str::to_owned);
            if cursor.is_none() {
                return Ok(Inventory {
                    rows,
                    last_heartbeat_at: page["last_heartbeat_at"].clone(),
                    stale_as_of: page["stale_as_of"].clone(),
                });
            }
        }
        Err(format!("{CLUSTERS}/{id}/containers: more than 50 pages").into())
    }
}

impl Plane {
    /// The pod names of the cluster's running rows, sorted.
    pub fn pods(&self, agent: &Agent) -> TestResult<Vec<String>> {
        let rows = self.server.running(&self.admin, &agent.id, None)?.rows;
        let mut pods: Vec<String> = rows
            .iter()
            .map(|row| row["pod"].as_str().unwrap_or("<none>").to_owned())
            .collect();
        pods.sort();
        Ok(pods)
    }

    /// `last_heartbeat_at` of the cluster's running inventory; null before the first heartbeat.
    pub fn last_heartbeat(&self, agent: &Agent) -> TestResult<Value> {
        let inventory = self.server.running(&self.admin, &agent.id, None)?;
        Ok(inventory.last_heartbeat_at)
    }
}

/// Polls `check` until it gives a value; an error names `what` when `WITHIN` passes first.
pub async fn eventually<T>(
    what: &str,
    mut check: impl AsyncFnMut() -> TestResult<Option<T>>,
) -> TestResult<T> {
    let started = std::time::Instant::now();
    loop {
        if let Some(value) = check().await? {
            return Ok(value);
        }
        if started.elapsed() > WITHIN {
            return Err(format!("{what}: not within {WITHIN:?}").into());
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

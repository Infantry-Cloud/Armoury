//! A fake Kubernetes API for the agent: its version, the identity Secret (read and merge patch), and
//! the lists and watches of pods, ReplicaSets and Jobs. A test adds a pod, which every open pod
//! watch gets as an event.

use std::{
    collections::{BTreeMap, HashMap},
    convert::Infallible,
    net::SocketAddr,
    path::PathBuf,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, AtomicUsize, Ordering},
    },
    time::Instant,
};

use axum::{
    Json, Router,
    body::Body,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio_stream::{StreamExt, wrappers::UnboundedReceiverStream};

use crate::{TestResult, WITHIN, pki::Pair};

/// The namespace of the agent, from its kubeconfig context.
const NAMESPACE: &str = "armoury-agent";
/// The chart-made identity Secret (`ARMOURY_IDENTITY_SECRET` default).
const SECRET: &str = "armoury-agent-credentials";

#[derive(Default)]
struct Cluster {
    /// The identity Secret's `data`, base64 as the API holds it.
    secret: Mutex<BTreeMap<String, String>>,
    patches: AtomicUsize,
    pods: Mutex<Vec<Value>>,
    pod_lists: AtomicUsize,
    /// Each open watch; a pod watch gets the events, an owner watch only stays open.
    pod_watches: Mutex<Vec<mpsc::UnboundedSender<String>>>,
    owner_watches: Mutex<Vec<mpsc::UnboundedSender<String>>>,
    version: AtomicU64,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Kube {
    pub kubeconfig: PathBuf,
    cluster: Arc<Cluster>,
}

/// A pod `name` in the namespace `shop` with one running container at a digest.
pub fn pod(name: &str) -> Value {
    let image = format!("registry.example/{name}:1");
    let digest = format!("{:064x}", name.len());
    json!({
        "apiVersion": "v1",
        "kind": "Pod",
        "metadata": {"name": name, "namespace": "shop", "uid": format!("uid-{name}")},
        "spec": {"containers": [{"name": "app", "image": image}]},
        "status": {"containerStatuses": [{
            "name": "app",
            "image": image,
            "imageID": format!("registry.example/{name}@sha256:{digest}"),
            "ready": true,
            "restartCount": 0,
            "state": {"running": {}},
        }]},
    })
}

impl Kube {
    /// Serves on a free loopback port with `pods` running and writes the agent's kubeconfig.
    pub async fn start(pods: &[Value]) -> TestResult<Self> {
        let cluster = Arc::new(Cluster::default());
        cluster.version.store(10, Ordering::SeqCst);
        *locked(&cluster.pods) = pods.to_vec();
        let secret = format!("/api/v1/namespaces/{NAMESPACE}/secrets/{{name}}");
        let routes = Router::new()
            .route("/version", get(version))
            .route(&secret, get(read_secret).patch(patch_secret))
            .route("/api/v1/pods", get(pods_of))
            .route("/apis/apps/v1/replicasets", get(owners))
            .route("/apis/batch/v1/jobs", get(owners))
            .with_state(cluster.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let addr: SocketAddr = listener.local_addr()?;
        tokio::spawn(async move { axum::serve(listener, routes).await });
        let kubeconfig = std::env::temp_dir().join(format!("armoury-agent-kube-{}", addr.port()));
        let config = json!({
            "apiVersion": "v1",
            "kind": "Config",
            "clusters": [{"name": "test", "cluster": {"server": format!("http://{addr}")}}],
            "users": [{"name": "agent", "user": {"token": "test"}}],
            "contexts": [{
                "name": "test",
                "context": {"cluster": "test", "user": "agent", "namespace": NAMESPACE},
            }],
            "current-context": "test",
        });
        // JSON is YAML, so the kubeconfig needs no YAML writer.
        std::fs::write(&kubeconfig, config.to_string())?;
        Ok(Self {
            kubeconfig,
            cluster,
        })
    }

    /// Puts `identity` from `ca_der` into the Secret, as an earlier run of the agent stored it.
    pub fn store_identity(&self, identity: &Pair, ca_der: &[u8]) {
        let mut data = locked(&self.cluster.secret);
        data.insert("key".to_owned(), STANDARD.encode(&identity.key_der));
        let certificate = STANDARD.encode(&identity.certificate_der);
        data.insert("certificate".to_owned(), certificate);
        data.insert("ca".to_owned(), STANDARD.encode(ca_der));
    }

    /// The value of `key` in the identity Secret.
    pub fn stored(&self, key: &str) -> Option<Vec<u8>> {
        let data = locked(&self.cluster.secret);
        data.get(key).and_then(|value| STANDARD.decode(value).ok())
    }

    /// How many times the agent patched the identity Secret.
    pub fn patches(&self) -> usize {
        self.cluster.patches.load(Ordering::SeqCst)
    }

    /// Waits until the agent has stored an identity, and returns its certificate.
    pub async fn identity_stored(&self) -> TestResult<Vec<u8>> {
        let started = Instant::now();
        loop {
            if let (true, Some(certificate)) = (self.patches() > 0, self.stored("certificate")) {
                return Ok(certificate);
            }
            if started.elapsed() > WITHIN {
                return Err(format!("no identity in the Secret within {WITHIN:?}").into());
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
    }

    /// How many times the agent listed the pods.
    pub fn pod_lists(&self) -> usize {
        self.cluster.pod_lists.load(Ordering::SeqCst)
    }

    /// Starts `pod`: later lists hold it, and each open pod watch gets it as an `ADDED` event.
    pub fn add_pod(&self, mut pod: Value) {
        let version = self.cluster.version.fetch_add(1, Ordering::SeqCst) + 1;
        pod["metadata"]["resourceVersion"] = json!(version.to_string());
        // Under the pods lock, so a watch that opens now gets the pod from its replay or from here.
        let mut pods = locked(&self.cluster.pods);
        pods.push(pod.clone());
        let event = added(&pod);
        locked(&self.cluster.pod_watches).retain(|watch| watch.send(event.clone()).is_ok());
    }
}

impl Drop for Kube {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.kubeconfig);
    }
}

async fn version() -> Json<Value> {
    Json(json!({
        "major": "1", "minor": "33", "gitVersion": "v1.33.0", "gitCommit": "test",
        "gitTreeState": "clean", "buildDate": "2026-01-01T00:00:00Z", "goVersion": "go1.24",
        "compiler": "gc", "platform": "linux/amd64",
    }))
}

fn secret(cluster: &Cluster) -> Value {
    json!({
        "apiVersion": "v1",
        "kind": "Secret",
        "metadata": {"name": SECRET, "namespace": NAMESPACE},
        "data": *locked(&cluster.secret),
    })
}

fn not_found() -> Response {
    let status = json!({"kind": "Status", "apiVersion": "v1", "status": "Failure", "reason": "NotFound", "code": 404});
    (StatusCode::NOT_FOUND, Json(status)).into_response()
}

async fn read_secret(State(cluster): State<Arc<Cluster>>, Path(name): Path<String>) -> Response {
    if name != SECRET {
        return not_found();
    }
    Json(secret(&cluster)).into_response()
}

/// A merge patch of `data`, the only write the agent's Role allows.
async fn patch_secret(
    State(cluster): State<Arc<Cluster>>,
    Path(name): Path<String>,
    Json(patch): Json<Value>,
) -> Response {
    if name != SECRET {
        return not_found();
    }
    if let Some(data) = patch["data"].as_object() {
        let mut stored = locked(&cluster.secret);
        for (key, value) in data {
            if let Some(value) = value.as_str() {
                stored.insert(key.clone(), value.to_owned());
            }
        }
    }
    cluster.patches.fetch_add(1, Ordering::SeqCst);
    Json(secret(&cluster)).into_response()
}

/// One watch event line for a pod that started.
fn added(pod: &Value) -> String {
    json!({"type": "ADDED", "object": pod}).to_string() + "\n"
}

/// An open watch: first `replay`, then the events that `watches` gets, as JSON lines, until the
/// agent closes it.
fn watch(watches: &Mutex<Vec<mpsc::UnboundedSender<String>>>, replay: Vec<String>) -> Response {
    let (sender, events) = mpsc::unbounded_channel();
    for event in replay {
        let _ = sender.send(event);
    }
    locked(watches).push(sender);
    let lines = UnboundedReceiverStream::new(events).map(Ok::<_, Infallible>);
    Body::from_stream(lines).into_response()
}

fn list(cluster: &Cluster, kind: &str, items: Vec<Value>) -> Response {
    let version = cluster.version.load(Ordering::SeqCst).to_string();
    let list = json!({"apiVersion": "v1", "kind": kind, "metadata": {"resourceVersion": version}, "items": items});
    Json(list).into_response()
}

async fn pods_of(
    State(cluster): State<Arc<Cluster>>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let pods = locked(&cluster.pods);
    if query.get("watch").is_some_and(|watch| watch == "true") {
        // As the real API: the watch starts after the list's resource version, so no pod is missed.
        let since: u64 = query
            .get("resourceVersion")
            .and_then(|version| version.parse().ok())
            .unwrap_or(0);
        let version = |pod: &Value| {
            let version = pod["metadata"]["resourceVersion"].as_str();
            version.and_then(|version| version.parse::<u64>().ok())
        };
        let later = |pod: &&Value| version(pod).is_some_and(|version| version > since);
        let replay = pods.iter().filter(later).map(added).collect();
        return watch(&cluster.pod_watches, replay);
    }
    cluster.pod_lists.fetch_add(1, Ordering::SeqCst);
    list(&cluster, "PodList", pods.clone())
}

/// ReplicaSets and Jobs: none, so each pod is its own workload.
async fn owners(
    State(cluster): State<Arc<Cluster>>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    if query.get("watch").is_some_and(|watch| watch == "true") {
        return watch(&cluster.owner_watches, Vec::new());
    }
    list(&cluster, "List", Vec::new())
}

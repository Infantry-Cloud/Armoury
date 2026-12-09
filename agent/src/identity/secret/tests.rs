//! The identity Secret against a mocked kube API: a save is one merge patch of `data`, and a
//! missing Secret is an error of both the save and the load.

use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use tokio::sync::mpsc;

use super::{Identity, Store};

const NAME: &str = "armoury-agent-credentials";
const PATH: &str = "/api/v1/namespaces/agents/secrets/armoury-agent-credentials";

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// One request as the API server saw it.
#[derive(Debug, PartialEq)]
struct Seen {
    method: String,
    path: String,
    content_type: Option<String>,
    body: Vec<u8>,
}

/// A store whose API answers every request with `status` and `answer`, and the requests it got.
fn store(status: u16, answer: &Value) -> (Store, mpsc::UnboundedReceiver<Seen>) {
    let (seen, requests) = mpsc::unbounded_channel();
    let answer = answer.to_string();
    let service = tower::service_fn(move |request: http::Request<kube::client::Body>| {
        let (seen, answer) = (seen.clone(), answer.clone());
        async move {
            let (parts, body) = request.into_parts();
            let content_type = parts.headers.get("content-type");
            let request = Seen {
                method: parts.method.to_string(),
                path: parts.uri.path().to_owned(),
                content_type: content_type.and_then(|value| Some(value.to_str().ok()?.to_owned())),
                body: body.collect_bytes().await?.to_vec(),
            };
            seen.send(request).map_err(|error| error.to_string())?;
            let answered = http::Response::builder()
                .status(status)
                .header("content-type", "application/json")
                .body(kube::client::Body::from(answer.into_bytes()))?;
            Ok::<_, Box<dyn std::error::Error + Send + Sync>>(answered)
        }
    });
    let client = kube::Client::new(service, "agents");
    (Store::new(client, NAME.to_owned()), requests)
}

fn secret(data: Value) -> Value {
    json!({"apiVersion": "v1", "kind": "Secret", "metadata": {"name": NAME}, "data": data})
}

fn not_found() -> Value {
    json!({"apiVersion": "v1", "kind": "Status", "status": "Failure", "reason": "NotFound", "code": 404,
        "message": format!("secrets \"{NAME}\" not found")})
}

fn enrolled() -> Identity {
    Identity {
        key_der: b"key".to_vec(),
        certificate_der: b"certificate".to_vec(),
        ca_der: b"ca".to_vec(),
        token_sha256: Some("abc123".to_owned()),
    }
}

/// The one request that the API got.
fn only(requests: &mut mpsc::UnboundedReceiver<Seen>) -> Result<Seen, String> {
    let request = requests.try_recv().map_err(|_| "no request")?;
    match requests.try_recv() {
        Ok(second) => Err(format!("a second request: {second:?}")),
        Err(_) => Ok(request),
    }
}

#[tokio::test]
async fn a_save_is_one_merge_patch_of_the_data() -> TestResult {
    let (store, mut requests) = store(200, &secret(json!({})));
    store.save(&enrolled()).await?;
    let request = only(&mut requests)?;
    assert_eq!(
        (request.method.as_str(), request.path.as_str()),
        ("PATCH", PATH)
    );
    assert_eq!(
        request.content_type.as_deref(),
        Some("application/merge-patch+json")
    );
    let mut body: Value = serde_json::from_slice(&request.body)?;
    let fields = body.as_object_mut().ok_or("a JSON object")?;
    // The type names and an empty `metadata` change nothing in a merge patch.
    fields.retain(|name, value| {
        !matches!(name.as_str(), "apiVersion" | "kind") && *value != json!({})
    });
    let stored = |value: &str| STANDARD.encode(value);
    assert_eq!(
        body,
        json!({"data": {
            "key": stored("key"),
            "certificate": stored("certificate"),
            "ca": stored("ca"),
            "token-sha256": stored("abc123"),
        }})
    );
    Ok(())
}

#[tokio::test]
async fn a_save_into_a_missing_secret_fails_and_creates_nothing() -> TestResult {
    let (store, mut requests) = store(404, &not_found());
    assert!(store.save(&enrolled()).await.is_err());
    assert_eq!(
        only(&mut requests)?.method,
        "PATCH",
        "no POST or PUT follows"
    );
    Ok(())
}

#[tokio::test]
async fn a_load_fails_without_the_secret_and_gives_none_for_an_empty_one() -> TestResult {
    let (missing, mut requests) = store(404, &not_found());
    assert!(
        missing.load().await.is_err(),
        "no Secret yet: the agent must not enrol"
    );
    let request = only(&mut requests)?;
    assert_eq!(
        (request.method.as_str(), request.path.as_str()),
        ("GET", PATH)
    );

    let mut empty = secret(json!({}));
    empty.as_object_mut().ok_or("an object")?.remove("data");
    let (chart_made, _requests) = store(200, &empty);
    assert!(chart_made.load().await?.is_none(), "the chart-made Secret");

    let (partial, _requests) = store(200, &secret(json!({"key": STANDARD.encode("key")})));
    assert!(
        partial.load().await?.is_none(),
        "a key without its certificate"
    );

    let data = json!({"key": STANDARD.encode("key"), "certificate": STANDARD.encode("certificate"), "ca": STANDARD.encode("ca")});
    let (full, _requests) = store(200, &secret(data));
    let loaded = full.load().await?.ok_or("a stored identity")?;
    assert_eq!(loaded.key_der, b"key");
    assert_eq!(loaded.token_sha256, None);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_missing_secret_is_read_again_and_never_taken_for_an_empty_one() {
    let (missing, mut requests) = store(404, &not_found());
    let hour = std::time::Duration::from_secs(3600);
    let waited = tokio::time::timeout(hour, missing.load_until_done()).await;
    assert!(
        waited.is_err(),
        "no answer, so the agent does not enrol yet"
    );
    let mut reads = 0;
    while let Ok(request) = requests.try_recv() {
        assert_eq!(request.method, "GET");
        reads += 1;
    }
    // 1 min, doubled: reads at 0, 1, 3, 7, 15 and 31 minutes.
    assert_eq!(reads, 6);
}

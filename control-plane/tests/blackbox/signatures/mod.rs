//! Story 4.10 helpers: the signature policy calls, an artifact's signature result in its detail and
//! the ledger entries of a check; `fleet` starts a control plane beside a registry stub, `signer`
//! signs an image in the stub with the real cosign, `keyless` is a public keyless-signed image,
//! `watch` a cosign that the tests can watch and steer.

pub mod fleet;
pub mod keyless;
pub mod signer;
pub mod watch;

use std::time::Duration;

use serde_json::{Value, json};
use sqlx::{PgConnection, query, query_as, query_scalar};

use jiff::Timestamp;

use super::{Response, Server, TestResult, becomes_true, posture::timestamp};

pub const POLICY: &str = "/api/v1/signature-policy";
/// The Helm list `control-plane.signatures.trustedSigners` as JSON: `[{"kind":"key","publicKey":
/// "<PEM>"}, {"kind":"keyless","issuer":"...","subject":"..."}]`.
pub const TRUSTED_SIGNERS: &str = "ARMOURY_SIGNATURES_TRUSTED_SIGNERS";
/// The Helm value `control-plane.signatures.trustedRoot`: a Sigstore trusted root (JSON text) that
/// replaces the built-in one.
pub const TRUSTED_ROOT: &str = "ARMOURY_SIGNATURES_TRUSTED_ROOT";
/// How long a check may take from its trigger to its result, the job queue included.
pub const CHECKS_WITHIN: Duration = Duration::from_secs(120);
const POLICY_CHANGED: &str = "signature.policy.changed";
const CHECKED: &str = "artifact.signature_checked";

/// A trusted public key as the API takes it.
pub fn key_signer(public_pem: &str) -> Value {
    json!({ "kind": "key", "public_key": public_pem })
}

/// A trusted keyless identity as the API takes it.
pub fn keyless_signer(issuer: &str, subject: &str) -> Value {
    json!({ "kind": "keyless", "issuer": issuer, "subject": subject })
}

/// The Helm list with these entries, as the chart writes `TRUSTED_SIGNERS`.
pub fn helm_signers(signers: &[Value]) -> (&'static str, Option<String>) {
    (TRUSTED_SIGNERS, Some(Value::from(signers).to_string()))
}

/// A trusted public key as the Helm values name it (camel case).
pub fn helm_key(public_pem: &str) -> Value {
    json!({ "kind": "key", "publicKey": public_pem })
}

/// The cosign version that `mise.toml` pins for the tests and the image.
pub fn pinned_cosign() -> TestResult<String> {
    include_str!("../../../../mise.toml")
        .lines()
        .find_map(|line| line.strip_prefix(r#""github:sigstore/cosign" = ""#))
        .and_then(|rest| rest.strip_suffix('"'))
        .map(str::to_owned)
        .ok_or_else(|| "mise.toml pins no github:sigstore/cosign".into())
}

impl Server {
    /// `GET /api/v1/signature-policy` as `session`: the 200 answer.
    pub fn policy(&self, session: &str) -> TestResult<Value> {
        let response = self.with_session("GET", POLICY, session)?;
        assert_eq!(response.status, 200, "{POLICY}: {}", response.body);
        response.json()
    }

    /// Waits until the policy has `version`: the start records the Helm list in the background.
    pub fn policy_becomes(&self, session: &str, version: i64) -> TestResult<Value> {
        let mut seen = Value::Null;
        let reached = becomes_true(CHECKS_WITHIN, || {
            seen = self.policy(session)?;
            Ok(seen["version"] == version)
        })?;
        assert!(
            reached,
            "the policy never reached version {version}: {seen}\n{}",
            self.log()
        );
        Ok(seen)
    }

    /// `PUT /api/v1/signature-policy` with `{version, signers}`; `version` is the one it replaces.
    pub fn put_policy(
        &self,
        session: &str,
        version: i64,
        signers: &[Value],
    ) -> TestResult<Response> {
        let body = json!({ "version": version, "signers": signers });
        self.json_call(session, "PUT", POLICY, &body)
    }

    /// Replaces the current policy with `signers` as an admin; gives the new policy.
    pub fn set_policy(&self, admin: &str, signers: &[Value]) -> TestResult<Value> {
        let current = self.policy(admin)?["version"]
            .as_i64()
            .ok_or("the policy has no version")?;
        let response = self.put_policy(admin, current, signers)?;
        assert_eq!(response.status, 200, "PUT {POLICY}: {}", response.body);
        response.json()
    }

    /// `signature` of `GET /api/v1/artifacts/{id}`; `Null` while the detail has none.
    pub fn signature(&self, session: &str, artifact: &str) -> TestResult<Value> {
        let path = format!("/api/v1/artifacts/{artifact}");
        let response = self.with_session("GET", &path, session)?;
        assert_eq!(response.status, 200, "{path}: {}", response.body);
        Ok(response.json()?["signature"].clone())
    }

    /// Waits until the artifact's signature has `state`; gives the signature then.
    pub fn signature_becomes(
        &self,
        session: &str,
        artifact: &str,
        state: &str,
    ) -> TestResult<Value> {
        self.signature_reaches(session, artifact, |seen| seen["state"] == state, state)
    }

    /// Waits until the artifact's signature has `state` from a check under policy `version`.
    pub fn checked_under(
        &self,
        session: &str,
        artifact: &str,
        state: &str,
        version: i64,
    ) -> TestResult<Value> {
        let reached = |seen: &Value| seen["state"] == state && seen["policy_version"] == version;
        let what = format!("{state} under policy version {version}");
        self.signature_reaches(session, artifact, reached, &what)
    }

    fn signature_reaches(
        &self,
        session: &str,
        artifact: &str,
        reached: impl Fn(&Value) -> bool,
        what: &str,
    ) -> TestResult<Value> {
        let mut seen = Value::Null;
        let done = becomes_true(CHECKS_WITHIN, || {
            seen = self.signature(session, artifact)?;
            Ok(reached(&seen))
        })?;
        if !done {
            let log = self.log();
            return Err(format!("the signature of {artifact} is not {what}: {seen}\n{log}").into());
        }
        Ok(seen)
    }
}

/// The ID of the artifact with `digest`; an error unless exactly one exists.
pub async fn artifact_of(sql: &mut PgConnection, digest: &str) -> TestResult<String> {
    let ids: Vec<String> =
        query_scalar("SELECT id::text FROM inventory.artifacts WHERE digest = $1")
            .bind(digest)
            .fetch_all(sql)
            .await?;
    match ids.as_slice() {
        [id] => Ok(id.clone()),
        _ => Err(format!("expected one artifact with {digest}, found {ids:?}").into()),
    }
}

/// One `artifact.signature_checked` or `signature.policy.changed` entry.
#[derive(Debug)]
pub struct Recorded {
    pub subject: String,
    pub payload: Value,
    pub tool_versions: Value,
    pub actor: String,
}

async fn recorded(
    sql: &mut PgConnection,
    entry_type: &str,
    subject: Option<&str>,
) -> TestResult<Vec<Recorded>> {
    let rows: Vec<(String, Value, Value, String)> = query_as(
        "SELECT subject, payload, tool_versions, actor FROM evidence.ledger \
         WHERE entry_type = $1 AND ($2::text IS NULL OR subject = $2) ORDER BY seq",
    )
    .bind(entry_type)
    .bind(subject)
    .fetch_all(sql)
    .await?;
    let entry = |(subject, payload, tool_versions, actor)| Recorded {
        subject,
        payload,
        tool_versions,
        actor,
    };
    Ok(rows.into_iter().map(entry).collect())
}

/// The `artifact.signature_checked` entries of one artifact, oldest first.
pub async fn checks_of(sql: &mut PgConnection, artifact: &str) -> TestResult<Vec<Recorded>> {
    recorded(sql, CHECKED, Some(&format!("artifact:{artifact}"))).await
}

/// Every `artifact.signature_checked` entry, oldest first.
pub async fn checks(sql: &mut PgConnection) -> TestResult<Vec<Recorded>> {
    recorded(sql, CHECKED, None).await
}

/// The `signature.policy.changed` entries, oldest first.
pub async fn policy_changes(sql: &mut PgConnection) -> TestResult<Vec<Recorded>> {
    recorded(sql, POLICY_CHANGED, None).await
}

/// Waits until no job of the artifact is open, so a check that was queued has run to its end.
pub async fn jobs_finalised(sql: &mut PgConnection, artifact: &str) -> TestResult {
    let open = "SELECT count(*) FROM river.river_job WHERE args->>'artifact_id' = $1 \
                AND finalized_at IS NULL";
    for _ in 0..480 {
        let count: i64 = query_scalar(open)
            .bind(artifact)
            .fetch_one(&mut *sql)
            .await?;
        if count == 0 {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    Err(format!("jobs of {artifact} are still open").into())
}

/// The artifact's jobs that are neither an SBOM job nor a scan job: (state, attempt, max attempts).
pub async fn check_jobs(
    sql: &mut PgConnection,
    artifact: &str,
) -> TestResult<Vec<(String, i16, i16)>> {
    Ok(query_as(
        "SELECT state::text, attempt, max_attempts FROM river.river_job \
         WHERE args->>'artifact_id' = $1 AND kind NOT IN ('inventory.sbom', 'scan.artifact') \
         ORDER BY id",
    )
    .bind(artifact)
    .fetch_all(sql)
    .await?)
}

/// Makes the artifact's waiting check jobs due now, instead of after their backoff.
pub async fn run_check_jobs_now(sql: &mut PgConnection, artifact: &str) -> TestResult {
    query(
        "UPDATE river.river_job SET state = 'available', scheduled_at = now() \
         WHERE args->>'artifact_id' = $1 AND kind NOT IN ('inventory.sbom', 'scan.artifact') \
         AND state IN ('retryable', 'scheduled')",
    )
    .bind(artifact)
    .execute(sql)
    .await?;
    Ok(())
}

const CLOCKS_AGREE_WITHIN: Duration = Duration::from_secs(60);

/// Asserts the fields of a result that a check under policy `version` wrote at or after `since`.
pub fn assert_checked(
    seen: &Value,
    state: &str,
    signer: Option<&str>,
    version: i64,
    since: Timestamp,
) -> TestResult {
    assert_eq!(seen["state"], state, "{seen}");
    assert_eq!(seen["signer"].as_str(), signer, "{seen}");
    assert_eq!(seen["policy_version"], version, "{seen}");
    let cosign = seen["cosign_version"].as_str().ok_or("no cosign_version")?;
    assert_eq!(cosign.trim_start_matches('v'), pinned_cosign()?, "{seen}");
    // A minute of tolerance: the database clock is another machine's.
    let checked = timestamp(&seen["checked_at"])?;
    let (from, to) = (
        since - CLOCKS_AGREE_WITHIN,
        Timestamp::now() + CLOCKS_AGREE_WITHIN,
    );
    assert!(from <= checked && checked <= to, "{seen}");
    Ok(())
}

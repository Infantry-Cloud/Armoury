//! D4: one signer's outcome from cosign's exit, stdout and stderr, and the artifact's state from
//! the outcomes of its signers. Anything not known as a verdict is `Failed`, never `Verified`.

use serde::Deserialize;

use crate::tools;

/// What one `cosign verify` call says about one signer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Verified,
    /// No signature of the digest at all.
    NotSigned,
    /// A signature exists, but it does not verify with this signer or does not match the digest.
    Untrusted,
    /// No verdict: cosign could not run or read the registry; the reason is cosign's own words.
    Failed(String),
}

/// The errors of cosign 3.1.6 that say a signature exists but no trusted signer made it for this
/// digest; a registry or network fault inside them is still `Failed`.
const UNTRUSTED: [&str; 2] = ["no matching signatures", "no matching attestations"];
const NOT_SIGNED: &str = "no signatures found";
/// NOTE: case-sensitive on purpose: "x509: certificate signed by unknown authority" is a verdict.
const FAULTS: [&str; 18] = [
    "dial tcp",
    "connection refused",
    "connection reset",
    "broken pipe",
    "i/o timeout",
    "no such host",
    "server misbehaving",
    "proxyconnect",
    "UNAUTHORIZED",
    "DENIED",
    "TOOMANYREQUESTS",
    "UNKNOWN:",
    "unexpected status code",
    "tls:",
    "TLS handshake",
    "Client.Timeout",
    "context deadline exceeded",
    ": EOF",
];

#[derive(Deserialize)]
struct Claim {
    critical: Critical,
}

#[derive(Deserialize)]
struct Critical {
    image: ClaimedImage,
}

#[derive(Deserialize)]
struct ClaimedImage {
    #[serde(rename = "docker-manifest-digest")]
    digest: String,
}

/// The outcome of one call for `digest`. NOTE: a `Failed` reason is cosign's own text, not yet
/// redacted: the caller redacts it before it is stored or logged.
pub fn classify(run: Result<tools::Output, tools::Error>, digest: &str) -> Outcome {
    match run {
        Ok(output) => verified(&output.stdout, digest),
        Err(tools::Error::Exit {
            code: Some(_),
            stderr,
        }) => verdict(&stderr),
        Err(tools::Error::Exit { code: None, stderr }) => Outcome::Failed(format!(
            "cosign was stopped by a signal: {}",
            last_words(&stderr)
        )),
        Err(tools::Error::TimedOut(limit)) => Outcome::Failed(format!(
            "cosign did not finish within {} s and was stopped",
            limit.as_secs()
        )),
        Err(error) => Outcome::Failed(format!("cosign could not run: {error}")),
    }
}

/// Exit 0 is `Verified` only with cosign's JSON answer, every claim naming exactly this digest.
fn verified(stdout: &[u8], digest: &str) -> Outcome {
    match serde_json::from_slice::<Vec<Claim>>(stdout) {
        Ok(claims)
            if !claims.is_empty()
                && claims
                    .iter()
                    .all(|claim| claim.critical.image.digest == digest) =>
        {
            Outcome::Verified
        }
        Ok(_) => Outcome::Failed(
            "cosign exited without error, but its answer names no verified signature of this digest"
                .to_owned(),
        ),
        Err(_) => Outcome::Failed(
            "cosign exited without error, but gave no verification answer".to_owned(),
        ),
    }
}

fn verdict(stderr: &str) -> Outcome {
    let words = last_words(stderr);
    let fault = FAULTS.iter().any(|fault| stderr.contains(fault));
    if !fault && UNTRUSTED.iter().any(|text| stderr.contains(text)) {
        return Outcome::Untrusted;
    }
    if !fault && stderr.contains(NOT_SIGNED) {
        return Outcome::NotSigned;
    }
    Outcome::Failed(if words.is_empty() {
        "cosign failed without a message".to_owned()
    } else {
        words
    })
}

/// cosign's last line without its `Error: ` and `error during command execution: ` prefixes.
fn last_words(stderr: &str) -> String {
    let line = stderr
        .lines()
        .map(str::trim)
        .rfind(|line| !line.is_empty())
        .unwrap_or_default();
    let line = line
        .strip_prefix("error during command execution: ")
        .unwrap_or(line);
    line.strip_prefix("Error: ").unwrap_or(line).to_owned()
}

/// A verdict after what the call's proxy guard saw: cosign turns a read that the guard refused or
/// did not reach into "no signatures found" or "no matching signatures" (DW-185).
pub fn guarded(outcome: Outcome, unreached: Option<String>) -> Outcome {
    match (outcome, unreached) {
        (Outcome::NotSigned | Outcome::Untrusted, Some(host)) => Outcome::Failed(format!(
            "cosign could not read the registry: the proxy guard refused or did not reach {host}"
        )),
        (outcome, _) => outcome,
    }
}

/// `NotSigned` after the control plane's own read (`listed`: a Sigstore bundle of the digest, or why
/// the read failed): cosign 3.1.6 also says "no signatures found" when its own read failed.
pub fn confirmed(listed: Result<bool, String>) -> Outcome {
    match listed {
        Ok(false) => Outcome::NotSigned,
        Ok(true) => Outcome::Failed(
            "the registry lists a signature bundle of this digest, but cosign could not read it"
                .to_owned(),
        ),
        Err(reason) => Outcome::Failed(format!(
            "the registry did not answer the read of its signatures: {reason}"
        )),
    }
}

/// The artifact's state from its signers' outcomes, in policy order: verified when any verifies
/// (with that signer), else failed when any failed, else untrusted when any saw a signature.
pub fn combine(outcomes: &[(String, Outcome)]) -> (State, Option<String>, Option<String>) {
    if let Some((signer, _)) = outcomes
        .iter()
        .find(|(_, outcome)| *outcome == Outcome::Verified)
    {
        return (State::Verified, Some(signer.clone()), None);
    }
    if let Some(reason) = outcomes.iter().find_map(|(_, outcome)| match outcome {
        Outcome::Failed(reason) => Some(reason.clone()),
        _ => None,
    }) {
        return (State::Failed, None, Some(reason));
    }
    if outcomes
        .iter()
        .any(|(_, outcome)| *outcome == Outcome::Untrusted)
    {
        return (State::Untrusted, None, None);
    }
    (State::NotSigned, None, None)
}

/// A stored check's state (O7); the other states are read-time only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Verified,
    NotSigned,
    Untrusted,
    Failed,
}

impl State {
    pub fn name(self) -> &'static str {
        match self {
            Self::Verified => "verified",
            Self::NotSigned => "not_signed",
            Self::Untrusted => "untrusted",
            Self::Failed => "failed",
        }
    }
}

#[cfg(test)]
mod tests;

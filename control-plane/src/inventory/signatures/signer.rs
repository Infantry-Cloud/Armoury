//! A trusted signer (O6): an ECDSA P-256 public key or an exact keyless identity, and the checks
//! that the API and the Helm list pass before a signer reaches the policy.

use armoury_httpapi::models;
use serde::{Deserialize, Serialize};

use crate::signing::PublicKey;

/// The most signers a policy holds: each one is one cosign call per check.
pub const SIGNER_LIMIT: usize = 100;
/// A keyless issuer or subject longer than this is no identity that a certificate carries.
pub const IDENTITY_LIMIT: usize = 2048;

/// A trusted signer as stored and checked; keyless identities are exact strings (no pattern).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Signer {
    Key {
        public_key: String,
        fingerprint: String,
    },
    Keyless {
        issuer: String,
        subject: String,
    },
}

impl Signer {
    /// How a result names this signer: the key fingerprint, or `<subject> (<issuer>)`.
    pub fn label(&self) -> String {
        match self {
            Self::Key { fingerprint, .. } => fingerprint.clone(),
            Self::Keyless { issuer, subject } => format!("{subject} ({issuer})"),
        }
    }

    pub fn shown(&self) -> models::Signer {
        let mut shown = models::Signer::new(String::new());
        match self {
            Self::Key {
                public_key,
                fingerprint,
            } => {
                "key".clone_into(&mut shown.kind);
                shown.public_key = Some(public_key.clone());
                shown.fingerprint = Some(fingerprint.clone());
            }
            Self::Keyless { issuer, subject } => {
                "keyless".clone_into(&mut shown.kind);
                shown.issuer = Some(issuer.clone());
                shown.subject = Some(subject.clone());
            }
        }
        shown
    }
}

/// One signer as the API or the Helm list names it, before validation.
pub struct Named<'a> {
    pub kind: &'a str,
    pub public_key: Option<&'a str>,
    pub issuer: Option<&'a str>,
    pub subject: Option<&'a str>,
}

impl<'a> From<&'a models::Signer> for Named<'a> {
    fn from(signer: &'a models::Signer) -> Self {
        Self {
            kind: &signer.kind,
            public_key: signer.public_key.as_deref(),
            issuer: signer.issuer.as_deref(),
            subject: signer.subject.as_deref(),
        }
    }
}

/// The checked signer list: an ECDSA P-256 public key, or a non-empty issuer and subject; no
/// duplicate. Err names the first bad signer (by position), never its key text.
pub fn validate<'a>(named: impl IntoIterator<Item = Named<'a>>) -> Result<Vec<Signer>, String> {
    let mut signers: Vec<Signer> = Vec::new();
    for (index, signer) in named.into_iter().enumerate() {
        let position = index + 1;
        let checked = match signer.kind {
            "key" => {
                let pem = signer
                    .public_key
                    .ok_or_else(|| format!("signer {position} has no public key"))?;
                let key = PublicKey::from_pem(pem)
                    .map_err(|reason| format!("the key of signer {position}: {reason}"))?;
                Signer::Key {
                    public_key: key.pem,
                    fingerprint: key.fingerprint,
                }
            }
            "keyless" => Signer::Keyless {
                issuer: identity(signer.issuer, "an OIDC issuer", position)?,
                subject: identity(signer.subject, "a subject", position)?,
            },
            _ => return Err(format!("signer {position} is neither a key nor keyless")),
        };
        if signers.contains(&checked) {
            return Err(format!("signer {position} is in the list twice"));
        }
        signers.push(checked);
    }
    if signers.len() > SIGNER_LIMIT {
        return Err(format!("a policy holds at most {SIGNER_LIMIT} signers"));
    }
    Ok(signers)
}

fn identity(value: Option<&str>, what: &str, position: usize) -> Result<String, String> {
    let value = value.map(str::trim).unwrap_or_default();
    if value.is_empty() {
        return Err(format!("signer {position} needs {what}"));
    }
    if value.len() > IDENTITY_LIMIT || value.chars().any(char::is_control) {
        return Err(format!(
            "signer {position} has {what} that is longer than {IDENTITY_LIMIT} bytes or holds a control character"
        ));
    }
    Ok(value.to_owned())
}

/// The Helm list `control-plane.signatures.trustedSigners` as JSON (Helm key names); `[]` or an
/// empty text is no Helm policy. Err refuses the start.
pub fn helm_signers(text: &str) -> Result<Vec<Signer>, String> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct HelmSigner {
        kind: String,
        public_key: Option<String>,
        issuer: Option<String>,
        subject: Option<String>,
    }
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    let listed: Vec<HelmSigner> =
        serde_json::from_str(text).map_err(|error| format!("not a signer list: {error}"))?;
    validate(listed.iter().map(|signer| Named {
        kind: &signer.kind,
        public_key: signer.public_key.as_deref(),
        issuer: signer.issuer.as_deref(),
        subject: signer.subject.as_deref(),
    }))
}

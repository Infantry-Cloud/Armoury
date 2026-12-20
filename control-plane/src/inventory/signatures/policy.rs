//! The signature policy (O6): its signers, their validation, its versions and each change, which the
//! ledger records and which queues a check of every artifact in scope in the same transaction.

use armoury_httpapi::models;
use riverqueue::{Client, database::begin_postgres};
use serde_json::json;
use sqlx::{PgConnection, PgPool};

use super::{ACTOR, enqueue_all, signer::Signer};
use crate::{evidence, inventory::Error};

/// Where the policy comes from: Settings → Policy, or the Helm list (read-only).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Settings,
    Helm,
}

impl Source {
    fn name(self) -> &'static str {
        match self {
            Self::Settings => "settings",
            Self::Helm => "helm",
        }
    }
}

/// One policy version; version 0 is the default: no signer, so nothing is checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Policy {
    pub version: i64,
    pub source: Source,
    pub signers: Vec<Signer>,
    pub changed_us: Option<i64>,
    pub changed_by: Option<String>,
}

impl Policy {
    fn none() -> Self {
        Self {
            version: 0,
            source: Source::Settings,
            signers: Vec::new(),
            changed_us: None,
            changed_by: None,
        }
    }

    pub fn shown(&self) -> Result<models::SignaturePolicy, Error> {
        let signers = self.signers.iter().map(Signer::shown).collect();
        let mut shown =
            models::SignaturePolicy::new(self.version, self.source.name().to_owned(), signers);
        shown.changed_at = self
            .changed_us
            .map(jiff::Timestamp::from_microsecond)
            .transpose()
            .map_err(|_| Error::UnknownValue {
                field: "signature_policies.changed_at",
                value: format!("{:?}", self.changed_us),
            })?;
        shown.changed_by.clone_from(&self.changed_by);
        Ok(shown)
    }
}

type PolicyRow = (i64, String, serde_json::Value, Option<i64>, Option<String>);

/// The newest version; version 0 when none is stored.
pub async fn current(connection: &mut PgConnection) -> Result<Policy, Error> {
    let row: Option<PolicyRow> = sqlx::query_as(
        "SELECT version, source, signers, floor(extract(epoch FROM changed_at) * 1000000)::bigint, \
         changed_by FROM inventory.signature_policies ORDER BY version DESC LIMIT 1",
    )
    .fetch_optional(connection)
    .await?;
    let Some((version, source, signers, changed_us, changed_by)) = row else {
        return Ok(Policy::none());
    };
    let source = match source.as_str() {
        "helm" => Source::Helm,
        "settings" => Source::Settings,
        other => {
            return Err(Error::UnknownValue {
                field: "signature_policies.source",
                value: other.to_owned(),
            });
        }
    };
    Ok(Policy {
        version,
        source,
        signers: serde_json::from_value(signers).map_err(Error::Json)?,
        changed_us,
        changed_by,
    })
}

/// A change request: the signers, where from, and for Settings the version it replaces.
pub struct Change<'a> {
    pub source: Source,
    pub signers: Vec<Signer>,
    /// Settings: the version the admin saw; None for the Helm list at start.
    pub replaces: Option<i64>,
    /// `user:<id>`, or the system actor for Helm.
    pub actor: &'a str,
    pub user_name: Option<&'a str>,
}

/// What a change did.
#[derive(Debug, PartialEq, Eq)]
pub enum Changed {
    Saved(Policy),
    /// The same signers as the current version: nothing written.
    Unchanged(Policy),
    /// `replaces` is not the current version.
    Stale,
}

/// Writes the next version with its ledger entry and the checks it needs, in one transaction.
pub async fn change(pool: &PgPool, queue: &Client, change: Change<'_>) -> Result<Changed, Error> {
    let mut transaction = begin_postgres(pool).await?;
    // NOTE: the ledger chain lock first: discovery appends before it reads the policy, so a new
    // artifact is either visible here or reads this version (no check is lost to the race).
    evidence::hold_chain(&mut transaction).await?;
    let now = current(&mut transaction).await?;
    if change
        .replaces
        .is_some_and(|version| version != now.version)
    {
        return Ok(Changed::Stale);
    }
    // NOTE: the Helm list at start over the same signers saved in Settings is still a new version.
    let same_source = change.source == Source::Settings || now.source == Source::Helm;
    if now.signers == change.signers && same_source {
        return Ok(Changed::Unchanged(now));
    }
    let version = now.version + 1;
    let signers = serde_json::to_value(&change.signers).map_err(Error::Json)?;
    let changed_us: i64 = sqlx::query_scalar(
        "INSERT INTO inventory.signature_policies (version, source, signers, changed_at, changed_by) \
         VALUES ($1, $2, $3, now(), $4) \
         RETURNING floor(extract(epoch FROM changed_at) * 1000000)::bigint",
    )
    .bind(version)
    .bind(change.source.name())
    .bind(&signers)
    .bind(change.user_name)
    .fetch_one(&mut *transaction)
    .await?;
    let fact = evidence::Fact {
        entry_type: "signature.policy.changed",
        subject: "signature-policy".to_owned(),
        payload: json!({
            "version": version,
            "source": change.source.name(),
            "signers": signers,
            "changed_by": change.user_name,
        }),
        payload_digest: None,
        tool_versions: json!({}),
        actor: change.actor,
    };
    evidence::append(&mut transaction, &fact).await?;
    if !change.signers.is_empty() {
        enqueue_all(&mut transaction, queue, version).await?;
    }
    transaction.commit().await?;
    Ok(Changed::Saved(Policy {
        version,
        source: change.source,
        signers: change.signers,
        changed_us: Some(changed_us),
        changed_by: change.user_name.map(str::to_owned),
    }))
}

/// Makes a non-empty Helm list the policy at start; the same list again writes nothing. A list
/// that Helm no longer sets is withdrawn with an empty version, so its signers stop being trusted.
pub async fn sync_helm(pool: &PgPool, queue: &Client, signers: &[Signer]) -> Result<(), Error> {
    if signers.is_empty() && current(&mut *pool.acquire().await?).await?.source != Source::Helm {
        return Ok(());
    }
    let request = Change {
        source: Source::Helm,
        signers: signers.to_vec(),
        replaces: None,
        actor: ACTOR,
        user_name: None,
    };
    if let Changed::Saved(policy) = change(pool, queue, request).await? {
        tracing::info!(
            version = policy.version,
            signers = policy.signers.len(),
            "the Helm signature policy is a new version"
        );
    }
    Ok(())
}

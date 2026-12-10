//! Renewal of the agent's identity: each identity is published before it is stored, then renewed
//! with a new key at half the certificate's lifetime.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use agent_proto::v1::IdentityErrorCode;
use rcgen::{CertificateParams, KeyPair};
use tokio::sync::watch;
use x509_parser::{prelude::FromDer, prelude::X509Certificate};

use super::{Error, FIRST_RETRY, Identity, backoff, client, client::Outcome, settings::Egress};

/// Publishes `identity` and then each renewed one, for ever; `saved` says that the first is the
/// stored one. Returns when `renew` gives `None`: only an admin helps then.
// NOTE: closures, not `AsyncFn`: rustc cannot prove an async closure's future `Send` for the spawn.
pub(super) async fn keep_current<Renewing, Saving>(
    mut identity: Identity,
    mut saved: bool,
    current: &watch::Sender<Option<Identity>>,
    renew: impl Fn(Identity) -> Renewing,
    save: impl Fn(Identity) -> Saving,
) where
    Renewing: Future<Output = Option<Identity>>,
    Saving: Future<Output = ()>,
{
    loop {
        // Before the save: a save that keeps failing must not keep the identity from the reporter.
        current.send_replace(Some(identity.clone()));
        // The floor stops a hot loop when the agent's clock runs ahead of the control plane's.
        let wait = renewal_due(&identity.certificate_der, now())
            .unwrap_or_default()
            .max(FIRST_RETRY);
        tracing::info!(renew_in_s = wait.as_secs(), "agent identity ready");
        let stored = async {
            if !saved {
                save(identity.clone()).await;
            }
            std::future::pending::<()>().await;
        };
        // A save that is still failing when the renewal is due gives way to the newer identity.
        tokio::select! {
            () = tokio::time::sleep(wait) => {}
            () = stored => {}
        }
        let Some(renewed) = renew(identity.clone()).await else {
            return;
        };
        (identity, saved) = (renewed, false);
    }
}

/// Renews with a new key; `None` when the control plane refuses the certificate (revoked).
pub(super) async fn renew_until_done(
    address: &str,
    egress: &Egress,
    identity: &Identity,
) -> Option<Identity> {
    let mut failures = 0;
    loop {
        let attempt = async {
            let key = KeyPair::generate()?;
            let csr = CertificateParams::default()
                .serialize_request(&key)?
                .der()
                .to_vec();
            Ok::<_, Error>((key, client::renew(address, egress, identity, csr).await?))
        };
        match attempt.await {
            Ok((key, Outcome::Issued(issued))) => {
                tracing::info!(
                    not_after = issued.not_after,
                    "the agent certificate was renewed"
                );
                return Some(Identity {
                    key_der: key.serialize_der(),
                    certificate_der: issued.certificate_der,
                    ca_der: issued.ca_der,
                    token_sha256: identity.token_sha256.clone(),
                });
            }
            Ok((_, Outcome::Refused(code))) => {
                let revoked = code == IdentityErrorCode::CertificateRefused;
                tracing::error!(
                    code = code.as_str_name(),
                    revoked,
                    "the control plane refused the agent certificate; an admin issues a new token"
                );
                return None;
            }
            Err(error) => {
                failures += 1;
                let wait = backoff(failures);
                // NOTE: the port ends a revoked, replaced or expired certificate's handshake, so it shows here.
                tracing::warn!(%error, retry_in_s = wait.as_secs(), "renewal failed: the control plane is unreachable or refused this certificate (revoked, enrolled again or expired); trying again");
                tokio::time::sleep(wait).await;
            }
        }
    }
}

/// The time until half the certificate's lifetime; zero when that has passed.
pub(super) fn renewal_due(certificate: &[u8], now: i64) -> Option<Duration> {
    let (_, parsed) = X509Certificate::from_der(certificate).ok()?;
    let validity = parsed.validity();
    let (start, end) = (
        validity.not_before.timestamp(),
        validity.not_after.timestamp(),
    );
    let due = start + (end - start) / 2;
    Some(Duration::from_secs(u64::try_from(due - now).unwrap_or(0)))
}

fn now() -> i64 {
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests;

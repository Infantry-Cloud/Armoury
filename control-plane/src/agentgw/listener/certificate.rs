//! The agent port's server certificate: issued by the built-in CA in memory, and again at half its
//! lifetime, so a long-running port never presents an expired one.

use std::sync::{Arc, Mutex};

use rustls::{
    crypto::CryptoProvider,
    pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
    server::{ClientHello, ResolvesServerCert},
    sign::CertifiedKey,
};

use super::super::{
    Error,
    authority::{Authority, SERVER_LIFETIME},
};

/// The server certificate, issued in memory and again at half its lifetime.
#[derive(Debug)]
pub struct ServerCertificate {
    authority: Arc<Authority>,
    provider: Arc<CryptoProvider>,
    /// The certificate and when it is due again, in Unix seconds.
    current: Mutex<(Arc<CertifiedKey>, i64)>,
}

impl ServerCertificate {
    pub fn new(authority: Arc<Authority>, provider: Arc<CryptoProvider>) -> Result<Self, Error> {
        let current = issue(&authority, &provider)?;
        Ok(Self {
            authority,
            provider,
            current: Mutex::new(current),
        })
    }

    /// The certificate at `now` (Unix seconds), issued again when it is due.
    fn at(&self, now: i64) -> Option<Arc<CertifiedKey>> {
        let mut current = self.current.lock().ok()?;
        if now >= current.1 {
            match issue(&self.authority, &self.provider) {
                Ok(renewed) => *current = renewed,
                Err(error) => {
                    tracing::error!(%error, "re-issuing the agent port certificate failed")
                }
            }
        }
        Some(current.0.clone())
    }
}

impl ResolvesServerCert for ServerCertificate {
    fn resolve(&self, _hello: ClientHello<'_>) -> Option<Arc<CertifiedKey>> {
        self.at(jiff::Timestamp::now().as_second())
    }
}

fn issue(
    authority: &Authority,
    provider: &CryptoProvider,
) -> Result<(Arc<CertifiedKey>, i64), Error> {
    let (issued, key) = authority.issue_server()?;
    let due = reissue_at(issued.not_after);
    let chain = vec![CertificateDer::from(issued.der), authority.ca_der().clone()];
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key));
    Ok((Arc::new(CertifiedKey::from_der(chain, key, provider)?), due))
}

/// When the server certificate is issued again: at half its lifetime, in Unix seconds.
fn reissue_at(not_after: i64) -> i64 {
    not_after - i64::try_from(SERVER_LIFETIME.as_secs() / 2).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_server_certificate_is_issued_again_at_half_its_lifetime() {
        let not_after = 1_000_000_000;
        let half = i64::try_from(SERVER_LIFETIME.as_secs() / 2).unwrap_or(0);
        assert!(half > 0);
        assert_eq!(reissue_at(not_after), not_after - half);
        assert!(reissue_at(not_after) < not_after);
    }

    #[test]
    fn a_due_server_certificate_is_replaced_and_a_current_one_is_kept() -> Result<(), Error> {
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let resolver = ServerCertificate::new(Arc::new(Authority::generated()?), provider)?;
        let due = resolver.current.lock().map_err(|_| Error::StoredCa)?.1;
        let first = resolver.at(due - 1).ok_or(Error::StoredCa)?;
        let kept = resolver.at(due - 1).ok_or(Error::StoredCa)?;
        assert!(Arc::ptr_eq(&first, &kept), "not due yet");
        let renewed = resolver.at(due).ok_or(Error::StoredCa)?;
        assert_ne!(renewed.cert[0], first.cert[0], "a new certificate when due");
        let next_due = resolver.current.lock().map_err(|_| Error::StoredCa)?.1;
        let after = resolver.at(next_due - 1).ok_or(Error::StoredCa)?;
        assert!(
            Arc::ptr_eq(&renewed, &after),
            "the new one is kept until its own due time"
        );
        Ok(())
    }
}

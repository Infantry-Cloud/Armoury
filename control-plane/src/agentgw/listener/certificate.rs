//! The agent port's server certificate: issued by the built-in CA in memory, and again at half its
//! lifetime, so a long-running port never presents an expired one. Or the operator's chain from a
//! `kubernetes.io/tls` Secret (Story 3.4, DW-115).

use std::sync::{Arc, Mutex};

use rustls::{
    RootCertStore, ServerConfig,
    crypto::CryptoProvider,
    pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, pem::PemObject},
    server::{ClientHello, ResolvesServerCert, WebPkiClientVerifier},
    sign::{CertifiedKey, SingleCertAndKey},
};

use super::super::{
    Error,
    authority::{Authority, SERVER_LIFETIME},
};

/// The files of `control-plane.agentPort.tls.secretName`: the chain, leaf first, and its key.
pub const CERT_FILE: &str = "ARMOURY_AGENT_TLS_CERT_FILE";
pub const KEY_FILE: &str = "ARMOURY_AGENT_TLS_KEY_FILE";

/// The operator's server chain and key; `Debug` shows the chain's length only.
#[derive(Clone)]
pub struct OperatorChain(pub Arc<CertifiedKey>);

impl std::fmt::Debug for OperatorChain {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "OperatorChain({} certificates)",
            self.0.cert.len()
        )
    }
}

/// The pair in the files `certificate` and `key`; `None` when neither is set. Errors name the
/// variable and the path, never a line of the files.
pub fn operator_chain(
    certificate: Option<String>,
    key: Option<String>,
) -> Result<Option<OperatorChain>, Error> {
    let invalid = |name, value: &str, rule| Error::Setting {
        name,
        value: value.to_owned(),
        rule,
    };
    let (certificate, key) = match (certificate, key) {
        (None, None) => return Ok(None),
        (Some(_), None) => return Err(invalid(KEY_FILE, "", "set with the certificate file")),
        (None, Some(_)) => return Err(invalid(CERT_FILE, "", "set with the key file")),
        (Some(certificate), Some(key)) => (certificate, key),
    };
    let chain: Vec<CertificateDer<'static>> = CertificateDer::pem_file_iter(&certificate)
        .and_then(Iterator::collect)
        .map_err(|_| {
            invalid(
                CERT_FILE,
                &certificate,
                "a readable PEM file of certificates",
            )
        })?;
    if chain.is_empty() {
        let rule = "a PEM file that holds the certificate chain, leaf first";
        return Err(invalid(CERT_FILE, &certificate, rule));
    }
    let private = PrivateKeyDer::from_pem_file(&key)
        .map_err(|_| invalid(KEY_FILE, &key, "a readable PEM file of one private key"))?;
    let provider = rustls::crypto::aws_lc_rs::default_provider();
    let rule = "its first certificate is not for the key in ARMOURY_AGENT_TLS_KEY_FILE";
    let certified =
        CertifiedKey::from_der(chain, private, &provider).map_err(|error| match error {
            rustls::Error::InconsistentKeys(_) => invalid(CERT_FILE, &certificate, rule),
            // Any other error is the key's: a kind that the port cannot sign with.
            _ => invalid(KEY_FILE, &key, "an RSA, ECDSA or Ed25519 private key"),
        })?;
    Ok(Some(OperatorChain(Arc::new(certified))))
}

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

/// Client certificates from the CA are verified when present; the server presents the operator's
/// chain when one is set, else the built-in one.
pub fn server_config(
    authority: Arc<Authority>,
    operator: Option<OperatorChain>,
) -> Result<ServerConfig, Error> {
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let mut roots = RootCertStore::empty();
    roots.add(authority.ca_der().clone())?;
    let verifier = WebPkiClientVerifier::builder_with_provider(Arc::new(roots), provider.clone())
        .allow_unauthenticated()
        .build()
        .map_err(|error| rustls::Error::General(error.to_string()))?;
    let resolver: Arc<dyn ResolvesServerCert> = match operator {
        Some(OperatorChain(chain)) => Arc::new(SingleCertAndKey::from(chain)),
        None => Arc::new(ServerCertificate::new(authority, provider.clone())?),
    };
    let mut config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .with_client_cert_verifier(verifier)
        .with_cert_resolver(resolver);
    config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    Ok(config)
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

    #[test]
    fn the_operator_pair_takes_a_sec1_key_and_names_the_file_at_fault()
    -> Result<(), Box<dyn std::error::Error>> {
        use base64::{Engine, engine::general_purpose::STANDARD};
        let folder = std::env::temp_dir().join(format!("armoury-pair-{}", std::process::id()));
        std::fs::create_dir_all(&folder)?;
        let write = |name: &str, label: &str, der: &[u8]| -> std::io::Result<Option<String>> {
            let pem = format!(
                "-----BEGIN {label}-----\n{}\n-----END {label}-----\n",
                STANDARD.encode(der)
            );
            let file = folder.join(name);
            std::fs::write(&file, pem)?;
            Ok(Some(file.display().to_string()))
        };
        let key = rcgen::KeyPair::generate()?;
        let host = vec!["agents.corp.example".to_owned()];
        let leaf = rcgen::CertificateParams::new(host)?.self_signed(&key)?;
        let certificate = write("tls.crt", "CERTIFICATE", leaf.der())?;
        // cert-manager writes PKCS #1 or SEC1 by default; SEC1 is the octet string inside PKCS #8.
        let pkcs8 = key.serialize_der();
        let (_, parsed) = x509_parser::der_parser::parse_der(&pkcs8)?;
        let sec1 = parsed.as_sequence()?.get(2).ok_or("no key")?.as_slice()?;
        let sec1 = write("sec1.key", "EC PRIVATE KEY", sec1)?;
        assert!(operator_chain(certificate.clone(), sec1)?.is_some());

        let faulty = |key| operator_chain(certificate.clone(), key).map(|_| ());
        let unusable = faulty(write("unusable.key", "PRIVATE KEY", &[0x30, 0x00])?);
        let named = |name| move |error: &Error| matches!(error, Error::Setting { name: at, .. } if *at == name);
        assert!(
            unusable.as_ref().is_err_and(named(KEY_FILE)),
            "{unusable:?}"
        );
        let other = rcgen::KeyPair::generate()?.serialize_der();
        let mismatch = faulty(write("other.key", "PRIVATE KEY", &other)?);
        assert!(
            mismatch.as_ref().is_err_and(named(CERT_FILE)),
            "{mismatch:?}"
        );
        let _ = std::fs::remove_dir_all(&folder);
        Ok(())
    }
}

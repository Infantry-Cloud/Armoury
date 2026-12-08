//! Unit tests of the agent identity: the renewal time and the server check before the token is sent.

use rcgen::{
    BasicConstraints, CertificateParams, ExtendedKeyUsagePurpose, IsCa, Issuer, KeyPair, SanType,
};
use rustls::{
    client::danger::ServerCertVerifier,
    pki_types::{CertificateDer, ServerName, UnixTime},
};

use super::{
    client::{Anchor, Gateway, SERVER_NAME, spki_sha256},
    *,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A CA and a server certificate for `name` that it signs: (CA DER, leaf DER).
fn chain(name: &str) -> Result<(Vec<u8>, Vec<u8>), Box<dyn std::error::Error>> {
    let ca_key = KeyPair::generate()?;
    let mut ca = CertificateParams::default();
    ca.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    let ca_der = ca.self_signed(&ca_key)?.der().to_vec();
    let mut leaf = CertificateParams::default();
    leaf.subject_alt_names = vec![SanType::DnsName(name.try_into()?)];
    leaf.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    let leaf_der = leaf.signed_by(&KeyPair::generate()?, &Issuer::from_params(&ca, &ca_key))?;
    Ok((ca_der, leaf_der.der().to_vec()))
}

fn verify(anchor: Anchor, ca: &[u8], leaf: &[u8]) -> bool {
    let presented = [CertificateDer::from(ca.to_vec())];
    // The agent dials an address; only the fixed name and the CA count.
    let dialled = ServerName::try_from("10.0.0.7").unwrap();
    Gateway::new(anchor)
        .verify_server_cert(
            &CertificateDer::from(leaf.to_vec()),
            &presented,
            &dialled,
            &[],
            UnixTime::now(),
        )
        .is_ok()
}

#[test]
fn renewal_is_due_at_half_the_lifetime() -> TestResult {
    let key = KeyPair::generate()?;
    let mut params = CertificateParams::default();
    params.not_before = time_at(1_000_000)?;
    params.not_after = time_at(1_000_000 + 30 * 24 * 3600)?;
    let certificate = params.self_signed(&key)?.der().to_vec();
    let half = 1_000_000 + 15 * 24 * 3600;
    assert_eq!(
        renewal_due(&certificate, half - 60),
        Some(Duration::from_secs(60))
    );
    assert_eq!(
        renewal_due(&certificate, half + 60),
        Some(Duration::ZERO),
        "overdue renews at once"
    );
    assert_eq!(renewal_due(b"not a certificate", half), None);
    Ok(())
}

#[test]
fn a_server_outside_the_token_ca_is_refused() -> TestResult {
    let (ca, leaf) = chain(SERVER_NAME)?;
    let (other_ca, other_leaf) = chain(SERVER_NAME)?;
    let fingerprint = spki_sha256(&ca).ok_or("no fingerprint")?;
    // The token's CA is found in the presented chain, whatever address was dialled.
    assert!(verify(Anchor::Fingerprint(fingerprint), &ca, &leaf));
    // Another CA, even with the same server name, is refused before the token is sent.
    assert!(!verify(
        Anchor::Fingerprint(fingerprint),
        &other_ca,
        &other_leaf
    ));
    // The right CA, but a certificate for another name.
    let (named_ca, named_leaf) = chain("elsewhere.example")?;
    let named = spki_sha256(&named_ca).ok_or("no fingerprint")?;
    assert!(!verify(Anchor::Fingerprint(named), &named_ca, &named_leaf));
    // After enrolment the stored CA is the anchor.
    assert!(verify(
        Anchor::Ca(CertificateDer::from(ca.clone())),
        &ca,
        &leaf
    ));
    assert!(!verify(
        Anchor::Ca(CertificateDer::from(ca)),
        &other_ca,
        &other_leaf
    ));
    Ok(())
}

#[test]
fn a_token_gives_its_fingerprint_only_in_the_v1_form() {
    let token = format!(
        "armoury-enroll-v1.{}.{}",
        "A".repeat(43),
        URL_SAFE_NO_PAD.encode([9_u8; 32])
    );
    assert_eq!(token_fingerprint(&token), Some([9; 32]));
    assert_eq!(token_fingerprint(&token.replace("-v1.", "-v2.")), None);
    assert_eq!(token_fingerprint("armoury-enroll-v1.only"), None);
}

#[test]
fn retries_back_off_to_one_hour() {
    assert_eq!(backoff(1), Duration::from_secs(60));
    assert_eq!(backoff(2), Duration::from_secs(120));
    assert_eq!(backoff(20), Duration::from_secs(3600));
}

fn time_at(seconds: i64) -> Result<time::OffsetDateTime, Box<dyn std::error::Error>> {
    Ok(time::OffsetDateTime::from_unix_timestamp(seconds)?)
}

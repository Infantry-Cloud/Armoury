//! Unit tests of the agent identity: the start decision, the answers, the renewal time and the
//! server check before the token is sent.

use rcgen::{
    BasicConstraints, CertificateParams, ExtendedKeyUsagePurpose, IsCa, Issuer, KeyPair, SanType,
};
use rustls::{
    client::danger::ServerCertVerifier,
    pki_types::{CertificateDer, ServerName, UnixTime},
};

use agent_proto::v1::{IdentityError, IdentityErrorCode, IdentityResponse};
use prost::Message;

use super::{
    client::{Anchor, Gateway, Outcome, SERVER_NAME, outcome, spki_sha256},
    renewal::renewal_due,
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

#[test]
fn the_identity_secret_reads_back_what_it_stores() -> TestResult {
    let stored = Identity {
        key_der: b"key".to_vec(),
        certificate_der: b"certificate".to_vec(),
        ca_der: b"ca".to_vec(),
        token_sha256: Some(token_sha256("first")),
    };
    let data = secret::data(&stored);
    let keys: Vec<&str> = data.keys().map(String::as_str).collect();
    assert_eq!(keys, ["ca", "certificate", "key", "token-sha256"]);
    let read = secret::identity(&data).ok_or("every value is stored")?;
    assert_eq!(read.key_der, stored.key_der);
    assert_eq!(read.certificate_der, stored.certificate_der);
    assert_eq!(read.ca_der, stored.ca_der);
    assert_eq!(read.token_sha256, stored.token_sha256);
    // A restart keeps this identity with the token that made it.
    assert_eq!(start(Some(&read), Some("first")), Start::Keep);

    let without_hash = Identity {
        token_sha256: None,
        ..stored
    };
    let read = secret::identity(&secret::data(&without_hash)).ok_or("no hash")?;
    assert_eq!(read.token_sha256, None);
    let mut partial = secret::data(&without_hash);
    partial.remove("ca");
    assert!(
        secret::identity(&partial).is_none(),
        "an identity without its CA"
    );
    Ok(())
}

#[test]
fn the_start_enrols_only_with_a_token_that_did_not_make_the_stored_identity() {
    let stored = |token: Option<&str>| Identity {
        key_der: Vec::new(),
        certificate_der: Vec::new(),
        ca_der: Vec::new(),
        token_sha256: token.map(token_sha256),
    };
    let made = stored(Some("first"));
    assert_eq!(start(None, None), Start::Wait);
    assert_eq!(start(None, Some("first")), Start::Enrol("first"));
    assert_eq!(start(Some(&made), None), Start::Keep);
    assert_eq!(
        start(Some(&made), Some("first")),
        Start::Keep,
        "the same token is spent"
    );
    assert_eq!(start(Some(&made), Some("second")), Start::Enrol("second"));
    assert_eq!(
        start(Some(&stored(None)), Some("first")),
        Start::Enrol("first")
    );
}

#[test]
fn a_refusal_is_final_and_a_server_error_is_tried_again() {
    let refusal = |code: IdentityErrorCode| {
        IdentityError {
            code: code.into(),
            ..Default::default()
        }
        .encode_to_vec()
    };
    let issued = IdentityResponse {
        not_after: 42,
        ..Default::default()
    };
    assert!(matches!(
        outcome(200, &issued.encode_to_vec()),
        Ok(Outcome::Issued(identity)) if identity.not_after == 42
    ));
    assert!(matches!(
        outcome(403, &refusal(IdentityErrorCode::TokenUsed)),
        Ok(Outcome::Refused(IdentityErrorCode::TokenUsed))
    ));
    assert!(matches!(
        outcome(401, &refusal(IdentityErrorCode::CertificateRequired)),
        Ok(Outcome::Refused(IdentityErrorCode::CertificateRequired))
    ));
    assert!(matches!(
        outcome(500, &refusal(IdentityErrorCode::TokenUsed)),
        Err(Error::Status(500))
    ));
    assert!(
        matches!(outcome(404, b""), Err(Error::Status(404))),
        "a 4xx without a code"
    );
}

#[test]
fn only_another_ca_or_name_is_a_wrong_server() -> TestResult {
    let (ca, leaf) = chain(SERVER_NAME)?;
    let (other_ca, other_leaf) = chain(SERVER_NAME)?;
    let fingerprint = spki_sha256(&ca).ok_or("no fingerprint")?;
    let check = |ca: &[u8], leaf: &[u8], at: UnixTime| {
        let gateway = Gateway::new(Anchor::Fingerprint(fingerprint));
        let presented = [CertificateDer::from(ca.to_vec())];
        let name = ServerName::try_from(SERVER_NAME).map_err(|error| error.to_string());
        let leaf = CertificateDer::from(leaf.to_vec());
        name.map(|name| {
            let verified = gateway.verify_server_cert(&leaf, &presented, &name, &[], at);
            (verified.is_ok(), gateway.is_wrong_server())
        })
    };
    assert_eq!(check(&ca, &leaf, UnixTime::now())?, (true, false));
    assert_eq!(
        check(&other_ca, &other_leaf, UnixTime::now())?,
        (false, true)
    );
    // A clock far behind the certificate: refused, but tried again later.
    let long_ago = UnixTime::since_unix_epoch(Duration::from_secs(1_000));
    assert_eq!(check(&ca, &leaf, long_ago)?, (false, false));
    Ok(())
}

fn time_at(seconds: i64) -> Result<time::OffsetDateTime, Box<dyn std::error::Error>> {
    Ok(time::OffsetDateTime::from_unix_timestamp(seconds)?)
}

#[test]
fn token_used_after_a_failed_try_names_a_lost_answer() {
    assert!(lost_answer(IdentityErrorCode::TokenUsed, 1));
    assert!(
        !lost_answer(IdentityErrorCode::TokenUsed, 0),
        "used before this run"
    );
    assert!(!lost_answer(IdentityErrorCode::TokenExpired, 2));
}

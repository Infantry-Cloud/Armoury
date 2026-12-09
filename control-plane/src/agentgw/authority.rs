//! The built-in agent CA: made one time under an advisory lock, its key sealed under the master
//! key; it issues the client certificates from CSRs and the agent port's server certificate.

use std::time::Duration;

use agent_proto::port::SERVER_NAME;
use rcgen::{
    BasicConstraints, CertificateParams, CertificateSigningRequestParams, DistinguishedName,
    DnType, ExtendedKeyUsagePurpose, IsCa, Issuer, KeyPair, KeyUsagePurpose, PublicKey, SanType,
    SerialNumber,
};
use rustls::pki_types::{CertificateDer, CertificateSigningRequestDer};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;
use x509_parser::{extensions::GeneralName, prelude::FromDer, prelude::X509Certificate};

use super::Error;
use crate::keyring::{MasterKeys, Sealed};

const CLUSTER_URN: &str = "urn:armoury:cluster:";
/// `pg_advisory_xact_lock` key of the CA creation, so two starts never make two CAs.
const CREATE_LOCK: i64 = 0x6172_6d6f_7572_7901;
/// ponytail: no CA rotation; upgrade path a second CA row with an overlap period.
const CA_LIFETIME: Duration = Duration::from_secs(20 * 365 * 24 * 60 * 60);
/// The server certificate is re-issued in memory at half this lifetime.
pub const SERVER_LIFETIME: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// `not_before` lies this far back, for clocks that run behind.
const CLOCK_SKEW: Duration = Duration::from_secs(5 * 60);

/// The stored CA row: its ID, certificate and sealed key.
type StoredCa = (Uuid, Vec<u8>, String, Vec<u8>, Vec<u8>);

/// A certificate as issued.
pub struct Issued {
    pub der: Vec<u8>,
    /// Unix seconds.
    pub not_after: i64,
}

impl Issued {
    /// SHA-256 of the DER form, in hex: the fingerprint that the ledger records.
    pub fn sha256(&self) -> String {
        hex::encode(Sha256::digest(&self.der))
    }
}

/// The CA with its key, in memory only; `Debug` shows the fingerprint.
pub struct Authority {
    issuer: Issuer<'static, KeyPair>,
    ca_der: CertificateDer<'static>,
    fingerprint: [u8; 32],
}

impl std::fmt::Debug for Authority {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Authority")
            .field("fingerprint", &hex::encode(self.fingerprint))
            .finish_non_exhaustive()
    }
}

impl Authority {
    /// Opens the stored CA, or makes and stores it when none exists yet.
    pub async fn load_or_create(pool: &PgPool, keys: &MasterKeys) -> Result<Self, Error> {
        let mut transaction = pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(CREATE_LOCK)
            .execute(&mut *transaction)
            .await?;
        let stored: Option<StoredCa> = sqlx::query_as(
            "SELECT id, certificate, key_id, wrapped_key, ciphertext FROM agentgw.authority \
             ORDER BY created_at LIMIT 1",
        )
        .fetch_optional(&mut *transaction)
        .await?;
        let authority = match stored {
            Some((id, certificate, key_id, wrapped_key, ciphertext)) => {
                let sealed = Sealed {
                    key_id,
                    wrapped_key,
                    ciphertext,
                };
                let key = KeyPair::try_from(keys.open(id, &sealed)?.as_slice())?;
                Self::new(certificate, key)?
            }
            None => {
                let (id, certificate, key) = create()?;
                let sealed = keys.seal(id, &key.serialize_der())?;
                sqlx::query(
                    "INSERT INTO agentgw.authority (id, certificate, key_id, wrapped_key, ciphertext) \
                     VALUES ($1, $2, $3, $4, $5)",
                )
                .bind(id)
                .bind(&certificate)
                .bind(&sealed.key_id)
                .bind(&sealed.wrapped_key)
                .bind(&sealed.ciphertext)
                .execute(&mut *transaction)
                .await?;
                tracing::info!("agent certificate authority created");
                Self::new(certificate, key)?
            }
        };
        transaction.commit().await?;
        Ok(authority)
    }

    /// A new CA in memory only, for unit tests.
    #[cfg(test)]
    pub(super) fn generated() -> Result<Self, Error> {
        let (_, certificate, key) = create()?;
        Self::new(certificate, key)
    }

    fn new(certificate: Vec<u8>, key: KeyPair) -> Result<Self, Error> {
        let ca_der = CertificateDer::from(certificate);
        let (_, parsed) = X509Certificate::from_der(&ca_der).map_err(|_| Error::StoredCa)?;
        let fingerprint = Sha256::digest(parsed.public_key().raw).into();
        Ok(Self {
            issuer: Issuer::from_ca_cert_der(&ca_der, key)?,
            ca_der,
            fingerprint,
        })
    }

    /// SHA-256 of the CA's SubjectPublicKeyInfo: the part of a token that the agent checks first.
    pub fn fingerprint(&self) -> &[u8; 32] {
        &self.fingerprint
    }

    pub fn ca_der(&self) -> &CertificateDer<'static> {
        &self.ca_der
    }

    /// A client certificate for `public_key` that names the cluster and generation, and nothing
    /// that the CSR asked for.
    pub fn issue_client(
        &self,
        public_key: &PublicKey,
        cluster: Uuid,
        generation: i64,
        lifetime: Duration,
    ) -> Result<Issued, Error> {
        let mut params = leaf_params("armoury-agent", lifetime)?;
        let urn = format!("{CLUSTER_URN}{cluster}:{generation}");
        params.subject_alt_names = vec![SanType::URI(urn.try_into()?)];
        params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ClientAuth];
        let not_after = params.not_after.unix_timestamp();
        let certificate = params.signed_by(public_key, &self.issuer)?;
        Ok(Issued {
            der: certificate.der().to_vec(),
            not_after,
        })
    }

    /// The server certificate for `SERVER_NAME` with a new key, as PKCS #8.
    pub fn issue_server(&self) -> Result<(Issued, Vec<u8>), Error> {
        let key = KeyPair::generate()?;
        let mut params = leaf_params(SERVER_NAME, SERVER_LIFETIME)?;
        params.subject_alt_names = vec![SanType::DnsName(SERVER_NAME.try_into()?)];
        params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        let not_after = params.not_after.unix_timestamp();
        let certificate = params.signed_by(&key, &self.issuer)?;
        let issued = Issued {
            der: certificate.der().to_vec(),
            not_after,
        };
        Ok((issued, key.serialize_der()))
    }
}

/// The public key of a CSR whose signature verifies; `None` for anything else.
pub fn csr_public_key(der: &[u8]) -> Option<PublicKey> {
    let request =
        CertificateSigningRequestParams::from_der(&CertificateSigningRequestDer::from(der));
    request.ok().map(|request| request.public_key)
}

/// The cluster and generation of a client certificate that the CA issued.
pub fn cluster_of(certificate: &[u8]) -> Option<(Uuid, i64)> {
    let (_, parsed) = X509Certificate::from_der(certificate).ok()?;
    let names = parsed.subject_alternative_name().ok()??;
    let [GeneralName::URI(uri)] = names.value.general_names.as_slice() else {
        return None;
    };
    let (id, generation) = uri.strip_prefix(CLUSTER_URN)?.split_once(':')?;
    Some((id.parse().ok()?, generation.parse().ok()?))
}

/// The end of a certificate's validity, in Unix seconds.
pub fn not_after_of(certificate: &[u8]) -> Option<i64> {
    let (_, parsed) = X509Certificate::from_der(certificate).ok()?;
    Some(parsed.validity().not_after.timestamp())
}

/// A new CA: its record ID, certificate and key.
fn create() -> Result<(Uuid, Vec<u8>, KeyPair), Error> {
    let key = KeyPair::generate()?;
    let mut params = CertificateParams::default();
    params.distinguished_name = name("Armoury agent CA");
    params.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
    params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    params.serial_number = Some(serial()?);
    (params.not_before, params.not_after) = validity(CA_LIFETIME)?;
    let certificate = params.self_signed(&key)?;
    Ok((Uuid::now_v7(), certificate.der().to_vec(), key))
}

fn leaf_params(common_name: &str, lifetime: Duration) -> Result<CertificateParams, Error> {
    let mut params = CertificateParams::default();
    params.distinguished_name = name(common_name);
    params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    params.use_authority_key_identifier_extension = true;
    params.serial_number = Some(serial()?);
    (params.not_before, params.not_after) = validity(lifetime)?;
    Ok(params)
}

fn name(common_name: &str) -> DistinguishedName {
    let mut name = DistinguishedName::new();
    name.push(DnType::CommonName, common_name);
    name
}

/// 16 random bytes with the top bit clear, so the serial stays a positive integer.
fn serial() -> Result<SerialNumber, Error> {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| Error::Random)?;
    bytes[0] &= 0x7f;
    Ok(SerialNumber::from_slice(&bytes))
}

fn validity(lifetime: Duration) -> Result<(OffsetDateTime, OffsetDateTime), Error> {
    let now = OffsetDateTime::now_utc();
    let later = |by: Duration| time::Duration::try_from(by).ok();
    let not_before = later(CLOCK_SKEW).and_then(|skew| now.checked_sub(skew));
    let not_after = later(lifetime).and_then(|lifetime| now.checked_add(lifetime));
    not_before.zip(not_after).ok_or(Error::Validity)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_client_certificate_names_only_its_cluster_and_generation() -> Result<(), Error> {
        let (_, certificate, key) = create()?;
        let authority = Authority::new(certificate, key)?;
        let agent = KeyPair::generate()?;
        let mut asked = CertificateParams::default();
        asked.subject_alt_names = vec![SanType::URI(
            "urn:armoury:cluster:00000000-0000-7000-8000-000000000001:9".try_into()?,
        )];
        let csr = asked.serialize_request(&agent)?;
        let public_key = csr_public_key(csr.der()).ok_or(Error::StoredCa)?;
        let cluster = Uuid::now_v7();
        let issued = authority.issue_client(&public_key, cluster, 3, SERVER_LIFETIME)?;
        assert_eq!(cluster_of(&issued.der), Some((cluster, 3)));
        assert!(csr_public_key(b"not a csr").is_none());
        // A CSR that parses but whose signature does not match its key proves no key.
        let mut forged = csr.der().to_vec();
        if let Some(last) = forged.last_mut() {
            *last ^= 0x01;
        }
        let parsed =
            x509_parser::certification_request::X509CertificationRequest::from_der(&forged);
        assert!(parsed.is_ok(), "the forged CSR still parses");
        assert!(csr_public_key(&forged).is_none());
        Ok(())
    }
}

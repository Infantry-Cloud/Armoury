//! Google Artifact Registry: a service-account JWT grant (RS256 via aws-lc-rs) and `packages.list`.

use armoury_httpapi::models::FailureCode;
use aws_lc_rs::{rand::SystemRandom, signature};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use oci_client::secrets::RegistryAuth;
use serde::Deserialize;
use serde_json::json;

use super::{Endpoints, ProviderPage, field, json};
use crate::inventory::{Credentials, Failure};

/// NOTE: the service account's IAM role keeps it read-only; the scope only admits the APIs.
const SCOPE: &str = "https://www.googleapis.com/auth/cloud-platform";
const PAGE_SIZE: u32 = 100;
const TOKEN_LIFETIME_SECONDS: i64 = 3600;

pub struct Session {
    access_token: String,
    location: String,
    project: String,
    repository: String,
}

#[derive(Deserialize)]
struct ServiceAccountKey {
    client_email: String,
    private_key: String,
}

#[derive(Deserialize)]
struct TokenAnswer {
    access_token: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PackagesAnswer {
    #[serde(default)]
    packages: Vec<Package>,
    next_page_token: Option<String>,
}

#[derive(Deserialize)]
struct Package {
    name: String,
}

impl Session {
    /// The access token that Google exchanged, kept out of messages.
    pub fn secret(&self) -> Option<&str> {
        Some(&self.access_token)
    }

    /// Exchanges a signed JWT for an access token; the registry takes it as `oauth2accesstoken`.
    pub async fn open(
        [location, project, repository]: [&String; 3],
        credentials: &Credentials,
        endpoints: &Endpoints,
    ) -> Result<(Self, RegistryAuth), Failure> {
        let key = field(&credentials.service_account_key, "service-account key")?;
        let assertion = assertion(key, endpoints.google_token.as_str(), jiff::Timestamp::now())?;
        let request = endpoints
            .http
            .post(endpoints.google_token.clone())
            .header("content-type", "application/x-www-form-urlencoded")
            .body(form(&[
                ("grant_type", "urn:ietf:params:oauth:grant-type:jwt-bearer"),
                ("assertion", &assertion),
            ]));
        let answer: TokenAnswer = json("the Google token endpoint", request).await?;
        let auth = RegistryAuth::Basic("oauth2accesstoken".to_owned(), answer.access_token.clone());
        let session = Self {
            access_token: answer.access_token,
            location: location.clone(),
            project: project.clone(),
            repository: repository.clone(),
        };
        Ok((session, auth))
    }

    pub async fn list(
        &self,
        endpoints: &Endpoints,
        token: Option<&str>,
    ) -> Result<ProviderPage, Failure> {
        let mut url = endpoints.artifact_registry.clone();
        url.set_path(&format!(
            "/v1/projects/{}/locations/{}/repositories/{}/packages",
            self.project, self.location, self.repository
        ));
        let mut query = vec![("pageSize", PAGE_SIZE.to_string())];
        if let Some(token) = token {
            query.push(("pageToken", token.to_owned()));
        }
        let request = endpoints
            .http
            .get(url)
            .query(&query)
            .bearer_auth(&self.access_token);
        let answer: PackagesAnswer = json("Artifact Registry", request).await?;
        let prefix = format!("{}/{}/", self.project, self.repository);
        let repositories = answer
            .packages
            .into_iter()
            .filter_map(|package| package_image(&package.name))
            .map(|image| format!("{prefix}{image}"))
            .collect();
        Ok(ProviderPage {
            repositories,
            next: answer.next_page_token.filter(|next| !next.is_empty()),
        })
    }
}

/// An `application/x-www-form-urlencoded` body (reqwest is built without its form feature).
fn form(pairs: &[(&str, &str)]) -> String {
    let Ok(mut url) = reqwest::Url::parse("http://form.invalid") else {
        return String::new();
    };
    url.query_pairs_mut().extend_pairs(pairs);
    url.query().unwrap_or_default().to_owned()
}

/// The image name of `projects/p/locations/l/repositories/r/packages/<name>`; `/` is `%2F` there.
fn package_image(name: &str) -> Option<String> {
    let encoded = name.rsplit_once("/packages/")?.1;
    Some(encoded.replace("%2F", "/").replace("%2f", "/"))
}

/// The RS256 JWT bearer grant (RFC 7523) of the service account, for `audience` at `now`.
fn assertion(key: &str, audience: &str, now: jiff::Timestamp) -> Result<String, Failure> {
    let unusable = |reason: &str| {
        Failure::new(
            FailureCode::Unauthorized,
            format!("the service-account key {reason}"),
        )
    };
    let key: ServiceAccountKey =
        serde_json::from_str(key).map_err(|_| unusable("is not a JSON key file"))?;
    let der = pem_body(&key.private_key).ok_or_else(|| unusable("has no PEM private key"))?;
    let pair = signature::RsaKeyPair::from_pkcs8(&der)
        .map_err(|_| unusable("has a private key that is not PKCS #8 RSA"))?;
    let issued = now.as_second();
    let header = URL_SAFE_NO_PAD.encode(json!({"alg": "RS256", "typ": "JWT"}).to_string());
    let claims = URL_SAFE_NO_PAD.encode(
        json!({
            "iss": key.client_email,
            "scope": SCOPE,
            "aud": audience,
            "iat": issued,
            "exp": issued + TOKEN_LIFETIME_SECONDS,
        })
        .to_string(),
    );
    let message = format!("{header}.{claims}");
    let mut signed = vec![0; pair.public_modulus_len()];
    pair.sign(
        &signature::RSA_PKCS1_SHA256,
        &SystemRandom::new(),
        message.as_bytes(),
        &mut signed,
    )
    .map_err(|_| unusable("cannot sign"))?;
    Ok(format!("{message}.{}", URL_SAFE_NO_PAD.encode(signed)))
}

/// The DER bytes of the first PEM block.
fn pem_body(pem: &str) -> Option<Vec<u8>> {
    let body: String = pem
        .lines()
        .map(str::trim)
        .skip_while(|line| !line.starts_with("-----BEGIN"))
        .skip(1)
        .take_while(|line| !line.starts_with("-----END"))
        .collect();
    STANDARD.decode(body).ok().filter(|der| !der.is_empty())
}

#[cfg(test)]
pub(super) fn assertion_for_test(key: &str, audience: &str) -> Result<String, Failure> {
    assertion(key, audience, jiff::Timestamp::now())
}

//! Amazon ECR: `GetAuthorizationToken` and `DescribeRepositories`, signed with SigV4 by hand.

use armoury_httpapi::models::FailureCode;
use aws_lc_rs::hmac;
use base64::{Engine, engine::general_purpose::STANDARD};
use oci_client::secrets::RegistryAuth;
use reqwest::Url;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::{Endpoints, ProviderPage, field, json};
use crate::inventory::{Credentials, Failure};

const TARGET_PREFIX: &str = "AmazonEC2ContainerRegistry_V20150921";
const PAGE_SIZE: u32 = 100;

pub struct Session {
    registry_id: String,
    region: String,
    access_key_id: String,
    secret_access_key: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AuthorizationAnswer {
    authorization_data: Vec<AuthorizationData>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AuthorizationData {
    authorization_token: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RepositoriesAnswer {
    #[serde(default)]
    repositories: Vec<Repository>,
    next_token: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Repository {
    repository_name: String,
}

impl Session {
    /// Checks the keys with `GetAuthorizationToken`; its token is the registry password.
    pub async fn open(
        registry_id: &str,
        region: &str,
        credentials: &Credentials,
        endpoints: &Endpoints,
    ) -> Result<(Self, RegistryAuth), Failure> {
        let session = Self {
            registry_id: registry_id.to_owned(),
            region: region.to_owned(),
            access_key_id: field(&credentials.access_key_id, "access key ID")?.to_owned(),
            secret_access_key: field(&credentials.secret_access_key, "secret access key")?
                .to_owned(),
        };
        let answer: AuthorizationAnswer = session
            .call(
                endpoints,
                "GetAuthorizationToken",
                &json!({"registryIds": [registry_id]}),
            )
            .await?;
        let invalid = || {
            Failure::new(
                FailureCode::InvalidResponse,
                "ECR gave no authorization token",
            )
        };
        let token = answer.authorization_data.first().ok_or_else(invalid)?;
        let decoded = STANDARD
            .decode(&token.authorization_token)
            .map_err(|_| invalid())?;
        let decoded = String::from_utf8(decoded).map_err(|_| invalid())?;
        let (user, password) = decoded.split_once(':').ok_or_else(invalid)?;
        let auth = RegistryAuth::Basic(user.to_owned(), password.to_owned());
        Ok((session, auth))
    }

    pub async fn list(
        &self,
        endpoints: &Endpoints,
        token: Option<&str>,
    ) -> Result<ProviderPage, Failure> {
        let mut body = json!({"registryId": self.registry_id, "maxResults": PAGE_SIZE});
        if let Some(token) = token {
            body["nextToken"] = Value::from(token);
        }
        let answer: RepositoriesAnswer =
            self.call(endpoints, "DescribeRepositories", &body).await?;
        Ok(ProviderPage {
            repositories: answer
                .repositories
                .into_iter()
                .map(|repository| repository.repository_name)
                .collect(),
            next: answer.next_token.filter(|next| !next.is_empty()),
        })
    }

    async fn call<T: serde::de::DeserializeOwned>(
        &self,
        endpoints: &Endpoints,
        action: &str,
        body: &Value,
    ) -> Result<T, Failure> {
        let url = match &endpoints.ecr {
            Some(url) => url.clone(),
            None => Url::parse(&format!("https://api.ecr.{}.amazonaws.com/", self.region))
                .map_err(|error| Failure::new(FailureCode::ProviderError, error.to_string()))?,
        };
        let host = match (url.host_str(), url.port()) {
            (Some(host), Some(port)) => format!("{host}:{port}"),
            (Some(host), None) => host.to_owned(),
            (None, _) => return Err(Failure::new(FailureCode::ProviderError, "no ECR host")),
        };
        let body = body.to_string();
        let target = format!("{TARGET_PREFIX}.{action}");
        let now = jiff::Timestamp::now();
        let signed = sign(&SigningInput {
            access_key_id: &self.access_key_id,
            secret_access_key: &self.secret_access_key,
            region: &self.region,
            host: &host,
            target: &target,
            amz_date: &now.strftime("%Y%m%dT%H%M%SZ").to_string(),
            body: &body,
        });
        let request = endpoints
            .http
            .post(url)
            .header("content-type", CONTENT_TYPE)
            .header("x-amz-date", signed.amz_date)
            .header("x-amz-target", target)
            .header("authorization", signed.authorization)
            .body(body);
        json(&format!("ECR {action}"), request).await
    }
}

const CONTENT_TYPE: &str = "application/x-amz-json-1.1";

struct SigningInput<'a> {
    access_key_id: &'a str,
    secret_access_key: &'a str,
    region: &'a str,
    host: &'a str,
    target: &'a str,
    amz_date: &'a str,
    body: &'a str,
}

struct Signed {
    amz_date: String,
    authorization: String,
}

/// AWS Signature Version 4 of one `POST /` JSON call to the `ecr` service.
fn sign(input: &SigningInput<'_>) -> Signed {
    let date = &input.amz_date[..8.min(input.amz_date.len())];
    let signed_headers = "content-type;host;x-amz-date;x-amz-target";
    let canonical = format!(
        "POST\n/\n\ncontent-type:{CONTENT_TYPE}\nhost:{}\nx-amz-date:{}\nx-amz-target:{}\n\n{signed_headers}\n{}",
        input.host,
        input.amz_date,
        input.target,
        hex::encode(Sha256::digest(input.body.as_bytes()))
    );
    let scope = format!("{date}/{}/ecr/aws4_request", input.region);
    let to_sign = format!(
        "AWS4-HMAC-SHA256\n{}\n{scope}\n{}",
        input.amz_date,
        hex::encode(Sha256::digest(canonical.as_bytes()))
    );
    let mac = |key: &[u8], data: &str| {
        hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, key), data.as_bytes())
            .as_ref()
            .to_vec()
    };
    let key = [date, input.region, "ecr", "aws4_request"].iter().fold(
        format!("AWS4{}", input.secret_access_key).into_bytes(),
        |key, part| mac(&key, part),
    );
    let signature = hex::encode(mac(&key, &to_sign));
    Signed {
        amz_date: input.amz_date.to_owned(),
        authorization: format!(
            "AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={signed_headers}, Signature={signature}",
            input.access_key_id
        ),
    }
}

#[cfg(test)]
pub(super) fn signature_for_test(secret: &str, amz_date: &str, body: &str) -> String {
    sign(&SigningInput {
        access_key_id: "AKIDEXAMPLE",
        secret_access_key: secret,
        region: "us-east-1",
        host: "api.ecr.us-east-1.amazonaws.com",
        target: "AmazonEC2ContainerRegistry_V20150921.DescribeRepositories",
        amz_date,
        body,
    })
    .authorization
}

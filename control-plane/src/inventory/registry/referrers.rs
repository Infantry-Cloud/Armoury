//! Whether a registry lists a Sigstore bundle for a digest: the OCI 1.1 referrers API, or the
//! `sha256-<hex>` referrers tag of a registry without it. A read that fails is an error, never "none".

use armoury_httpapi::models::FailureCode;
use oci_client::{
    Reference,
    errors::{OciDistributionError, OciErrorCode},
    manifest::{ImageIndexEntry, OciManifest},
};

use super::{Registry, oci_failure};
use crate::inventory::Failure;

/// The artifact type of a Sigstore bundle (a cosign 3 signature or attestation), any version.
const BUNDLE: &str = "application/vnd.dev.sigstore.bundle";

fn any_bundle(entries: &[ImageIndexEntry]) -> bool {
    entries.iter().any(|entry| {
        entry
            .artifact_type
            .as_deref()
            .is_some_and(|kind| kind.starts_with(BUNDLE))
    })
}

impl Registry {
    /// True when the registry lists a Sigstore bundle as a referrer of `digest`.
    pub async fn lists_signature_bundle(
        &self,
        repository: &str,
        digest: &str,
    ) -> Result<bool, Failure> {
        // The tag first: this read also gives the client its credentials for the referrers call.
        let tag = self.reference(repository, &digest.replacen(':', "-", 1));
        let tagged = match self.oci.fetch_manifest_digest(&tag, &self.auth).await {
            Ok(_) => true,
            Err(error) if oci_failure(&error).code == FailureCode::NotFound => false,
            Err(error) => return Err(oci_failure(&error)),
        };
        let subject = Reference::with_digest(self.host(), repository.to_owned(), digest.to_owned());
        match self.oci.pull_referrers(&subject, None).await {
            Ok(index) if any_bundle(&index.manifests) => return Ok(true),
            Ok(_) => {}
            Err(error) if no_api(&error) => {}
            Err(error) => return Err(oci_failure(&error)),
        }
        if !tagged {
            return Ok(false);
        }
        // NOTE: oci-client 0.18 reads a refused read of the referrers tag as "no referrers".
        match self.oci.pull_manifest(&tag, &self.auth).await {
            Ok((OciManifest::ImageIndex(index), _)) => Ok(any_bundle(&index.manifests)),
            Ok(_) => Ok(false),
            Err(error) => Err(oci_failure(&error)),
        }
    }
}

/// As go-containerregistry (cosign) reads it: a 400 or a body that is no index says the registry
/// has no referrers API, so the tag decides. A refusal or a rate limit stays an error.
fn no_api(error: &OciDistributionError) -> bool {
    match error {
        OciDistributionError::ServerError {
            code: 400 | 405 | 406,
            ..
        }
        | OciDistributionError::ManifestParsingError(_) => true,
        OciDistributionError::RegistryError { envelope, .. } => !matches!(
            envelope.errors.first().map(|error| &error.code),
            Some(OciErrorCode::Unauthorized | OciErrorCode::Denied | OciErrorCode::Toomanyrequests)
        ),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use axum::{
        Router,
        body::Body,
        extract::{Request, State},
        http::{Method, StatusCode},
        response::Response,
    };
    use oci_client::secrets::RegistryAuth;

    use super::*;
    use crate::inventory::stub_server::serve;

    const DIGEST: &str = "sha256:c65807f0db417acb213e4e982c1be730f93a58f34a06ff5115c81b0fc0fa8ddf";
    const TAG: &str = "sha256-c65807f0db417acb213e4e982c1be730f93a58f34a06ff5115c81b0fc0fa8ddf";
    const INDEX: &str = "application/vnd.oci.image.index.v1+json";

    /// How the stub answers the referrers API and the referrers tag: a status and a body.
    #[derive(Clone)]
    struct Answers {
        api: (u16, String),
        tag: (u16, String),
        /// The answer to a `GET` of the tag when its `HEAD` answers 200 with a digest.
        tag_get: Option<(u16, String)>,
    }

    fn index(artifact_types: &[&str]) -> String {
        let entries: Vec<_> = artifact_types
            .iter()
            .map(|kind| {
                serde_json::json!({
                    "mediaType": "application/vnd.oci.image.manifest.v1+json",
                    "digest": format!("sha256:{}", "b".repeat(64)),
                    "size": 2,
                    "artifactType": kind,
                })
            })
            .collect();
        serde_json::json!({ "schemaVersion": 2, "mediaType": INDEX, "manifests": entries })
            .to_string()
    }

    fn error(code: &str) -> String {
        format!(r#"{{"errors":[{{"code":"{code}","message":"{code}"}}]}}"#)
    }

    async fn answer(State(answers): State<Answers>, request: Request) -> Response {
        let path = request.uri().path();
        let head = request.method() == Method::HEAD;
        let (status, body) = match answers.tag_get.clone() {
            _ if path.contains("/referrers/") => answers.api,
            Some(_) if path.ends_with(TAG) && head => (200, String::new()),
            Some(got) if path.ends_with(TAG) => got,
            None if path.ends_with(TAG) => answers.tag,
            _ => (404, String::new()),
        };
        let mut response = Response::builder()
            .status(StatusCode::from_u16(status).unwrap())
            .header("content-type", INDEX);
        if head && answers.tag_get.is_some() {
            // A `HEAD` with a digest is the whole answer for oci-client: it reads no body then.
            response = response.header("docker-content-digest", DIGEST);
        }
        response.body(Body::from(body)).unwrap()
    }

    async fn listed(api: (u16, String), tag: (u16, String)) -> Result<bool, Failure> {
        read(Answers {
            api,
            tag,
            tag_get: None,
        })
        .await
    }

    async fn read(answers: Answers) -> Result<bool, Failure> {
        let router = Router::new().fallback(answer).with_state(answers);
        let base = serve(router).await;
        let registry =
            Registry::new(base, RegistryAuth::Anonymous, reqwest::Client::new()).unwrap();
        registry.lists_signature_bundle("team/app", DIGEST).await
    }

    #[tokio::test]
    async fn a_listed_bundle_is_found_by_the_api_or_by_the_tag() {
        let bundle = index(&["application/vnd.dev.sigstore.bundle.v0.3+json"]);
        let none = (404, error("NAME_UNKNOWN"));
        let by_api = listed((200, bundle.clone()), none.clone()).await;
        assert!(by_api.unwrap());
        let by_tag = listed(none.clone(), (200, bundle.clone())).await;
        assert!(by_tag.unwrap());
        // A registry that answers 400, or a page that is no index, has no referrers API: its tag counts.
        let no_api = [
            (400, "bad request".to_owned()),
            (400, error("UNSUPPORTED")),
            (200, "<html>not found</html>".to_owned()),
        ];
        for api in no_api {
            let what = format!("the referrers API answers {} {}", api.0, api.1);
            assert!(
                listed(api.clone(), (200, bundle.clone())).await.unwrap(),
                "{what}"
            );
            assert!(!listed(api, none.clone()).await.unwrap(), "{what}, no tag");
        }
    }

    #[tokio::test]
    async fn no_bundle_is_the_registrys_own_answer() {
        let none = (404, error("MANIFEST_UNKNOWN"));
        assert!(!listed(none.clone(), none.clone()).await.unwrap());
        assert!(!listed((200, index(&[])), none.clone()).await.unwrap());
        // Another artifact (an SBOM) is no signature bundle.
        let sbom = index(&["application/spdx+json"]);
        assert!(!listed(none, (200, sbom)).await.unwrap());
    }

    #[tokio::test]
    async fn a_read_that_fails_is_an_error_and_never_none() {
        let none = (404, error("MANIFEST_UNKNOWN"));
        let faults = [
            (500, error("UNKNOWN")),
            (503, "upstream unavailable".to_owned()),
            (429, error("TOOMANYREQUESTS")),
            (403, error("DENIED")),
        ];
        for fault in faults {
            let api = listed(fault.clone(), none.clone()).await;
            assert!(api.is_err(), "the referrers API answers {}", fault.0);
            let tag = listed(none.clone(), fault.clone()).await;
            assert!(tag.is_err(), "the referrers tag answers {}", fault.0);
        }
        assert!(listed((401, String::new()), none.clone()).await.is_err());
        // The tag exists (its `HEAD` answers), but its read is refused: oci-client says "none" there.
        let refused = Answers {
            api: none.clone(),
            tag: none,
            tag_get: Some((403, error("DENIED"))),
        };
        assert!(read(refused).await.is_err(), "a refused read of the tag");
    }
}

#![allow(unused_qualifications)]

#[cfg(feature = "server")]
use http::HeaderValue;
use validator::Validate;

#[cfg(feature = "server")]
use crate::header;
use crate::{models, types::*};

#[cfg(feature = "server")]
#[allow(dead_code)]
pub type SSE = std::pin::Pin<std::boxed::Box<dyn futures_util::Stream<Item = std::result::Result<axum::response::sse::Event, std::convert::Infallible>> + std::marker::Send + std::marker::Sync>>;

#[allow(dead_code)]
fn from_validation_error(e: validator::ValidationError) -> validator::ValidationErrors {
    let mut errs = validator::ValidationErrors::new();
    errs.add("na", e);
    errs
}

/// XSS detection relies on `ammonia`, which is only pulled in by the `server` feature.
/// Without it (e.g. models-only WASM builds), values are never flagged as HTML.
#[cfg(feature = "server")]
fn contains_html(v: &str) -> bool {
    ammonia::is_html(v)
}

#[cfg(not(feature = "server"))]
fn contains_html(_v: &str) -> bool {
    false
}

#[allow(dead_code)]
pub fn check_xss_string(v: &str) -> std::result::Result<(), validator::ValidationError> {
    if contains_html(v) {
        std::result::Result::Err(validator::ValidationError::new("xss detected"))
    } else {
        std::result::Result::Ok(())
    }
}

#[allow(dead_code)]
pub fn check_xss_vec_string(v: &[String]) -> std::result::Result<(), validator::ValidationError> {
    if v.iter().any(|i| contains_html(i)) {
        std::result::Result::Err(validator::ValidationError::new("xss detected"))
    } else {
        std::result::Result::Ok(())
    }
}

#[allow(dead_code)]
pub fn check_xss_map_string(
    v: &std::collections::HashMap<String, String>,
) -> std::result::Result<(), validator::ValidationError> {
    if v.keys().any(|k| contains_html(k)) || v.values().any(|v| contains_html(v)) {
        std::result::Result::Err(validator::ValidationError::new("xss detected"))
    } else {
        std::result::Result::Ok(())
    }
}

#[allow(dead_code)]
pub fn check_xss_map_nested<T>(
    v: &std::collections::HashMap<String, T>,
) -> std::result::Result<(), validator::ValidationError>
where
    T: validator::Validate,
{
    if v.keys().any(|k| contains_html(k)) || v.values().any(|v| v.validate().is_err()) {
        std::result::Result::Err(validator::ValidationError::new("xss detected"))
    } else {
        std::result::Result::Ok(())
    }
}

#[allow(dead_code)]
pub fn check_xss_map<T>(v: &std::collections::HashMap<String, T>) -> std::result::Result<(), validator::ValidationError> {
    if v.keys().any(|k| contains_html(k)) {
        std::result::Result::Err(validator::ValidationError::new("xss detected"))
    } else {
        std::result::Result::Ok(())
    }
}


    #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
    #[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
    pub struct CheckArtifactPathParams {
                pub id: uuid::Uuid,
    }



    #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
    #[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
    pub struct ListArtifactAuditTrailPathParams {
                pub id: uuid::Uuid,
    }


    #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
    #[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
    pub struct ListArtifactAuditTrailQueryParams {
            /// The `next_cursor` of the previous page.
                #[serde(rename = "cursor")]
                #[validate(
                        length(max = 256),
              )]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub cursor: Option<String>,
            /// Entries per page; 25 when omitted.
                #[serde(rename = "limit")]
                #[validate(
                        range(min = 1u32, max = 100u32),
              )]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub limit: Option<u32>,
    }


    #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
    #[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
    pub struct ListArtifactPackagesPathParams {
                pub id: uuid::Uuid,
    }


    #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
    #[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
    pub struct ListArtifactPackagesQueryParams {
            /// The `next_cursor` of the previous page.
                #[serde(rename = "cursor")]
                #[validate(
                        length(max = 8192),
              )]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub cursor: Option<String>,
            /// Packages per page; 25 when omitted.
                #[serde(rename = "limit")]
                #[validate(
                        range(min = 1u32, max = 100u32),
              )]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub limit: Option<u32>,
    }


    #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
    #[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
    pub struct ListArtifactsQueryParams {
            /// The `next_cursor` of the previous page.
                #[serde(rename = "cursor")]
                #[validate(
                        length(max = 2048),
              )]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub cursor: Option<String>,
            /// Software per page; 25 when omitted.
                #[serde(rename = "limit")]
                #[validate(
                        range(min = 1u32, max = 100u32),
              )]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub limit: Option<u32>,
    }




    #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
    #[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
    pub struct FinishOidcSignInQueryParams {
                #[serde(rename = "code")]
                #[validate(
                        length(max = 4096),
              )]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub code: Option<String>,
                #[serde(rename = "state")]
                #[validate(
                        length(max = 1024),
              )]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub state: Option<String>,
                #[serde(rename = "error")]
                #[validate(
                        length(max = 1024),
              )]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub error: Option<String>,
    }






    #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
    #[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
    pub struct CreateClusterEnrollmentPathParams {
                pub id: uuid::Uuid,
    }



    #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
    #[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
    pub struct ListClusterContainersPathParams {
                pub id: uuid::Uuid,
    }


    #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
    #[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
    pub struct ListClusterContainersQueryParams {
            /// Only the containers of this Kubernetes namespace.
                #[serde(rename = "namespace")]
                #[validate(
                        length(max = 253),
              )]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub namespace: Option<String>,
            /// The `next_cursor` of the previous page.
                #[serde(rename = "cursor")]
                #[validate(
                        length(max = 2048),
              )]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub cursor: Option<String>,
            /// Containers per page; 100 when omitted.
                #[serde(rename = "limit")]
                #[validate(
                        range(min = 1u32, max = 500u32),
              )]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub limit: Option<u32>,
    }



    #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
    #[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
    pub struct RevokeClusterPathParams {
                pub id: uuid::Uuid,
    }




    #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
    #[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
    pub struct DeleteConnectionPathParams {
                pub id: uuid::Uuid,
    }



    #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
    #[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
    pub struct ListConnectionsQueryParams {
            /// The `next_cursor` of the previous page.
                #[serde(rename = "cursor")]
                #[validate(
                        length(max = 256),
              )]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub cursor: Option<String>,
                #[serde(rename = "limit")]
                #[validate(
                        range(min = 1u32, max = 100u32),
              )]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub limit: Option<u32>,
    }


    #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
    #[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
    pub struct RetryConnectionPathParams {
                pub id: uuid::Uuid,
    }



    #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
    #[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
    pub struct TestConnectionQueryParams {
            /// Use the stored credentials of this connection when the body has none (an edit).
                #[serde(rename = "connection_id")]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub connection_id: Option<uuid::Uuid>,
    }


    #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
    #[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
    pub struct UpdateConnectionPathParams {
                pub id: uuid::Uuid,
    }



    #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
    #[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
    pub struct GetAuditEntryPathParams {
                pub id: uuid::Uuid,
    }




    #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
    #[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
    pub struct ListAuditEntriesQueryParams {
            /// The `next_cursor` of the previous page.
                #[serde(rename = "cursor")]
                #[validate(
                        length(max = 256),
              )]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub cursor: Option<String>,
            /// Entries per page; 25 when omitted.
                #[serde(rename = "limit")]
                #[validate(
                        range(min = 1u32, max = 100u32),
              )]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub limit: Option<u32>,
            /// Only the entries of this recorded type, for example `scan.completed`.
                #[serde(rename = "entry_type")]
                #[validate(
                        length(max = 200),
              )]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub entry_type: Option<String>,
            /// Only the entries about this kind of subject.
                #[serde(rename = "subject_kind")]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub subject_kind: Option<models::AuditSubjectKind>,
            /// Only the entries about this exact subject. For `finding:<id>` of a finding in scope, also the decisions that apply to it and were made under an earlier vulnerability ID.
                #[serde(rename = "subject")]
                #[validate(
                        length(max = 1024),
              )]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub subject: Option<String>,
            /// Only the entries recorded at this time or later.
                #[serde(rename = "from")]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub from: Option<jiff::Timestamp>,
            /// Only the entries recorded before this time.
                #[serde(rename = "to")]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub to: Option<jiff::Timestamp>,
    }



    #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
    #[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
    pub struct GetFindingPathParams {
            /// The `id` that the findings list gave.
                pub id: String,
    }



    #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
    #[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
    pub struct ListFindingsQueryParams {
            /// The `next_cursor` of the previous page.
                #[serde(rename = "cursor")]
                #[validate(
                        length(max = 2048),
              )]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub cursor: Option<String>,
            /// Finding groups per page; 25 when omitted.
                #[serde(rename = "limit")]
                #[validate(
                        range(min = 1u32, max = 100u32),
              )]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub limit: Option<u32>,
            /// True returns only the finding groups that need attention, in the same order.
                #[serde(rename = "needs_attention")]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub needs_attention: Option<bool>,
            /// Only the finding groups with a place on this artifact; `page.total` and `page.matching` count them, `page.counts` stays fleet-wide. Each one then has `artifact_status`, which `status` and `page.matching` read.
                #[serde(rename = "artifact_id")]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub artifact_id: Option<uuid::Uuid>,
            /// Only the vulnerabilities, or only the licence finding groups.
                #[serde(rename = "kind")]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub kind: Option<models::FindingKind>,
            /// Only the finding groups with this review status at any place; with `artifact_id`, at that artifact.
                #[serde(rename = "status")]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub status: Option<models::TriageStatus>,
            /// Only the finding groups of this severity group.
                #[serde(rename = "group")]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub group: Option<models::SeverityGroup>,
            /// A literal part, in upper or lower case, of the package name with its version (`name version` or `name@version`) or of any alias at any place; blank is no filter.
                #[serde(rename = "q")]
                #[validate(
                        length(max = 200),
              )]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub q: Option<String>,
    }











    #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
    #[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
    pub struct GetArtifactPathParams {
                pub id: uuid::Uuid,
    }




    #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
    #[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
    pub struct ListFindingPlacesPathParams {
            /// The `id` that the findings list gave.
                pub id: String,
    }



    #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
    #[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
    pub struct RecordDecisionPathParams {
            /// The `id` that the findings list gave.
                pub id: String,
    }



    #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
    #[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
    pub struct ExportVexQueryParams {
            /// The format of the document; `openvex` when omitted.
                #[serde(rename = "format")]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub format: Option<models::VexFormat>,
            /// Only the statements about this piece of software; the whole fleet when omitted.
                #[serde(rename = "artifact_id")]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub artifact_id: Option<uuid::Uuid>,
    }



    #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
    #[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
    pub struct ListVexDocumentsQueryParams {
            /// The `next_cursor` of the previous page.
                #[serde(rename = "cursor")]
                #[validate(
                        length(max = 256),
              )]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub cursor: Option<String>,
            /// Documents per page; 25 when omitted.
                #[serde(rename = "limit")]
                #[validate(
                        range(min = 1u32, max = 100u32),
              )]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub limit: Option<u32>,
    }


    #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
    #[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
    pub struct ListVexStatementsPathParams {
                pub id: uuid::Uuid,
    }


    #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
    #[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
    pub struct ListVexStatementsQueryParams {
            /// The `next_cursor` of the previous page.
                #[serde(rename = "cursor")]
                #[validate(
                        length(max = 256),
              )]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub cursor: Option<String>,
            /// Statements per page; 25 when omitted.
                #[serde(rename = "limit")]
                #[validate(
                        range(min = 1u32, max = 100u32),
              )]
                    #[serde(skip_serializing_if="Option::is_none")]
                    pub limit: Option<u32>,
    }



/// How the agent's last heartbeat reached the agent port: `grpc` (the gRPC report stream) or `long_poll` (the HTTPS long-poll fallback, where HTTP/2 cannot pass).
/// Enumeration of values.
/// Since this enum's variants do not hold data, we can easily define them as `#[repr(C)]`
/// which helps with FFI.
#[allow(non_camel_case_types, clippy::large_enum_variant)]
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "conversion", derive(frunk_enum_derive::LabelledGenericEnum))]
pub enum AgentTransport {
    #[serde(rename = "grpc")]
    Grpc,
    #[serde(rename = "long_poll")]
    LongPoll,
}

impl validator::Validate for AgentTransport
{
    fn validate(&self) -> std::result::Result<(), validator::ValidationErrors> {
        std::result::Result::Ok(())
    }
}

impl std::fmt::Display for AgentTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            AgentTransport::Grpc => write!(f, "grpc"),
            AgentTransport::LongPoll => write!(f, "long_poll"),
        }
    }
}

impl std::str::FromStr for AgentTransport {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "grpc" => std::result::Result::Ok(AgentTransport::Grpc),
            "long_poll" => std::result::Result::Ok(AgentTransport::LongPoll),
            _ => std::result::Result::Err(format!(r#"Value not valid: {s}"#)),
        }
    }
}


/// One piece of software in scope (present under a connection).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct Artifact {
    #[serde(rename = "id")]
    pub id: uuid::Uuid,

    /// The repository or package name.
    #[serde(rename = "name")]
          #[validate(custom(function = "check_xss_string"))]
    pub name: String,

    /// The package version, else the lowest tag, else the short digest.
    #[serde(rename = "version")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub version: Option<String>,

    #[serde(rename = "type")]
          #[validate(nested)]
    pub r_type: models::ArtifactType,

    #[serde(rename = "source")]
          #[validate(nested)]
    pub source: models::ArtifactSource,

    #[serde(rename = "state")]
          #[validate(nested)]
    pub state: models::ArtifactState,

    #[serde(rename = "step")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub step: Option<models::ArtifactStep>,

    /// `checked` only: the finding groups (key ID and package version) among its findings.
    #[serde(rename = "issues")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub issues: Option<i64>,

    /// The packages in its stored SBOM; absent before one is stored.
    #[serde(rename = "package_count")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub package_count: Option<i64>,

    #[serde(rename = "deployment")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub deployment: Option<models::ArtifactDeployment>,

}



impl Artifact {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(id: uuid::Uuid, name: String, r_type: models::ArtifactType, source: models::ArtifactSource, state: models::ArtifactState, ) -> Artifact {
        Artifact {
 id,
 name,
 version: None,
 r_type,
 source,
 state,
 step: None,
 issues: None,
 package_count: None,
 deployment: None,
        }
    }
}

/// Converts the Artifact value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for Artifact {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping id in query parameter serialization


            Some("name".to_string()),
            Some(self.name.to_string()),


            self.version.as_ref().map(|version| {
                [
                    "version".to_string(),
                    version.to_string(),
                ].join(",")
            }),

            // Skipping type in query parameter serialization

            // Skipping source in query parameter serialization

            // Skipping state in query parameter serialization

            // Skipping step in query parameter serialization


            self.issues.as_ref().map(|issues| {
                [
                    "issues".to_string(),
                    issues.to_string(),
                ].join(",")
            }),


            self.package_count.as_ref().map(|package_count| {
                [
                    "package_count".to_string(),
                    package_count.to_string(),
                ].join(",")
            }),

            // Skipping deployment in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a Artifact value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for Artifact {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub id: Vec<uuid::Uuid>,
            pub name: Vec<String>,
            pub version: Vec<String>,
            pub r_type: Vec<models::ArtifactType>,
            pub source: Vec<models::ArtifactSource>,
            pub state: Vec<models::ArtifactState>,
            pub step: Vec<models::ArtifactStep>,
            pub issues: Vec<i64>,
            pub package_count: Vec<i64>,
            pub deployment: Vec<models::ArtifactDeployment>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing Artifact".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "id" => intermediate_rep.id.push(<uuid::Uuid as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "name" => intermediate_rep.name.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "version" => intermediate_rep.version.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "type" => intermediate_rep.r_type.push(<models::ArtifactType as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "source" => intermediate_rep.source.push(<models::ArtifactSource as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "state" => intermediate_rep.state.push(<models::ArtifactState as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "step" => intermediate_rep.step.push(<models::ArtifactStep as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "issues" => intermediate_rep.issues.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "package_count" => intermediate_rep.package_count.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "deployment" => intermediate_rep.deployment.push(<models::ArtifactDeployment as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing Artifact".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(Artifact {
            id: intermediate_rep.id.into_iter().next().ok_or_else(|| "id missing in Artifact".to_string())?,
            name: intermediate_rep.name.into_iter().next().ok_or_else(|| "name missing in Artifact".to_string())?,
            version: intermediate_rep.version.into_iter().next(),
            r_type: intermediate_rep.r_type.into_iter().next().ok_or_else(|| "type missing in Artifact".to_string())?,
            source: intermediate_rep.source.into_iter().next().ok_or_else(|| "source missing in Artifact".to_string())?,
            state: intermediate_rep.state.into_iter().next().ok_or_else(|| "state missing in Artifact".to_string())?,
            step: intermediate_rep.step.into_iter().next(),
            issues: intermediate_rep.issues.into_iter().next(),
            package_count: intermediate_rep.package_count.into_iter().next(),
            deployment: intermediate_rep.deployment.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<Artifact> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<Artifact>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<Artifact>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for Artifact - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<Artifact> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <Artifact as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into Artifact - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// Where an image runs, linked by digest (never by tag); only an `image` can run. Present after any cluster agent has reported. A copy is a running container in a cluster that is not revoked; stale and disconnected clusters still count.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct ArtifactDeployment {
    #[serde(rename = "copies")]
    pub copies: i64,

    /// The clusters where it has copies.
    #[serde(rename = "clusters")]
    pub clusters: i64,

    /// The first of those clusters by name; absent without copies.
    #[serde(rename = "cluster")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub cluster: Option<String>,

    /// Without copies: when its last copy ended (a revoked cluster's at its revocation); absent when it never ran.
    #[serde(rename = "last_deployed_at")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub last_deployed_at: Option<jiff::Timestamp>,

    /// With copies in a `stale` or `disconnected` cluster: the earliest last heartbeat among those clusters. Its copies still count; they read as of this time.
    #[serde(rename = "as_of")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub as_of: Option<jiff::Timestamp>,

}



impl ArtifactDeployment {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(copies: i64, clusters: i64, ) -> ArtifactDeployment {
        ArtifactDeployment {
 copies,
 clusters,
 cluster: None,
 last_deployed_at: None,
 as_of: None,
        }
    }
}

/// Converts the ArtifactDeployment value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for ArtifactDeployment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("copies".to_string()),
            Some(self.copies.to_string()),


            Some("clusters".to_string()),
            Some(self.clusters.to_string()),


            self.cluster.as_ref().map(|cluster| {
                [
                    "cluster".to_string(),
                    cluster.to_string(),
                ].join(",")
            }),

            // Skipping last_deployed_at in query parameter serialization

            // Skipping as_of in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a ArtifactDeployment value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for ArtifactDeployment {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub copies: Vec<i64>,
            pub clusters: Vec<i64>,
            pub cluster: Vec<String>,
            pub last_deployed_at: Vec<jiff::Timestamp>,
            pub as_of: Vec<jiff::Timestamp>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing ArtifactDeployment".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "copies" => intermediate_rep.copies.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "clusters" => intermediate_rep.clusters.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "cluster" => intermediate_rep.cluster.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "last_deployed_at" => intermediate_rep.last_deployed_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "as_of" => intermediate_rep.as_of.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing ArtifactDeployment".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(ArtifactDeployment {
            copies: intermediate_rep.copies.into_iter().next().ok_or_else(|| "copies missing in ArtifactDeployment".to_string())?,
            clusters: intermediate_rep.clusters.into_iter().next().ok_or_else(|| "clusters missing in ArtifactDeployment".to_string())?,
            cluster: intermediate_rep.cluster.into_iter().next(),
            last_deployed_at: intermediate_rep.last_deployed_at.into_iter().next(),
            as_of: intermediate_rep.as_of.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<ArtifactDeployment> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<ArtifactDeployment>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<ArtifactDeployment>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for ArtifactDeployment - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<ArtifactDeployment> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <ArtifactDeployment as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into ArtifactDeployment - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// One piece of software: the list fields, its fingerprint, tags, packages, failure, its own finding group trend (as posture's, restricted to it) and provenance (its coverage, the SBOM caveats).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct ArtifactDetail {
    #[serde(rename = "id")]
    pub id: uuid::Uuid,

    #[serde(rename = "name")]
          #[validate(custom(function = "check_xss_string"))]
    pub name: String,

    #[serde(rename = "version")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub version: Option<String>,

    #[serde(rename = "type")]
          #[validate(nested)]
    pub r_type: models::ArtifactType,

    #[serde(rename = "source")]
          #[validate(nested)]
    pub source: models::ArtifactSource,

    #[serde(rename = "state")]
          #[validate(nested)]
    pub state: models::ArtifactState,

    #[serde(rename = "step")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub step: Option<models::ArtifactStep>,

    #[serde(rename = "issues")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub issues: Option<i64>,

    #[serde(rename = "package_count")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub package_count: Option<i64>,

    /// The manifest digest, or a package archive's checksum.
    #[serde(rename = "digest")]
          #[validate(custom(function = "check_xss_string"))]
    pub digest: String,

    #[serde(rename = "tags")]
          #[validate(custom(function = "check_xss_vec_string"))]
    pub tags: Vec<String>,

    /// The image config `created` time; absent when unknown.
    #[serde(rename = "built_at")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub built_at: Option<jiff::Timestamp>,

    /// When its last scan finished; absent before one.
    #[serde(rename = "last_checked_at")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub last_checked_at: Option<jiff::Timestamp>,

    #[serde(rename = "packages")]
          #[validate(nested)]
    pub packages: models::ArtifactPackageCounts,

    #[serde(rename = "failure")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub failure: Option<models::ArtifactFailure>,

    #[serde(rename = "issues_trend")]
          #[validate(nested)]
    pub issues_trend: Vec<models::TrendPoint>,

    #[serde(rename = "provenance")]
          #[validate(nested)]
    pub provenance: models::Provenance,

    #[serde(rename = "deployment")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub deployment: Option<models::ArtifactDeployment>,

    /// With `deployment`: where it runs, then where it ran by the latest end; at most 100.
    #[serde(rename = "locations")]
    #[validate(
            length(max = 100),
          nested,
    )]
    #[serde(skip_serializing_if="Option::is_none")]
    pub locations: Option<Vec<models::RunningLocation>>,

    #[serde(rename = "signature")]
          #[validate(nested)]
    pub signature: models::ArtifactSignature,

}



impl ArtifactDetail {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(id: uuid::Uuid, name: String, r_type: models::ArtifactType, source: models::ArtifactSource, state: models::ArtifactState, digest: String, tags: Vec<String>, packages: models::ArtifactPackageCounts, issues_trend: Vec<models::TrendPoint>, provenance: models::Provenance, signature: models::ArtifactSignature, ) -> ArtifactDetail {
        ArtifactDetail {
 id,
 name,
 version: None,
 r_type,
 source,
 state,
 step: None,
 issues: None,
 package_count: None,
 digest,
 tags,
 built_at: None,
 last_checked_at: None,
 packages,
 failure: None,
 issues_trend,
 provenance,
 deployment: None,
 locations: None,
 signature,
        }
    }
}

/// Converts the ArtifactDetail value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for ArtifactDetail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping id in query parameter serialization


            Some("name".to_string()),
            Some(self.name.to_string()),


            self.version.as_ref().map(|version| {
                [
                    "version".to_string(),
                    version.to_string(),
                ].join(",")
            }),

            // Skipping type in query parameter serialization

            // Skipping source in query parameter serialization

            // Skipping state in query parameter serialization

            // Skipping step in query parameter serialization


            self.issues.as_ref().map(|issues| {
                [
                    "issues".to_string(),
                    issues.to_string(),
                ].join(",")
            }),


            self.package_count.as_ref().map(|package_count| {
                [
                    "package_count".to_string(),
                    package_count.to_string(),
                ].join(",")
            }),


            Some("digest".to_string()),
            Some(self.digest.to_string()),


            Some("tags".to_string()),
            Some(self.tags.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")),

            // Skipping built_at in query parameter serialization

            // Skipping last_checked_at in query parameter serialization

            // Skipping packages in query parameter serialization

            // Skipping failure in query parameter serialization

            // Skipping issues_trend in query parameter serialization

            // Skipping provenance in query parameter serialization

            // Skipping deployment in query parameter serialization

            // Skipping locations in query parameter serialization

            // Skipping signature in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a ArtifactDetail value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for ArtifactDetail {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub id: Vec<uuid::Uuid>,
            pub name: Vec<String>,
            pub version: Vec<String>,
            pub r_type: Vec<models::ArtifactType>,
            pub source: Vec<models::ArtifactSource>,
            pub state: Vec<models::ArtifactState>,
            pub step: Vec<models::ArtifactStep>,
            pub issues: Vec<i64>,
            pub package_count: Vec<i64>,
            pub digest: Vec<String>,
            pub tags: Vec<Vec<String>>,
            pub built_at: Vec<jiff::Timestamp>,
            pub last_checked_at: Vec<jiff::Timestamp>,
            pub packages: Vec<models::ArtifactPackageCounts>,
            pub failure: Vec<models::ArtifactFailure>,
            pub issues_trend: Vec<Vec<models::TrendPoint>>,
            pub provenance: Vec<models::Provenance>,
            pub deployment: Vec<models::ArtifactDeployment>,
            pub locations: Vec<Vec<models::RunningLocation>>,
            pub signature: Vec<models::ArtifactSignature>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing ArtifactDetail".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "id" => intermediate_rep.id.push(<uuid::Uuid as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "name" => intermediate_rep.name.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "version" => intermediate_rep.version.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "type" => intermediate_rep.r_type.push(<models::ArtifactType as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "source" => intermediate_rep.source.push(<models::ArtifactSource as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "state" => intermediate_rep.state.push(<models::ArtifactState as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "step" => intermediate_rep.step.push(<models::ArtifactStep as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "issues" => intermediate_rep.issues.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "package_count" => intermediate_rep.package_count.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "digest" => intermediate_rep.digest.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    "tags" => return std::result::Result::Err("Parsing a container in this style is not supported in ArtifactDetail".to_string()),
                    #[allow(clippy::redundant_clone)]
                    "built_at" => intermediate_rep.built_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "last_checked_at" => intermediate_rep.last_checked_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "packages" => intermediate_rep.packages.push(<models::ArtifactPackageCounts as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "failure" => intermediate_rep.failure.push(<models::ArtifactFailure as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    "issues_trend" => return std::result::Result::Err("Parsing a container in this style is not supported in ArtifactDetail".to_string()),
                    #[allow(clippy::redundant_clone)]
                    "provenance" => intermediate_rep.provenance.push(<models::Provenance as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "deployment" => intermediate_rep.deployment.push(<models::ArtifactDeployment as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    "locations" => return std::result::Result::Err("Parsing a container in this style is not supported in ArtifactDetail".to_string()),
                    #[allow(clippy::redundant_clone)]
                    "signature" => intermediate_rep.signature.push(<models::ArtifactSignature as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing ArtifactDetail".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(ArtifactDetail {
            id: intermediate_rep.id.into_iter().next().ok_or_else(|| "id missing in ArtifactDetail".to_string())?,
            name: intermediate_rep.name.into_iter().next().ok_or_else(|| "name missing in ArtifactDetail".to_string())?,
            version: intermediate_rep.version.into_iter().next(),
            r_type: intermediate_rep.r_type.into_iter().next().ok_or_else(|| "type missing in ArtifactDetail".to_string())?,
            source: intermediate_rep.source.into_iter().next().ok_or_else(|| "source missing in ArtifactDetail".to_string())?,
            state: intermediate_rep.state.into_iter().next().ok_or_else(|| "state missing in ArtifactDetail".to_string())?,
            step: intermediate_rep.step.into_iter().next(),
            issues: intermediate_rep.issues.into_iter().next(),
            package_count: intermediate_rep.package_count.into_iter().next(),
            digest: intermediate_rep.digest.into_iter().next().ok_or_else(|| "digest missing in ArtifactDetail".to_string())?,
            tags: intermediate_rep.tags.into_iter().next().ok_or_else(|| "tags missing in ArtifactDetail".to_string())?,
            built_at: intermediate_rep.built_at.into_iter().next(),
            last_checked_at: intermediate_rep.last_checked_at.into_iter().next(),
            packages: intermediate_rep.packages.into_iter().next().ok_or_else(|| "packages missing in ArtifactDetail".to_string())?,
            failure: intermediate_rep.failure.into_iter().next(),
            issues_trend: intermediate_rep.issues_trend.into_iter().next().ok_or_else(|| "issues_trend missing in ArtifactDetail".to_string())?,
            provenance: intermediate_rep.provenance.into_iter().next().ok_or_else(|| "provenance missing in ArtifactDetail".to_string())?,
            deployment: intermediate_rep.deployment.into_iter().next(),
            locations: intermediate_rep.locations.into_iter().next(),
            signature: intermediate_rep.signature.into_iter().next().ok_or_else(|| "signature missing in ArtifactDetail".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<ArtifactDetail> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<ArtifactDetail>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<ArtifactDetail>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for ArtifactDetail - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<ArtifactDetail> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <ArtifactDetail as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into ArtifactDetail - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// Why the SBOM or scan failed, and when its job runs again.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct ArtifactFailure {
    /// Note: inline enums are not fully supported by openapi-generator
    #[serde(rename = "stage")]
          #[validate(custom(function = "check_xss_string"))]
    pub stage: String,

    #[serde(rename = "reason")]
          #[validate(custom(function = "check_xss_string"))]
    pub reason: String,

    /// When this reason first showed.
    #[serde(rename = "at")]
    pub at: jiff::Timestamp,

    /// The attempts so far, while the job retries.
    #[serde(rename = "attempt")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub attempt: Option<i64>,

    #[serde(rename = "next_attempt_at")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub next_attempt_at: Option<jiff::Timestamp>,

}



impl ArtifactFailure {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(stage: String, reason: String, at: jiff::Timestamp, ) -> ArtifactFailure {
        ArtifactFailure {
 stage,
 reason,
 at,
 attempt: None,
 next_attempt_at: None,
        }
    }
}

/// Converts the ArtifactFailure value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for ArtifactFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("stage".to_string()),
            Some(self.stage.to_string()),


            Some("reason".to_string()),
            Some(self.reason.to_string()),

            // Skipping at in query parameter serialization


            self.attempt.as_ref().map(|attempt| {
                [
                    "attempt".to_string(),
                    attempt.to_string(),
                ].join(",")
            }),

            // Skipping next_attempt_at in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a ArtifactFailure value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for ArtifactFailure {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub stage: Vec<String>,
            pub reason: Vec<String>,
            pub at: Vec<jiff::Timestamp>,
            pub attempt: Vec<i64>,
            pub next_attempt_at: Vec<jiff::Timestamp>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing ArtifactFailure".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "stage" => intermediate_rep.stage.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "reason" => intermediate_rep.reason.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "at" => intermediate_rep.at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "attempt" => intermediate_rep.attempt.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "next_attempt_at" => intermediate_rep.next_attempt_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing ArtifactFailure".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(ArtifactFailure {
            stage: intermediate_rep.stage.into_iter().next().ok_or_else(|| "stage missing in ArtifactFailure".to_string())?,
            reason: intermediate_rep.reason.into_iter().next().ok_or_else(|| "reason missing in ArtifactFailure".to_string())?,
            at: intermediate_rep.at.into_iter().next().ok_or_else(|| "at missing in ArtifactFailure".to_string())?,
            attempt: intermediate_rep.attempt.into_iter().next(),
            next_attempt_at: intermediate_rep.next_attempt_at.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<ArtifactFailure> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<ArtifactFailure>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<ArtifactFailure>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for ArtifactFailure - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<ArtifactFailure> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <ArtifactFailure as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into ArtifactFailure - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// One page of software; after any cluster agent has reported, deployed software comes first and `deployment` holds the fleet counts.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct ArtifactList {
    #[serde(rename = "items")]
          #[validate(nested)]
    pub items: Vec<models::Artifact>,

    #[serde(rename = "page")]
          #[validate(nested)]
    pub page: models::Page,

    #[serde(rename = "deployment")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub deployment: Option<models::DeploymentCounts>,

}



impl ArtifactList {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(items: Vec<models::Artifact>, page: models::Page, ) -> ArtifactList {
        ArtifactList {
 items,
 page,
 deployment: None,
        }
    }
}

/// Converts the ArtifactList value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for ArtifactList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping items in query parameter serialization

            // Skipping page in query parameter serialization

            // Skipping deployment in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a ArtifactList value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for ArtifactList {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub items: Vec<Vec<models::Artifact>>,
            pub page: Vec<models::Page>,
            pub deployment: Vec<models::DeploymentCounts>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing ArtifactList".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    "items" => return std::result::Result::Err("Parsing a container in this style is not supported in ArtifactList".to_string()),
                    #[allow(clippy::redundant_clone)]
                    "page" => intermediate_rep.page.push(<models::Page as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "deployment" => intermediate_rep.deployment.push(<models::DeploymentCounts as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing ArtifactList".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(ArtifactList {
            items: intermediate_rep.items.into_iter().next().ok_or_else(|| "items missing in ArtifactList".to_string())?,
            page: intermediate_rep.page.into_iter().next().ok_or_else(|| "page missing in ArtifactList".to_string())?,
            deployment: intermediate_rep.deployment.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<ArtifactList> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<ArtifactList>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<ArtifactList>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for ArtifactList - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<ArtifactList> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <ArtifactList as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into ArtifactList - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// One package of a stored SBOM, with its end-of-life status at read time.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct ArtifactPackage {
    #[serde(rename = "name")]
          #[validate(custom(function = "check_xss_string"))]
    pub name: String,

    #[serde(rename = "version")]
          #[validate(custom(function = "check_xss_string"))]
    pub version: String,

    /// The package type that Syft reports, for example `apk` or `npm`.
    #[serde(rename = "type")]
          #[validate(custom(function = "check_xss_string"))]
    pub r_type: String,

    #[serde(rename = "purl")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub purl: Option<String>,

    #[serde(rename = "end_of_life")]
          #[validate(nested)]
    pub end_of_life: models::PackageEndOfLife,

}



impl ArtifactPackage {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(name: String, version: String, r_type: String, end_of_life: models::PackageEndOfLife, ) -> ArtifactPackage {
        ArtifactPackage {
 name,
 version,
 r_type,
 purl: None,
 end_of_life,
        }
    }
}

/// Converts the ArtifactPackage value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for ArtifactPackage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("name".to_string()),
            Some(self.name.to_string()),


            Some("version".to_string()),
            Some(self.version.to_string()),


            Some("type".to_string()),
            Some(self.r_type.to_string()),


            self.purl.as_ref().map(|purl| {
                [
                    "purl".to_string(),
                    purl.to_string(),
                ].join(",")
            }),

            // Skipping end_of_life in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a ArtifactPackage value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for ArtifactPackage {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub name: Vec<String>,
            pub version: Vec<String>,
            pub r_type: Vec<String>,
            pub purl: Vec<String>,
            pub end_of_life: Vec<models::PackageEndOfLife>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing ArtifactPackage".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "name" => intermediate_rep.name.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "version" => intermediate_rep.version.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "type" => intermediate_rep.r_type.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "purl" => intermediate_rep.purl.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "end_of_life" => intermediate_rep.end_of_life.push(<models::PackageEndOfLife as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing ArtifactPackage".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(ArtifactPackage {
            name: intermediate_rep.name.into_iter().next().ok_or_else(|| "name missing in ArtifactPackage".to_string())?,
            version: intermediate_rep.version.into_iter().next().ok_or_else(|| "version missing in ArtifactPackage".to_string())?,
            r_type: intermediate_rep.r_type.into_iter().next().ok_or_else(|| "type missing in ArtifactPackage".to_string())?,
            purl: intermediate_rep.purl.into_iter().next(),
            end_of_life: intermediate_rep.end_of_life.into_iter().next().ok_or_else(|| "end_of_life missing in ArtifactPackage".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<ArtifactPackage> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<ArtifactPackage>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<ArtifactPackage>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for ArtifactPackage - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<ArtifactPackage> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <ArtifactPackage as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into ArtifactPackage - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The packages of the stored SBOM; `direct` are those no other package depends on, absent when the SBOM records no dependency (or was made before Armoury read them). `past_end_of_life` and `no_end_of_life_data` count the distinct packages (as the packages list) whose end-of-life status is `past` or `unknown`; both are absent without a stored SBOM or an end-of-life snapshot.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct ArtifactPackageCounts {
    #[serde(rename = "count")]
    pub count: i64,

    #[serde(rename = "direct")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub direct: Option<i64>,

    #[serde(rename = "indirect")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub indirect: Option<i64>,

    #[serde(rename = "past_end_of_life")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub past_end_of_life: Option<i64>,

    #[serde(rename = "no_end_of_life_data")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub no_end_of_life_data: Option<i64>,

}



impl ArtifactPackageCounts {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(count: i64, ) -> ArtifactPackageCounts {
        ArtifactPackageCounts {
 count,
 direct: None,
 indirect: None,
 past_end_of_life: None,
 no_end_of_life_data: None,
        }
    }
}

/// Converts the ArtifactPackageCounts value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for ArtifactPackageCounts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("count".to_string()),
            Some(self.count.to_string()),


            self.direct.as_ref().map(|direct| {
                [
                    "direct".to_string(),
                    direct.to_string(),
                ].join(",")
            }),


            self.indirect.as_ref().map(|indirect| {
                [
                    "indirect".to_string(),
                    indirect.to_string(),
                ].join(",")
            }),


            self.past_end_of_life.as_ref().map(|past_end_of_life| {
                [
                    "past_end_of_life".to_string(),
                    past_end_of_life.to_string(),
                ].join(",")
            }),


            self.no_end_of_life_data.as_ref().map(|no_end_of_life_data| {
                [
                    "no_end_of_life_data".to_string(),
                    no_end_of_life_data.to_string(),
                ].join(",")
            }),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a ArtifactPackageCounts value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for ArtifactPackageCounts {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub count: Vec<i64>,
            pub direct: Vec<i64>,
            pub indirect: Vec<i64>,
            pub past_end_of_life: Vec<i64>,
            pub no_end_of_life_data: Vec<i64>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing ArtifactPackageCounts".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "count" => intermediate_rep.count.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "direct" => intermediate_rep.direct.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "indirect" => intermediate_rep.indirect.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "past_end_of_life" => intermediate_rep.past_end_of_life.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "no_end_of_life_data" => intermediate_rep.no_end_of_life_data.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing ArtifactPackageCounts".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(ArtifactPackageCounts {
            count: intermediate_rep.count.into_iter().next().ok_or_else(|| "count missing in ArtifactPackageCounts".to_string())?,
            direct: intermediate_rep.direct.into_iter().next(),
            indirect: intermediate_rep.indirect.into_iter().next(),
            past_end_of_life: intermediate_rep.past_end_of_life.into_iter().next(),
            no_end_of_life_data: intermediate_rep.no_end_of_life_data.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<ArtifactPackageCounts> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<ArtifactPackageCounts>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<ArtifactPackageCounts>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for ArtifactPackageCounts - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<ArtifactPackageCounts> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <ArtifactPackageCounts as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into ArtifactPackageCounts - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct ArtifactPackageList {
    #[serde(rename = "items")]
          #[validate(nested)]
    pub items: Vec<models::ArtifactPackage>,

    #[serde(rename = "page")]
          #[validate(nested)]
    pub page: models::Page,

}



impl ArtifactPackageList {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(items: Vec<models::ArtifactPackage>, page: models::Page, ) -> ArtifactPackageList {
        ArtifactPackageList {
 items,
 page,
        }
    }
}

/// Converts the ArtifactPackageList value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for ArtifactPackageList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping items in query parameter serialization

            // Skipping page in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a ArtifactPackageList value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for ArtifactPackageList {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub items: Vec<Vec<models::ArtifactPackage>>,
            pub page: Vec<models::Page>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing ArtifactPackageList".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    "items" => return std::result::Result::Err("Parsing a container in this style is not supported in ArtifactPackageList".to_string()),
                    #[allow(clippy::redundant_clone)]
                    "page" => intermediate_rep.page.push(<models::Page as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing ArtifactPackageList".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(ArtifactPackageList {
            items: intermediate_rep.items.into_iter().next().ok_or_else(|| "items missing in ArtifactPackageList".to_string())?,
            page: intermediate_rep.page.into_iter().next().ok_or_else(|| "page missing in ArtifactPackageList".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<ArtifactPackageList> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<ArtifactPackageList>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<ArtifactPackageList>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for ArtifactPackageList - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<ArtifactPackageList> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <ArtifactPackageList as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into ArtifactPackageList - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The signature check of this software under the current signature policy (FR32). `verified`: a trusted signer's signature verifies; `not_signed`: no signature; `untrusted`: signed, but by no trusted signer or not for this digest; `failed`: the check could not run (`reason`); `not_checked`: a type that is not checked; `no_policy`: no trusted signer is set; `pending`: no result for the current policy version yet. The other fields come with a check (`verified`, `not_signed`, `untrusted`, `failed`). Shown only: never a finding group or a Needs attention count.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct ArtifactSignature {
    /// Note: inline enums are not fully supported by openapi-generator
    #[serde(rename = "state")]
          #[validate(custom(function = "check_xss_string"))]
    pub state: String,

    /// With `verified`, the key's `sha256:` fingerprint, or `<subject> (<issuer>)`.
    #[serde(rename = "signer")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub signer: Option<String>,

    #[serde(rename = "policy_version")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub policy_version: Option<i64>,

    #[serde(rename = "cosign_version")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub cosign_version: Option<String>,

    #[serde(rename = "checked_at")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub checked_at: Option<jiff::Timestamp>,

    /// With `failed`, why the check could not run.
    #[serde(rename = "reason")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub reason: Option<String>,

}



impl ArtifactSignature {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(state: String, ) -> ArtifactSignature {
        ArtifactSignature {
 state,
 signer: None,
 policy_version: None,
 cosign_version: None,
 checked_at: None,
 reason: None,
        }
    }
}

/// Converts the ArtifactSignature value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for ArtifactSignature {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("state".to_string()),
            Some(self.state.to_string()),


            self.signer.as_ref().map(|signer| {
                [
                    "signer".to_string(),
                    signer.to_string(),
                ].join(",")
            }),


            self.policy_version.as_ref().map(|policy_version| {
                [
                    "policy_version".to_string(),
                    policy_version.to_string(),
                ].join(",")
            }),


            self.cosign_version.as_ref().map(|cosign_version| {
                [
                    "cosign_version".to_string(),
                    cosign_version.to_string(),
                ].join(",")
            }),

            // Skipping checked_at in query parameter serialization


            self.reason.as_ref().map(|reason| {
                [
                    "reason".to_string(),
                    reason.to_string(),
                ].join(",")
            }),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a ArtifactSignature value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for ArtifactSignature {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub state: Vec<String>,
            pub signer: Vec<String>,
            pub policy_version: Vec<i64>,
            pub cosign_version: Vec<String>,
            pub checked_at: Vec<jiff::Timestamp>,
            pub reason: Vec<String>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing ArtifactSignature".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "state" => intermediate_rep.state.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "signer" => intermediate_rep.signer.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "policy_version" => intermediate_rep.policy_version.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "cosign_version" => intermediate_rep.cosign_version.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "checked_at" => intermediate_rep.checked_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "reason" => intermediate_rep.reason.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing ArtifactSignature".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(ArtifactSignature {
            state: intermediate_rep.state.into_iter().next().ok_or_else(|| "state missing in ArtifactSignature".to_string())?,
            signer: intermediate_rep.signer.into_iter().next(),
            policy_version: intermediate_rep.policy_version.into_iter().next(),
            cosign_version: intermediate_rep.cosign_version.into_iter().next(),
            checked_at: intermediate_rep.checked_at.into_iter().next(),
            reason: intermediate_rep.reason.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<ArtifactSignature> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<ArtifactSignature>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<ArtifactSignature>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for ArtifactSignature - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<ArtifactSignature> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <ArtifactSignature as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into ArtifactSignature - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The connection the software came from.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct ArtifactSource {
    #[serde(rename = "kind")]
          #[validate(nested)]
    pub kind: models::ConnectionKind,

    #[serde(rename = "connection_id")]
    pub connection_id: uuid::Uuid,

    /// The host of the connection URL.
    #[serde(rename = "host")]
          #[validate(custom(function = "check_xss_string"))]
    pub host: String,

}



impl ArtifactSource {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(kind: models::ConnectionKind, connection_id: uuid::Uuid, host: String, ) -> ArtifactSource {
        ArtifactSource {
 kind,
 connection_id,
 host,
        }
    }
}

/// Converts the ArtifactSource value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for ArtifactSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping kind in query parameter serialization

            // Skipping connection_id in query parameter serialization


            Some("host".to_string()),
            Some(self.host.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a ArtifactSource value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for ArtifactSource {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub kind: Vec<models::ConnectionKind>,
            pub connection_id: Vec<uuid::Uuid>,
            pub host: Vec<String>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing ArtifactSource".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "kind" => intermediate_rep.kind.push(<models::ConnectionKind as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "connection_id" => intermediate_rep.connection_id.push(<uuid::Uuid as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "host" => intermediate_rep.host.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing ArtifactSource".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(ArtifactSource {
            kind: intermediate_rep.kind.into_iter().next().ok_or_else(|| "kind missing in ArtifactSource".to_string())?,
            connection_id: intermediate_rep.connection_id.into_iter().next().ok_or_else(|| "connection_id missing in ArtifactSource".to_string())?,
            host: intermediate_rep.host.into_iter().next().ok_or_else(|| "host missing in ArtifactSource".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<ArtifactSource> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<ArtifactSource>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<ArtifactSource>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for ArtifactSource - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<ArtifactSource> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <ArtifactSource as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into ArtifactSource - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// As posture decides it, first match wins: `checked` (scan done), `failed` (SBOM or scan failed), `unsupported` (a type Syft cannot catalogue), `no_database` (no vulnerability DB), else `waiting`.
/// Enumeration of values.
/// Since this enum's variants do not hold data, we can easily define them as `#[repr(C)]`
/// which helps with FFI.
#[allow(non_camel_case_types, clippy::large_enum_variant)]
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "conversion", derive(frunk_enum_derive::LabelledGenericEnum))]
pub enum ArtifactState {
    #[serde(rename = "checked")]
    Checked,
    #[serde(rename = "waiting")]
    Waiting,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "unsupported")]
    Unsupported,
    #[serde(rename = "no_database")]
    NoDatabase,
}

impl validator::Validate for ArtifactState
{
    fn validate(&self) -> std::result::Result<(), validator::ValidationErrors> {
        std::result::Result::Ok(())
    }
}

impl std::fmt::Display for ArtifactState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            ArtifactState::Checked => write!(f, "checked"),
            ArtifactState::Waiting => write!(f, "waiting"),
            ArtifactState::Failed => write!(f, "failed"),
            ArtifactState::Unsupported => write!(f, "unsupported"),
            ArtifactState::NoDatabase => write!(f, "no_database"),
        }
    }
}

impl std::str::FromStr for ArtifactState {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "checked" => std::result::Result::Ok(ArtifactState::Checked),
            "waiting" => std::result::Result::Ok(ArtifactState::Waiting),
            "failed" => std::result::Result::Ok(ArtifactState::Failed),
            "unsupported" => std::result::Result::Ok(ArtifactState::Unsupported),
            "no_database" => std::result::Result::Ok(ArtifactState::NoDatabase),
            _ => std::result::Result::Err(format!(r#"Value not valid: {s}"#)),
        }
    }
}


/// The open job of the software: `reading_packages` (its SBOM runs), `checking_issues` (its scan runs) or `waiting` (a job waits its turn); absent with no open job, or only one that retries.
/// Enumeration of values.
/// Since this enum's variants do not hold data, we can easily define them as `#[repr(C)]`
/// which helps with FFI.
#[allow(non_camel_case_types, clippy::large_enum_variant)]
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "conversion", derive(frunk_enum_derive::LabelledGenericEnum))]
pub enum ArtifactStep {
    #[serde(rename = "reading_packages")]
    ReadingPackages,
    #[serde(rename = "checking_issues")]
    CheckingIssues,
    #[serde(rename = "waiting")]
    Waiting,
}

impl validator::Validate for ArtifactStep
{
    fn validate(&self) -> std::result::Result<(), validator::ValidationErrors> {
        std::result::Result::Ok(())
    }
}

impl std::fmt::Display for ArtifactStep {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            ArtifactStep::ReadingPackages => write!(f, "reading_packages"),
            ArtifactStep::CheckingIssues => write!(f, "checking_issues"),
            ArtifactStep::Waiting => write!(f, "waiting"),
        }
    }
}

impl std::str::FromStr for ArtifactStep {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "reading_packages" => std::result::Result::Ok(ArtifactStep::ReadingPackages),
            "checking_issues" => std::result::Result::Ok(ArtifactStep::CheckingIssues),
            "waiting" => std::result::Result::Ok(ArtifactStep::Waiting),
            _ => std::result::Result::Err(format!(r#"Value not valid: {s}"#)),
        }
    }
}


/// What a piece of software is; a package carries its version.
/// Enumeration of values.
/// Since this enum's variants do not hold data, we can easily define them as `#[repr(C)]`
/// which helps with FFI.
#[allow(non_camel_case_types, clippy::large_enum_variant)]
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "conversion", derive(frunk_enum_derive::LabelledGenericEnum))]
pub enum ArtifactType {
    #[serde(rename = "image")]
    Image,
    #[serde(rename = "package")]
    Package,
    #[serde(rename = "oci_artifact")]
    OciArtifact,
    #[serde(rename = "filesystem")]
    Filesystem,
}

impl validator::Validate for ArtifactType
{
    fn validate(&self) -> std::result::Result<(), validator::ValidationErrors> {
        std::result::Result::Ok(())
    }
}

impl std::fmt::Display for ArtifactType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            ArtifactType::Image => write!(f, "image"),
            ArtifactType::Package => write!(f, "package"),
            ArtifactType::OciArtifact => write!(f, "oci_artifact"),
            ArtifactType::Filesystem => write!(f, "filesystem"),
        }
    }
}

impl std::str::FromStr for ArtifactType {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "image" => std::result::Result::Ok(ArtifactType::Image),
            "package" => std::result::Result::Ok(ArtifactType::Package),
            "oci_artifact" => std::result::Result::Ok(ArtifactType::OciArtifact),
            "filesystem" => std::result::Result::Ok(ArtifactType::Filesystem),
            _ => std::result::Result::Err(format!(r#"Value not valid: {s}"#)),
        }
    }
}


/// What a `triage.decision_recorded` entry decided.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct AuditDecision {
    #[serde(rename = "status")]
          #[validate(nested)]
    pub status: models::DecisionStatus,

    #[serde(rename = "reason")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub reason: Option<String>,

    /// The one piece of software that it covers, as recorded; absent for all places.
    #[serde(rename = "software")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub software: Option<models::FindingPlace>,

}



impl AuditDecision {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(status: models::DecisionStatus, ) -> AuditDecision {
        AuditDecision {
 status,
 reason: None,
 software: None,
        }
    }
}

/// Converts the AuditDecision value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for AuditDecision {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping status in query parameter serialization


            self.reason.as_ref().map(|reason| {
                [
                    "reason".to_string(),
                    reason.to_string(),
                ].join(",")
            }),

            // Skipping software in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a AuditDecision value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for AuditDecision {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub status: Vec<models::DecisionStatus>,
            pub reason: Vec<String>,
            pub software: Vec<models::FindingPlace>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing AuditDecision".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "status" => intermediate_rep.status.push(<models::DecisionStatus as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "reason" => intermediate_rep.reason.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "software" => intermediate_rep.software.push(<models::FindingPlace as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing AuditDecision".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(AuditDecision {
            status: intermediate_rep.status.into_iter().next().ok_or_else(|| "status missing in AuditDecision".to_string())?,
            reason: intermediate_rep.reason.into_iter().next(),
            software: intermediate_rep.software.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<AuditDecision> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<AuditDecision>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<AuditDecision>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for AuditDecision - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<AuditDecision> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <AuditDecision as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into AuditDecision - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// One evidence ledger entry; entries are never edited or removed.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct AuditEntry {
    #[serde(rename = "id")]
    pub id: uuid::Uuid,

    /// The place of the entry in the ledger; the first is 1.
    #[serde(rename = "seq")]
    pub seq: i64,

    #[serde(rename = "recorded_at")]
    pub recorded_at: jiff::Timestamp,

    /// For example `sbom.generated`, `scan.completed` or `artifact.check_requested`.
    #[serde(rename = "entry_type")]
          #[validate(custom(function = "check_xss_string"))]
    pub entry_type: String,

    /// The technical ID of what the entry is about, as recorded, for example `artifact:<id>`.
    #[serde(rename = "subject")]
          #[validate(custom(function = "check_xss_string"))]
    pub subject: String,

    #[serde(rename = "subject_kind")]
          #[validate(nested)]
    pub subject_kind: models::AuditSubjectKind,

    /// The subject in words, for example `payments-api 3.4.1`; absent when no name is known any more.
    #[serde(rename = "subject_name")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub subject_name: Option<String>,

    /// The name of the user who acted (the user ID when no name was recorded), `armoury-agent`, else `armoury`.
    #[serde(rename = "actor")]
          #[validate(custom(function = "check_xss_string"))]
    pub actor: String,

    #[serde(rename = "tool_versions")]
          #[validate(custom(function = "check_xss_map_string"))]
    pub tool_versions: std::collections::HashMap<String, String>,

    /// The version of the feed that an `enrichment.*.activated` entry made current.
    #[serde(rename = "feed_version")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub feed_version: Option<String>,

    /// `scan.completed` only.
    #[serde(rename = "finding_count")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub finding_count: Option<i64>,

    #[serde(rename = "decision")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub decision: Option<models::AuditDecision>,

    /// The entry that this one replaces; that entry stays.
    #[serde(rename = "supersedes")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub supersedes: Option<uuid::Uuid>,

    /// The entries that replace this one, the oldest first: more than one when it was a decision that applied to several findings.
    #[serde(rename = "superseded_by")]
    pub superseded_by: Vec<uuid::Uuid>,

}



impl AuditEntry {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(id: uuid::Uuid, seq: i64, recorded_at: jiff::Timestamp, entry_type: String, subject: String, subject_kind: models::AuditSubjectKind, actor: String, tool_versions: std::collections::HashMap<String, String>, superseded_by: Vec<uuid::Uuid>, ) -> AuditEntry {
        AuditEntry {
 id,
 seq,
 recorded_at,
 entry_type,
 subject,
 subject_kind,
 subject_name: None,
 actor,
 tool_versions,
 feed_version: None,
 finding_count: None,
 decision: None,
 supersedes: None,
 superseded_by,
        }
    }
}

/// Converts the AuditEntry value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for AuditEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping id in query parameter serialization


            Some("seq".to_string()),
            Some(self.seq.to_string()),

            // Skipping recorded_at in query parameter serialization


            Some("entry_type".to_string()),
            Some(self.entry_type.to_string()),


            Some("subject".to_string()),
            Some(self.subject.to_string()),

            // Skipping subject_kind in query parameter serialization


            self.subject_name.as_ref().map(|subject_name| {
                [
                    "subject_name".to_string(),
                    subject_name.to_string(),
                ].join(",")
            }),


            Some("actor".to_string()),
            Some(self.actor.to_string()),

            // Skipping tool_versions in query parameter serialization


            self.feed_version.as_ref().map(|feed_version| {
                [
                    "feed_version".to_string(),
                    feed_version.to_string(),
                ].join(",")
            }),


            self.finding_count.as_ref().map(|finding_count| {
                [
                    "finding_count".to_string(),
                    finding_count.to_string(),
                ].join(",")
            }),

            // Skipping decision in query parameter serialization

            // Skipping supersedes in query parameter serialization

            // Skipping superseded_by in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a AuditEntry value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for AuditEntry {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub id: Vec<uuid::Uuid>,
            pub seq: Vec<i64>,
            pub recorded_at: Vec<jiff::Timestamp>,
            pub entry_type: Vec<String>,
            pub subject: Vec<String>,
            pub subject_kind: Vec<models::AuditSubjectKind>,
            pub subject_name: Vec<String>,
            pub actor: Vec<String>,
            pub tool_versions: Vec<std::collections::HashMap<String, String>>,
            pub feed_version: Vec<String>,
            pub finding_count: Vec<i64>,
            pub decision: Vec<models::AuditDecision>,
            pub supersedes: Vec<uuid::Uuid>,
            pub superseded_by: Vec<Vec<uuid::Uuid>>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing AuditEntry".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "id" => intermediate_rep.id.push(<uuid::Uuid as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "seq" => intermediate_rep.seq.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "recorded_at" => intermediate_rep.recorded_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "entry_type" => intermediate_rep.entry_type.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "subject" => intermediate_rep.subject.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "subject_kind" => intermediate_rep.subject_kind.push(<models::AuditSubjectKind as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "subject_name" => intermediate_rep.subject_name.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "actor" => intermediate_rep.actor.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    "tool_versions" => return std::result::Result::Err("Parsing a container in this style is not supported in AuditEntry".to_string()),
                    #[allow(clippy::redundant_clone)]
                    "feed_version" => intermediate_rep.feed_version.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "finding_count" => intermediate_rep.finding_count.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "decision" => intermediate_rep.decision.push(<models::AuditDecision as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "supersedes" => intermediate_rep.supersedes.push(<uuid::Uuid as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    "superseded_by" => return std::result::Result::Err("Parsing a container in this style is not supported in AuditEntry".to_string()),
                    _ => return std::result::Result::Err("Unexpected key while parsing AuditEntry".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(AuditEntry {
            id: intermediate_rep.id.into_iter().next().ok_or_else(|| "id missing in AuditEntry".to_string())?,
            seq: intermediate_rep.seq.into_iter().next().ok_or_else(|| "seq missing in AuditEntry".to_string())?,
            recorded_at: intermediate_rep.recorded_at.into_iter().next().ok_or_else(|| "recorded_at missing in AuditEntry".to_string())?,
            entry_type: intermediate_rep.entry_type.into_iter().next().ok_or_else(|| "entry_type missing in AuditEntry".to_string())?,
            subject: intermediate_rep.subject.into_iter().next().ok_or_else(|| "subject missing in AuditEntry".to_string())?,
            subject_kind: intermediate_rep.subject_kind.into_iter().next().ok_or_else(|| "subject_kind missing in AuditEntry".to_string())?,
            subject_name: intermediate_rep.subject_name.into_iter().next(),
            actor: intermediate_rep.actor.into_iter().next().ok_or_else(|| "actor missing in AuditEntry".to_string())?,
            tool_versions: intermediate_rep.tool_versions.into_iter().next().ok_or_else(|| "tool_versions missing in AuditEntry".to_string())?,
            feed_version: intermediate_rep.feed_version.into_iter().next(),
            finding_count: intermediate_rep.finding_count.into_iter().next(),
            decision: intermediate_rep.decision.into_iter().next(),
            supersedes: intermediate_rep.supersedes.into_iter().next(),
            superseded_by: intermediate_rep.superseded_by.into_iter().next().ok_or_else(|| "superseded_by missing in AuditEntry".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<AuditEntry> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<AuditEntry>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<AuditEntry>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for AuditEntry - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<AuditEntry> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <AuditEntry as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into AuditEntry - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct AuditEntryDetail {
    #[serde(rename = "entry")]
          #[validate(nested)]
    pub entry: models::AuditEntry,

    /// What was recorded, as indented JSON text, so that no number changes; absent when only a digest was recorded.
    #[serde(rename = "content")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub content: Option<String>,

    /// `sha256:<hex>` of the content that is kept outside the ledger, for example an SBOM.
    #[serde(rename = "content_digest")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub content_digest: Option<String>,

}



impl AuditEntryDetail {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(entry: models::AuditEntry, ) -> AuditEntryDetail {
        AuditEntryDetail {
 entry,
 content: None,
 content_digest: None,
        }
    }
}

/// Converts the AuditEntryDetail value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for AuditEntryDetail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping entry in query parameter serialization


            self.content.as_ref().map(|content| {
                [
                    "content".to_string(),
                    content.to_string(),
                ].join(",")
            }),


            self.content_digest.as_ref().map(|content_digest| {
                [
                    "content_digest".to_string(),
                    content_digest.to_string(),
                ].join(",")
            }),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a AuditEntryDetail value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for AuditEntryDetail {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub entry: Vec<models::AuditEntry>,
            pub content: Vec<String>,
            pub content_digest: Vec<String>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing AuditEntryDetail".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "entry" => intermediate_rep.entry.push(<models::AuditEntry as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "content" => intermediate_rep.content.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "content_digest" => intermediate_rep.content_digest.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing AuditEntryDetail".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(AuditEntryDetail {
            entry: intermediate_rep.entry.into_iter().next().ok_or_else(|| "entry missing in AuditEntryDetail".to_string())?,
            content: intermediate_rep.content.into_iter().next(),
            content_digest: intermediate_rep.content_digest.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<AuditEntryDetail> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<AuditEntryDetail>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<AuditEntryDetail>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for AuditEntryDetail - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<AuditEntryDetail> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <AuditEntryDetail as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into AuditEntryDetail - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct AuditEntryList {
    #[serde(rename = "items")]
          #[validate(nested)]
    pub items: Vec<models::AuditEntry>,

    #[serde(rename = "page")]
          #[validate(nested)]
    pub page: models::Page,

}



impl AuditEntryList {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(items: Vec<models::AuditEntry>, page: models::Page, ) -> AuditEntryList {
        AuditEntryList {
 items,
 page,
        }
    }
}

/// Converts the AuditEntryList value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for AuditEntryList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping items in query parameter serialization

            // Skipping page in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a AuditEntryList value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for AuditEntryList {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub items: Vec<Vec<models::AuditEntry>>,
            pub page: Vec<models::Page>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing AuditEntryList".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    "items" => return std::result::Result::Err("Parsing a container in this style is not supported in AuditEntryList".to_string()),
                    #[allow(clippy::redundant_clone)]
                    "page" => intermediate_rep.page.push(<models::Page as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing AuditEntryList".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(AuditEntryList {
            items: intermediate_rep.items.into_iter().next().ok_or_else(|| "items missing in AuditEntryList".to_string())?,
            page: intermediate_rep.page.into_iter().next().ok_or_else(|| "page missing in AuditEntryList".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<AuditEntryList> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<AuditEntryList>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<AuditEntryList>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for AuditEntryList - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<AuditEntryList> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <AuditEntryList as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into AuditEntryList - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// What an entry is about. `vulnerability_data`: a Grype DB, an enrichment snapshot or a feed bundle; `vendor_vex`: an imported vendor VEX document; `audit_trail`: a checkpoint or a signing key; `other`: a subject of no known kind.
/// Enumeration of values.
/// Since this enum's variants do not hold data, we can easily define them as `#[repr(C)]`
/// which helps with FFI.
#[allow(non_camel_case_types, clippy::large_enum_variant)]
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "conversion", derive(frunk_enum_derive::LabelledGenericEnum))]
pub enum AuditSubjectKind {
    #[serde(rename = "software")]
    Software,
    #[serde(rename = "finding")]
    Finding,
    #[serde(rename = "connection")]
    Connection,
    #[serde(rename = "cluster")]
    Cluster,
    #[serde(rename = "vulnerability_data")]
    VulnerabilityData,
    #[serde(rename = "vendor_vex")]
    VendorVex,
    #[serde(rename = "signature_policy")]
    SignaturePolicy,
    #[serde(rename = "audit_trail")]
    AuditTrail,
    #[serde(rename = "other")]
    Other,
}

impl validator::Validate for AuditSubjectKind
{
    fn validate(&self) -> std::result::Result<(), validator::ValidationErrors> {
        std::result::Result::Ok(())
    }
}

impl std::fmt::Display for AuditSubjectKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            AuditSubjectKind::Software => write!(f, "software"),
            AuditSubjectKind::Finding => write!(f, "finding"),
            AuditSubjectKind::Connection => write!(f, "connection"),
            AuditSubjectKind::Cluster => write!(f, "cluster"),
            AuditSubjectKind::VulnerabilityData => write!(f, "vulnerability_data"),
            AuditSubjectKind::VendorVex => write!(f, "vendor_vex"),
            AuditSubjectKind::SignaturePolicy => write!(f, "signature_policy"),
            AuditSubjectKind::AuditTrail => write!(f, "audit_trail"),
            AuditSubjectKind::Other => write!(f, "other"),
        }
    }
}

impl std::str::FromStr for AuditSubjectKind {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "software" => std::result::Result::Ok(AuditSubjectKind::Software),
            "finding" => std::result::Result::Ok(AuditSubjectKind::Finding),
            "connection" => std::result::Result::Ok(AuditSubjectKind::Connection),
            "cluster" => std::result::Result::Ok(AuditSubjectKind::Cluster),
            "vulnerability_data" => std::result::Result::Ok(AuditSubjectKind::VulnerabilityData),
            "vendor_vex" => std::result::Result::Ok(AuditSubjectKind::VendorVex),
            "signature_policy" => std::result::Result::Ok(AuditSubjectKind::SignaturePolicy),
            "audit_trail" => std::result::Result::Ok(AuditSubjectKind::AuditTrail),
            "other" => std::result::Result::Ok(AuditSubjectKind::Other),
            _ => std::result::Result::Err(format!(r#"Value not valid: {s}"#)),
        }
    }
}


/// The resolved auth configuration from the Helm values; it never holds a secret value.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct AuthConfig {
    #[serde(rename = "bootstrap_admin")]
          #[validate(nested)]
    pub bootstrap_admin: models::BootstrapAdminConfig,

    #[serde(rename = "session")]
          #[validate(nested)]
    pub session: models::SessionConfig,

    #[serde(rename = "sign_in_limits")]
          #[validate(nested)]
    pub sign_in_limits: models::SignInLimitsConfig,

    /// The OIDC settings, or null when OIDC sign-in is off.
    #[serde(rename = "oidc")]
    pub oidc: Nullable<models::OidcConfig>,

}



impl AuthConfig {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(bootstrap_admin: models::BootstrapAdminConfig, session: models::SessionConfig, sign_in_limits: models::SignInLimitsConfig, oidc: Nullable<models::OidcConfig>, ) -> AuthConfig {
        AuthConfig {
 bootstrap_admin,
 session,
 sign_in_limits,
 oidc,
        }
    }
}

/// Converts the AuthConfig value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for AuthConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping bootstrap_admin in query parameter serialization

            // Skipping session in query parameter serialization

            // Skipping sign_in_limits in query parameter serialization

            // Skipping oidc in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a AuthConfig value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for AuthConfig {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub bootstrap_admin: Vec<models::BootstrapAdminConfig>,
            pub session: Vec<models::SessionConfig>,
            pub sign_in_limits: Vec<models::SignInLimitsConfig>,
            pub oidc: Vec<models::OidcConfig>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing AuthConfig".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "bootstrap_admin" => intermediate_rep.bootstrap_admin.push(<models::BootstrapAdminConfig as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "session" => intermediate_rep.session.push(<models::SessionConfig as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "sign_in_limits" => intermediate_rep.sign_in_limits.push(<models::SignInLimitsConfig as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    "oidc" => return std::result::Result::Err("Parsing a nullable type in this style is not supported in AuthConfig".to_string()),
                    _ => return std::result::Result::Err("Unexpected key while parsing AuthConfig".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(AuthConfig {
            bootstrap_admin: intermediate_rep.bootstrap_admin.into_iter().next().ok_or_else(|| "bootstrap_admin missing in AuthConfig".to_string())?,
            session: intermediate_rep.session.into_iter().next().ok_or_else(|| "session missing in AuthConfig".to_string())?,
            sign_in_limits: intermediate_rep.sign_in_limits.into_iter().next().ok_or_else(|| "sign_in_limits missing in AuthConfig".to_string())?,
            oidc: std::result::Result::Err("Nullable types not supported in AuthConfig".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<AuthConfig> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<AuthConfig>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<AuthConfig>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for AuthConfig - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<AuthConfig> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <AuthConfig as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into AuthConfig - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// `basic` (user name and password or token), `aws` (ECR access key), `google` (Artifact Registry service-account key). A package feed takes `anonymous` or `basic`.
/// Enumeration of values.
/// Since this enum's variants do not hold data, we can easily define them as `#[repr(C)]`
/// which helps with FFI.
#[allow(non_camel_case_types, clippy::large_enum_variant)]
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "conversion", derive(frunk_enum_derive::LabelledGenericEnum))]
pub enum AuthType {
    #[serde(rename = "anonymous")]
    Anonymous,
    #[serde(rename = "basic")]
    Basic,
    #[serde(rename = "aws")]
    Aws,
    #[serde(rename = "google")]
    Google,
}

impl validator::Validate for AuthType
{
    fn validate(&self) -> std::result::Result<(), validator::ValidationErrors> {
        std::result::Result::Ok(())
    }
}

impl std::fmt::Display for AuthType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            AuthType::Anonymous => write!(f, "anonymous"),
            AuthType::Basic => write!(f, "basic"),
            AuthType::Aws => write!(f, "aws"),
            AuthType::Google => write!(f, "google"),
        }
    }
}

impl std::str::FromStr for AuthType {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "anonymous" => std::result::Result::Ok(AuthType::Anonymous),
            "basic" => std::result::Result::Ok(AuthType::Basic),
            "aws" => std::result::Result::Ok(AuthType::Aws),
            "google" => std::result::Result::Ok(AuthType::Google),
            _ => std::result::Result::Err(format!(r#"Value not valid: {s}"#)),
        }
    }
}


/// The bootstrap admin; the password is never part of an answer.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct BootstrapAdminConfig {
    #[serde(rename = "username")]
          #[validate(custom(function = "check_xss_string"))]
    pub username: String,

}



impl BootstrapAdminConfig {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(username: String, ) -> BootstrapAdminConfig {
        BootstrapAdminConfig {
 username,
        }
    }
}

/// Converts the BootstrapAdminConfig value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for BootstrapAdminConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("username".to_string()),
            Some(self.username.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a BootstrapAdminConfig value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for BootstrapAdminConfig {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub username: Vec<String>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing BootstrapAdminConfig".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "username" => intermediate_rep.username.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing BootstrapAdminConfig".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(BootstrapAdminConfig {
            username: intermediate_rep.username.into_iter().next().ok_or_else(|| "username missing in BootstrapAdminConfig".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<BootstrapAdminConfig> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<BootstrapAdminConfig>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<BootstrapAdminConfig>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for BootstrapAdminConfig - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<BootstrapAdminConfig> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <BootstrapAdminConfig as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into BootstrapAdminConfig - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The first entry whose sequence, previous hash or own hash does not verify, a checkpoint that does not hold, the head of the newest checkpoint kept outside the database that the ledger lacks, or the ledger copy of a newest outside checkpoint that does not verify.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct BrokenEntry {
    #[serde(rename = "id")]
          #[validate(custom(function = "check_xss_string"))]
    pub id: String,

    #[serde(rename = "seq")]
    pub seq: i64,

    #[serde(rename = "reason")]
          #[validate(custom(function = "check_xss_string"))]
    pub reason: String,

}



impl BrokenEntry {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(id: String, seq: i64, reason: String, ) -> BrokenEntry {
        BrokenEntry {
 id,
 seq,
 reason,
        }
    }
}

/// Converts the BrokenEntry value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for BrokenEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("id".to_string()),
            Some(self.id.to_string()),


            Some("seq".to_string()),
            Some(self.seq.to_string()),


            Some("reason".to_string()),
            Some(self.reason.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a BrokenEntry value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for BrokenEntry {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub id: Vec<String>,
            pub seq: Vec<i64>,
            pub reason: Vec<String>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing BrokenEntry".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "id" => intermediate_rep.id.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "seq" => intermediate_rep.seq.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "reason" => intermediate_rep.reason.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing BrokenEntry".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(BrokenEntry {
            id: intermediate_rep.id.into_iter().next().ok_or_else(|| "id missing in BrokenEntry".to_string())?,
            seq: intermediate_rep.seq.into_iter().next().ok_or_else(|| "seq missing in BrokenEntry".to_string())?,
            reason: intermediate_rep.reason.into_iter().next().ok_or_else(|| "reason missing in BrokenEntry".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<BrokenEntry> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<BrokenEntry>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<BrokenEntry>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for BrokenEntry - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<BrokenEntry> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <BrokenEntry as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into BrokenEntry - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The pipeline's work while artifacts wait their turn, or while a re-evaluation against a new vulnerability database waits for its rescans.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct Checking {
    /// True while any artifact in scope is waiting (`provenance.coverage.waiting` above 0) or a re-evaluation run waits (`reevaluating` present).
    #[serde(rename = "active")]
    pub active: bool,

    /// The pipeline estimate of `scan.backlog()`; absent when idle or unknown.
    #[serde(rename = "estimate_seconds")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub estimate_seconds: Option<i64>,

    /// While a re-evaluation run waits: the software it selected that is not yet checked against its database (0 while the run finishes). Absent when no run waits.
    #[serde(rename = "reevaluating")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub reevaluating: Option<i64>,

}



impl Checking {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(active: bool, ) -> Checking {
        Checking {
 active,
 estimate_seconds: None,
 reevaluating: None,
        }
    }
}

/// Converts the Checking value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for Checking {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("active".to_string()),
            Some(self.active.to_string()),


            self.estimate_seconds.as_ref().map(|estimate_seconds| {
                [
                    "estimate_seconds".to_string(),
                    estimate_seconds.to_string(),
                ].join(",")
            }),


            self.reevaluating.as_ref().map(|reevaluating| {
                [
                    "reevaluating".to_string(),
                    reevaluating.to_string(),
                ].join(",")
            }),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a Checking value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for Checking {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub active: Vec<bool>,
            pub estimate_seconds: Vec<i64>,
            pub reevaluating: Vec<i64>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing Checking".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "active" => intermediate_rep.active.push(<bool as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "estimate_seconds" => intermediate_rep.estimate_seconds.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "reevaluating" => intermediate_rep.reevaluating.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing Checking".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(Checking {
            active: intermediate_rep.active.into_iter().next().ok_or_else(|| "active missing in Checking".to_string())?,
            estimate_seconds: intermediate_rep.estimate_seconds.into_iter().next(),
            reevaluating: intermediate_rep.reevaluating.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<Checking> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<Checking>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<Checking>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for Checking - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<Checking> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <Checking as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into Checking - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// A cluster whose agent enrols at the agent port; it never holds a token or a key.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct Cluster {
    #[serde(rename = "id")]
    pub id: uuid::Uuid,

    #[serde(rename = "name")]
          #[validate(custom(function = "check_xss_string"))]
    pub name: String,

    #[serde(rename = "state")]
          #[validate(nested)]
    pub state: models::ClusterState,

    #[serde(rename = "created_at")]
    pub created_at: jiff::Timestamp,

    /// Present only while the cluster is `revoked`.
    #[serde(rename = "revoked_at")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub revoked_at: Option<jiff::Timestamp>,

    /// Present only while the cluster is `enrolled`.
    #[serde(rename = "connection")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub connection: Option<models::ConnectionState>,

    /// The arrival time of the agent's last heartbeat; absent before the first.
    #[serde(rename = "last_seen_at")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub last_seen_at: Option<jiff::Timestamp>,

    /// The transport of the agent's last heartbeat; present with `last_seen_at`.
    #[serde(rename = "transport")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub transport: Option<models::AgentTransport>,

}



impl Cluster {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(id: uuid::Uuid, name: String, state: models::ClusterState, created_at: jiff::Timestamp, ) -> Cluster {
        Cluster {
 id,
 name,
 state,
 created_at,
 revoked_at: None,
 connection: None,
 last_seen_at: None,
 transport: None,
        }
    }
}

/// Converts the Cluster value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for Cluster {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping id in query parameter serialization


            Some("name".to_string()),
            Some(self.name.to_string()),

            // Skipping state in query parameter serialization

            // Skipping created_at in query parameter serialization

            // Skipping revoked_at in query parameter serialization

            // Skipping connection in query parameter serialization

            // Skipping last_seen_at in query parameter serialization

            // Skipping transport in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a Cluster value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for Cluster {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub id: Vec<uuid::Uuid>,
            pub name: Vec<String>,
            pub state: Vec<models::ClusterState>,
            pub created_at: Vec<jiff::Timestamp>,
            pub revoked_at: Vec<jiff::Timestamp>,
            pub connection: Vec<models::ConnectionState>,
            pub last_seen_at: Vec<jiff::Timestamp>,
            pub transport: Vec<models::AgentTransport>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing Cluster".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "id" => intermediate_rep.id.push(<uuid::Uuid as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "name" => intermediate_rep.name.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "state" => intermediate_rep.state.push(<models::ClusterState as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "created_at" => intermediate_rep.created_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "revoked_at" => intermediate_rep.revoked_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "connection" => intermediate_rep.connection.push(<models::ConnectionState as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "last_seen_at" => intermediate_rep.last_seen_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "transport" => intermediate_rep.transport.push(<models::AgentTransport as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing Cluster".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(Cluster {
            id: intermediate_rep.id.into_iter().next().ok_or_else(|| "id missing in Cluster".to_string())?,
            name: intermediate_rep.name.into_iter().next().ok_or_else(|| "name missing in Cluster".to_string())?,
            state: intermediate_rep.state.into_iter().next().ok_or_else(|| "state missing in Cluster".to_string())?,
            created_at: intermediate_rep.created_at.into_iter().next().ok_or_else(|| "created_at missing in Cluster".to_string())?,
            revoked_at: intermediate_rep.revoked_at.into_iter().next(),
            connection: intermediate_rep.connection.into_iter().next(),
            last_seen_at: intermediate_rep.last_seen_at.into_iter().next(),
            transport: intermediate_rep.transport.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<Cluster> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<Cluster>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<Cluster>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for Cluster - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<Cluster> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <Cluster as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into Cluster - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// A cluster with a single-use enrollment token; shown one time.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct ClusterEnrollment {
    #[serde(rename = "cluster")]
          #[validate(nested)]
    pub cluster: models::Cluster,

    /// `armoury-enroll-v1.<32 random bytes>.<SHA-256 of the CA public key>`, both base64url without padding. Only its hash is stored, so no later answer shows it.
    #[serde(rename = "token")]
          #[validate(custom(function = "check_xss_string"))]
    pub token: String,

    #[serde(rename = "expires_at")]
    pub expires_at: jiff::Timestamp,

}



impl ClusterEnrollment {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(cluster: models::Cluster, token: String, expires_at: jiff::Timestamp, ) -> ClusterEnrollment {
        ClusterEnrollment {
 cluster,
 token,
 expires_at,
        }
    }
}

/// Converts the ClusterEnrollment value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for ClusterEnrollment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping cluster in query parameter serialization


            Some("token".to_string()),
            Some(self.token.to_string()),

            // Skipping expires_at in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a ClusterEnrollment value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for ClusterEnrollment {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub cluster: Vec<models::Cluster>,
            pub token: Vec<String>,
            pub expires_at: Vec<jiff::Timestamp>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing ClusterEnrollment".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "cluster" => intermediate_rep.cluster.push(<models::Cluster as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "token" => intermediate_rep.token.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "expires_at" => intermediate_rep.expires_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing ClusterEnrollment".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(ClusterEnrollment {
            cluster: intermediate_rep.cluster.into_iter().next().ok_or_else(|| "cluster missing in ClusterEnrollment".to_string())?,
            token: intermediate_rep.token.into_iter().next().ok_or_else(|| "token missing in ClusterEnrollment".to_string())?,
            expires_at: intermediate_rep.expires_at.into_iter().next().ok_or_else(|| "expires_at missing in ClusterEnrollment".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<ClusterEnrollment> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<ClusterEnrollment>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<ClusterEnrollment>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for ClusterEnrollment - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<ClusterEnrollment> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <ClusterEnrollment as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into ClusterEnrollment - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct ClusterInput {
    /// Unique, for example `prod-eu-west`; outer spaces are removed.
    #[serde(rename = "name")]
    #[validate(
            length(max = 63),
          custom(function = "check_xss_string"),
    )]
    pub name: String,

}



impl ClusterInput {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(name: String, ) -> ClusterInput {
        ClusterInput {
 name,
        }
    }
}

/// Converts the ClusterInput value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for ClusterInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("name".to_string()),
            Some(self.name.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a ClusterInput value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for ClusterInput {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub name: Vec<String>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing ClusterInput".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "name" => intermediate_rep.name.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing ClusterInput".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(ClusterInput {
            name: intermediate_rep.name.into_iter().next().ok_or_else(|| "name missing in ClusterInput".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<ClusterInput> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<ClusterInput>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<ClusterInput>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for ClusterInput - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<ClusterInput> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <ClusterInput as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into ClusterInput - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct ClusterList {
    #[serde(rename = "items")]
          #[validate(nested)]
    pub items: Vec<models::Cluster>,

}



impl ClusterList {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(items: Vec<models::Cluster>, ) -> ClusterList {
        ClusterList {
 items,
        }
    }
}

/// Converts the ClusterList value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for ClusterList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping items in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a ClusterList value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for ClusterList {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub items: Vec<Vec<models::Cluster>>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing ClusterList".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    "items" => return std::result::Result::Err("Parsing a container in this style is not supported in ClusterList".to_string()),
                    _ => return std::result::Result::Err("Unexpected key while parsing ClusterList".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(ClusterList {
            items: intermediate_rep.items.into_iter().next().ok_or_else(|| "items missing in ClusterList".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<ClusterList> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<ClusterList>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<ClusterList>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for ClusterList - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<ClusterList> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <ClusterList as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into ClusterList - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// `pending` (no agent has enrolled with a token yet), `enrolled` (an agent holds a valid certificate) or `revoked` (every certificate of the cluster is refused).
/// Enumeration of values.
/// Since this enum's variants do not hold data, we can easily define them as `#[repr(C)]`
/// which helps with FFI.
#[allow(non_camel_case_types, clippy::large_enum_variant)]
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "conversion", derive(frunk_enum_derive::LabelledGenericEnum))]
pub enum ClusterState {
    #[serde(rename = "pending")]
    Pending,
    #[serde(rename = "enrolled")]
    Enrolled,
    #[serde(rename = "revoked")]
    Revoked,
}

impl validator::Validate for ClusterState
{
    fn validate(&self) -> std::result::Result<(), validator::ValidationErrors> {
        std::result::Result::Ok(())
    }
}

impl std::fmt::Display for ClusterState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            ClusterState::Pending => write!(f, "pending"),
            ClusterState::Enrolled => write!(f, "enrolled"),
            ClusterState::Revoked => write!(f, "revoked"),
        }
    }
}

impl std::str::FromStr for ClusterState {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "pending" => std::result::Result::Ok(ClusterState::Pending),
            "enrolled" => std::result::Result::Ok(ClusterState::Enrolled),
            "revoked" => std::result::Result::Ok(ClusterState::Revoked),
            _ => std::result::Result::Err(format!(r#"Value not valid: {s}"#)),
        }
    }
}


/// One CVSS metric of a CNA container.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct CnaCvss {
    #[serde(rename = "version")]
          #[validate(custom(function = "check_xss_string"))]
    pub version: String,

    #[serde(rename = "vector")]
          #[validate(custom(function = "check_xss_string"))]
    pub vector: String,

    #[serde(rename = "base_score")]
    pub base_score: f64,

}



impl CnaCvss {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(version: String, vector: String, base_score: f64, ) -> CnaCvss {
        CnaCvss {
 version,
 vector,
 base_score,
        }
    }
}

/// Converts the CnaCvss value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for CnaCvss {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("version".to_string()),
            Some(self.version.to_string()),


            Some("vector".to_string()),
            Some(self.vector.to_string()),


            Some("base_score".to_string()),
            Some(self.base_score.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a CnaCvss value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for CnaCvss {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub version: Vec<String>,
            pub vector: Vec<String>,
            pub base_score: Vec<f64>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing CnaCvss".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "version" => intermediate_rep.version.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "vector" => intermediate_rep.vector.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "base_score" => intermediate_rep.base_score.push(<f64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing CnaCvss".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(CnaCvss {
            version: intermediate_rep.version.into_iter().next().ok_or_else(|| "version missing in CnaCvss".to_string())?,
            vector: intermediate_rep.vector.into_iter().next().ok_or_else(|| "vector missing in CnaCvss".to_string())?,
            base_score: intermediate_rep.base_score.into_iter().next().ok_or_else(|| "base_score missing in CnaCvss".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<CnaCvss> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<CnaCvss>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<CnaCvss>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for CnaCvss - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<CnaCvss> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <CnaCvss as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into CnaCvss - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The CVE List v5 record that joins the finding group: the `PUBLISHED` record of the key ID, else of the first other CVE alias, with its CNA's CVSS.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct CnaDetail {
    #[serde(rename = "cve_id")]
          #[validate(custom(function = "check_xss_string"))]
    pub cve_id: String,

    /// The CNA's short name, else its organisation ID; empty when the record names neither.
    #[serde(rename = "assigner")]
          #[validate(custom(function = "check_xss_string"))]
    pub assigner: String,

    /// Each CNA `cvssV*` metric; empty when the CNA scored none.
    #[serde(rename = "cvss")]
          #[validate(nested)]
    pub cvss: Vec<models::CnaCvss>,

    /// The CVE List version (YYYY-MM-DD) of the snapshot that wrote the record.
    #[serde(rename = "version")]
          #[validate(custom(function = "check_xss_string"))]
    pub version: String,

    #[serde(rename = "retrieved_at")]
    pub retrieved_at: jiff::Timestamp,

}



impl CnaDetail {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(cve_id: String, assigner: String, cvss: Vec<models::CnaCvss>, version: String, retrieved_at: jiff::Timestamp, ) -> CnaDetail {
        CnaDetail {
 cve_id,
 assigner,
 cvss,
 version,
 retrieved_at,
        }
    }
}

/// Converts the CnaDetail value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for CnaDetail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("cve_id".to_string()),
            Some(self.cve_id.to_string()),


            Some("assigner".to_string()),
            Some(self.assigner.to_string()),

            // Skipping cvss in query parameter serialization


            Some("version".to_string()),
            Some(self.version.to_string()),

            // Skipping retrieved_at in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a CnaDetail value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for CnaDetail {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub cve_id: Vec<String>,
            pub assigner: Vec<String>,
            pub cvss: Vec<Vec<models::CnaCvss>>,
            pub version: Vec<String>,
            pub retrieved_at: Vec<jiff::Timestamp>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing CnaDetail".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "cve_id" => intermediate_rep.cve_id.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "assigner" => intermediate_rep.assigner.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    "cvss" => return std::result::Result::Err("Parsing a container in this style is not supported in CnaDetail".to_string()),
                    #[allow(clippy::redundant_clone)]
                    "version" => intermediate_rep.version.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "retrieved_at" => intermediate_rep.retrieved_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing CnaDetail".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(CnaDetail {
            cve_id: intermediate_rep.cve_id.into_iter().next().ok_or_else(|| "cve_id missing in CnaDetail".to_string())?,
            assigner: intermediate_rep.assigner.into_iter().next().ok_or_else(|| "assigner missing in CnaDetail".to_string())?,
            cvss: intermediate_rep.cvss.into_iter().next().ok_or_else(|| "cvss missing in CnaDetail".to_string())?,
            version: intermediate_rep.version.into_iter().next().ok_or_else(|| "version missing in CnaDetail".to_string())?,
            retrieved_at: intermediate_rep.retrieved_at.into_iter().next().ok_or_else(|| "retrieved_at missing in CnaDetail".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<CnaDetail> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<CnaDetail>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<CnaDetail>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for CnaDetail - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<CnaDetail> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <CnaDetail as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into CnaDetail - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// A registry or package feed connection; it never holds a credential.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct Connection {
    #[serde(rename = "id")]
    pub id: uuid::Uuid,

    #[serde(rename = "kind")]
          #[validate(nested)]
    pub kind: models::ConnectionKind,

    #[serde(rename = "url")]
          #[validate(custom(function = "check_xss_string"))]
    pub url: String,

    #[serde(rename = "auth_type")]
          #[validate(nested)]
    pub auth_type: models::AuthType,

    #[serde(rename = "discovery_mode")]
          #[validate(nested)]
    pub discovery_mode: models::DiscoveryMode,

    #[serde(rename = "provider")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub provider: Option<models::Provider>,

    #[serde(rename = "repositories")]
          #[validate(custom(function = "check_xss_vec_string"))]
    pub repositories: Vec<String>,

    #[serde(rename = "status")]
          #[validate(nested)]
    pub status: models::ConnectionStatus,

    #[serde(rename = "last_success_at")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub last_success_at: Option<jiff::Timestamp>,

    #[serde(rename = "last_error")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub last_error: Option<models::ConnectionError>,

    #[serde(rename = "next_retry_at")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub next_retry_at: Option<jiff::Timestamp>,

    /// Images (a repository and a manifest digest) found under this connection and still listed by the registry; a digest that no tag points at any more is not counted. A feed counts its present package versions.
    #[serde(rename = "images_found")]
    pub images_found: i64,

    #[serde(rename = "created_at")]
    pub created_at: jiff::Timestamp,

}



impl Connection {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(id: uuid::Uuid, kind: models::ConnectionKind, url: String, auth_type: models::AuthType, discovery_mode: models::DiscoveryMode, repositories: Vec<String>, status: models::ConnectionStatus, images_found: i64, created_at: jiff::Timestamp, ) -> Connection {
        Connection {
 id,
 kind,
 url,
 auth_type,
 discovery_mode,
 provider: None,
 repositories,
 status,
 last_success_at: None,
 last_error: None,
 next_retry_at: None,
 images_found,
 created_at,
        }
    }
}

/// Converts the Connection value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for Connection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping id in query parameter serialization

            // Skipping kind in query parameter serialization


            Some("url".to_string()),
            Some(self.url.to_string()),

            // Skipping auth_type in query parameter serialization

            // Skipping discovery_mode in query parameter serialization

            // Skipping provider in query parameter serialization


            Some("repositories".to_string()),
            Some(self.repositories.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")),

            // Skipping status in query parameter serialization

            // Skipping last_success_at in query parameter serialization

            // Skipping last_error in query parameter serialization

            // Skipping next_retry_at in query parameter serialization


            Some("images_found".to_string()),
            Some(self.images_found.to_string()),

            // Skipping created_at in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a Connection value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for Connection {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub id: Vec<uuid::Uuid>,
            pub kind: Vec<models::ConnectionKind>,
            pub url: Vec<String>,
            pub auth_type: Vec<models::AuthType>,
            pub discovery_mode: Vec<models::DiscoveryMode>,
            pub provider: Vec<models::Provider>,
            pub repositories: Vec<Vec<String>>,
            pub status: Vec<models::ConnectionStatus>,
            pub last_success_at: Vec<jiff::Timestamp>,
            pub last_error: Vec<models::ConnectionError>,
            pub next_retry_at: Vec<jiff::Timestamp>,
            pub images_found: Vec<i64>,
            pub created_at: Vec<jiff::Timestamp>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing Connection".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "id" => intermediate_rep.id.push(<uuid::Uuid as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "kind" => intermediate_rep.kind.push(<models::ConnectionKind as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "url" => intermediate_rep.url.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "auth_type" => intermediate_rep.auth_type.push(<models::AuthType as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "discovery_mode" => intermediate_rep.discovery_mode.push(<models::DiscoveryMode as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "provider" => intermediate_rep.provider.push(<models::Provider as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    "repositories" => return std::result::Result::Err("Parsing a container in this style is not supported in Connection".to_string()),
                    #[allow(clippy::redundant_clone)]
                    "status" => intermediate_rep.status.push(<models::ConnectionStatus as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "last_success_at" => intermediate_rep.last_success_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "last_error" => intermediate_rep.last_error.push(<models::ConnectionError as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "next_retry_at" => intermediate_rep.next_retry_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "images_found" => intermediate_rep.images_found.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "created_at" => intermediate_rep.created_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing Connection".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(Connection {
            id: intermediate_rep.id.into_iter().next().ok_or_else(|| "id missing in Connection".to_string())?,
            kind: intermediate_rep.kind.into_iter().next().ok_or_else(|| "kind missing in Connection".to_string())?,
            url: intermediate_rep.url.into_iter().next().ok_or_else(|| "url missing in Connection".to_string())?,
            auth_type: intermediate_rep.auth_type.into_iter().next().ok_or_else(|| "auth_type missing in Connection".to_string())?,
            discovery_mode: intermediate_rep.discovery_mode.into_iter().next().ok_or_else(|| "discovery_mode missing in Connection".to_string())?,
            provider: intermediate_rep.provider.into_iter().next(),
            repositories: intermediate_rep.repositories.into_iter().next().ok_or_else(|| "repositories missing in Connection".to_string())?,
            status: intermediate_rep.status.into_iter().next().ok_or_else(|| "status missing in Connection".to_string())?,
            last_success_at: intermediate_rep.last_success_at.into_iter().next(),
            last_error: intermediate_rep.last_error.into_iter().next(),
            next_retry_at: intermediate_rep.next_retry_at.into_iter().next(),
            images_found: intermediate_rep.images_found.into_iter().next().ok_or_else(|| "images_found missing in Connection".to_string())?,
            created_at: intermediate_rep.created_at.into_iter().next().ok_or_else(|| "created_at missing in Connection".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<Connection> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<Connection>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<Connection>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for Connection - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<Connection> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <Connection as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into Connection - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The last enumeration failure, kept until an enumeration finishes.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct ConnectionError {
    #[serde(rename = "code")]
          #[validate(nested)]
    pub code: models::FailureCode,

    #[serde(rename = "message")]
          #[validate(custom(function = "check_xss_string"))]
    pub message: String,

    #[serde(rename = "at")]
    pub at: jiff::Timestamp,

}



impl ConnectionError {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(code: models::FailureCode, message: String, at: jiff::Timestamp, ) -> ConnectionError {
        ConnectionError {
 code,
 message,
 at,
        }
    }
}

/// Converts the ConnectionError value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for ConnectionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping code in query parameter serialization


            Some("message".to_string()),
            Some(self.message.to_string()),

            // Skipping at in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a ConnectionError value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for ConnectionError {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub code: Vec<models::FailureCode>,
            pub message: Vec<String>,
            pub at: Vec<jiff::Timestamp>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing ConnectionError".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "code" => intermediate_rep.code.push(<models::FailureCode as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "message" => intermediate_rep.message.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "at" => intermediate_rep.at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing ConnectionError".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(ConnectionError {
            code: intermediate_rep.code.into_iter().next().ok_or_else(|| "code missing in ConnectionError".to_string())?,
            message: intermediate_rep.message.into_iter().next().ok_or_else(|| "message missing in ConnectionError".to_string())?,
            at: intermediate_rep.at.into_iter().next().ok_or_else(|| "at missing in ConnectionError".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<ConnectionError> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<ConnectionError>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<ConnectionError>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for ConnectionError - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<ConnectionError> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <ConnectionError as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into ConnectionError - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct ConnectionInput {
    /// The connection kind; `registry` when omitted.
    #[serde(rename = "kind")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub kind: Option<models::ConnectionKind>,

    /// The registry URL (http or https); Artifact Registry and Docker Hub include the repository or namespace path. A feed: npm the registry URL, PyPI the simple index URL (pip `index-url`), Maven the repository root, Cargo the sparse index root (its `config.json`), Go the `GOPROXY` root; each may have a path. There is no default.
    #[serde(rename = "url")]
    #[validate(
            length(max = 2048),
          custom(function = "check_xss_string"),
    )]
    pub url: String,

    #[serde(rename = "auth_type")]
          #[validate(nested)]
    pub auth_type: models::AuthType,

    #[serde(rename = "discovery_mode")]
          #[validate(nested)]
    pub discovery_mode: models::DiscoveryMode,

    /// Repository list mode only; a name, or a prefix that ends with `/`. A feed's package filter (1 to 1000 entries): npm a package name or a scope `@team/`; PyPI a project name; Maven `groupId:artifactId`, or a `groupId` for every artifact the repository lists in that group; Cargo a crate name (stored lower case); Go one module path (no prefix).
    #[serde(rename = "repositories")]
    #[validate(
            length(max = 1000),
          custom(function = "check_xss_vec_string"),
    )]
    #[serde(skip_serializing_if="Option::is_none")]
    pub repositories: Option<Vec<String>>,

    #[serde(rename = "credentials")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub credentials: Option<models::Credentials>,

}



impl ConnectionInput {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(url: String, auth_type: models::AuthType, discovery_mode: models::DiscoveryMode, ) -> ConnectionInput {
        ConnectionInput {
 kind: None,
 url,
 auth_type,
 discovery_mode,
 repositories: None,
 credentials: None,
        }
    }
}

/// Converts the ConnectionInput value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for ConnectionInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping kind in query parameter serialization


            Some("url".to_string()),
            Some(self.url.to_string()),

            // Skipping auth_type in query parameter serialization

            // Skipping discovery_mode in query parameter serialization


            self.repositories.as_ref().map(|repositories| {
                [
                    "repositories".to_string(),
                    repositories.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(","),
                ].join(",")
            }),

            // Skipping credentials in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a ConnectionInput value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for ConnectionInput {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub kind: Vec<models::ConnectionKind>,
            pub url: Vec<String>,
            pub auth_type: Vec<models::AuthType>,
            pub discovery_mode: Vec<models::DiscoveryMode>,
            pub repositories: Vec<Vec<String>>,
            pub credentials: Vec<models::Credentials>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing ConnectionInput".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "kind" => intermediate_rep.kind.push(<models::ConnectionKind as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "url" => intermediate_rep.url.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "auth_type" => intermediate_rep.auth_type.push(<models::AuthType as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "discovery_mode" => intermediate_rep.discovery_mode.push(<models::DiscoveryMode as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    "repositories" => return std::result::Result::Err("Parsing a container in this style is not supported in ConnectionInput".to_string()),
                    #[allow(clippy::redundant_clone)]
                    "credentials" => intermediate_rep.credentials.push(<models::Credentials as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing ConnectionInput".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(ConnectionInput {
            kind: intermediate_rep.kind.into_iter().next(),
            url: intermediate_rep.url.into_iter().next().ok_or_else(|| "url missing in ConnectionInput".to_string())?,
            auth_type: intermediate_rep.auth_type.into_iter().next().ok_or_else(|| "auth_type missing in ConnectionInput".to_string())?,
            discovery_mode: intermediate_rep.discovery_mode.into_iter().next().ok_or_else(|| "discovery_mode missing in ConnectionInput".to_string())?,
            repositories: intermediate_rep.repositories.into_iter().next(),
            credentials: intermediate_rep.credentials.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<ConnectionInput> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<ConnectionInput>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<ConnectionInput>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for ConnectionInput - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<ConnectionInput> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <ConnectionInput as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into ConnectionInput - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// What the connection reads: a container `registry`, or an `npm`, `pypi`, `maven`, `cargo` or `go` package feed. It never changes after the first save.
/// Enumeration of values.
/// Since this enum's variants do not hold data, we can easily define them as `#[repr(C)]`
/// which helps with FFI.
#[allow(non_camel_case_types, clippy::large_enum_variant)]
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "conversion", derive(frunk_enum_derive::LabelledGenericEnum))]
pub enum ConnectionKind {
    #[serde(rename = "registry")]
    Registry,
    #[serde(rename = "npm")]
    Npm,
    #[serde(rename = "pypi")]
    Pypi,
    #[serde(rename = "maven")]
    Maven,
    #[serde(rename = "cargo")]
    Cargo,
    #[serde(rename = "go")]
    Go,
}

impl validator::Validate for ConnectionKind
{
    fn validate(&self) -> std::result::Result<(), validator::ValidationErrors> {
        std::result::Result::Ok(())
    }
}

impl std::fmt::Display for ConnectionKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            ConnectionKind::Registry => write!(f, "registry"),
            ConnectionKind::Npm => write!(f, "npm"),
            ConnectionKind::Pypi => write!(f, "pypi"),
            ConnectionKind::Maven => write!(f, "maven"),
            ConnectionKind::Cargo => write!(f, "cargo"),
            ConnectionKind::Go => write!(f, "go"),
        }
    }
}

impl std::str::FromStr for ConnectionKind {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "registry" => std::result::Result::Ok(ConnectionKind::Registry),
            "npm" => std::result::Result::Ok(ConnectionKind::Npm),
            "pypi" => std::result::Result::Ok(ConnectionKind::Pypi),
            "maven" => std::result::Result::Ok(ConnectionKind::Maven),
            "cargo" => std::result::Result::Ok(ConnectionKind::Cargo),
            "go" => std::result::Result::Ok(ConnectionKind::Go),
            _ => std::result::Result::Err(format!(r#"Value not valid: {s}"#)),
        }
    }
}


#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct ConnectionList {
    #[serde(rename = "items")]
          #[validate(nested)]
    pub items: Vec<models::Connection>,

    #[serde(rename = "page")]
          #[validate(nested)]
    pub page: models::Page,

}



impl ConnectionList {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(items: Vec<models::Connection>, page: models::Page, ) -> ConnectionList {
        ConnectionList {
 items,
 page,
        }
    }
}

/// Converts the ConnectionList value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for ConnectionList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping items in query parameter serialization

            // Skipping page in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a ConnectionList value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for ConnectionList {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub items: Vec<Vec<models::Connection>>,
            pub page: Vec<models::Page>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing ConnectionList".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    "items" => return std::result::Result::Err("Parsing a container in this style is not supported in ConnectionList".to_string()),
                    #[allow(clippy::redundant_clone)]
                    "page" => intermediate_rep.page.push(<models::Page as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing ConnectionList".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(ConnectionList {
            items: intermediate_rep.items.into_iter().next().ok_or_else(|| "items missing in ConnectionList".to_string())?,
            page: intermediate_rep.page.into_iter().next().ok_or_else(|| "page missing in ConnectionList".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<ConnectionList> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<ConnectionList>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<ConnectionList>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for ConnectionList - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<ConnectionList> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <ConnectionList as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into ConnectionList - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// An enrolled cluster's connection, from the age of its last heartbeat at query time: `reporting`, `stale` (older than `control-plane.agentPort.staleAfter`, 5 min by default) or `disconnected` (older than `disconnectedAfter`, 60 min by default, or no heartbeat yet).
/// Enumeration of values.
/// Since this enum's variants do not hold data, we can easily define them as `#[repr(C)]`
/// which helps with FFI.
#[allow(non_camel_case_types, clippy::large_enum_variant)]
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "conversion", derive(frunk_enum_derive::LabelledGenericEnum))]
pub enum ConnectionState {
    #[serde(rename = "reporting")]
    Reporting,
    #[serde(rename = "stale")]
    Stale,
    #[serde(rename = "disconnected")]
    Disconnected,
}

impl validator::Validate for ConnectionState
{
    fn validate(&self) -> std::result::Result<(), validator::ValidationErrors> {
        std::result::Result::Ok(())
    }
}

impl std::fmt::Display for ConnectionState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            ConnectionState::Reporting => write!(f, "reporting"),
            ConnectionState::Stale => write!(f, "stale"),
            ConnectionState::Disconnected => write!(f, "disconnected"),
        }
    }
}

impl std::str::FromStr for ConnectionState {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "reporting" => std::result::Result::Ok(ConnectionState::Reporting),
            "stale" => std::result::Result::Ok(ConnectionState::Stale),
            "disconnected" => std::result::Result::Ok(ConnectionState::Disconnected),
            _ => std::result::Result::Err(format!(r#"Value not valid: {s}"#)),
        }
    }
}


/// Enumeration of values.
/// Since this enum's variants do not hold data, we can easily define them as `#[repr(C)]`
/// which helps with FFI.
#[allow(non_camel_case_types, clippy::large_enum_variant)]
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "conversion", derive(frunk_enum_derive::LabelledGenericEnum))]
pub enum ConnectionStatus {
    #[serde(rename = "pending")]
    Pending,
    #[serde(rename = "ok")]
    Ok,
    #[serde(rename = "failing")]
    Failing,
}

impl validator::Validate for ConnectionStatus
{
    fn validate(&self) -> std::result::Result<(), validator::ValidationErrors> {
        std::result::Result::Ok(())
    }
}

impl std::fmt::Display for ConnectionStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            ConnectionStatus::Pending => write!(f, "pending"),
            ConnectionStatus::Ok => write!(f, "ok"),
            ConnectionStatus::Failing => write!(f, "failing"),
        }
    }
}

impl std::str::FromStr for ConnectionStatus {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "pending" => std::result::Result::Ok(ConnectionStatus::Pending),
            "ok" => std::result::Result::Ok(ConnectionStatus::Ok),
            "failing" => std::result::Result::Ok(ConnectionStatus::Failing),
            _ => std::result::Result::Err(format!(r#"Value not valid: {s}"#)),
        }
    }
}


#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct ConnectionTestResult {
    #[serde(rename = "ok")]
    pub ok: bool,

    #[serde(rename = "code")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub code: Option<models::FailureCode>,

    /// The registry's own words, for the details line; the UI words come from `code`.
    #[serde(rename = "message")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub message: Option<String>,

    /// True when the registry answers `/v2/_catalog`.
    #[serde(rename = "catalog")]
    pub catalog: bool,

    #[serde(rename = "suggested_mode")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub suggested_mode: Option<models::DiscoveryMode>,

}



impl ConnectionTestResult {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(ok: bool, catalog: bool, ) -> ConnectionTestResult {
        ConnectionTestResult {
 ok,
 code: None,
 message: None,
 catalog,
 suggested_mode: None,
        }
    }
}

/// Converts the ConnectionTestResult value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for ConnectionTestResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("ok".to_string()),
            Some(self.ok.to_string()),

            // Skipping code in query parameter serialization


            self.message.as_ref().map(|message| {
                [
                    "message".to_string(),
                    message.to_string(),
                ].join(",")
            }),


            Some("catalog".to_string()),
            Some(self.catalog.to_string()),

            // Skipping suggested_mode in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a ConnectionTestResult value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for ConnectionTestResult {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub ok: Vec<bool>,
            pub code: Vec<models::FailureCode>,
            pub message: Vec<String>,
            pub catalog: Vec<bool>,
            pub suggested_mode: Vec<models::DiscoveryMode>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing ConnectionTestResult".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "ok" => intermediate_rep.ok.push(<bool as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "code" => intermediate_rep.code.push(<models::FailureCode as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "message" => intermediate_rep.message.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "catalog" => intermediate_rep.catalog.push(<bool as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "suggested_mode" => intermediate_rep.suggested_mode.push(<models::DiscoveryMode as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing ConnectionTestResult".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(ConnectionTestResult {
            ok: intermediate_rep.ok.into_iter().next().ok_or_else(|| "ok missing in ConnectionTestResult".to_string())?,
            code: intermediate_rep.code.into_iter().next(),
            message: intermediate_rep.message.into_iter().next(),
            catalog: intermediate_rep.catalog.into_iter().next().ok_or_else(|| "catalog missing in ConnectionTestResult".to_string())?,
            suggested_mode: intermediate_rep.suggested_mode.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<ConnectionTestResult> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<ConnectionTestResult>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<ConnectionTestResult>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for ConnectionTestResult - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<ConnectionTestResult> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <ConnectionTestResult as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into ConnectionTestResult - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The artifacts in scope by state; `sbomd` counts those with a stored SBOM. `runtime` is present after any cluster agent has reported.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct Coverage {
    #[serde(rename = "in_scope")]
    pub in_scope: i64,

    #[serde(rename = "sbomd")]
    pub sbomd: i64,

    #[serde(rename = "scanned")]
    pub scanned: i64,

    #[serde(rename = "failed")]
    pub failed: i64,

    #[serde(rename = "unsupported")]
    pub unsupported: i64,

    #[serde(rename = "no_database")]
    pub no_database: i64,

    #[serde(rename = "waiting")]
    pub waiting: i64,

    #[serde(rename = "runtime")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub runtime: Option<models::RuntimeCoverage>,

}



impl Coverage {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(in_scope: i64, sbomd: i64, scanned: i64, failed: i64, unsupported: i64, no_database: i64, waiting: i64, ) -> Coverage {
        Coverage {
 in_scope,
 sbomd,
 scanned,
 failed,
 unsupported,
 no_database,
 waiting,
 runtime: None,
        }
    }
}

/// Converts the Coverage value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for Coverage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("in_scope".to_string()),
            Some(self.in_scope.to_string()),


            Some("sbomd".to_string()),
            Some(self.sbomd.to_string()),


            Some("scanned".to_string()),
            Some(self.scanned.to_string()),


            Some("failed".to_string()),
            Some(self.failed.to_string()),


            Some("unsupported".to_string()),
            Some(self.unsupported.to_string()),


            Some("no_database".to_string()),
            Some(self.no_database.to_string()),


            Some("waiting".to_string()),
            Some(self.waiting.to_string()),

            // Skipping runtime in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a Coverage value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for Coverage {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub in_scope: Vec<i64>,
            pub sbomd: Vec<i64>,
            pub scanned: Vec<i64>,
            pub failed: Vec<i64>,
            pub unsupported: Vec<i64>,
            pub no_database: Vec<i64>,
            pub waiting: Vec<i64>,
            pub runtime: Vec<models::RuntimeCoverage>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing Coverage".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "in_scope" => intermediate_rep.in_scope.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "sbomd" => intermediate_rep.sbomd.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "scanned" => intermediate_rep.scanned.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "failed" => intermediate_rep.failed.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "unsupported" => intermediate_rep.unsupported.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "no_database" => intermediate_rep.no_database.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "waiting" => intermediate_rep.waiting.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "runtime" => intermediate_rep.runtime.push(<models::RuntimeCoverage as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing Coverage".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(Coverage {
            in_scope: intermediate_rep.in_scope.into_iter().next().ok_or_else(|| "in_scope missing in Coverage".to_string())?,
            sbomd: intermediate_rep.sbomd.into_iter().next().ok_or_else(|| "sbomd missing in Coverage".to_string())?,
            scanned: intermediate_rep.scanned.into_iter().next().ok_or_else(|| "scanned missing in Coverage".to_string())?,
            failed: intermediate_rep.failed.into_iter().next().ok_or_else(|| "failed missing in Coverage".to_string())?,
            unsupported: intermediate_rep.unsupported.into_iter().next().ok_or_else(|| "unsupported missing in Coverage".to_string())?,
            no_database: intermediate_rep.no_database.into_iter().next().ok_or_else(|| "no_database missing in Coverage".to_string())?,
            waiting: intermediate_rep.waiting.into_iter().next().ok_or_else(|| "waiting missing in Coverage".to_string())?,
            runtime: intermediate_rep.runtime.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<Coverage> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<Coverage>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<Coverage>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for Coverage - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<Coverage> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <Coverage as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into Coverage - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// Read-only registry credentials; write-only, never in an answer. `basic`: `username` and `password`; `aws`: `access_key_id` and `secret_access_key`; `google`: `service_account_key` (JSON).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct Credentials {
    #[serde(rename = "username")]
    #[validate(
            length(max = 256),
          custom(function = "check_xss_string"),
    )]
    #[serde(skip_serializing_if="Option::is_none")]
    pub username: Option<String>,

    #[serde(rename = "password")]
    #[validate(
            length(max = 4096),
          custom(function = "check_xss_string"),
    )]
    #[serde(skip_serializing_if="Option::is_none")]
    pub password: Option<String>,

    #[serde(rename = "access_key_id")]
    #[validate(
            length(max = 128),
          custom(function = "check_xss_string"),
    )]
    #[serde(skip_serializing_if="Option::is_none")]
    pub access_key_id: Option<String>,

    #[serde(rename = "secret_access_key")]
    #[validate(
            length(max = 256),
          custom(function = "check_xss_string"),
    )]
    #[serde(skip_serializing_if="Option::is_none")]
    pub secret_access_key: Option<String>,

    #[serde(rename = "service_account_key")]
    #[validate(
            length(max = 16384),
          custom(function = "check_xss_string"),
    )]
    #[serde(skip_serializing_if="Option::is_none")]
    pub service_account_key: Option<String>,

}



impl Credentials {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new() -> Credentials {
        Credentials {
 username: None,
 password: None,
 access_key_id: None,
 secret_access_key: None,
 service_account_key: None,
        }
    }
}

/// Converts the Credentials value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for Credentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            self.username.as_ref().map(|username| {
                [
                    "username".to_string(),
                    username.to_string(),
                ].join(",")
            }),


            self.password.as_ref().map(|password| {
                [
                    "password".to_string(),
                    password.to_string(),
                ].join(",")
            }),


            self.access_key_id.as_ref().map(|access_key_id| {
                [
                    "access_key_id".to_string(),
                    access_key_id.to_string(),
                ].join(",")
            }),


            self.secret_access_key.as_ref().map(|secret_access_key| {
                [
                    "secret_access_key".to_string(),
                    secret_access_key.to_string(),
                ].join(",")
            }),


            self.service_account_key.as_ref().map(|service_account_key| {
                [
                    "service_account_key".to_string(),
                    service_account_key.to_string(),
                ].join(",")
            }),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a Credentials value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for Credentials {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub username: Vec<String>,
            pub password: Vec<String>,
            pub access_key_id: Vec<String>,
            pub secret_access_key: Vec<String>,
            pub service_account_key: Vec<String>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing Credentials".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "username" => intermediate_rep.username.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "password" => intermediate_rep.password.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "access_key_id" => intermediate_rep.access_key_id.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "secret_access_key" => intermediate_rep.secret_access_key.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "service_account_key" => intermediate_rep.service_account_key.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing Credentials".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(Credentials {
            username: intermediate_rep.username.into_iter().next(),
            password: intermediate_rep.password.into_iter().next(),
            access_key_id: intermediate_rep.access_key_id.into_iter().next(),
            secret_access_key: intermediate_rep.secret_access_key.into_iter().next(),
            service_account_key: intermediate_rep.service_account_key.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<Credentials> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<Credentials>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<Credentials>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for Credentials - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<Credentials> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <Credentials as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into Credentials - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// One CVSS entry of a vulnerability record of the finding group: a Grype record, or for a finding group that OSV found an OSV record (`source` `osv`, Story 4.13).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct CvssDetail {
    /// The ID of the Grype or OSV record that carries it.
    #[serde(rename = "record")]
          #[validate(custom(function = "check_xss_string"))]
    pub record: String,

    /// Who scored it, as a Grype record names it; `osv` for a vector from an OSV record; absent when the record names nobody.
    #[serde(rename = "source")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub source: Option<String>,

    #[serde(rename = "version")]
          #[validate(custom(function = "check_xss_string"))]
    pub version: String,

    #[serde(rename = "vector")]
          #[validate(custom(function = "check_xss_string"))]
    pub vector: String,

    #[serde(rename = "base_score")]
    pub base_score: f64,

    /// When the Grype DB that gave the record was retrieved (`activated_at`); for source `osv`, the `retrieved_at` of the OSV snapshot of the record that the finding group joins.
    #[serde(rename = "retrieved_at")]
    pub retrieved_at: jiff::Timestamp,

}



impl CvssDetail {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(record: String, version: String, vector: String, base_score: f64, retrieved_at: jiff::Timestamp, ) -> CvssDetail {
        CvssDetail {
 record,
 source: None,
 version,
 vector,
 base_score,
 retrieved_at,
        }
    }
}

/// Converts the CvssDetail value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for CvssDetail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("record".to_string()),
            Some(self.record.to_string()),


            self.source.as_ref().map(|source| {
                [
                    "source".to_string(),
                    source.to_string(),
                ].join(",")
            }),


            Some("version".to_string()),
            Some(self.version.to_string()),


            Some("vector".to_string()),
            Some(self.vector.to_string()),


            Some("base_score".to_string()),
            Some(self.base_score.to_string()),

            // Skipping retrieved_at in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a CvssDetail value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for CvssDetail {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub record: Vec<String>,
            pub source: Vec<String>,
            pub version: Vec<String>,
            pub vector: Vec<String>,
            pub base_score: Vec<f64>,
            pub retrieved_at: Vec<jiff::Timestamp>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing CvssDetail".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "record" => intermediate_rep.record.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "source" => intermediate_rep.source.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "version" => intermediate_rep.version.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "vector" => intermediate_rep.vector.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "base_score" => intermediate_rep.base_score.push(<f64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "retrieved_at" => intermediate_rep.retrieved_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing CvssDetail".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(CvssDetail {
            record: intermediate_rep.record.into_iter().next().ok_or_else(|| "record missing in CvssDetail".to_string())?,
            source: intermediate_rep.source.into_iter().next(),
            version: intermediate_rep.version.into_iter().next().ok_or_else(|| "version missing in CvssDetail".to_string())?,
            vector: intermediate_rep.vector.into_iter().next().ok_or_else(|| "vector missing in CvssDetail".to_string())?,
            base_score: intermediate_rep.base_score.into_iter().next().ok_or_else(|| "base_score missing in CvssDetail".to_string())?,
            retrieved_at: intermediate_rep.retrieved_at.into_iter().next().ok_or_else(|| "retrieved_at missing in CvssDetail".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<CvssDetail> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<CvssDetail>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<CvssDetail>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for CvssDetail - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<CvssDetail> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <CvssDetail as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into CvssDetail - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// What a decision covers. `all_places`: this vulnerability in this package version on every piece of software that has it, also software found later. `artifact`: the same on one piece of software only (one digest or package version), where it overrides the `all_places` one.
/// Enumeration of values.
/// Since this enum's variants do not hold data, we can easily define them as `#[repr(C)]`
/// which helps with FFI.
#[allow(non_camel_case_types, clippy::large_enum_variant)]
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "conversion", derive(frunk_enum_derive::LabelledGenericEnum))]
pub enum DecisionScope {
    #[serde(rename = "all_places")]
    AllPlaces,
    #[serde(rename = "artifact")]
    Artifact,
}

impl validator::Validate for DecisionScope
{
    fn validate(&self) -> std::result::Result<(), validator::ValidationErrors> {
        std::result::Result::Ok(())
    }
}

impl std::fmt::Display for DecisionScope {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            DecisionScope::AllPlaces => write!(f, "all_places"),
            DecisionScope::Artifact => write!(f, "artifact"),
        }
    }
}

impl std::str::FromStr for DecisionScope {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "all_places" => std::result::Result::Ok(DecisionScope::AllPlaces),
            "artifact" => std::result::Result::Ok(DecisionScope::Artifact),
            _ => std::result::Result::Err(format!(r#"Value not valid: {s}"#)),
        }
    }
}


/// A status that a person can record; `untriaged` is derived and never recorded.
/// Enumeration of values.
/// Since this enum's variants do not hold data, we can easily define them as `#[repr(C)]`
/// which helps with FFI.
#[allow(non_camel_case_types, clippy::large_enum_variant)]
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "conversion", derive(frunk_enum_derive::LabelledGenericEnum))]
pub enum DecisionStatus {
    #[serde(rename = "not_affected")]
    NotAffected,
    #[serde(rename = "mitigated")]
    Mitigated,
    #[serde(rename = "accepted")]
    Accepted,
    #[serde(rename = "fix_planned")]
    FixPlanned,
}

impl validator::Validate for DecisionStatus
{
    fn validate(&self) -> std::result::Result<(), validator::ValidationErrors> {
        std::result::Result::Ok(())
    }
}

impl std::fmt::Display for DecisionStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            DecisionStatus::NotAffected => write!(f, "not_affected"),
            DecisionStatus::Mitigated => write!(f, "mitigated"),
            DecisionStatus::Accepted => write!(f, "accepted"),
            DecisionStatus::FixPlanned => write!(f, "fix_planned"),
        }
    }
}

impl std::str::FromStr for DecisionStatus {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "not_affected" => std::result::Result::Ok(DecisionStatus::NotAffected),
            "mitigated" => std::result::Result::Ok(DecisionStatus::Mitigated),
            "accepted" => std::result::Result::Ok(DecisionStatus::Accepted),
            "fix_planned" => std::result::Result::Ok(DecisionStatus::FixPlanned),
            _ => std::result::Result::Err(format!(r#"Value not valid: {s}"#)),
        }
    }
}


/// The software in scope by whether it runs in a connected cluster.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct DeploymentCounts {
    #[serde(rename = "deployed")]
    pub deployed: i64,

    #[serde(rename = "not_deployed")]
    pub not_deployed: i64,

}



impl DeploymentCounts {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(deployed: i64, not_deployed: i64, ) -> DeploymentCounts {
        DeploymentCounts {
 deployed,
 not_deployed,
        }
    }
}

/// Converts the DeploymentCounts value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for DeploymentCounts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("deployed".to_string()),
            Some(self.deployed.to_string()),


            Some("not_deployed".to_string()),
            Some(self.not_deployed.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a DeploymentCounts value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for DeploymentCounts {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub deployed: Vec<i64>,
            pub not_deployed: Vec<i64>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing DeploymentCounts".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "deployed" => intermediate_rep.deployed.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "not_deployed" => intermediate_rep.not_deployed.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing DeploymentCounts".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(DeploymentCounts {
            deployed: intermediate_rep.deployed.into_iter().next().ok_or_else(|| "deployed missing in DeploymentCounts".to_string())?,
            not_deployed: intermediate_rep.not_deployed.into_iter().next().ok_or_else(|| "not_deployed missing in DeploymentCounts".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<DeploymentCounts> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<DeploymentCounts>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<DeploymentCounts>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for DeploymentCounts - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<DeploymentCounts> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <DeploymentCounts as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into DeploymentCounts - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// How enumeration finds repositories; `provider` needs an ECR, Artifact Registry or Docker Hub URL. A package feed takes `repository_list` only.
/// Enumeration of values.
/// Since this enum's variants do not hold data, we can easily define them as `#[repr(C)]`
/// which helps with FFI.
#[allow(non_camel_case_types, clippy::large_enum_variant)]
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "conversion", derive(frunk_enum_derive::LabelledGenericEnum))]
pub enum DiscoveryMode {
    #[serde(rename = "catalog")]
    Catalog,
    #[serde(rename = "provider")]
    Provider,
    #[serde(rename = "repository_list")]
    RepositoryList,
}

impl validator::Validate for DiscoveryMode
{
    fn validate(&self) -> std::result::Result<(), validator::ValidationErrors> {
        std::result::Result::Ok(())
    }
}

impl std::fmt::Display for DiscoveryMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            DiscoveryMode::Catalog => write!(f, "catalog"),
            DiscoveryMode::Provider => write!(f, "provider"),
            DiscoveryMode::RepositoryList => write!(f, "repository_list"),
        }
    }
}

impl std::str::FromStr for DiscoveryMode {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "catalog" => std::result::Result::Ok(DiscoveryMode::Catalog),
            "provider" => std::result::Result::Ok(DiscoveryMode::Provider),
            "repository_list" => std::result::Result::Ok(DiscoveryMode::RepositoryList),
            _ => std::result::Result::Err(format!(r#"Value not valid: {s}"#)),
        }
    }
}


/// The EPSS score of the finding group in the current EPSS snapshot.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct EpssDetail {
    /// The raw EPSS probability, from 0 to 1.
    #[serde(rename = "value")]
    pub value: f64,

    /// The alias (a CVE ID) that the score is for.
    #[serde(rename = "vulnerability_id")]
          #[validate(custom(function = "check_xss_string"))]
    pub vulnerability_id: String,

    /// The score date of the snapshot (YYYY-MM-DD).
    #[serde(rename = "version")]
          #[validate(custom(function = "check_xss_string"))]
    pub version: String,

    #[serde(rename = "retrieved_at")]
    pub retrieved_at: jiff::Timestamp,

}



impl EpssDetail {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(value: f64, vulnerability_id: String, version: String, retrieved_at: jiff::Timestamp, ) -> EpssDetail {
        EpssDetail {
 value,
 vulnerability_id,
 version,
 retrieved_at,
        }
    }
}

/// Converts the EpssDetail value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for EpssDetail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("value".to_string()),
            Some(self.value.to_string()),


            Some("vulnerability_id".to_string()),
            Some(self.vulnerability_id.to_string()),


            Some("version".to_string()),
            Some(self.version.to_string()),

            // Skipping retrieved_at in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a EpssDetail value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for EpssDetail {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub value: Vec<f64>,
            pub vulnerability_id: Vec<String>,
            pub version: Vec<String>,
            pub retrieved_at: Vec<jiff::Timestamp>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing EpssDetail".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "value" => intermediate_rep.value.push(<f64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "vulnerability_id" => intermediate_rep.vulnerability_id.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "version" => intermediate_rep.version.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "retrieved_at" => intermediate_rep.retrieved_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing EpssDetail".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(EpssDetail {
            value: intermediate_rep.value.into_iter().next().ok_or_else(|| "value missing in EpssDetail".to_string())?,
            vulnerability_id: intermediate_rep.vulnerability_id.into_iter().next().ok_or_else(|| "vulnerability_id missing in EpssDetail".to_string())?,
            version: intermediate_rep.version.into_iter().next().ok_or_else(|| "version missing in EpssDetail".to_string())?,
            retrieved_at: intermediate_rep.retrieved_at.into_iter().next().ok_or_else(|| "retrieved_at missing in EpssDetail".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<EpssDetail> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<EpssDetail>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<EpssDetail>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for EpssDetail - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<EpssDetail> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <EpssDetail as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into EpssDetail - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The error envelope of every failed request.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct Error {
    #[serde(rename = "error")]
          #[validate(nested)]
    pub error: models::ErrorBody,

}



impl Error {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(error: models::ErrorBody, ) -> Error {
        Error {
 error,
        }
    }
}

/// Converts the Error value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping error in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a Error value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for Error {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub error: Vec<models::ErrorBody>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing Error".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "error" => intermediate_rep.error.push(<models::ErrorBody as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing Error".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(Error {
            error: intermediate_rep.error.into_iter().next().ok_or_else(|| "error missing in Error".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<Error> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<Error>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<Error>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for Error - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<Error> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <Error as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into Error - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct ErrorBody {
    /// A stable machine-readable code, for example `not_ready`.
    #[serde(rename = "code")]
          #[validate(custom(function = "check_xss_string"))]
    pub code: String,

    /// A plain-language message for people.
    #[serde(rename = "message")]
          #[validate(custom(function = "check_xss_string"))]
    pub message: String,

    /// Optional structured context.
    #[serde(rename = "details")]
          #[validate(custom(function = "check_xss_map"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub details: Option<std::collections::HashMap<String, crate::types::Object>>,

}



impl ErrorBody {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(code: String, message: String, ) -> ErrorBody {
        ErrorBody {
 code,
 message,
 details: None,
        }
    }
}

/// Converts the ErrorBody value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for ErrorBody {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("code".to_string()),
            Some(self.code.to_string()),


            Some("message".to_string()),
            Some(self.message.to_string()),

            // Skipping details in query parameter serialization
            // Skipping details in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a ErrorBody value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for ErrorBody {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub code: Vec<String>,
            pub message: Vec<String>,
            pub details: Vec<std::collections::HashMap<String, crate::types::Object>>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing ErrorBody".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "code" => intermediate_rep.code.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "message" => intermediate_rep.message.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    "details" => return std::result::Result::Err("Parsing a container in this style is not supported in ErrorBody".to_string()),
                    _ => return std::result::Result::Err("Unexpected key while parsing ErrorBody".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(ErrorBody {
            code: intermediate_rep.code.into_iter().next().ok_or_else(|| "code missing in ErrorBody".to_string())?,
            message: intermediate_rep.message.into_iter().next().ok_or_else(|| "message missing in ErrorBody".to_string())?,
            details: intermediate_rep.details.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<ErrorBody> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<ErrorBody>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<ErrorBody>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for ErrorBody - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<ErrorBody> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <ErrorBody as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into ErrorBody - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct EvidenceVerification {
    /// Note: inline enums are not fully supported by openapi-generator
    #[serde(rename = "status")]
          #[validate(custom(function = "check_xss_string"))]
    pub status: String,

    /// The number of entries in the ledger.
    #[serde(rename = "entries")]
    pub entries: i64,

    #[serde(rename = "first_broken")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub first_broken: Option<models::BrokenEntry>,

    /// The entries above the head (`head_seq`) of the latest signed checkpoint that verified, without that checkpoint entry (all entries when none did); a change to them is not detected until the next checkpoint.
    #[serde(rename = "uncovered_entries")]
    pub uncovered_entries: i64,

    #[serde(rename = "latest_checkpoint")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub latest_checkpoint: Option<models::LatestCheckpoint>,

}



impl EvidenceVerification {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(status: String, entries: i64, uncovered_entries: i64, ) -> EvidenceVerification {
        EvidenceVerification {
 status,
 entries,
 first_broken: None,
 uncovered_entries,
 latest_checkpoint: None,
        }
    }
}

/// Converts the EvidenceVerification value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for EvidenceVerification {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("status".to_string()),
            Some(self.status.to_string()),


            Some("entries".to_string()),
            Some(self.entries.to_string()),

            // Skipping first_broken in query parameter serialization


            Some("uncovered_entries".to_string()),
            Some(self.uncovered_entries.to_string()),

            // Skipping latest_checkpoint in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a EvidenceVerification value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for EvidenceVerification {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub status: Vec<String>,
            pub entries: Vec<i64>,
            pub first_broken: Vec<models::BrokenEntry>,
            pub uncovered_entries: Vec<i64>,
            pub latest_checkpoint: Vec<models::LatestCheckpoint>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing EvidenceVerification".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "status" => intermediate_rep.status.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "entries" => intermediate_rep.entries.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "first_broken" => intermediate_rep.first_broken.push(<models::BrokenEntry as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "uncovered_entries" => intermediate_rep.uncovered_entries.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "latest_checkpoint" => intermediate_rep.latest_checkpoint.push(<models::LatestCheckpoint as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing EvidenceVerification".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(EvidenceVerification {
            status: intermediate_rep.status.into_iter().next().ok_or_else(|| "status missing in EvidenceVerification".to_string())?,
            entries: intermediate_rep.entries.into_iter().next().ok_or_else(|| "entries missing in EvidenceVerification".to_string())?,
            first_broken: intermediate_rep.first_broken.into_iter().next(),
            uncovered_entries: intermediate_rep.uncovered_entries.into_iter().next().ok_or_else(|| "uncovered_entries missing in EvidenceVerification".to_string())?,
            latest_checkpoint: intermediate_rep.latest_checkpoint.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<EvidenceVerification> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<EvidenceVerification>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<EvidenceVerification>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for EvidenceVerification - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<EvidenceVerification> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <EvidenceVerification as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into EvidenceVerification - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// Why a test or an enumeration failed; the UI maps each code to its own words.
/// Enumeration of values.
/// Since this enum's variants do not hold data, we can easily define them as `#[repr(C)]`
/// which helps with FFI.
#[allow(non_camel_case_types, clippy::large_enum_variant)]
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "conversion", derive(frunk_enum_derive::LabelledGenericEnum))]
pub enum FailureCode {
    #[serde(rename = "unreachable")]
    Unreachable,
    #[serde(rename = "unauthorized")]
    Unauthorized,
    #[serde(rename = "no_catalog")]
    NoCatalog,
    #[serde(rename = "not_found")]
    NotFound,
    #[serde(rename = "provider_error")]
    ProviderError,
    #[serde(rename = "credentials_unreadable")]
    CredentialsUnreadable,
    #[serde(rename = "invalid_response")]
    InvalidResponse,
}

impl validator::Validate for FailureCode
{
    fn validate(&self) -> std::result::Result<(), validator::ValidationErrors> {
        std::result::Result::Ok(())
    }
}

impl std::fmt::Display for FailureCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            FailureCode::Unreachable => write!(f, "unreachable"),
            FailureCode::Unauthorized => write!(f, "unauthorized"),
            FailureCode::NoCatalog => write!(f, "no_catalog"),
            FailureCode::NotFound => write!(f, "not_found"),
            FailureCode::ProviderError => write!(f, "provider_error"),
            FailureCode::CredentialsUnreadable => write!(f, "credentials_unreadable"),
            FailureCode::InvalidResponse => write!(f, "invalid_response"),
        }
    }
}

impl std::str::FromStr for FailureCode {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "unreachable" => std::result::Result::Ok(FailureCode::Unreachable),
            "unauthorized" => std::result::Result::Ok(FailureCode::Unauthorized),
            "no_catalog" => std::result::Result::Ok(FailureCode::NoCatalog),
            "not_found" => std::result::Result::Ok(FailureCode::NotFound),
            "provider_error" => std::result::Result::Ok(FailureCode::ProviderError),
            "credentials_unreadable" => std::result::Result::Ok(FailureCode::CredentialsUnreadable),
            "invalid_response" => std::result::Result::Ok(FailureCode::InvalidResponse),
            _ => std::result::Result::Err(format!(r#"Value not valid: {s}"#)),
        }
    }
}


/// One component of an import: `activated` when it was newer and is now active, `unchanged` when it equals the active one and was not written.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct FeedBundleComponent {
    /// Note: inline enums are not fully supported by openapi-generator
    #[serde(rename = "name")]
          #[validate(custom(function = "check_xss_string"))]
    pub name: String,

    #[serde(rename = "version")]
          #[validate(custom(function = "check_xss_string"))]
    pub version: String,

    /// Note: inline enums are not fully supported by openapi-generator
    #[serde(rename = "outcome")]
          #[validate(custom(function = "check_xss_string"))]
    pub outcome: String,

}



impl FeedBundleComponent {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(name: String, version: String, outcome: String, ) -> FeedBundleComponent {
        FeedBundleComponent {
 name,
 version,
 outcome,
        }
    }
}

/// Converts the FeedBundleComponent value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for FeedBundleComponent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("name".to_string()),
            Some(self.name.to_string()),


            Some("version".to_string()),
            Some(self.version.to_string()),


            Some("outcome".to_string()),
            Some(self.outcome.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a FeedBundleComponent value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for FeedBundleComponent {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub name: Vec<String>,
            pub version: Vec<String>,
            pub outcome: Vec<String>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing FeedBundleComponent".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "name" => intermediate_rep.name.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "version" => intermediate_rep.version.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "outcome" => intermediate_rep.outcome.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing FeedBundleComponent".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(FeedBundleComponent {
            name: intermediate_rep.name.into_iter().next().ok_or_else(|| "name missing in FeedBundleComponent".to_string())?,
            version: intermediate_rep.version.into_iter().next().ok_or_else(|| "version missing in FeedBundleComponent".to_string())?,
            outcome: intermediate_rep.outcome.into_iter().next().ok_or_else(|| "outcome missing in FeedBundleComponent".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<FeedBundleComponent> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<FeedBundleComponent>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<FeedBundleComponent>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for FeedBundleComponent - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<FeedBundleComponent> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <FeedBundleComponent as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into FeedBundleComponent - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// One imported offline bundle: `sha256:<hex>` of its `manifest.json`, its creation time and each component in manifest order.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct FeedBundleImport {
    /// `sha256:<hex>` of the bundle's `manifest.json` bytes.
    #[serde(rename = "manifest_digest")]
          #[validate(custom(function = "check_xss_string"))]
    pub manifest_digest: String,

    #[serde(rename = "created_at")]
    pub created_at: jiff::Timestamp,

    #[serde(rename = "components")]
          #[validate(nested)]
    pub components: Vec<models::FeedBundleComponent>,

}



impl FeedBundleImport {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(manifest_digest: String, created_at: jiff::Timestamp, components: Vec<models::FeedBundleComponent>, ) -> FeedBundleImport {
        FeedBundleImport {
 manifest_digest,
 created_at,
 components,
        }
    }
}

/// Converts the FeedBundleImport value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for FeedBundleImport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("manifest_digest".to_string()),
            Some(self.manifest_digest.to_string()),

            // Skipping created_at in query parameter serialization

            // Skipping components in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a FeedBundleImport value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for FeedBundleImport {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub manifest_digest: Vec<String>,
            pub created_at: Vec<jiff::Timestamp>,
            pub components: Vec<Vec<models::FeedBundleComponent>>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing FeedBundleImport".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "manifest_digest" => intermediate_rep.manifest_digest.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "created_at" => intermediate_rep.created_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    "components" => return std::result::Result::Err("Parsing a container in this style is not supported in FeedBundleImport".to_string()),
                    _ => return std::result::Result::Err("Unexpected key while parsing FeedBundleImport".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(FeedBundleImport {
            manifest_digest: intermediate_rep.manifest_digest.into_iter().next().ok_or_else(|| "manifest_digest missing in FeedBundleImport".to_string())?,
            created_at: intermediate_rep.created_at.into_iter().next().ok_or_else(|| "created_at missing in FeedBundleImport".to_string())?,
            components: intermediate_rep.components.into_iter().next().ok_or_else(|| "components missing in FeedBundleImport".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<FeedBundleImport> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<FeedBundleImport>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<FeedBundleImport>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for FeedBundleImport - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<FeedBundleImport> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <FeedBundleImport as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into FeedBundleImport - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The last failed update or import since the start, kept after a later success.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct FeedFailure {
    #[serde(rename = "at")]
    pub at: jiff::Timestamp,

    #[serde(rename = "reason")]
          #[validate(custom(function = "check_xss_string"))]
    pub reason: String,

}



impl FeedFailure {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(at: jiff::Timestamp, reason: String, ) -> FeedFailure {
        FeedFailure {
 at,
 reason,
        }
    }
}

/// Converts the FeedFailure value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for FeedFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping at in query parameter serialization


            Some("reason".to_string()),
            Some(self.reason.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a FeedFailure value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for FeedFailure {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub at: Vec<jiff::Timestamp>,
            pub reason: Vec<String>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing FeedFailure".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "at" => intermediate_rep.at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "reason" => intermediate_rep.reason.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing FeedFailure".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(FeedFailure {
            at: intermediate_rep.at.into_iter().next().ok_or_else(|| "at missing in FeedFailure".to_string())?,
            reason: intermediate_rep.reason.into_iter().next().ok_or_else(|| "reason missing in FeedFailure".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<FeedFailure> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<FeedFailure>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<FeedFailure>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for FeedFailure - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<FeedFailure> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <FeedFailure as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into FeedFailure - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// Each feed's status for Settings → Sources, in the strip's order; `bundle` only when air-gapped. Last success and last failure are this process's: a restart forgets them.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct FeedList {
    /// The server time of this answer.
    #[serde(rename = "as_of")]
    pub as_of: jiff::Timestamp,

    #[serde(rename = "air_gapped")]
    pub air_gapped: bool,

    #[serde(rename = "osv_mode")]
          #[validate(nested)]
    pub osv_mode: models::OsvMode,

    #[serde(rename = "feeds")]
          #[validate(nested)]
    pub feeds: Vec<models::FeedStatus>,

}



impl FeedList {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(as_of: jiff::Timestamp, air_gapped: bool, osv_mode: models::OsvMode, feeds: Vec<models::FeedStatus>, ) -> FeedList {
        FeedList {
 as_of,
 air_gapped,
 osv_mode,
 feeds,
        }
    }
}

/// Converts the FeedList value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for FeedList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping as_of in query parameter serialization


            Some("air_gapped".to_string()),
            Some(self.air_gapped.to_string()),

            // Skipping osv_mode in query parameter serialization

            // Skipping feeds in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a FeedList value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for FeedList {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub as_of: Vec<jiff::Timestamp>,
            pub air_gapped: Vec<bool>,
            pub osv_mode: Vec<models::OsvMode>,
            pub feeds: Vec<Vec<models::FeedStatus>>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing FeedList".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "as_of" => intermediate_rep.as_of.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "air_gapped" => intermediate_rep.air_gapped.push(<bool as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "osv_mode" => intermediate_rep.osv_mode.push(<models::OsvMode as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    "feeds" => return std::result::Result::Err("Parsing a container in this style is not supported in FeedList".to_string()),
                    _ => return std::result::Result::Err("Unexpected key while parsing FeedList".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(FeedList {
            as_of: intermediate_rep.as_of.into_iter().next().ok_or_else(|| "as_of missing in FeedList".to_string())?,
            air_gapped: intermediate_rep.air_gapped.into_iter().next().ok_or_else(|| "air_gapped missing in FeedList".to_string())?,
            osv_mode: intermediate_rep.osv_mode.into_iter().next().ok_or_else(|| "osv_mode missing in FeedList".to_string())?,
            feeds: intermediate_rep.feeds.into_iter().next().ok_or_else(|| "feeds missing in FeedList".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<FeedList> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<FeedList>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<FeedList>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for FeedList - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<FeedList> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <FeedList as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into FeedList - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// A feed that Settings → Sources lists; `end_of_life` is endoflife.date, `bundle` the offline feed bundle (air-gapped only).
/// Enumeration of values.
/// Since this enum's variants do not hold data, we can easily define them as `#[repr(C)]`
/// which helps with FFI.
#[allow(non_camel_case_types, clippy::large_enum_variant)]
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "conversion", derive(frunk_enum_derive::LabelledGenericEnum))]
pub enum FeedName {
    #[serde(rename = "vulnerability_db")]
    VulnerabilityDb,
    #[serde(rename = "kev")]
    Kev,
    #[serde(rename = "epss")]
    Epss,
    #[serde(rename = "cve_list")]
    CveList,
    #[serde(rename = "osv")]
    Osv,
    #[serde(rename = "end_of_life")]
    EndOfLife,
    #[serde(rename = "bundle")]
    Bundle,
}

impl validator::Validate for FeedName
{
    fn validate(&self) -> std::result::Result<(), validator::ValidationErrors> {
        std::result::Result::Ok(())
    }
}

impl std::fmt::Display for FeedName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            FeedName::VulnerabilityDb => write!(f, "vulnerability_db"),
            FeedName::Kev => write!(f, "kev"),
            FeedName::Epss => write!(f, "epss"),
            FeedName::CveList => write!(f, "cve_list"),
            FeedName::Osv => write!(f, "osv"),
            FeedName::EndOfLife => write!(f, "end_of_life"),
            FeedName::Bundle => write!(f, "bundle"),
        }
    }
}

impl std::str::FromStr for FeedName {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "vulnerability_db" => std::result::Result::Ok(FeedName::VulnerabilityDb),
            "kev" => std::result::Result::Ok(FeedName::Kev),
            "epss" => std::result::Result::Ok(FeedName::Epss),
            "cve_list" => std::result::Result::Ok(FeedName::CveList),
            "osv" => std::result::Result::Ok(FeedName::Osv),
            "end_of_life" => std::result::Result::Ok(FeedName::EndOfLife),
            "bundle" => std::result::Result::Ok(FeedName::Bundle),
            _ => std::result::Result::Err(format!(r#"Value not valid: {s}"#)),
        }
    }
}


/// One feed's newest versions and its last success and failure in this process.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct FeedStatus {
    #[serde(rename = "feed")]
          #[validate(nested)]
    pub feed: models::FeedName,

    /// At most the 10 newest, newest first: Grype DB versions by activation, KEV, EPSS, CVE List, OSV and end-of-life snapshots by activation order, bundles by import (`version` is the manifest digest, `as_of` its creation time).
    #[serde(rename = "versions")]
    #[validate(
            length(max = 10),
          nested,
    )]
    pub versions: Vec<models::FeedVersion>,

    /// The last successful update or import since the start; absent before one.
    #[serde(rename = "last_success")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub last_success: Option<jiff::Timestamp>,

    #[serde(rename = "last_failure")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub last_failure: Option<models::FeedFailure>,

}



impl FeedStatus {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(feed: models::FeedName, versions: Vec<models::FeedVersion>, ) -> FeedStatus {
        FeedStatus {
 feed,
 versions,
 last_success: None,
 last_failure: None,
        }
    }
}

/// Converts the FeedStatus value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for FeedStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping feed in query parameter serialization

            // Skipping versions in query parameter serialization

            // Skipping last_success in query parameter serialization

            // Skipping last_failure in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a FeedStatus value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for FeedStatus {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub feed: Vec<models::FeedName>,
            pub versions: Vec<Vec<models::FeedVersion>>,
            pub last_success: Vec<jiff::Timestamp>,
            pub last_failure: Vec<models::FeedFailure>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing FeedStatus".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "feed" => intermediate_rep.feed.push(<models::FeedName as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    "versions" => return std::result::Result::Err("Parsing a container in this style is not supported in FeedStatus".to_string()),
                    #[allow(clippy::redundant_clone)]
                    "last_success" => intermediate_rep.last_success.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "last_failure" => intermediate_rep.last_failure.push(<models::FeedFailure as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing FeedStatus".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(FeedStatus {
            feed: intermediate_rep.feed.into_iter().next().ok_or_else(|| "feed missing in FeedStatus".to_string())?,
            versions: intermediate_rep.versions.into_iter().next().ok_or_else(|| "versions missing in FeedStatus".to_string())?,
            last_success: intermediate_rep.last_success.into_iter().next(),
            last_failure: intermediate_rep.last_failure.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<FeedStatus> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<FeedStatus>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<FeedStatus>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for FeedStatus - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<FeedStatus> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <FeedStatus as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into FeedStatus - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct FeedVersion {
    #[serde(rename = "version")]
          #[validate(custom(function = "check_xss_string"))]
    pub version: String,

    #[serde(rename = "as_of")]
    pub as_of: jiff::Timestamp,

}



impl FeedVersion {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(version: String, as_of: jiff::Timestamp, ) -> FeedVersion {
        FeedVersion {
 version,
 as_of,
        }
    }
}

/// Converts the FeedVersion value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for FeedVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("version".to_string()),
            Some(self.version.to_string()),

            // Skipping as_of in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a FeedVersion value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for FeedVersion {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub version: Vec<String>,
            pub as_of: Vec<jiff::Timestamp>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing FeedVersion".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "version" => intermediate_rep.version.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "as_of" => intermediate_rep.as_of.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing FeedVersion".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(FeedVersion {
            version: intermediate_rep.version.into_iter().next().ok_or_else(|| "version missing in FeedVersion".to_string())?,
            as_of: intermediate_rep.as_of.into_iter().next().ok_or_else(|| "as_of missing in FeedVersion".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<FeedVersion> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<FeedVersion>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<FeedVersion>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for FeedVersion - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<FeedVersion> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <FeedVersion as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into FeedVersion - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// Fleet-wide finding group counts; no filter changes them.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct FindingCounts {
    #[serde(rename = "groups")]
          #[validate(nested)]
    pub groups: models::SeverityGroupCounts,

    /// The critical finding groups that are actively exploited.
    #[serde(rename = "exploited")]
    pub exploited: i64,

    #[serde(rename = "statuses")]
          #[validate(nested)]
    pub statuses: models::TriageStatusCounts,

    /// All finding groups.
    #[serde(rename = "open")]
    pub open: i64,

    /// The finding groups with no place Not reviewed yet.
    #[serde(rename = "reviewed")]
    pub reviewed: i64,

    /// The finding groups with a decision at any place, which a VEX export covers.
    #[serde(rename = "decided")]
    pub decided: i64,

    #[serde(rename = "needs_attention")]
    pub needs_attention: i64,

}



impl FindingCounts {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(groups: models::SeverityGroupCounts, exploited: i64, statuses: models::TriageStatusCounts, open: i64, reviewed: i64, decided: i64, needs_attention: i64, ) -> FindingCounts {
        FindingCounts {
 groups,
 exploited,
 statuses,
 open,
 reviewed,
 decided,
 needs_attention,
        }
    }
}

/// Converts the FindingCounts value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for FindingCounts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping groups in query parameter serialization


            Some("exploited".to_string()),
            Some(self.exploited.to_string()),

            // Skipping statuses in query parameter serialization


            Some("open".to_string()),
            Some(self.open.to_string()),


            Some("reviewed".to_string()),
            Some(self.reviewed.to_string()),


            Some("decided".to_string()),
            Some(self.decided.to_string()),


            Some("needs_attention".to_string()),
            Some(self.needs_attention.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a FindingCounts value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for FindingCounts {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub groups: Vec<models::SeverityGroupCounts>,
            pub exploited: Vec<i64>,
            pub statuses: Vec<models::TriageStatusCounts>,
            pub open: Vec<i64>,
            pub reviewed: Vec<i64>,
            pub decided: Vec<i64>,
            pub needs_attention: Vec<i64>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing FindingCounts".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "groups" => intermediate_rep.groups.push(<models::SeverityGroupCounts as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "exploited" => intermediate_rep.exploited.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "statuses" => intermediate_rep.statuses.push(<models::TriageStatusCounts as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "open" => intermediate_rep.open.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "reviewed" => intermediate_rep.reviewed.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "decided" => intermediate_rep.decided.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "needs_attention" => intermediate_rep.needs_attention.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing FindingCounts".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(FindingCounts {
            groups: intermediate_rep.groups.into_iter().next().ok_or_else(|| "groups missing in FindingCounts".to_string())?,
            exploited: intermediate_rep.exploited.into_iter().next().ok_or_else(|| "exploited missing in FindingCounts".to_string())?,
            statuses: intermediate_rep.statuses.into_iter().next().ok_or_else(|| "statuses missing in FindingCounts".to_string())?,
            open: intermediate_rep.open.into_iter().next().ok_or_else(|| "open missing in FindingCounts".to_string())?,
            reviewed: intermediate_rep.reviewed.into_iter().next().ok_or_else(|| "reviewed missing in FindingCounts".to_string())?,
            decided: intermediate_rep.decided.into_iter().next().ok_or_else(|| "decided missing in FindingCounts".to_string())?,
            needs_attention: intermediate_rep.needs_attention.into_iter().next().ok_or_else(|| "needs_attention missing in FindingCounts".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<FindingCounts> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<FindingCounts>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<FindingCounts>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for FindingCounts - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<FindingCounts> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <FindingCounts as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into FindingCounts - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// One finding group as the list gives it, with its order explanation, its decisions and what vendors say.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct FindingDetail {
    #[serde(rename = "issue")]
          #[validate(nested)]
    pub issue: models::FindingGroup,

    #[serde(rename = "order")]
          #[validate(nested)]
    pub order: models::FindingOrder,

    /// Every decision on this finding group, of both scopes, the newest first. The first `all_places` one gives its `decision`; the first `artifact` one of a place is that place's own.
    #[serde(rename = "decisions")]
          #[validate(nested)]
    pub decisions: Vec<models::TriageDecision>,

    /// When the place of this finding group that was checked longest ago was checked, so it is true for every place.
    #[serde(rename = "checked_at")]
    pub checked_at: jiff::Timestamp,

    /// The current claims of vendors, by vendor and then the newest first: for each place and vendor the latest statement that covers it. Equal claims about several places are one item.
    #[serde(rename = "vendor_claims")]
          #[validate(nested)]
    pub vendor_claims: Vec<models::VendorClaim>,

}



impl FindingDetail {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(issue: models::FindingGroup, order: models::FindingOrder, decisions: Vec<models::TriageDecision>, checked_at: jiff::Timestamp, vendor_claims: Vec<models::VendorClaim>, ) -> FindingDetail {
        FindingDetail {
 issue,
 order,
 decisions,
 checked_at,
 vendor_claims,
        }
    }
}

/// Converts the FindingDetail value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for FindingDetail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping issue in query parameter serialization

            // Skipping order in query parameter serialization

            // Skipping decisions in query parameter serialization

            // Skipping checked_at in query parameter serialization

            // Skipping vendor_claims in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a FindingDetail value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for FindingDetail {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub issue: Vec<models::FindingGroup>,
            pub order: Vec<models::FindingOrder>,
            pub decisions: Vec<Vec<models::TriageDecision>>,
            pub checked_at: Vec<jiff::Timestamp>,
            pub vendor_claims: Vec<Vec<models::VendorClaim>>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing FindingDetail".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "issue" => intermediate_rep.issue.push(<models::FindingGroup as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "order" => intermediate_rep.order.push(<models::FindingOrder as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    "decisions" => return std::result::Result::Err("Parsing a container in this style is not supported in FindingDetail".to_string()),
                    #[allow(clippy::redundant_clone)]
                    "checked_at" => intermediate_rep.checked_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    "vendor_claims" => return std::result::Result::Err("Parsing a container in this style is not supported in FindingDetail".to_string()),
                    _ => return std::result::Result::Err("Unexpected key while parsing FindingDetail".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(FindingDetail {
            issue: intermediate_rep.issue.into_iter().next().ok_or_else(|| "issue missing in FindingDetail".to_string())?,
            order: intermediate_rep.order.into_iter().next().ok_or_else(|| "order missing in FindingDetail".to_string())?,
            decisions: intermediate_rep.decisions.into_iter().next().ok_or_else(|| "decisions missing in FindingDetail".to_string())?,
            checked_at: intermediate_rep.checked_at.into_iter().next().ok_or_else(|| "checked_at missing in FindingDetail".to_string())?,
            vendor_claims: intermediate_rep.vendor_claims.into_iter().next().ok_or_else(|| "vendor_claims missing in FindingDetail".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<FindingDetail> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<FindingDetail>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<FindingDetail>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for FindingDetail - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<FindingDetail> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <FindingDetail as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into FindingDetail - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The fix from the vulnerability record: `state` as Grype reports it (`fixed`, `not-fixed`, `wont-fix` or `unknown`), or for an OSV-found finding group `fixed` when a range that holds the version has a `fixed` event, else `unknown`; and the fixed versions.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct FindingFix {
    #[serde(rename = "state")]
          #[validate(custom(function = "check_xss_string"))]
    pub state: String,

    #[serde(rename = "versions")]
          #[validate(custom(function = "check_xss_vec_string"))]
    pub versions: Vec<String>,

}



impl FindingFix {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(state: String, versions: Vec<String>, ) -> FindingFix {
        FindingFix {
 state,
 versions,
        }
    }
}

/// Converts the FindingFix value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for FindingFix {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("state".to_string()),
            Some(self.state.to_string()),


            Some("versions".to_string()),
            Some(self.versions.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a FindingFix value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for FindingFix {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub state: Vec<String>,
            pub versions: Vec<Vec<String>>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing FindingFix".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "state" => intermediate_rep.state.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    "versions" => return std::result::Result::Err("Parsing a container in this style is not supported in FindingFix".to_string()),
                    _ => return std::result::Result::Err("Unexpected key while parsing FindingFix".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(FindingFix {
            state: intermediate_rep.state.into_iter().next().ok_or_else(|| "state missing in FindingFix".to_string())?,
            versions: intermediate_rep.versions.into_iter().next().ok_or_else(|| "versions missing in FindingFix".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<FindingFix> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<FindingFix>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<FindingFix>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for FindingFix - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<FindingFix> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <FindingFix as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into FindingFix - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// A finding group: one vulnerability (its key ID) in one package version, across all its places (the artifacts in scope with it). Severity, sentence and fix come from one representative place: the highest severity, then the latest scan, then the artifact ID.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct FindingGroup {
    /// Opaque and stable while the key ID and package version stay the same.
    #[serde(rename = "id")]
          #[validate(custom(function = "check_xss_string"))]
    pub id: String,

    /// The key ID (the CVE ID when the vulnerability has one, else the original ID).
    #[serde(rename = "vulnerability_id")]
          #[validate(custom(function = "check_xss_string"))]
    pub vulnerability_id: String,

    #[serde(rename = "package")]
          #[validate(nested)]
    pub package: models::FindingPackage,

    #[serde(rename = "group")]
          #[validate(nested)]
    pub group: models::SeverityGroup,

    /// Actively exploited: the current KEV snapshot lists any alias of the vulnerability at any place; false while there is no KEV snapshot.
    #[serde(rename = "kev")]
    pub kev: bool,

    /// The artifacts in scope that have this finding group.
    #[serde(rename = "places")]
    pub places: i64,

    #[serde(rename = "first_place")]
          #[validate(nested)]
    pub first_place: models::FindingPlace,

    /// The finding-wide status, that of the latest `all_places` decision.
    #[serde(rename = "triage_status")]
          #[validate(nested)]
    pub triage_status: models::TriageStatus,

    /// The places whose own decision has another status than `triage_status`.
    #[serde(rename = "mixed")]
    pub mixed: i64,

    /// The places with their own decision, whatever its status.
    #[serde(rename = "own_decisions")]
    pub own_decisions: i64,

    /// The status that applies at the software of the `artifact_id` filter; absent without it.
    #[serde(rename = "artifact_status")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub artifact_status: Option<models::TriageStatus>,

    /// Any place Not reviewed yet AND (actively exploited OR critical); or a licence violation with any place Not reviewed yet.
    #[serde(rename = "needs_attention")]
    pub needs_attention: bool,

    /// The decision that gives `triage_status`; absent while it is `untriaged`.
    #[serde(rename = "decision")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub decision: Option<models::TriageDecision>,

    #[serde(rename = "sentence")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub sentence: Option<models::IssueSentence>,

    #[serde(rename = "fix")]
          #[validate(nested)]
    pub fix: models::FindingFix,

    /// What found the finding group: the distinct sources of its places, sorted. `osv` is a local evaluation of an OSV record that Grype does not match (Story 4.13).
    #[serde(rename = "sources")]
    #[validate(
            length(min = 1),
          nested,
    )]
    pub sources: Vec<models::FindingSource>,

    #[serde(rename = "details")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub details: Option<models::IssueDetails>,

}



impl FindingGroup {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(id: String, vulnerability_id: String, package: models::FindingPackage, group: models::SeverityGroup, kev: bool, places: i64, first_place: models::FindingPlace, triage_status: models::TriageStatus, mixed: i64, own_decisions: i64, needs_attention: bool, fix: models::FindingFix, sources: Vec<models::FindingSource>, ) -> FindingGroup {
        FindingGroup {
 id,
 vulnerability_id,
 package,
 group,
 kev,
 places,
 first_place,
 triage_status,
 mixed,
 own_decisions,
 artifact_status: None,
 needs_attention,
 decision: None,
 sentence: None,
 fix,
 sources,
 details: None,
        }
    }
}

/// Converts the FindingGroup value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for FindingGroup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("id".to_string()),
            Some(self.id.to_string()),


            Some("vulnerability_id".to_string()),
            Some(self.vulnerability_id.to_string()),

            // Skipping package in query parameter serialization

            // Skipping group in query parameter serialization


            Some("kev".to_string()),
            Some(self.kev.to_string()),


            Some("places".to_string()),
            Some(self.places.to_string()),

            // Skipping first_place in query parameter serialization

            // Skipping triage_status in query parameter serialization


            Some("mixed".to_string()),
            Some(self.mixed.to_string()),


            Some("own_decisions".to_string()),
            Some(self.own_decisions.to_string()),

            // Skipping artifact_status in query parameter serialization


            Some("needs_attention".to_string()),
            Some(self.needs_attention.to_string()),

            // Skipping decision in query parameter serialization

            // Skipping sentence in query parameter serialization

            // Skipping fix in query parameter serialization

            // Skipping sources in query parameter serialization

            // Skipping details in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a FindingGroup value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for FindingGroup {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub id: Vec<String>,
            pub vulnerability_id: Vec<String>,
            pub package: Vec<models::FindingPackage>,
            pub group: Vec<models::SeverityGroup>,
            pub kev: Vec<bool>,
            pub places: Vec<i64>,
            pub first_place: Vec<models::FindingPlace>,
            pub triage_status: Vec<models::TriageStatus>,
            pub mixed: Vec<i64>,
            pub own_decisions: Vec<i64>,
            pub artifact_status: Vec<models::TriageStatus>,
            pub needs_attention: Vec<bool>,
            pub decision: Vec<models::TriageDecision>,
            pub sentence: Vec<models::IssueSentence>,
            pub fix: Vec<models::FindingFix>,
            pub sources: Vec<Vec<models::FindingSource>>,
            pub details: Vec<models::IssueDetails>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing FindingGroup".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "id" => intermediate_rep.id.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "vulnerability_id" => intermediate_rep.vulnerability_id.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "package" => intermediate_rep.package.push(<models::FindingPackage as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "group" => intermediate_rep.group.push(<models::SeverityGroup as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "kev" => intermediate_rep.kev.push(<bool as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "places" => intermediate_rep.places.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "first_place" => intermediate_rep.first_place.push(<models::FindingPlace as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "triage_status" => intermediate_rep.triage_status.push(<models::TriageStatus as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "mixed" => intermediate_rep.mixed.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "own_decisions" => intermediate_rep.own_decisions.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "artifact_status" => intermediate_rep.artifact_status.push(<models::TriageStatus as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "needs_attention" => intermediate_rep.needs_attention.push(<bool as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "decision" => intermediate_rep.decision.push(<models::TriageDecision as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "sentence" => intermediate_rep.sentence.push(<models::IssueSentence as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "fix" => intermediate_rep.fix.push(<models::FindingFix as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    "sources" => return std::result::Result::Err("Parsing a container in this style is not supported in FindingGroup".to_string()),
                    #[allow(clippy::redundant_clone)]
                    "details" => intermediate_rep.details.push(<models::IssueDetails as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing FindingGroup".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(FindingGroup {
            id: intermediate_rep.id.into_iter().next().ok_or_else(|| "id missing in FindingGroup".to_string())?,
            vulnerability_id: intermediate_rep.vulnerability_id.into_iter().next().ok_or_else(|| "vulnerability_id missing in FindingGroup".to_string())?,
            package: intermediate_rep.package.into_iter().next().ok_or_else(|| "package missing in FindingGroup".to_string())?,
            group: intermediate_rep.group.into_iter().next().ok_or_else(|| "group missing in FindingGroup".to_string())?,
            kev: intermediate_rep.kev.into_iter().next().ok_or_else(|| "kev missing in FindingGroup".to_string())?,
            places: intermediate_rep.places.into_iter().next().ok_or_else(|| "places missing in FindingGroup".to_string())?,
            first_place: intermediate_rep.first_place.into_iter().next().ok_or_else(|| "first_place missing in FindingGroup".to_string())?,
            triage_status: intermediate_rep.triage_status.into_iter().next().ok_or_else(|| "triage_status missing in FindingGroup".to_string())?,
            mixed: intermediate_rep.mixed.into_iter().next().ok_or_else(|| "mixed missing in FindingGroup".to_string())?,
            own_decisions: intermediate_rep.own_decisions.into_iter().next().ok_or_else(|| "own_decisions missing in FindingGroup".to_string())?,
            artifact_status: intermediate_rep.artifact_status.into_iter().next(),
            needs_attention: intermediate_rep.needs_attention.into_iter().next().ok_or_else(|| "needs_attention missing in FindingGroup".to_string())?,
            decision: intermediate_rep.decision.into_iter().next(),
            sentence: intermediate_rep.sentence.into_iter().next(),
            fix: intermediate_rep.fix.into_iter().next().ok_or_else(|| "fix missing in FindingGroup".to_string())?,
            sources: intermediate_rep.sources.into_iter().next().ok_or_else(|| "sources missing in FindingGroup".to_string())?,
            details: intermediate_rep.details.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<FindingGroup> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<FindingGroup>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<FindingGroup>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for FindingGroup - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<FindingGroup> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <FindingGroup as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into FindingGroup - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct FindingGroupList {
    #[serde(rename = "items")]
          #[validate(nested)]
    pub items: Vec<models::FindingGroup>,

    #[serde(rename = "page")]
          #[validate(nested)]
    pub page: models::FindingGroupPage,

}



impl FindingGroupList {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(items: Vec<models::FindingGroup>, page: models::FindingGroupPage, ) -> FindingGroupList {
        FindingGroupList {
 items,
 page,
        }
    }
}

/// Converts the FindingGroupList value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for FindingGroupList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping items in query parameter serialization

            // Skipping page in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a FindingGroupList value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for FindingGroupList {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub items: Vec<Vec<models::FindingGroup>>,
            pub page: Vec<models::FindingGroupPage>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing FindingGroupList".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    "items" => return std::result::Result::Err("Parsing a container in this style is not supported in FindingGroupList".to_string()),
                    #[allow(clippy::redundant_clone)]
                    "page" => intermediate_rep.page.push(<models::FindingGroupPage as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing FindingGroupList".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(FindingGroupList {
            items: intermediate_rep.items.into_iter().next().ok_or_else(|| "items missing in FindingGroupList".to_string())?,
            page: intermediate_rep.page.into_iter().next().ok_or_else(|| "page missing in FindingGroupList".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<FindingGroupList> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<FindingGroupList>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<FindingGroupList>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for FindingGroupList - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<FindingGroupList> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <FindingGroupList as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into FindingGroupList - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The cursor page of the finding groups, with the fleet-wide counts and those of the filters.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct FindingGroupPage {
    #[serde(rename = "next_cursor")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub next_cursor: Option<String>,

    /// The finding groups of the list as filtered, on every page.
    #[serde(rename = "total")]
    pub total: i64,

    #[serde(rename = "counts")]
          #[validate(nested)]
    pub counts: models::FindingCounts,

    #[serde(rename = "matching")]
          #[validate(nested)]
    pub matching: models::MatchingCounts,

}



impl FindingGroupPage {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(total: i64, counts: models::FindingCounts, matching: models::MatchingCounts, ) -> FindingGroupPage {
        FindingGroupPage {
 next_cursor: None,
 total,
 counts,
 matching,
        }
    }
}

/// Converts the FindingGroupPage value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for FindingGroupPage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            self.next_cursor.as_ref().map(|next_cursor| {
                [
                    "next_cursor".to_string(),
                    next_cursor.to_string(),
                ].join(",")
            }),


            Some("total".to_string()),
            Some(self.total.to_string()),

            // Skipping counts in query parameter serialization

            // Skipping matching in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a FindingGroupPage value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for FindingGroupPage {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub next_cursor: Vec<String>,
            pub total: Vec<i64>,
            pub counts: Vec<models::FindingCounts>,
            pub matching: Vec<models::MatchingCounts>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing FindingGroupPage".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "next_cursor" => intermediate_rep.next_cursor.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "total" => intermediate_rep.total.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "counts" => intermediate_rep.counts.push(<models::FindingCounts as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "matching" => intermediate_rep.matching.push(<models::MatchingCounts as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing FindingGroupPage".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(FindingGroupPage {
            next_cursor: intermediate_rep.next_cursor.into_iter().next(),
            total: intermediate_rep.total.into_iter().next().ok_or_else(|| "total missing in FindingGroupPage".to_string())?,
            counts: intermediate_rep.counts.into_iter().next().ok_or_else(|| "counts missing in FindingGroupPage".to_string())?,
            matching: intermediate_rep.matching.into_iter().next().ok_or_else(|| "matching missing in FindingGroupPage".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<FindingGroupPage> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<FindingGroupPage>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<FindingGroupPage>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for FindingGroupPage - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<FindingGroupPage> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <FindingGroupPage as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into FindingGroupPage - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// What a finding group is; `licence` holds the licence violations and warnings.
/// Enumeration of values.
/// Since this enum's variants do not hold data, we can easily define them as `#[repr(C)]`
/// which helps with FFI.
#[allow(non_camel_case_types, clippy::large_enum_variant)]
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "conversion", derive(frunk_enum_derive::LabelledGenericEnum))]
pub enum FindingKind {
    #[serde(rename = "vulnerability")]
    Vulnerability,
    #[serde(rename = "licence")]
    Licence,
}

impl validator::Validate for FindingKind
{
    fn validate(&self) -> std::result::Result<(), validator::ValidationErrors> {
        std::result::Result::Ok(())
    }
}

impl std::fmt::Display for FindingKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            FindingKind::Vulnerability => write!(f, "vulnerability"),
            FindingKind::Licence => write!(f, "licence"),
        }
    }
}

impl std::str::FromStr for FindingKind {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "vulnerability" => std::result::Result::Ok(FindingKind::Vulnerability),
            "licence" => std::result::Result::Ok(FindingKind::Licence),
            _ => std::result::Result::Err(format!(r#"Value not valid: {s}"#)),
        }
    }
}


/// The finding groups of each kind.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct FindingKindCounts {
    #[serde(rename = "all")]
    pub all: i64,

    #[serde(rename = "vulnerability")]
    pub vulnerability: i64,

    #[serde(rename = "licence")]
    pub licence: i64,

}



impl FindingKindCounts {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(all: i64, vulnerability: i64, licence: i64, ) -> FindingKindCounts {
        FindingKindCounts {
 all,
 vulnerability,
 licence,
        }
    }
}

/// Converts the FindingKindCounts value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for FindingKindCounts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("all".to_string()),
            Some(self.all.to_string()),


            Some("vulnerability".to_string()),
            Some(self.vulnerability.to_string()),


            Some("licence".to_string()),
            Some(self.licence.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a FindingKindCounts value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for FindingKindCounts {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub all: Vec<i64>,
            pub vulnerability: Vec<i64>,
            pub licence: Vec<i64>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing FindingKindCounts".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "all" => intermediate_rep.all.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "vulnerability" => intermediate_rep.vulnerability.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "licence" => intermediate_rep.licence.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing FindingKindCounts".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(FindingKindCounts {
            all: intermediate_rep.all.into_iter().next().ok_or_else(|| "all missing in FindingKindCounts".to_string())?,
            vulnerability: intermediate_rep.vulnerability.into_iter().next().ok_or_else(|| "vulnerability missing in FindingKindCounts".to_string())?,
            licence: intermediate_rep.licence.into_iter().next().ok_or_else(|| "licence missing in FindingKindCounts".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<FindingKindCounts> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<FindingKindCounts>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<FindingKindCounts>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for FindingKindCounts - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<FindingKindCounts> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <FindingKindCounts as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into FindingKindCounts - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// Why a finding group has its place: its group, its position over all the finding groups in scope (no filter) and each input of the order. An explanation, never a rating.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct FindingOrder {
    #[serde(rename = "group")]
          #[validate(nested)]
    pub group: models::SeverityGroup,

    /// The place in the group; 1 is the first.
    #[serde(rename = "position")]
    pub position: i64,

    /// The finding groups in the group.
    #[serde(rename = "group_size")]
    pub group_size: i64,

    /// The severity, the KEV status and the EPSS value, in the order they apply.
    #[serde(rename = "inputs")]
          #[validate(nested)]
    pub inputs: Vec<models::OrderInput>,

    /// The position and the rule of the group, in words.
    #[serde(rename = "words")]
          #[validate(custom(function = "check_xss_string"))]
    pub words: String,

}



impl FindingOrder {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(group: models::SeverityGroup, position: i64, group_size: i64, inputs: Vec<models::OrderInput>, words: String, ) -> FindingOrder {
        FindingOrder {
 group,
 position,
 group_size,
 inputs,
 words,
        }
    }
}

/// Converts the FindingOrder value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for FindingOrder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping group in query parameter serialization


            Some("position".to_string()),
            Some(self.position.to_string()),


            Some("group_size".to_string()),
            Some(self.group_size.to_string()),

            // Skipping inputs in query parameter serialization


            Some("words".to_string()),
            Some(self.words.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a FindingOrder value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for FindingOrder {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub group: Vec<models::SeverityGroup>,
            pub position: Vec<i64>,
            pub group_size: Vec<i64>,
            pub inputs: Vec<Vec<models::OrderInput>>,
            pub words: Vec<String>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing FindingOrder".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "group" => intermediate_rep.group.push(<models::SeverityGroup as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "position" => intermediate_rep.position.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "group_size" => intermediate_rep.group_size.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    "inputs" => return std::result::Result::Err("Parsing a container in this style is not supported in FindingOrder".to_string()),
                    #[allow(clippy::redundant_clone)]
                    "words" => intermediate_rep.words.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing FindingOrder".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(FindingOrder {
            group: intermediate_rep.group.into_iter().next().ok_or_else(|| "group missing in FindingOrder".to_string())?,
            position: intermediate_rep.position.into_iter().next().ok_or_else(|| "position missing in FindingOrder".to_string())?,
            group_size: intermediate_rep.group_size.into_iter().next().ok_or_else(|| "group_size missing in FindingOrder".to_string())?,
            inputs: intermediate_rep.inputs.into_iter().next().ok_or_else(|| "inputs missing in FindingOrder".to_string())?,
            words: intermediate_rep.words.into_iter().next().ok_or_else(|| "words missing in FindingOrder".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<FindingOrder> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<FindingOrder>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<FindingOrder>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for FindingOrder - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<FindingOrder> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <FindingOrder as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into FindingOrder - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The package version of a finding group; purl qualifiers (arch, distro) never split a finding group.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct FindingPackage {
    #[serde(rename = "name")]
          #[validate(custom(function = "check_xss_string"))]
    pub name: String,

    #[serde(rename = "version")]
          #[validate(custom(function = "check_xss_string"))]
    pub version: String,

    /// The package type that Syft reports, for example `java-archive` or `npm`.
    #[serde(rename = "type")]
          #[validate(custom(function = "check_xss_string"))]
    pub r_type: String,

    /// The package URL without qualifiers; absent when Syft gave none.
    #[serde(rename = "purl")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub purl: Option<String>,

}



impl FindingPackage {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(name: String, version: String, r_type: String, ) -> FindingPackage {
        FindingPackage {
 name,
 version,
 r_type,
 purl: None,
        }
    }
}

/// Converts the FindingPackage value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for FindingPackage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("name".to_string()),
            Some(self.name.to_string()),


            Some("version".to_string()),
            Some(self.version.to_string()),


            Some("type".to_string()),
            Some(self.r_type.to_string()),


            self.purl.as_ref().map(|purl| {
                [
                    "purl".to_string(),
                    purl.to_string(),
                ].join(",")
            }),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a FindingPackage value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for FindingPackage {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub name: Vec<String>,
            pub version: Vec<String>,
            pub r_type: Vec<String>,
            pub purl: Vec<String>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing FindingPackage".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "name" => intermediate_rep.name.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "version" => intermediate_rep.version.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "type" => intermediate_rep.r_type.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "purl" => intermediate_rep.purl.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing FindingPackage".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(FindingPackage {
            name: intermediate_rep.name.into_iter().next().ok_or_else(|| "name missing in FindingPackage".to_string())?,
            version: intermediate_rep.version.into_iter().next().ok_or_else(|| "version missing in FindingPackage".to_string())?,
            r_type: intermediate_rep.r_type.into_iter().next().ok_or_else(|| "type missing in FindingPackage".to_string())?,
            purl: intermediate_rep.purl.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<FindingPackage> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<FindingPackage>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<FindingPackage>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for FindingPackage - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<FindingPackage> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <FindingPackage as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into FindingPackage - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// One piece of software, as people name it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct FindingPlace {
    /// The repository or package name.
    #[serde(rename = "name")]
          #[validate(custom(function = "check_xss_string"))]
    pub name: String,

    /// The package version, else the lowest tag; absent when there is neither.
    #[serde(rename = "version")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub version: Option<String>,

}



impl FindingPlace {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(name: String, ) -> FindingPlace {
        FindingPlace {
 name,
 version: None,
        }
    }
}

/// Converts the FindingPlace value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for FindingPlace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("name".to_string()),
            Some(self.name.to_string()),


            self.version.as_ref().map(|version| {
                [
                    "version".to_string(),
                    version.to_string(),
                ].join(",")
            }),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a FindingPlace value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for FindingPlace {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub name: Vec<String>,
            pub version: Vec<String>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing FindingPlace".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "name" => intermediate_rep.name.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "version" => intermediate_rep.version.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing FindingPlace".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(FindingPlace {
            name: intermediate_rep.name.into_iter().next().ok_or_else(|| "name missing in FindingPlace".to_string())?,
            version: intermediate_rep.version.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<FindingPlace> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<FindingPlace>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<FindingPlace>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for FindingPlace - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<FindingPlace> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <FindingPlace as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into FindingPlace - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// One place of a finding group and the review status that applies there.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct FindingPlaceReview {
    #[serde(rename = "artifact_id")]
    pub artifact_id: uuid::Uuid,

    /// The repository or package name.
    #[serde(rename = "name")]
          #[validate(custom(function = "check_xss_string"))]
    pub name: String,

    /// The package version, else the lowest tag; absent when there is neither.
    #[serde(rename = "version")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub version: Option<String>,

    #[serde(rename = "digest")]
          #[validate(custom(function = "check_xss_string"))]
    pub digest: String,

    /// That of its own decision, else the finding-wide one.
    #[serde(rename = "triage_status")]
          #[validate(nested)]
    pub triage_status: models::TriageStatus,

    /// Its own decision; absent when the finding-wide status applies.
    #[serde(rename = "decision")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub decision: Option<models::TriageDecision>,

}



impl FindingPlaceReview {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(artifact_id: uuid::Uuid, name: String, digest: String, triage_status: models::TriageStatus, ) -> FindingPlaceReview {
        FindingPlaceReview {
 artifact_id,
 name,
 version: None,
 digest,
 triage_status,
 decision: None,
        }
    }
}

/// Converts the FindingPlaceReview value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for FindingPlaceReview {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping artifact_id in query parameter serialization


            Some("name".to_string()),
            Some(self.name.to_string()),


            self.version.as_ref().map(|version| {
                [
                    "version".to_string(),
                    version.to_string(),
                ].join(",")
            }),


            Some("digest".to_string()),
            Some(self.digest.to_string()),

            // Skipping triage_status in query parameter serialization

            // Skipping decision in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a FindingPlaceReview value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for FindingPlaceReview {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub artifact_id: Vec<uuid::Uuid>,
            pub name: Vec<String>,
            pub version: Vec<String>,
            pub digest: Vec<String>,
            pub triage_status: Vec<models::TriageStatus>,
            pub decision: Vec<models::TriageDecision>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing FindingPlaceReview".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "artifact_id" => intermediate_rep.artifact_id.push(<uuid::Uuid as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "name" => intermediate_rep.name.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "version" => intermediate_rep.version.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "digest" => intermediate_rep.digest.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "triage_status" => intermediate_rep.triage_status.push(<models::TriageStatus as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "decision" => intermediate_rep.decision.push(<models::TriageDecision as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing FindingPlaceReview".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(FindingPlaceReview {
            artifact_id: intermediate_rep.artifact_id.into_iter().next().ok_or_else(|| "artifact_id missing in FindingPlaceReview".to_string())?,
            name: intermediate_rep.name.into_iter().next().ok_or_else(|| "name missing in FindingPlaceReview".to_string())?,
            version: intermediate_rep.version.into_iter().next(),
            digest: intermediate_rep.digest.into_iter().next().ok_or_else(|| "digest missing in FindingPlaceReview".to_string())?,
            triage_status: intermediate_rep.triage_status.into_iter().next().ok_or_else(|| "triage_status missing in FindingPlaceReview".to_string())?,
            decision: intermediate_rep.decision.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<FindingPlaceReview> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<FindingPlaceReview>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<FindingPlaceReview>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for FindingPlaceReview - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<FindingPlaceReview> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <FindingPlaceReview as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into FindingPlaceReview - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct FindingPlaceReviewList {
    #[serde(rename = "items")]
          #[validate(nested)]
    pub items: Vec<models::FindingPlaceReview>,

}



impl FindingPlaceReviewList {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(items: Vec<models::FindingPlaceReview>, ) -> FindingPlaceReviewList {
        FindingPlaceReviewList {
 items,
        }
    }
}

/// Converts the FindingPlaceReviewList value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for FindingPlaceReviewList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping items in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a FindingPlaceReviewList value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for FindingPlaceReviewList {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub items: Vec<Vec<models::FindingPlaceReview>>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing FindingPlaceReviewList".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    "items" => return std::result::Result::Err("Parsing a container in this style is not supported in FindingPlaceReviewList".to_string()),
                    _ => return std::result::Result::Err("Unexpected key while parsing FindingPlaceReviewList".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(FindingPlaceReviewList {
            items: intermediate_rep.items.into_iter().next().ok_or_else(|| "items missing in FindingPlaceReviewList".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<FindingPlaceReviewList> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<FindingPlaceReviewList>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<FindingPlaceReviewList>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for FindingPlaceReviewList - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<FindingPlaceReviewList> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <FindingPlaceReviewList as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into FindingPlaceReviewList - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The review state of a finding group over all its places.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct FindingReview {
    /// The finding-wide status, that of the latest `all_places` decision.
    #[serde(rename = "triage_status")]
          #[validate(nested)]
    pub triage_status: models::TriageStatus,

    #[serde(rename = "places")]
    pub places: i64,

    /// The places whose own decision has another status than `triage_status`.
    #[serde(rename = "mixed")]
    pub mixed: i64,

    /// The places with their own decision, whatever its status.
    #[serde(rename = "own_decisions")]
    pub own_decisions: i64,

    /// Whether no place is Not reviewed yet.
    #[serde(rename = "reviewed")]
    pub reviewed: bool,

}



impl FindingReview {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(triage_status: models::TriageStatus, places: i64, mixed: i64, own_decisions: i64, reviewed: bool, ) -> FindingReview {
        FindingReview {
 triage_status,
 places,
 mixed,
 own_decisions,
 reviewed,
        }
    }
}

/// Converts the FindingReview value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for FindingReview {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping triage_status in query parameter serialization


            Some("places".to_string()),
            Some(self.places.to_string()),


            Some("mixed".to_string()),
            Some(self.mixed.to_string()),


            Some("own_decisions".to_string()),
            Some(self.own_decisions.to_string()),


            Some("reviewed".to_string()),
            Some(self.reviewed.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a FindingReview value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for FindingReview {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub triage_status: Vec<models::TriageStatus>,
            pub places: Vec<i64>,
            pub mixed: Vec<i64>,
            pub own_decisions: Vec<i64>,
            pub reviewed: Vec<bool>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing FindingReview".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "triage_status" => intermediate_rep.triage_status.push(<models::TriageStatus as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "places" => intermediate_rep.places.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "mixed" => intermediate_rep.mixed.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "own_decisions" => intermediate_rep.own_decisions.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "reviewed" => intermediate_rep.reviewed.push(<bool as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing FindingReview".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(FindingReview {
            triage_status: intermediate_rep.triage_status.into_iter().next().ok_or_else(|| "triage_status missing in FindingReview".to_string())?,
            places: intermediate_rep.places.into_iter().next().ok_or_else(|| "places missing in FindingReview".to_string())?,
            mixed: intermediate_rep.mixed.into_iter().next().ok_or_else(|| "mixed missing in FindingReview".to_string())?,
            own_decisions: intermediate_rep.own_decisions.into_iter().next().ok_or_else(|| "own_decisions missing in FindingReview".to_string())?,
            reviewed: intermediate_rep.reviewed.into_iter().next().ok_or_else(|| "reviewed missing in FindingReview".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<FindingReview> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<FindingReview>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<FindingReview>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for FindingReview - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<FindingReview> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <FindingReview as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into FindingReview - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// What made a finding; `grype_db` a Grype scan, `osv` the OSV range evaluation.
/// Enumeration of values.
/// Since this enum's variants do not hold data, we can easily define them as `#[repr(C)]`
/// which helps with FFI.
#[allow(non_camel_case_types, clippy::large_enum_variant)]
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "conversion", derive(frunk_enum_derive::LabelledGenericEnum))]
pub enum FindingSource {
    #[serde(rename = "grype_db")]
    GrypeDb,
    #[serde(rename = "osv")]
    Osv,
}

impl validator::Validate for FindingSource
{
    fn validate(&self) -> std::result::Result<(), validator::ValidationErrors> {
        std::result::Result::Ok(())
    }
}

impl std::fmt::Display for FindingSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            FindingSource::GrypeDb => write!(f, "grype_db"),
            FindingSource::Osv => write!(f, "osv"),
        }
    }
}

impl std::str::FromStr for FindingSource {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "grype_db" => std::result::Result::Ok(FindingSource::GrypeDb),
            "osv" => std::result::Result::Ok(FindingSource::Osv),
            _ => std::result::Result::Err(format!(r#"Value not valid: {s}"#)),
        }
    }
}


/// The age of one source. `vulnerability_db`: the current DB's build time, stale after its threshold, when there is none, or when its last update failed. `sbom_index`: the oldest connection's last enumeration, stale after 4 re-enumeration intervals. `kev`, `epss`, `cve_list`, `osv` and `end_of_life`: the last successful check of the source (else its newest snapshot's retrieval), stale after its threshold, when there is no snapshot, or when its last fetch or validation failed; `end_of_life` is listed only by Software detail. `bundle` (air-gapped only, listed last): the newest imported offline bundle's creation time, stale after the bundle threshold, when none was imported, or when the last import failed. Thresholds are chart values: each daily feed 48 h by default (`control-plane.freshness.staleAfter`); air-gapped, every feed uses the bundle threshold, 7 days by default (`control-plane.freshness.bundleStaleAfter`).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct FreshnessFeed {
    /// Note: inline enums are not fully supported by openapi-generator
    #[serde(rename = "feed")]
          #[validate(custom(function = "check_xss_string"))]
    pub feed: String,

    /// Absent when the source has no data yet.
    #[serde(rename = "as_of")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub as_of: Option<jiff::Timestamp>,

    #[serde(rename = "stale")]
    pub stale: bool,

    /// Why the last update of the source failed; absent when it succeeded or has not run. The current data stays in use.
    #[serde(rename = "reason")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub reason: Option<String>,

    /// A stale source's plain-words caveat, the same string as its entry in `provenance.caveats`. Absent when fresh, for a never-loaded feed (a `feed_missing` gap names it) and, air-gapped, for each feed while the bundle is stale (its caveat speaks for them). Never on `sbom_index`.
    #[serde(rename = "caveat")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub caveat: Option<String>,

}



impl FreshnessFeed {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(feed: String, stale: bool, ) -> FreshnessFeed {
        FreshnessFeed {
 feed,
 as_of: None,
 stale,
 reason: None,
 caveat: None,
        }
    }
}

/// Converts the FreshnessFeed value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for FreshnessFeed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("feed".to_string()),
            Some(self.feed.to_string()),

            // Skipping as_of in query parameter serialization


            Some("stale".to_string()),
            Some(self.stale.to_string()),


            self.reason.as_ref().map(|reason| {
                [
                    "reason".to_string(),
                    reason.to_string(),
                ].join(",")
            }),


            self.caveat.as_ref().map(|caveat| {
                [
                    "caveat".to_string(),
                    caveat.to_string(),
                ].join(",")
            }),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a FreshnessFeed value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for FreshnessFeed {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub feed: Vec<String>,
            pub as_of: Vec<jiff::Timestamp>,
            pub stale: Vec<bool>,
            pub reason: Vec<String>,
            pub caveat: Vec<String>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing FreshnessFeed".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "feed" => intermediate_rep.feed.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "as_of" => intermediate_rep.as_of.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "stale" => intermediate_rep.stale.push(<bool as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "reason" => intermediate_rep.reason.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "caveat" => intermediate_rep.caveat.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing FreshnessFeed".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(FreshnessFeed {
            feed: intermediate_rep.feed.into_iter().next().ok_or_else(|| "feed missing in FreshnessFeed".to_string())?,
            as_of: intermediate_rep.as_of.into_iter().next(),
            stale: intermediate_rep.stale.into_iter().next().ok_or_else(|| "stale missing in FreshnessFeed".to_string())?,
            reason: intermediate_rep.reason.into_iter().next(),
            caveat: intermediate_rep.caveat.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<FreshnessFeed> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<FreshnessFeed>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<FreshnessFeed>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for FreshnessFeed - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<FreshnessFeed> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <FreshnessFeed as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into FreshnessFeed - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// `not_reporting` only: the cluster that is not reporting.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct GapCluster {
    #[serde(rename = "cluster_id")]
    pub cluster_id: uuid::Uuid,

    #[serde(rename = "name")]
          #[validate(custom(function = "check_xss_string"))]
    pub name: String,

}



impl GapCluster {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(cluster_id: uuid::Uuid, name: String, ) -> GapCluster {
        GapCluster {
 cluster_id,
 name,
        }
    }
}

/// Converts the GapCluster value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for GapCluster {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping cluster_id in query parameter serialization


            Some("name".to_string()),
            Some(self.name.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a GapCluster value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for GapCluster {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub cluster_id: Vec<uuid::Uuid>,
            pub name: Vec<String>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing GapCluster".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "cluster_id" => intermediate_rep.cluster_id.push(<uuid::Uuid as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "name" => intermediate_rep.name.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing GapCluster".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(GapCluster {
            cluster_id: intermediate_rep.cluster_id.into_iter().next().ok_or_else(|| "cluster_id missing in GapCluster".to_string())?,
            name: intermediate_rep.name.into_iter().next().ok_or_else(|| "name missing in GapCluster".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<GapCluster> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<GapCluster>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<GapCluster>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for GapCluster - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<GapCluster> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <GapCluster as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into GapCluster - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// Why software is not checked: `waiting` its turn, `failed` (SBOM or scan), `unsupported` (a type Syft cannot catalogue), `no_database` (no vulnerability DB), `unreachable` (a failing connection). `feed_missing`: a feed that was never loaded (`feed` names it; `count` is 0); no `vulnerability_db` one while `no_database` is present, and air-gapped before the first bundle import only `bundle`. After any cluster agent has reported: `not_reporting` (an enrolled cluster that is `stale` or `disconnected`) and `unmatched` (running image digests that match no image in scope).
/// Enumeration of values.
/// Since this enum's variants do not hold data, we can easily define them as `#[repr(C)]`
/// which helps with FFI.
#[allow(non_camel_case_types, clippy::large_enum_variant)]
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "conversion", derive(frunk_enum_derive::LabelledGenericEnum))]
pub enum GapKind {
    #[serde(rename = "waiting")]
    Waiting,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "unsupported")]
    Unsupported,
    #[serde(rename = "no_database")]
    NoDatabase,
    #[serde(rename = "feed_missing")]
    FeedMissing,
    #[serde(rename = "unreachable")]
    Unreachable,
    #[serde(rename = "not_reporting")]
    NotReporting,
    #[serde(rename = "unmatched")]
    Unmatched,
}

impl validator::Validate for GapKind
{
    fn validate(&self) -> std::result::Result<(), validator::ValidationErrors> {
        std::result::Result::Ok(())
    }
}

impl std::fmt::Display for GapKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            GapKind::Waiting => write!(f, "waiting"),
            GapKind::Failed => write!(f, "failed"),
            GapKind::Unsupported => write!(f, "unsupported"),
            GapKind::NoDatabase => write!(f, "no_database"),
            GapKind::FeedMissing => write!(f, "feed_missing"),
            GapKind::Unreachable => write!(f, "unreachable"),
            GapKind::NotReporting => write!(f, "not_reporting"),
            GapKind::Unmatched => write!(f, "unmatched"),
        }
    }
}

impl std::str::FromStr for GapKind {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "waiting" => std::result::Result::Ok(GapKind::Waiting),
            "failed" => std::result::Result::Ok(GapKind::Failed),
            "unsupported" => std::result::Result::Ok(GapKind::Unsupported),
            "no_database" => std::result::Result::Ok(GapKind::NoDatabase),
            "feed_missing" => std::result::Result::Ok(GapKind::FeedMissing),
            "unreachable" => std::result::Result::Ok(GapKind::Unreachable),
            "not_reporting" => std::result::Result::Ok(GapKind::NotReporting),
            "unmatched" => std::result::Result::Ok(GapKind::Unmatched),
            _ => std::result::Result::Err(format!(r#"Value not valid: {s}"#)),
        }
    }
}


/// The connection with most of the gap's artifacts (`unreachable`: the failing connection).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct GapSource {
    #[serde(rename = "connection_id")]
    pub connection_id: uuid::Uuid,

    #[serde(rename = "url")]
          #[validate(custom(function = "check_xss_string"))]
    pub url: String,

    /// The gap's artifacts under this connection.
    #[serde(rename = "count")]
    pub count: i64,

}



impl GapSource {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(connection_id: uuid::Uuid, url: String, count: i64, ) -> GapSource {
        GapSource {
 connection_id,
 url,
 count,
        }
    }
}

/// Converts the GapSource value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for GapSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping connection_id in query parameter serialization


            Some("url".to_string()),
            Some(self.url.to_string()),


            Some("count".to_string()),
            Some(self.count.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a GapSource value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for GapSource {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub connection_id: Vec<uuid::Uuid>,
            pub url: Vec<String>,
            pub count: Vec<i64>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing GapSource".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "connection_id" => intermediate_rep.connection_id.push(<uuid::Uuid as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "url" => intermediate_rep.url.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "count" => intermediate_rep.count.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing GapSource".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(GapSource {
            connection_id: intermediate_rep.connection_id.into_iter().next().ok_or_else(|| "connection_id missing in GapSource".to_string())?,
            url: intermediate_rep.url.into_iter().next().ok_or_else(|| "url missing in GapSource".to_string())?,
            count: intermediate_rep.count.into_iter().next().ok_or_else(|| "count missing in GapSource".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<GapSource> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<GapSource>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<GapSource>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for GapSource - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<GapSource> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <GapSource as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into GapSource - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct Health {
    /// Note: inline enums are not fully supported by openapi-generator
    #[serde(rename = "status")]
          #[validate(custom(function = "check_xss_string"))]
    pub status: String,

}



impl Health {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(status: String, ) -> Health {
        Health {
 status,
        }
    }
}

/// Converts the Health value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for Health {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("status".to_string()),
            Some(self.status.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a Health value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for Health {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub status: Vec<String>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing Health".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "status" => intermediate_rep.status.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing Health".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(Health {
            status: intermediate_rep.status.into_iter().next().ok_or_else(|| "status missing in Health".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<Health> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<Health>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<Health>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for Health - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<Health> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <Health as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into Health - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct HealthWarning {
    /// `headroom` (the database uses its warning share of the capacity), `partitions` (less than one month of partitions remains) or `checkpoint` (the last ledger checkpoint attempt failed; the previous checkpoint stays in force).
    #[serde(rename = "code")]
          #[validate(custom(function = "check_xss_string"))]
    pub code: String,

    #[serde(rename = "message")]
          #[validate(custom(function = "check_xss_string"))]
    pub message: String,

}



impl HealthWarning {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(code: String, message: String, ) -> HealthWarning {
        HealthWarning {
 code,
 message,
        }
    }
}

/// Converts the HealthWarning value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for HealthWarning {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("code".to_string()),
            Some(self.code.to_string()),


            Some("message".to_string()),
            Some(self.message.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a HealthWarning value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for HealthWarning {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub code: Vec<String>,
            pub message: Vec<String>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing HealthWarning".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "code" => intermediate_rep.code.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "message" => intermediate_rep.message.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing HealthWarning".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(HealthWarning {
            code: intermediate_rep.code.into_iter().next().ok_or_else(|| "code missing in HealthWarning".to_string())?,
            message: intermediate_rep.message.into_iter().next().ok_or_else(|| "message missing in HealthWarning".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<HealthWarning> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<HealthWarning>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<HealthWarning>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for HealthWarning - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<HealthWarning> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <HealthWarning as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into HealthWarning - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct Instance {
    /// True when the deployment allows no outbound connections (Helm value `airGapped`).
    #[serde(rename = "air_gapped")]
    pub air_gapped: bool,

    /// True when OIDC sign-in is configured (Helm value `global.auth.oidc.issuer`).
    #[serde(rename = "oidc_sign_in")]
    pub oidc_sign_in: bool,

    /// The `host:port` of the agent port that the agent install one-liner dials (Helm value `control-plane.agentPort.address`, else `<host>:443` of the agent Ingress, else the in-cluster Service address).
    #[serde(rename = "agent_address")]
          #[validate(custom(function = "check_xss_string"))]
    pub agent_address: String,

}



impl Instance {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(air_gapped: bool, oidc_sign_in: bool, agent_address: String, ) -> Instance {
        Instance {
 air_gapped,
 oidc_sign_in,
 agent_address,
        }
    }
}

/// Converts the Instance value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for Instance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("air_gapped".to_string()),
            Some(self.air_gapped.to_string()),


            Some("oidc_sign_in".to_string()),
            Some(self.oidc_sign_in.to_string()),


            Some("agent_address".to_string()),
            Some(self.agent_address.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a Instance value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for Instance {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub air_gapped: Vec<bool>,
            pub oidc_sign_in: Vec<bool>,
            pub agent_address: Vec<String>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing Instance".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "air_gapped" => intermediate_rep.air_gapped.push(<bool as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "oidc_sign_in" => intermediate_rep.oidc_sign_in.push(<bool as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "agent_address" => intermediate_rep.agent_address.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing Instance".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(Instance {
            air_gapped: intermediate_rep.air_gapped.into_iter().next().ok_or_else(|| "air_gapped missing in Instance".to_string())?,
            oidc_sign_in: intermediate_rep.oidc_sign_in.into_iter().next().ok_or_else(|| "oidc_sign_in missing in Instance".to_string())?,
            agent_address: intermediate_rep.agent_address.into_iter().next().ok_or_else(|| "agent_address missing in Instance".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<Instance> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<Instance>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<Instance>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for Instance - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<Instance> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <Instance as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into Instance - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The technical details of a finding group, each datum with its source and retrieval time. `kev` and `epss` join the current snapshots on any alias of any place (the earliest KEV `dateAdded`, the highest EPSS value); `cvss` is the representative place's, absent when it was scanned before CVSS was recorded. `cna` and `osv` are the CVE List and OSV records that join on any alias; each source keeps its own values, and none replaces another. EPSS is a raw value, never a rating.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct IssueDetails {
    /// The key ID and every related ID of every place, sorted.
    #[serde(rename = "aliases")]
          #[validate(custom(function = "check_xss_vec_string"))]
    pub aliases: Vec<String>,

    #[serde(rename = "kev")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub kev: Option<models::KevDetail>,

    #[serde(rename = "epss")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub epss: Option<models::EpssDetail>,

    #[serde(rename = "cvss")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub cvss: Option<Vec<models::CvssDetail>>,

    #[serde(rename = "cna")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub cna: Option<models::CnaDetail>,

    #[serde(rename = "osv")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub osv: Option<models::OsvDetail>,

}



impl IssueDetails {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(aliases: Vec<String>, ) -> IssueDetails {
        IssueDetails {
 aliases,
 kev: None,
 epss: None,
 cvss: None,
 cna: None,
 osv: None,
        }
    }
}

/// Converts the IssueDetails value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for IssueDetails {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("aliases".to_string()),
            Some(self.aliases.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")),

            // Skipping kev in query parameter serialization

            // Skipping epss in query parameter serialization

            // Skipping cvss in query parameter serialization

            // Skipping cna in query parameter serialization

            // Skipping osv in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a IssueDetails value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for IssueDetails {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub aliases: Vec<Vec<String>>,
            pub kev: Vec<models::KevDetail>,
            pub epss: Vec<models::EpssDetail>,
            pub cvss: Vec<Vec<models::CvssDetail>>,
            pub cna: Vec<models::CnaDetail>,
            pub osv: Vec<models::OsvDetail>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing IssueDetails".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    "aliases" => return std::result::Result::Err("Parsing a container in this style is not supported in IssueDetails".to_string()),
                    #[allow(clippy::redundant_clone)]
                    "kev" => intermediate_rep.kev.push(<models::KevDetail as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "epss" => intermediate_rep.epss.push(<models::EpssDetail as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    "cvss" => return std::result::Result::Err("Parsing a container in this style is not supported in IssueDetails".to_string()),
                    #[allow(clippy::redundant_clone)]
                    "cna" => intermediate_rep.cna.push(<models::CnaDetail as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "osv" => intermediate_rep.osv.push(<models::OsvDetail as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing IssueDetails".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(IssueDetails {
            aliases: intermediate_rep.aliases.into_iter().next().ok_or_else(|| "aliases missing in IssueDetails".to_string())?,
            kev: intermediate_rep.kev.into_iter().next(),
            epss: intermediate_rep.epss.into_iter().next(),
            cvss: intermediate_rep.cvss.into_iter().next(),
            cna: intermediate_rep.cna.into_iter().next(),
            osv: intermediate_rep.osv.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<IssueDetails> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<IssueDetails>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<IssueDetails>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for IssueDetails - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<IssueDetails> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <IssueDetails as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into IssueDetails - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The first sentence of a description, unchanged: up to and including the first `.`, `!` or `?` that whitespace or the end follows, else the whole description. The source is the first that has one (Q2 precedence): the CNA description of the CVE List record (`cve_list`), the Grype DB record (`grype_db`), then the OSV record's `summary`, else its `details` (`osv`).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct IssueSentence {
    #[serde(rename = "text")]
          #[validate(custom(function = "check_xss_string"))]
    pub text: String,

    /// Note: inline enums are not fully supported by openapi-generator
    #[serde(rename = "source")]
          #[validate(custom(function = "check_xss_string"))]
    pub source: String,

    /// When the source was retrieved: the Grype DB's `activated_at`, or the `retrieved_at` of the enrichment snapshot that wrote the record.
    #[serde(rename = "retrieved_at")]
    pub retrieved_at: jiff::Timestamp,

}



impl IssueSentence {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(text: String, source: String, retrieved_at: jiff::Timestamp, ) -> IssueSentence {
        IssueSentence {
 text,
 source,
 retrieved_at,
        }
    }
}

/// Converts the IssueSentence value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for IssueSentence {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("text".to_string()),
            Some(self.text.to_string()),


            Some("source".to_string()),
            Some(self.source.to_string()),

            // Skipping retrieved_at in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a IssueSentence value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for IssueSentence {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub text: Vec<String>,
            pub source: Vec<String>,
            pub retrieved_at: Vec<jiff::Timestamp>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing IssueSentence".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "text" => intermediate_rep.text.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "source" => intermediate_rep.source.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "retrieved_at" => intermediate_rep.retrieved_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing IssueSentence".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(IssueSentence {
            text: intermediate_rep.text.into_iter().next().ok_or_else(|| "text missing in IssueSentence".to_string())?,
            source: intermediate_rep.source.into_iter().next().ok_or_else(|| "source missing in IssueSentence".to_string())?,
            retrieved_at: intermediate_rep.retrieved_at.into_iter().next().ok_or_else(|| "retrieved_at missing in IssueSentence".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<IssueSentence> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<IssueSentence>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<IssueSentence>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for IssueSentence - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<IssueSentence> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <IssueSentence as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into IssueSentence - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The KEV entry of the finding group in the current KEV snapshot.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct KevDetail {
    /// The entry's `dateAdded` (YYYY-MM-DD).
    #[serde(rename = "added")]
          #[validate(custom(function = "check_xss_string"))]
    pub added: String,

    /// The catalogue's `catalogVersion`.
    #[serde(rename = "version")]
          #[validate(custom(function = "check_xss_string"))]
    pub version: String,

    #[serde(rename = "retrieved_at")]
    pub retrieved_at: jiff::Timestamp,

}



impl KevDetail {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(added: String, version: String, retrieved_at: jiff::Timestamp, ) -> KevDetail {
        KevDetail {
 added,
 version,
 retrieved_at,
        }
    }
}

/// Converts the KevDetail value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for KevDetail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("added".to_string()),
            Some(self.added.to_string()),


            Some("version".to_string()),
            Some(self.version.to_string()),

            // Skipping retrieved_at in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a KevDetail value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for KevDetail {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub added: Vec<String>,
            pub version: Vec<String>,
            pub retrieved_at: Vec<jiff::Timestamp>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing KevDetail".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "added" => intermediate_rep.added.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "version" => intermediate_rep.version.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "retrieved_at" => intermediate_rep.retrieved_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing KevDetail".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(KevDetail {
            added: intermediate_rep.added.into_iter().next().ok_or_else(|| "added missing in KevDetail".to_string())?,
            version: intermediate_rep.version.into_iter().next().ok_or_else(|| "version missing in KevDetail".to_string())?,
            retrieved_at: intermediate_rep.retrieved_at.into_iter().next().ok_or_else(|| "retrieved_at missing in KevDetail".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<KevDetail> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<KevDetail>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<KevDetail>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for KevDetail - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<KevDetail> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <KevDetail as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into KevDetail - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The latest `ledger.checkpoint_signed` entry that verified; absent when none did.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct LatestCheckpoint {
    /// The checkpoint entry.
    #[serde(rename = "id")]
          #[validate(custom(function = "check_xss_string"))]
    pub id: String,

    #[serde(rename = "seq")]
    pub seq: i64,

    /// The entry that the checkpoint seals, the newest it covers.
    #[serde(rename = "head_seq")]
    pub head_seq: i64,

    #[serde(rename = "made_at")]
    pub made_at: jiff::Timestamp,

    /// The statement in the object store; its signature is this key with `.sigstore.json` after it.
    #[serde(rename = "object_key")]
          #[validate(custom(function = "check_xss_string"))]
    pub object_key: String,

}



impl LatestCheckpoint {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(id: String, seq: i64, head_seq: i64, made_at: jiff::Timestamp, object_key: String, ) -> LatestCheckpoint {
        LatestCheckpoint {
 id,
 seq,
 head_seq,
 made_at,
 object_key,
        }
    }
}

/// Converts the LatestCheckpoint value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for LatestCheckpoint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("id".to_string()),
            Some(self.id.to_string()),


            Some("seq".to_string()),
            Some(self.seq.to_string()),


            Some("head_seq".to_string()),
            Some(self.head_seq.to_string()),

            // Skipping made_at in query parameter serialization


            Some("object_key".to_string()),
            Some(self.object_key.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a LatestCheckpoint value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for LatestCheckpoint {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub id: Vec<String>,
            pub seq: Vec<i64>,
            pub head_seq: Vec<i64>,
            pub made_at: Vec<jiff::Timestamp>,
            pub object_key: Vec<String>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing LatestCheckpoint".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "id" => intermediate_rep.id.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "seq" => intermediate_rep.seq.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "head_seq" => intermediate_rep.head_seq.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "made_at" => intermediate_rep.made_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "object_key" => intermediate_rep.object_key.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing LatestCheckpoint".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(LatestCheckpoint {
            id: intermediate_rep.id.into_iter().next().ok_or_else(|| "id missing in LatestCheckpoint".to_string())?,
            seq: intermediate_rep.seq.into_iter().next().ok_or_else(|| "seq missing in LatestCheckpoint".to_string())?,
            head_seq: intermediate_rep.head_seq.into_iter().next().ok_or_else(|| "head_seq missing in LatestCheckpoint".to_string())?,
            made_at: intermediate_rep.made_at.into_iter().next().ok_or_else(|| "made_at missing in LatestCheckpoint".to_string())?,
            object_key: intermediate_rep.object_key.into_iter().next().ok_or_else(|| "object_key missing in LatestCheckpoint".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<LatestCheckpoint> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<LatestCheckpoint>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<LatestCheckpoint>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for LatestCheckpoint - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<LatestCheckpoint> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <LatestCheckpoint as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into LatestCheckpoint - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The finding group counts beside the filters, each over the filters it names.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct MatchingCounts {
    /// Over every filter except `group`.
    #[serde(rename = "groups")]
          #[validate(nested)]
    pub groups: models::SeverityGroupCounts,

    /// Over `q` and `artifact_id`.
    #[serde(rename = "kinds")]
          #[validate(nested)]
    pub kinds: models::FindingKindCounts,

    /// Over `kind`, `q` and `artifact_id`.
    #[serde(rename = "statuses")]
          #[validate(nested)]
    pub statuses: models::TriageStatusCounts,

    /// The finding groups with a decision at any place, or with `artifact_id` at that artifact; over `kind`, `q` and `artifact_id`.
    #[serde(rename = "decided")]
    pub decided: i64,

}



impl MatchingCounts {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(groups: models::SeverityGroupCounts, kinds: models::FindingKindCounts, statuses: models::TriageStatusCounts, decided: i64, ) -> MatchingCounts {
        MatchingCounts {
 groups,
 kinds,
 statuses,
 decided,
        }
    }
}

/// Converts the MatchingCounts value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for MatchingCounts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping groups in query parameter serialization

            // Skipping kinds in query parameter serialization

            // Skipping statuses in query parameter serialization


            Some("decided".to_string()),
            Some(self.decided.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a MatchingCounts value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for MatchingCounts {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub groups: Vec<models::SeverityGroupCounts>,
            pub kinds: Vec<models::FindingKindCounts>,
            pub statuses: Vec<models::TriageStatusCounts>,
            pub decided: Vec<i64>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing MatchingCounts".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "groups" => intermediate_rep.groups.push(<models::SeverityGroupCounts as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "kinds" => intermediate_rep.kinds.push(<models::FindingKindCounts as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "statuses" => intermediate_rep.statuses.push(<models::TriageStatusCounts as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "decided" => intermediate_rep.decided.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing MatchingCounts".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(MatchingCounts {
            groups: intermediate_rep.groups.into_iter().next().ok_or_else(|| "groups missing in MatchingCounts".to_string())?,
            kinds: intermediate_rep.kinds.into_iter().next().ok_or_else(|| "kinds missing in MatchingCounts".to_string())?,
            statuses: intermediate_rep.statuses.into_iter().next().ok_or_else(|| "statuses missing in MatchingCounts".to_string())?,
            decided: intermediate_rep.decided.into_iter().next().ok_or_else(|| "decided missing in MatchingCounts".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<MatchingCounts> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<MatchingCounts>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<MatchingCounts>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for MatchingCounts - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<MatchingCounts> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <MatchingCounts as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into MatchingCounts - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct OidcConfig {
    #[serde(rename = "issuer")]
          #[validate(custom(function = "check_xss_string"))]
    pub issuer: String,

    #[serde(rename = "client_id")]
          #[validate(custom(function = "check_xss_string"))]
    pub client_id: String,

    /// `redacted` for a confidential client; absent for a public client (PKCE only).
    #[serde(rename = "client_secret")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub client_secret: Option<String>,

    #[serde(rename = "redirect_url")]
          #[validate(custom(function = "check_xss_string"))]
    pub redirect_url: String,

    #[serde(rename = "scopes")]
          #[validate(custom(function = "check_xss_vec_string"))]
    pub scopes: Vec<String>,

    #[serde(rename = "username_claim")]
          #[validate(custom(function = "check_xss_string"))]
    pub username_claim: String,

    #[serde(rename = "role_claim")]
          #[validate(custom(function = "check_xss_string"))]
    pub role_claim: String,

    #[serde(rename = "roles")]
          #[validate(nested)]
    pub roles: models::OidcRoleMapping,

}



impl OidcConfig {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(issuer: String, client_id: String, redirect_url: String, scopes: Vec<String>, username_claim: String, role_claim: String, roles: models::OidcRoleMapping, ) -> OidcConfig {
        OidcConfig {
 issuer,
 client_id,
 client_secret: None,
 redirect_url,
 scopes,
 username_claim,
 role_claim,
 roles,
        }
    }
}

/// Converts the OidcConfig value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for OidcConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("issuer".to_string()),
            Some(self.issuer.to_string()),


            Some("client_id".to_string()),
            Some(self.client_id.to_string()),


            self.client_secret.as_ref().map(|client_secret| {
                [
                    "client_secret".to_string(),
                    client_secret.to_string(),
                ].join(",")
            }),


            Some("redirect_url".to_string()),
            Some(self.redirect_url.to_string()),


            Some("scopes".to_string()),
            Some(self.scopes.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")),


            Some("username_claim".to_string()),
            Some(self.username_claim.to_string()),


            Some("role_claim".to_string()),
            Some(self.role_claim.to_string()),

            // Skipping roles in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a OidcConfig value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for OidcConfig {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub issuer: Vec<String>,
            pub client_id: Vec<String>,
            pub client_secret: Vec<String>,
            pub redirect_url: Vec<String>,
            pub scopes: Vec<Vec<String>>,
            pub username_claim: Vec<String>,
            pub role_claim: Vec<String>,
            pub roles: Vec<models::OidcRoleMapping>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing OidcConfig".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "issuer" => intermediate_rep.issuer.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "client_id" => intermediate_rep.client_id.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "client_secret" => intermediate_rep.client_secret.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "redirect_url" => intermediate_rep.redirect_url.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    "scopes" => return std::result::Result::Err("Parsing a container in this style is not supported in OidcConfig".to_string()),
                    #[allow(clippy::redundant_clone)]
                    "username_claim" => intermediate_rep.username_claim.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "role_claim" => intermediate_rep.role_claim.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "roles" => intermediate_rep.roles.push(<models::OidcRoleMapping as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing OidcConfig".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(OidcConfig {
            issuer: intermediate_rep.issuer.into_iter().next().ok_or_else(|| "issuer missing in OidcConfig".to_string())?,
            client_id: intermediate_rep.client_id.into_iter().next().ok_or_else(|| "client_id missing in OidcConfig".to_string())?,
            client_secret: intermediate_rep.client_secret.into_iter().next(),
            redirect_url: intermediate_rep.redirect_url.into_iter().next().ok_or_else(|| "redirect_url missing in OidcConfig".to_string())?,
            scopes: intermediate_rep.scopes.into_iter().next().ok_or_else(|| "scopes missing in OidcConfig".to_string())?,
            username_claim: intermediate_rep.username_claim.into_iter().next().ok_or_else(|| "username_claim missing in OidcConfig".to_string())?,
            role_claim: intermediate_rep.role_claim.into_iter().next().ok_or_else(|| "role_claim missing in OidcConfig".to_string())?,
            roles: intermediate_rep.roles.into_iter().next().ok_or_else(|| "roles missing in OidcConfig".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<OidcConfig> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<OidcConfig>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<OidcConfig>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for OidcConfig - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<OidcConfig> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <OidcConfig as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into OidcConfig - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The claim values that map to each role; the highest mapped role wins.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct OidcRoleMapping {
    #[serde(rename = "admin")]
          #[validate(custom(function = "check_xss_vec_string"))]
    pub admin: Vec<String>,

    #[serde(rename = "analyst")]
          #[validate(custom(function = "check_xss_vec_string"))]
    pub analyst: Vec<String>,

    #[serde(rename = "auditor")]
          #[validate(custom(function = "check_xss_vec_string"))]
    pub auditor: Vec<String>,

}



impl OidcRoleMapping {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(admin: Vec<String>, analyst: Vec<String>, auditor: Vec<String>, ) -> OidcRoleMapping {
        OidcRoleMapping {
 admin,
 analyst,
 auditor,
        }
    }
}

/// Converts the OidcRoleMapping value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for OidcRoleMapping {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("admin".to_string()),
            Some(self.admin.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")),


            Some("analyst".to_string()),
            Some(self.analyst.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")),


            Some("auditor".to_string()),
            Some(self.auditor.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a OidcRoleMapping value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for OidcRoleMapping {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub admin: Vec<Vec<String>>,
            pub analyst: Vec<Vec<String>>,
            pub auditor: Vec<Vec<String>>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing OidcRoleMapping".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    "admin" => return std::result::Result::Err("Parsing a container in this style is not supported in OidcRoleMapping".to_string()),
                    "analyst" => return std::result::Result::Err("Parsing a container in this style is not supported in OidcRoleMapping".to_string()),
                    "auditor" => return std::result::Result::Err("Parsing a container in this style is not supported in OidcRoleMapping".to_string()),
                    _ => return std::result::Result::Err("Unexpected key while parsing OidcRoleMapping".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(OidcRoleMapping {
            admin: intermediate_rep.admin.into_iter().next().ok_or_else(|| "admin missing in OidcRoleMapping".to_string())?,
            analyst: intermediate_rep.analyst.into_iter().next().ok_or_else(|| "analyst missing in OidcRoleMapping".to_string())?,
            auditor: intermediate_rep.auditor.into_iter().next().ok_or_else(|| "auditor missing in OidcRoleMapping".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<OidcRoleMapping> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<OidcRoleMapping>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<OidcRoleMapping>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for OidcRoleMapping - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<OidcRoleMapping> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <OidcRoleMapping as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into OidcRoleMapping - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// One input of the order, from the snapshot that was read. Without `value` the source has none for the finding group; without `version` too, no data of the source is loaded.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct OrderInput {
    #[serde(rename = "input")]
          #[validate(nested)]
    pub input: models::OrderInputName,

    /// The severity, the KEV `dateAdded` (YYYY-MM-DD) or the raw EPSS value as an exact decimal.
    #[serde(rename = "value")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub value: Option<String>,

    #[serde(rename = "source")]
          #[validate(nested)]
    pub source: models::OrderInputSource,

    /// The ID in the source that the value is for.
    #[serde(rename = "record")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub record: Option<String>,

    /// The version of the Grype DB or of the source's snapshot.
    #[serde(rename = "version")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub version: Option<String>,

    /// When that version was retrieved.
    #[serde(rename = "retrieved_at")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub retrieved_at: Option<jiff::Timestamp>,

    /// The input in words.
    #[serde(rename = "words")]
          #[validate(custom(function = "check_xss_string"))]
    pub words: String,

}



impl OrderInput {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(input: models::OrderInputName, source: models::OrderInputSource, words: String, ) -> OrderInput {
        OrderInput {
 input,
 value: None,
 source,
 record: None,
 version: None,
 retrieved_at: None,
 words,
        }
    }
}

/// Converts the OrderInput value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for OrderInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping input in query parameter serialization


            self.value.as_ref().map(|value| {
                [
                    "value".to_string(),
                    value.to_string(),
                ].join(",")
            }),

            // Skipping source in query parameter serialization


            self.record.as_ref().map(|record| {
                [
                    "record".to_string(),
                    record.to_string(),
                ].join(",")
            }),


            self.version.as_ref().map(|version| {
                [
                    "version".to_string(),
                    version.to_string(),
                ].join(",")
            }),

            // Skipping retrieved_at in query parameter serialization


            Some("words".to_string()),
            Some(self.words.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a OrderInput value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for OrderInput {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub input: Vec<models::OrderInputName>,
            pub value: Vec<String>,
            pub source: Vec<models::OrderInputSource>,
            pub record: Vec<String>,
            pub version: Vec<String>,
            pub retrieved_at: Vec<jiff::Timestamp>,
            pub words: Vec<String>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing OrderInput".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "input" => intermediate_rep.input.push(<models::OrderInputName as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "value" => intermediate_rep.value.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "source" => intermediate_rep.source.push(<models::OrderInputSource as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "record" => intermediate_rep.record.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "version" => intermediate_rep.version.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "retrieved_at" => intermediate_rep.retrieved_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "words" => intermediate_rep.words.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing OrderInput".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(OrderInput {
            input: intermediate_rep.input.into_iter().next().ok_or_else(|| "input missing in OrderInput".to_string())?,
            value: intermediate_rep.value.into_iter().next(),
            source: intermediate_rep.source.into_iter().next().ok_or_else(|| "source missing in OrderInput".to_string())?,
            record: intermediate_rep.record.into_iter().next(),
            version: intermediate_rep.version.into_iter().next(),
            retrieved_at: intermediate_rep.retrieved_at.into_iter().next(),
            words: intermediate_rep.words.into_iter().next().ok_or_else(|| "words missing in OrderInput".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<OrderInput> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<OrderInput>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<OrderInput>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for OrderInput - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<OrderInput> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <OrderInput as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into OrderInput - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// What the order reads.
/// Enumeration of values.
/// Since this enum's variants do not hold data, we can easily define them as `#[repr(C)]`
/// which helps with FFI.
#[allow(non_camel_case_types, clippy::large_enum_variant)]
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "conversion", derive(frunk_enum_derive::LabelledGenericEnum))]
pub enum OrderInputName {
    #[serde(rename = "severity")]
    Severity,
    #[serde(rename = "exploited")]
    Exploited,
    #[serde(rename = "epss")]
    Epss,
}

impl validator::Validate for OrderInputName
{
    fn validate(&self) -> std::result::Result<(), validator::ValidationErrors> {
        std::result::Result::Ok(())
    }
}

impl std::fmt::Display for OrderInputName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            OrderInputName::Severity => write!(f, "severity"),
            OrderInputName::Exploited => write!(f, "exploited"),
            OrderInputName::Epss => write!(f, "epss"),
        }
    }
}

impl std::str::FromStr for OrderInputName {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "severity" => std::result::Result::Ok(OrderInputName::Severity),
            "exploited" => std::result::Result::Ok(OrderInputName::Exploited),
            "epss" => std::result::Result::Ok(OrderInputName::Epss),
            _ => std::result::Result::Err(format!(r#"Value not valid: {s}"#)),
        }
    }
}


/// Where an input comes from; a severity is from the Grype DB, or from the OSV record of a finding group that OSV found.
/// Enumeration of values.
/// Since this enum's variants do not hold data, we can easily define them as `#[repr(C)]`
/// which helps with FFI.
#[allow(non_camel_case_types, clippy::large_enum_variant)]
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "conversion", derive(frunk_enum_derive::LabelledGenericEnum))]
pub enum OrderInputSource {
    #[serde(rename = "grype_db")]
    GrypeDb,
    #[serde(rename = "osv")]
    Osv,
    #[serde(rename = "kev")]
    Kev,
    #[serde(rename = "epss")]
    Epss,
}

impl validator::Validate for OrderInputSource
{
    fn validate(&self) -> std::result::Result<(), validator::ValidationErrors> {
        std::result::Result::Ok(())
    }
}

impl std::fmt::Display for OrderInputSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            OrderInputSource::GrypeDb => write!(f, "grype_db"),
            OrderInputSource::Osv => write!(f, "osv"),
            OrderInputSource::Kev => write!(f, "kev"),
            OrderInputSource::Epss => write!(f, "epss"),
        }
    }
}

impl std::str::FromStr for OrderInputSource {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "grype_db" => std::result::Result::Ok(OrderInputSource::GrypeDb),
            "osv" => std::result::Result::Ok(OrderInputSource::Osv),
            "kev" => std::result::Result::Ok(OrderInputSource::Kev),
            "epss" => std::result::Result::Ok(OrderInputSource::Epss),
            _ => std::result::Result::Err(format!(r#"Value not valid: {s}"#)),
        }
    }
}


/// The OSV record that joins the finding group on its ID, `aliases` or `upstream`: one whose ID is an alias of the finding group first, an NVD-derived `CVE-` record last.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct OsvDetail {
    #[serde(rename = "id")]
          #[validate(custom(function = "check_xss_string"))]
    pub id: String,

    /// Each `severity[]` entry as OSV gives it, then the word of its `database_specific.severity`; empty when it has neither.
    #[serde(rename = "severity")]
          #[validate(nested)]
    pub severity: Vec<models::OsvSeverity>,

    /// The newest `modified` of the OSV snapshot that wrote the record.
    #[serde(rename = "version")]
          #[validate(custom(function = "check_xss_string"))]
    pub version: String,

    #[serde(rename = "retrieved_at")]
    pub retrieved_at: jiff::Timestamp,

}



impl OsvDetail {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(id: String, severity: Vec<models::OsvSeverity>, version: String, retrieved_at: jiff::Timestamp, ) -> OsvDetail {
        OsvDetail {
 id,
 severity,
 version,
 retrieved_at,
        }
    }
}

/// Converts the OsvDetail value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for OsvDetail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("id".to_string()),
            Some(self.id.to_string()),

            // Skipping severity in query parameter serialization


            Some("version".to_string()),
            Some(self.version.to_string()),

            // Skipping retrieved_at in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a OsvDetail value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for OsvDetail {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub id: Vec<String>,
            pub severity: Vec<Vec<models::OsvSeverity>>,
            pub version: Vec<String>,
            pub retrieved_at: Vec<jiff::Timestamp>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing OsvDetail".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "id" => intermediate_rep.id.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    "severity" => return std::result::Result::Err("Parsing a container in this style is not supported in OsvDetail".to_string()),
                    #[allow(clippy::redundant_clone)]
                    "version" => intermediate_rep.version.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "retrieved_at" => intermediate_rep.retrieved_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing OsvDetail".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(OsvDetail {
            id: intermediate_rep.id.into_iter().next().ok_or_else(|| "id missing in OsvDetail".to_string())?,
            severity: intermediate_rep.severity.into_iter().next().ok_or_else(|| "severity missing in OsvDetail".to_string())?,
            version: intermediate_rep.version.into_iter().next().ok_or_else(|| "version missing in OsvDetail".to_string())?,
            retrieved_at: intermediate_rep.retrieved_at.into_iter().next().ok_or_else(|| "retrieved_at missing in OsvDetail".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<OsvDetail> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<OsvDetail>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<OsvDetail>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for OsvDetail - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<OsvDetail> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <OsvDetail as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into OsvDetail - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The instance's own OSV mode (`ARMOURY_OSV_MODE`, never an imported bundle's). `ids` asks OSV only about the vulnerabilities that Grype found, so OSV adds no findings of its own; `fleet` and `full` also make findings for OSV records that Grype misses in npm, PyPI, Go, crates.io, Maven, NuGet, RubyGems and Packagist packages.
/// Enumeration of values.
/// Since this enum's variants do not hold data, we can easily define them as `#[repr(C)]`
/// which helps with FFI.
#[allow(non_camel_case_types, clippy::large_enum_variant)]
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "conversion", derive(frunk_enum_derive::LabelledGenericEnum))]
pub enum OsvMode {
    #[serde(rename = "ids")]
    Ids,
    #[serde(rename = "fleet")]
    Fleet,
    #[serde(rename = "full")]
    Full,
}

impl validator::Validate for OsvMode
{
    fn validate(&self) -> std::result::Result<(), validator::ValidationErrors> {
        std::result::Result::Ok(())
    }
}

impl std::fmt::Display for OsvMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            OsvMode::Ids => write!(f, "ids"),
            OsvMode::Fleet => write!(f, "fleet"),
            OsvMode::Full => write!(f, "full"),
        }
    }
}

impl std::str::FromStr for OsvMode {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "ids" => std::result::Result::Ok(OsvMode::Ids),
            "fleet" => std::result::Result::Ok(OsvMode::Fleet),
            "full" => std::result::Result::Ok(OsvMode::Full),
            _ => std::result::Result::Err(format!(r#"Value not valid: {s}"#)),
        }
    }
}


/// One `severity[]` entry of an OSV record, or its `database_specific` severity word.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct OsvSeverity {
    /// The score's type (`CVSS_V3`, `CVSS_V4`, `Ubuntu`, ...); `database_specific` for the severity word of the record's `database_specific`.
    #[serde(rename = "type")]
          #[validate(custom(function = "check_xss_string"))]
    pub r_type: String,

    /// The vector or value as OSV gives it.
    #[serde(rename = "score")]
          #[validate(custom(function = "check_xss_string"))]
    pub score: String,

}



impl OsvSeverity {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(r_type: String, score: String, ) -> OsvSeverity {
        OsvSeverity {
 r_type,
 score,
        }
    }
}

/// Converts the OsvSeverity value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for OsvSeverity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("type".to_string()),
            Some(self.r_type.to_string()),


            Some("score".to_string()),
            Some(self.score.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a OsvSeverity value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for OsvSeverity {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub r_type: Vec<String>,
            pub score: Vec<String>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing OsvSeverity".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "type" => intermediate_rep.r_type.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "score" => intermediate_rep.score.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing OsvSeverity".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(OsvSeverity {
            r_type: intermediate_rep.r_type.into_iter().next().ok_or_else(|| "type missing in OsvSeverity".to_string())?,
            score: intermediate_rep.score.into_iter().next().ok_or_else(|| "score missing in OsvSeverity".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<OsvSeverity> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<OsvSeverity>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<OsvSeverity>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for OsvSeverity - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<OsvSeverity> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <OsvSeverity as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into OsvSeverity - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// A package's end of life by the current endoflife.date snapshot, matched on its exact purl (type, namespace and name) and the longest release cycle that its version starts with. `past`: the cycle's end of life is on or before today (UTC). `supported`: any other matched cycle. `unknown`: no purl, no product with that purl, no matching cycle, or no snapshot; never `supported`. `date` is the cycle's end of life when announced; `release` is `<product> <cycle>` when matched; `version` and `retrieved_at` are the snapshot's, absent without one. Shown only: it makes no finding group and no Needs attention count.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct PackageEndOfLife {
    /// Note: inline enums are not fully supported by openapi-generator
    #[serde(rename = "status")]
          #[validate(custom(function = "check_xss_string"))]
    pub status: String,

    #[serde(rename = "date")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub date: Option<jiff::civil::Date>,

    #[serde(rename = "release")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub release: Option<String>,

    #[serde(rename = "version")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub version: Option<String>,

    #[serde(rename = "retrieved_at")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub retrieved_at: Option<jiff::Timestamp>,

}



impl PackageEndOfLife {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(status: String, ) -> PackageEndOfLife {
        PackageEndOfLife {
 status,
 date: None,
 release: None,
 version: None,
 retrieved_at: None,
        }
    }
}

/// Converts the PackageEndOfLife value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for PackageEndOfLife {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("status".to_string()),
            Some(self.status.to_string()),

            // Skipping date in query parameter serialization


            self.release.as_ref().map(|release| {
                [
                    "release".to_string(),
                    release.to_string(),
                ].join(",")
            }),


            self.version.as_ref().map(|version| {
                [
                    "version".to_string(),
                    version.to_string(),
                ].join(",")
            }),

            // Skipping retrieved_at in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a PackageEndOfLife value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for PackageEndOfLife {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub status: Vec<String>,
            pub date: Vec<jiff::civil::Date>,
            pub release: Vec<String>,
            pub version: Vec<String>,
            pub retrieved_at: Vec<jiff::Timestamp>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing PackageEndOfLife".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "status" => intermediate_rep.status.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "date" => intermediate_rep.date.push(<jiff::civil::Date as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "release" => intermediate_rep.release.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "version" => intermediate_rep.version.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "retrieved_at" => intermediate_rep.retrieved_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing PackageEndOfLife".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(PackageEndOfLife {
            status: intermediate_rep.status.into_iter().next().ok_or_else(|| "status missing in PackageEndOfLife".to_string())?,
            date: intermediate_rep.date.into_iter().next(),
            release: intermediate_rep.release.into_iter().next(),
            version: intermediate_rep.version.into_iter().next(),
            retrieved_at: intermediate_rep.retrieved_at.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<PackageEndOfLife> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<PackageEndOfLife>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<PackageEndOfLife>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for PackageEndOfLife - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<PackageEndOfLife> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <PackageEndOfLife as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into PackageEndOfLife - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The cursor page of a list; `next_cursor` is absent on the last page.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct Page {
    #[serde(rename = "next_cursor")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub next_cursor: Option<String>,

    /// All items of the list, on every page.
    #[serde(rename = "total")]
    pub total: i64,

}



impl Page {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(total: i64, ) -> Page {
        Page {
 next_cursor: None,
 total,
        }
    }
}

/// Converts the Page value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for Page {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            self.next_cursor.as_ref().map(|next_cursor| {
                [
                    "next_cursor".to_string(),
                    next_cursor.to_string(),
                ].join(",")
            }),


            Some("total".to_string()),
            Some(self.total.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a Page value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for Page {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub next_cursor: Vec<String>,
            pub total: Vec<i64>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing Page".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "next_cursor" => intermediate_rep.next_cursor.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "total" => intermediate_rep.total.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing Page".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(Page {
            next_cursor: intermediate_rep.next_cursor.into_iter().next(),
            total: intermediate_rep.total.into_iter().next().ok_or_else(|| "total missing in Page".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<Page> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<Page>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<Page>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for Page - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<Page> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <Page as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into Page - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The Home summary (FR16). In scope: every artifact still present under a connection; each is in one state, first match wins: checked (scan done), failed (SBOM or scan failed), unsupported (Syft cannot catalogue its type), no_database (no vulnerability DB), else waiting.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct Posture {
    /// The server time of this answer; every age is measured from it.
    #[serde(rename = "as_of")]
    pub as_of: jiff::Timestamp,

    /// Registry and package feed connections.
    #[serde(rename = "connections")]
    pub connections: i64,

    /// The latest finished scan of a checked artifact; absent before the first.
    #[serde(rename = "last_checked_at")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub last_checked_at: Option<jiff::Timestamp>,

    #[serde(rename = "checking")]
          #[validate(nested)]
    pub checking: models::Checking,

    /// One per kind with a count above 0, one `feed_missing` per never-loaded feed and one `unreachable` per failing connection, in the order waiting, failed, unsupported, no_database, feed_missing, unreachable.
    #[serde(rename = "gaps")]
          #[validate(nested)]
    pub gaps: Vec<models::PostureGap>,

    /// Open finding groups once a day from `as_of` minus 30 days to `as_of`, oldest first, counted from the findings and their history on the software in scope at each point. Points before the first recorded finding are left out; the last point is `as_of`.
    #[serde(rename = "issues_trend")]
          #[validate(nested)]
    pub issues_trend: Vec<models::TrendPoint>,

    #[serde(rename = "provenance")]
          #[validate(nested)]
    pub provenance: models::Provenance,

}



impl Posture {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(as_of: jiff::Timestamp, connections: i64, checking: models::Checking, gaps: Vec<models::PostureGap>, issues_trend: Vec<models::TrendPoint>, provenance: models::Provenance, ) -> Posture {
        Posture {
 as_of,
 connections,
 last_checked_at: None,
 checking,
 gaps,
 issues_trend,
 provenance,
        }
    }
}

/// Converts the Posture value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for Posture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping as_of in query parameter serialization


            Some("connections".to_string()),
            Some(self.connections.to_string()),

            // Skipping last_checked_at in query parameter serialization

            // Skipping checking in query parameter serialization

            // Skipping gaps in query parameter serialization

            // Skipping issues_trend in query parameter serialization

            // Skipping provenance in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a Posture value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for Posture {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub as_of: Vec<jiff::Timestamp>,
            pub connections: Vec<i64>,
            pub last_checked_at: Vec<jiff::Timestamp>,
            pub checking: Vec<models::Checking>,
            pub gaps: Vec<Vec<models::PostureGap>>,
            pub issues_trend: Vec<Vec<models::TrendPoint>>,
            pub provenance: Vec<models::Provenance>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing Posture".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "as_of" => intermediate_rep.as_of.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "connections" => intermediate_rep.connections.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "last_checked_at" => intermediate_rep.last_checked_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "checking" => intermediate_rep.checking.push(<models::Checking as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    "gaps" => return std::result::Result::Err("Parsing a container in this style is not supported in Posture".to_string()),
                    "issues_trend" => return std::result::Result::Err("Parsing a container in this style is not supported in Posture".to_string()),
                    #[allow(clippy::redundant_clone)]
                    "provenance" => intermediate_rep.provenance.push(<models::Provenance as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing Posture".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(Posture {
            as_of: intermediate_rep.as_of.into_iter().next().ok_or_else(|| "as_of missing in Posture".to_string())?,
            connections: intermediate_rep.connections.into_iter().next().ok_or_else(|| "connections missing in Posture".to_string())?,
            last_checked_at: intermediate_rep.last_checked_at.into_iter().next(),
            checking: intermediate_rep.checking.into_iter().next().ok_or_else(|| "checking missing in Posture".to_string())?,
            gaps: intermediate_rep.gaps.into_iter().next().ok_or_else(|| "gaps missing in Posture".to_string())?,
            issues_trend: intermediate_rep.issues_trend.into_iter().next().ok_or_else(|| "issues_trend missing in Posture".to_string())?,
            provenance: intermediate_rep.provenance.into_iter().next().ok_or_else(|| "provenance missing in Posture".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<Posture> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<Posture>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<Posture>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for Posture - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<Posture> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <Posture as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into Posture - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// A coverage gap; its software is counted but its finding groups are unknown, not absent.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct PostureGap {
    #[serde(rename = "kind")]
          #[validate(nested)]
    pub kind: models::GapKind,

    /// The artifacts in scope with this gap; `not_reporting`: the cluster's running containers (copies); `unmatched`: the distinct running digests that match no image in scope.
    #[serde(rename = "count")]
    pub count: i64,

    #[serde(rename = "source")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub source: Option<models::GapSource>,

    #[serde(rename = "cluster")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub cluster: Option<models::GapCluster>,

    /// `unsupported` only: up to 3 media types, the most common first.
    #[serde(rename = "media_types")]
          #[validate(custom(function = "check_xss_vec_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub media_types: Option<Vec<String>>,

    #[serde(rename = "feed")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub feed: Option<models::FeedName>,

    /// `unreachable`: the connection's last failure. `not_reporting`: the cluster's last heartbeat, absent before the first.
    #[serde(rename = "since")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub since: Option<jiff::Timestamp>,

}



impl PostureGap {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(kind: models::GapKind, count: i64, ) -> PostureGap {
        PostureGap {
 kind,
 count,
 source: None,
 cluster: None,
 media_types: None,
 feed: None,
 since: None,
        }
    }
}

/// Converts the PostureGap value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for PostureGap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping kind in query parameter serialization


            Some("count".to_string()),
            Some(self.count.to_string()),

            // Skipping source in query parameter serialization

            // Skipping cluster in query parameter serialization


            self.media_types.as_ref().map(|media_types| {
                [
                    "media_types".to_string(),
                    media_types.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(","),
                ].join(",")
            }),

            // Skipping feed in query parameter serialization

            // Skipping since in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a PostureGap value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for PostureGap {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub kind: Vec<models::GapKind>,
            pub count: Vec<i64>,
            pub source: Vec<models::GapSource>,
            pub cluster: Vec<models::GapCluster>,
            pub media_types: Vec<Vec<String>>,
            pub feed: Vec<models::FeedName>,
            pub since: Vec<jiff::Timestamp>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing PostureGap".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "kind" => intermediate_rep.kind.push(<models::GapKind as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "count" => intermediate_rep.count.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "source" => intermediate_rep.source.push(<models::GapSource as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "cluster" => intermediate_rep.cluster.push(<models::GapCluster as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    "media_types" => return std::result::Result::Err("Parsing a container in this style is not supported in PostureGap".to_string()),
                    #[allow(clippy::redundant_clone)]
                    "feed" => intermediate_rep.feed.push(<models::FeedName as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "since" => intermediate_rep.since.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing PostureGap".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(PostureGap {
            kind: intermediate_rep.kind.into_iter().next().ok_or_else(|| "kind missing in PostureGap".to_string())?,
            count: intermediate_rep.count.into_iter().next().ok_or_else(|| "count missing in PostureGap".to_string())?,
            source: intermediate_rep.source.into_iter().next(),
            cluster: intermediate_rep.cluster.into_iter().next(),
            media_types: intermediate_rep.media_types.into_iter().next(),
            feed: intermediate_rep.feed.into_iter().next(),
            since: intermediate_rep.since.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<PostureGap> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<PostureGap>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<PostureGap>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for PostureGap - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<PostureGap> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <PostureGap as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into PostureGap - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The per-user preferences; each user reads and writes only their own.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct Preferences {
    #[serde(rename = "theme")]
          #[validate(nested)]
    pub theme: models::Theme,

    /// True when single-key shortcuts work outside text fields.
    #[serde(rename = "single_key_shortcuts")]
    pub single_key_shortcuts: bool,

}



impl Preferences {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(theme: models::Theme, single_key_shortcuts: bool, ) -> Preferences {
        Preferences {
 theme,
 single_key_shortcuts,
        }
    }
}

/// Converts the Preferences value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for Preferences {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping theme in query parameter serialization


            Some("single_key_shortcuts".to_string()),
            Some(self.single_key_shortcuts.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a Preferences value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for Preferences {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub theme: Vec<models::Theme>,
            pub single_key_shortcuts: Vec<bool>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing Preferences".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "theme" => intermediate_rep.theme.push(<models::Theme as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "single_key_shortcuts" => intermediate_rep.single_key_shortcuts.push(<bool as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing Preferences".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(Preferences {
            theme: intermediate_rep.theme.into_iter().next().ok_or_else(|| "theme missing in Preferences".to_string())?,
            single_key_shortcuts: intermediate_rep.single_key_shortcuts.into_iter().next().ok_or_else(|| "single_key_shortcuts missing in Preferences".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<Preferences> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<Preferences>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<Preferences>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for Preferences - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<Preferences> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <Preferences as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into Preferences - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// How an answer was made (ARCH14): every answer-bearing response carries it. `caveats` is empty when the answer is complete.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct Provenance {
    #[serde(rename = "sources")]
          #[validate(nested)]
    pub sources: Vec<models::ProvenanceSource>,

    #[serde(rename = "coverage")]
          #[validate(nested)]
    pub coverage: models::Coverage,

    #[serde(rename = "freshness")]
          #[validate(nested)]
    pub freshness: Vec<models::FreshnessFeed>,

    /// Plain technical sentences on what the answer does not cover.
    #[serde(rename = "caveats")]
          #[validate(custom(function = "check_xss_vec_string"))]
    pub caveats: Vec<String>,

}



impl Provenance {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(sources: Vec<models::ProvenanceSource>, coverage: models::Coverage, freshness: Vec<models::FreshnessFeed>, caveats: Vec<String>, ) -> Provenance {
        Provenance {
 sources,
 coverage,
 freshness,
 caveats,
        }
    }
}

/// Converts the Provenance value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for Provenance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping sources in query parameter serialization

            // Skipping coverage in query parameter serialization

            // Skipping freshness in query parameter serialization


            Some("caveats".to_string()),
            Some(self.caveats.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a Provenance value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for Provenance {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub sources: Vec<Vec<models::ProvenanceSource>>,
            pub coverage: Vec<models::Coverage>,
            pub freshness: Vec<Vec<models::FreshnessFeed>>,
            pub caveats: Vec<Vec<String>>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing Provenance".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    "sources" => return std::result::Result::Err("Parsing a container in this style is not supported in Provenance".to_string()),
                    #[allow(clippy::redundant_clone)]
                    "coverage" => intermediate_rep.coverage.push(<models::Coverage as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    "freshness" => return std::result::Result::Err("Parsing a container in this style is not supported in Provenance".to_string()),
                    "caveats" => return std::result::Result::Err("Parsing a container in this style is not supported in Provenance".to_string()),
                    _ => return std::result::Result::Err("Unexpected key while parsing Provenance".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(Provenance {
            sources: intermediate_rep.sources.into_iter().next().ok_or_else(|| "sources missing in Provenance".to_string())?,
            coverage: intermediate_rep.coverage.into_iter().next().ok_or_else(|| "coverage missing in Provenance".to_string())?,
            freshness: intermediate_rep.freshness.into_iter().next().ok_or_else(|| "freshness missing in Provenance".to_string())?,
            caveats: intermediate_rep.caveats.into_iter().next().ok_or_else(|| "caveats missing in Provenance".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<Provenance> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<Provenance>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<Provenance>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for Provenance - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<Provenance> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <Provenance as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into Provenance - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// One tool or feed version behind the checked artifacts. `at` is the latest SBOM (syft) or scan (grype) with it, or when the DB (grype_db) or the newest enrichment snapshot (kev, epss, cve_list, osv, end_of_life) was retrieved. In the posture answer, the enrichment sources are listed for every checked artifact, whose finding groups join their snapshots and records at read time. `end_of_life` (endoflife.date) is listed only by Software detail, whose packages join it at read time; its `count` is 1 when the artifact has a stored SBOM.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct ProvenanceSource {
    /// Note: inline enums are not fully supported by openapi-generator
    #[serde(rename = "name")]
          #[validate(custom(function = "check_xss_string"))]
    pub name: String,

    #[serde(rename = "version")]
          #[validate(custom(function = "check_xss_string"))]
    pub version: String,

    /// The checked artifacts made with this version.
    #[serde(rename = "count")]
    pub count: i64,

    #[serde(rename = "at")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub at: Option<jiff::Timestamp>,

    /// `grype_db` only: true for the DB that new scans use.
    #[serde(rename = "current")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub current: Option<bool>,

}



impl ProvenanceSource {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(name: String, version: String, count: i64, ) -> ProvenanceSource {
        ProvenanceSource {
 name,
 version,
 count,
 at: None,
 current: None,
        }
    }
}

/// Converts the ProvenanceSource value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for ProvenanceSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("name".to_string()),
            Some(self.name.to_string()),


            Some("version".to_string()),
            Some(self.version.to_string()),


            Some("count".to_string()),
            Some(self.count.to_string()),

            // Skipping at in query parameter serialization


            self.current.as_ref().map(|current| {
                [
                    "current".to_string(),
                    current.to_string(),
                ].join(",")
            }),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a ProvenanceSource value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for ProvenanceSource {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub name: Vec<String>,
            pub version: Vec<String>,
            pub count: Vec<i64>,
            pub at: Vec<jiff::Timestamp>,
            pub current: Vec<bool>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing ProvenanceSource".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "name" => intermediate_rep.name.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "version" => intermediate_rep.version.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "count" => intermediate_rep.count.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "at" => intermediate_rep.at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "current" => intermediate_rep.current.push(<bool as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing ProvenanceSource".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(ProvenanceSource {
            name: intermediate_rep.name.into_iter().next().ok_or_else(|| "name missing in ProvenanceSource".to_string())?,
            version: intermediate_rep.version.into_iter().next().ok_or_else(|| "version missing in ProvenanceSource".to_string())?,
            count: intermediate_rep.count.into_iter().next().ok_or_else(|| "count missing in ProvenanceSource".to_string())?,
            at: intermediate_rep.at.into_iter().next(),
            current: intermediate_rep.current.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<ProvenanceSource> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<ProvenanceSource>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<ProvenanceSource>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for ProvenanceSource - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<ProvenanceSource> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <ProvenanceSource as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into ProvenanceSource - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The registry provider that the URL host names.
/// Enumeration of values.
/// Since this enum's variants do not hold data, we can easily define them as `#[repr(C)]`
/// which helps with FFI.
#[allow(non_camel_case_types, clippy::large_enum_variant)]
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "conversion", derive(frunk_enum_derive::LabelledGenericEnum))]
pub enum Provider {
    #[serde(rename = "ecr")]
    Ecr,
    #[serde(rename = "artifact_registry")]
    ArtifactRegistry,
    #[serde(rename = "docker_hub")]
    DockerHub,
}

impl validator::Validate for Provider
{
    fn validate(&self) -> std::result::Result<(), validator::ValidationErrors> {
        std::result::Result::Ok(())
    }
}

impl std::fmt::Display for Provider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            Provider::Ecr => write!(f, "ecr"),
            Provider::ArtifactRegistry => write!(f, "artifact_registry"),
            Provider::DockerHub => write!(f, "docker_hub"),
        }
    }
}

impl std::str::FromStr for Provider {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "ecr" => std::result::Result::Ok(Provider::Ecr),
            "artifact_registry" => std::result::Result::Ok(Provider::ArtifactRegistry),
            "docker_hub" => std::result::Result::Ok(Provider::DockerHub),
            _ => std::result::Result::Err(format!(r#"Value not valid: {s}"#)),
        }
    }
}


#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct Readiness {
    /// Note: inline enums are not fully supported by openapi-generator
    #[serde(rename = "status")]
          #[validate(custom(function = "check_xss_string"))]
    pub status: String,

    /// The highest applied database migration.
    #[serde(rename = "schema_version")]
    pub schema_version: i64,

}



impl Readiness {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(status: String, schema_version: i64, ) -> Readiness {
        Readiness {
 status,
 schema_version,
        }
    }
}

/// Converts the Readiness value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for Readiness {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("status".to_string()),
            Some(self.status.to_string()),


            Some("schema_version".to_string()),
            Some(self.schema_version.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a Readiness value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for Readiness {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub status: Vec<String>,
            pub schema_version: Vec<i64>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing Readiness".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "status" => intermediate_rep.status.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "schema_version" => intermediate_rep.schema_version.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing Readiness".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(Readiness {
            status: intermediate_rep.status.into_iter().next().ok_or_else(|| "status missing in Readiness".to_string())?,
            schema_version: intermediate_rep.schema_version.into_iter().next().ok_or_else(|| "schema_version missing in Readiness".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<Readiness> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<Readiness>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<Readiness>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for Readiness - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<Readiness> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <Readiness as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into Readiness - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// A decision as stored, and the review state of its finding group after it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct RecordedDecision {
    #[serde(rename = "decision")]
          #[validate(nested)]
    pub decision: models::TriageDecision,

    #[serde(rename = "finding")]
          #[validate(nested)]
    pub finding: models::FindingReview,

}



impl RecordedDecision {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(decision: models::TriageDecision, finding: models::FindingReview, ) -> RecordedDecision {
        RecordedDecision {
 decision,
 finding,
        }
    }
}

/// Converts the RecordedDecision value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for RecordedDecision {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping decision in query parameter serialization

            // Skipping finding in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a RecordedDecision value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for RecordedDecision {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub decision: Vec<models::TriageDecision>,
            pub finding: Vec<models::FindingReview>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing RecordedDecision".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "decision" => intermediate_rep.decision.push(<models::TriageDecision as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "finding" => intermediate_rep.finding.push(<models::FindingReview as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing RecordedDecision".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(RecordedDecision {
            decision: intermediate_rep.decision.into_iter().next().ok_or_else(|| "decision missing in RecordedDecision".to_string())?,
            finding: intermediate_rep.finding.into_iter().next().ok_or_else(|| "finding missing in RecordedDecision".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<RecordedDecision> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<RecordedDecision>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<RecordedDecision>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for RecordedDecision - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<RecordedDecision> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <RecordedDecision as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into RecordedDecision - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// Enumeration of values.
/// Since this enum's variants do not hold data, we can easily define them as `#[repr(C)]`
/// which helps with FFI.
#[allow(non_camel_case_types, clippy::large_enum_variant)]
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "conversion", derive(frunk_enum_derive::LabelledGenericEnum))]
pub enum Role {
    #[serde(rename = "admin")]
    Admin,
    #[serde(rename = "analyst")]
    Analyst,
    #[serde(rename = "auditor")]
    Auditor,
}

impl validator::Validate for Role
{
    fn validate(&self) -> std::result::Result<(), validator::ValidationErrors> {
        std::result::Result::Ok(())
    }
}

impl std::fmt::Display for Role {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            Role::Admin => write!(f, "admin"),
            Role::Analyst => write!(f, "analyst"),
            Role::Auditor => write!(f, "auditor"),
        }
    }
}

impl std::str::FromStr for Role {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "admin" => std::result::Result::Ok(Role::Admin),
            "analyst" => std::result::Result::Ok(Role::Analyst),
            "auditor" => std::result::Result::Ok(Role::Auditor),
            _ => std::result::Result::Err(format!(r#"Value not valid: {s}"#)),
        }
    }
}


/// One container that runs now, where it runs and the digest that runs. Without a digest it is `unresolved` and keeps its image reference.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct RunningContainer {
    #[serde(rename = "namespace")]
          #[validate(custom(function = "check_xss_string"))]
    pub namespace: String,

    /// The kind at the top of the pod's owner chain, for example `Deployment`; `Pod` for a bare pod.
    #[serde(rename = "workload_kind")]
          #[validate(custom(function = "check_xss_string"))]
    pub workload_kind: String,

    #[serde(rename = "workload_name")]
          #[validate(custom(function = "check_xss_string"))]
    pub workload_name: String,

    #[serde(rename = "pod")]
          #[validate(custom(function = "check_xss_string"))]
    pub pod: String,

    #[serde(rename = "container")]
          #[validate(custom(function = "check_xss_string"))]
    pub container: String,

    /// The image reference of the pod spec.
    #[serde(rename = "image")]
          #[validate(custom(function = "check_xss_string"))]
    pub image: String,

    /// The running image digest, `sha256:<64 hex>`; absent when `unresolved`.
    #[serde(rename = "digest")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub digest: Option<String>,

    /// True when the container runtime reported no digest.
    #[serde(rename = "unresolved")]
    pub unresolved: bool,

    #[serde(rename = "match")]
          #[validate(nested)]
    pub r_match: models::RunningMatch,

    #[serde(rename = "first_seen_at")]
    pub first_seen_at: jiff::Timestamp,

}



impl RunningContainer {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(namespace: String, workload_kind: String, workload_name: String, pod: String, container: String, image: String, unresolved: bool, r_match: models::RunningMatch, first_seen_at: jiff::Timestamp, ) -> RunningContainer {
        RunningContainer {
 namespace,
 workload_kind,
 workload_name,
 pod,
 container,
 image,
 digest: None,
 unresolved,
 r_match,
 first_seen_at,
        }
    }
}

/// Converts the RunningContainer value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for RunningContainer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("namespace".to_string()),
            Some(self.namespace.to_string()),


            Some("workload_kind".to_string()),
            Some(self.workload_kind.to_string()),


            Some("workload_name".to_string()),
            Some(self.workload_name.to_string()),


            Some("pod".to_string()),
            Some(self.pod.to_string()),


            Some("container".to_string()),
            Some(self.container.to_string()),


            Some("image".to_string()),
            Some(self.image.to_string()),


            self.digest.as_ref().map(|digest| {
                [
                    "digest".to_string(),
                    digest.to_string(),
                ].join(",")
            }),


            Some("unresolved".to_string()),
            Some(self.unresolved.to_string()),

            // Skipping match in query parameter serialization

            // Skipping first_seen_at in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a RunningContainer value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for RunningContainer {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub namespace: Vec<String>,
            pub workload_kind: Vec<String>,
            pub workload_name: Vec<String>,
            pub pod: Vec<String>,
            pub container: Vec<String>,
            pub image: Vec<String>,
            pub digest: Vec<String>,
            pub unresolved: Vec<bool>,
            pub r_match: Vec<models::RunningMatch>,
            pub first_seen_at: Vec<jiff::Timestamp>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing RunningContainer".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "namespace" => intermediate_rep.namespace.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "workload_kind" => intermediate_rep.workload_kind.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "workload_name" => intermediate_rep.workload_name.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "pod" => intermediate_rep.pod.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "container" => intermediate_rep.container.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "image" => intermediate_rep.image.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "digest" => intermediate_rep.digest.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "unresolved" => intermediate_rep.unresolved.push(<bool as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "match" => intermediate_rep.r_match.push(<models::RunningMatch as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "first_seen_at" => intermediate_rep.first_seen_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing RunningContainer".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(RunningContainer {
            namespace: intermediate_rep.namespace.into_iter().next().ok_or_else(|| "namespace missing in RunningContainer".to_string())?,
            workload_kind: intermediate_rep.workload_kind.into_iter().next().ok_or_else(|| "workload_kind missing in RunningContainer".to_string())?,
            workload_name: intermediate_rep.workload_name.into_iter().next().ok_or_else(|| "workload_name missing in RunningContainer".to_string())?,
            pod: intermediate_rep.pod.into_iter().next().ok_or_else(|| "pod missing in RunningContainer".to_string())?,
            container: intermediate_rep.container.into_iter().next().ok_or_else(|| "container missing in RunningContainer".to_string())?,
            image: intermediate_rep.image.into_iter().next().ok_or_else(|| "image missing in RunningContainer".to_string())?,
            digest: intermediate_rep.digest.into_iter().next(),
            unresolved: intermediate_rep.unresolved.into_iter().next().ok_or_else(|| "unresolved missing in RunningContainer".to_string())?,
            r_match: intermediate_rep.r_match.into_iter().next().ok_or_else(|| "match missing in RunningContainer".to_string())?,
            first_seen_at: intermediate_rep.first_seen_at.into_iter().next().ok_or_else(|| "first_seen_at missing in RunningContainer".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<RunningContainer> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<RunningContainer>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<RunningContainer>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for RunningContainer - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<RunningContainer> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <RunningContainer as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into RunningContainer - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct RunningContainerList {
    #[serde(rename = "items")]
          #[validate(nested)]
    pub items: Vec<models::RunningContainer>,

    #[serde(rename = "page")]
          #[validate(nested)]
    pub page: models::RunningContainerPage,

    /// The arrival time of the agent's last heartbeat; absent before the first.
    #[serde(rename = "last_heartbeat_at")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub last_heartbeat_at: Option<jiff::Timestamp>,

    /// Present when the rows are no longer current: the revocation time of a revoked cluster, or the last heartbeat of an enrolled cluster that is `stale` or `disconnected`. The rows stay; they read as of this time.
    #[serde(rename = "stale_as_of")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub stale_as_of: Option<jiff::Timestamp>,

}



impl RunningContainerList {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(items: Vec<models::RunningContainer>, page: models::RunningContainerPage, ) -> RunningContainerList {
        RunningContainerList {
 items,
 page,
 last_heartbeat_at: None,
 stale_as_of: None,
        }
    }
}

/// Converts the RunningContainerList value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for RunningContainerList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping items in query parameter serialization

            // Skipping page in query parameter serialization

            // Skipping last_heartbeat_at in query parameter serialization

            // Skipping stale_as_of in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a RunningContainerList value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for RunningContainerList {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub items: Vec<Vec<models::RunningContainer>>,
            pub page: Vec<models::RunningContainerPage>,
            pub last_heartbeat_at: Vec<jiff::Timestamp>,
            pub stale_as_of: Vec<jiff::Timestamp>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing RunningContainerList".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    "items" => return std::result::Result::Err("Parsing a container in this style is not supported in RunningContainerList".to_string()),
                    #[allow(clippy::redundant_clone)]
                    "page" => intermediate_rep.page.push(<models::RunningContainerPage as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "last_heartbeat_at" => intermediate_rep.last_heartbeat_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "stale_as_of" => intermediate_rep.stale_as_of.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing RunningContainerList".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(RunningContainerList {
            items: intermediate_rep.items.into_iter().next().ok_or_else(|| "items missing in RunningContainerList".to_string())?,
            page: intermediate_rep.page.into_iter().next().ok_or_else(|| "page missing in RunningContainerList".to_string())?,
            last_heartbeat_at: intermediate_rep.last_heartbeat_at.into_iter().next(),
            stale_as_of: intermediate_rep.stale_as_of.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<RunningContainerList> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<RunningContainerList>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<RunningContainerList>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for RunningContainerList - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<RunningContainerList> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <RunningContainerList as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into RunningContainerList - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The cursor page of the running containers; `next_cursor` is absent on the last page.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct RunningContainerPage {
    #[serde(rename = "next_cursor")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub next_cursor: Option<String>,

}



impl RunningContainerPage {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new() -> RunningContainerPage {
        RunningContainerPage {
 next_cursor: None,
        }
    }
}

/// Converts the RunningContainerPage value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for RunningContainerPage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            self.next_cursor.as_ref().map(|next_cursor| {
                [
                    "next_cursor".to_string(),
                    next_cursor.to_string(),
                ].join(",")
            }),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a RunningContainerPage value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for RunningContainerPage {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub next_cursor: Vec<String>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing RunningContainerPage".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "next_cursor" => intermediate_rep.next_cursor.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing RunningContainerPage".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(RunningContainerPage {
            next_cursor: intermediate_rep.next_cursor.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<RunningContainerPage> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<RunningContainerPage>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<RunningContainerPage>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for RunningContainerPage - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<RunningContainerPage> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <RunningContainerPage as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into RunningContainerPage - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// One workload where an image runs or ran. While it has copies `last_seen_at` is the cluster's last heartbeat (before the first one, its newest copy's first sighting) and `ended_at` is absent; after, both are when its last copy ended.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct RunningLocation {
    #[serde(rename = "cluster_id")]
    pub cluster_id: uuid::Uuid,

    #[serde(rename = "cluster")]
          #[validate(custom(function = "check_xss_string"))]
    pub cluster: String,

    #[serde(rename = "namespace")]
          #[validate(custom(function = "check_xss_string"))]
    pub namespace: String,

    #[serde(rename = "workload_kind")]
          #[validate(custom(function = "check_xss_string"))]
    pub workload_kind: String,

    #[serde(rename = "workload_name")]
          #[validate(custom(function = "check_xss_string"))]
    pub workload_name: String,

    #[serde(rename = "copies")]
    pub copies: i64,

    #[serde(rename = "first_seen_at")]
    pub first_seen_at: jiff::Timestamp,

    #[serde(rename = "last_seen_at")]
    pub last_seen_at: jiff::Timestamp,

    #[serde(rename = "ended_at")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub ended_at: Option<jiff::Timestamp>,

    /// While it has copies in a `stale` or `disconnected` cluster: that cluster's last heartbeat. The copies still count; they read as of this time.
    #[serde(rename = "as_of")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub as_of: Option<jiff::Timestamp>,

}



impl RunningLocation {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(cluster_id: uuid::Uuid, cluster: String, namespace: String, workload_kind: String, workload_name: String, copies: i64, first_seen_at: jiff::Timestamp, last_seen_at: jiff::Timestamp, ) -> RunningLocation {
        RunningLocation {
 cluster_id,
 cluster,
 namespace,
 workload_kind,
 workload_name,
 copies,
 first_seen_at,
 last_seen_at,
 ended_at: None,
 as_of: None,
        }
    }
}

/// Converts the RunningLocation value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for RunningLocation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping cluster_id in query parameter serialization


            Some("cluster".to_string()),
            Some(self.cluster.to_string()),


            Some("namespace".to_string()),
            Some(self.namespace.to_string()),


            Some("workload_kind".to_string()),
            Some(self.workload_kind.to_string()),


            Some("workload_name".to_string()),
            Some(self.workload_name.to_string()),


            Some("copies".to_string()),
            Some(self.copies.to_string()),

            // Skipping first_seen_at in query parameter serialization

            // Skipping last_seen_at in query parameter serialization

            // Skipping ended_at in query parameter serialization

            // Skipping as_of in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a RunningLocation value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for RunningLocation {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub cluster_id: Vec<uuid::Uuid>,
            pub cluster: Vec<String>,
            pub namespace: Vec<String>,
            pub workload_kind: Vec<String>,
            pub workload_name: Vec<String>,
            pub copies: Vec<i64>,
            pub first_seen_at: Vec<jiff::Timestamp>,
            pub last_seen_at: Vec<jiff::Timestamp>,
            pub ended_at: Vec<jiff::Timestamp>,
            pub as_of: Vec<jiff::Timestamp>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing RunningLocation".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "cluster_id" => intermediate_rep.cluster_id.push(<uuid::Uuid as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "cluster" => intermediate_rep.cluster.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "namespace" => intermediate_rep.namespace.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "workload_kind" => intermediate_rep.workload_kind.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "workload_name" => intermediate_rep.workload_name.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "copies" => intermediate_rep.copies.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "first_seen_at" => intermediate_rep.first_seen_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "last_seen_at" => intermediate_rep.last_seen_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "ended_at" => intermediate_rep.ended_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "as_of" => intermediate_rep.as_of.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing RunningLocation".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(RunningLocation {
            cluster_id: intermediate_rep.cluster_id.into_iter().next().ok_or_else(|| "cluster_id missing in RunningLocation".to_string())?,
            cluster: intermediate_rep.cluster.into_iter().next().ok_or_else(|| "cluster missing in RunningLocation".to_string())?,
            namespace: intermediate_rep.namespace.into_iter().next().ok_or_else(|| "namespace missing in RunningLocation".to_string())?,
            workload_kind: intermediate_rep.workload_kind.into_iter().next().ok_or_else(|| "workload_kind missing in RunningLocation".to_string())?,
            workload_name: intermediate_rep.workload_name.into_iter().next().ok_or_else(|| "workload_name missing in RunningLocation".to_string())?,
            copies: intermediate_rep.copies.into_iter().next().ok_or_else(|| "copies missing in RunningLocation".to_string())?,
            first_seen_at: intermediate_rep.first_seen_at.into_iter().next().ok_or_else(|| "first_seen_at missing in RunningLocation".to_string())?,
            last_seen_at: intermediate_rep.last_seen_at.into_iter().next().ok_or_else(|| "last_seen_at missing in RunningLocation".to_string())?,
            ended_at: intermediate_rep.ended_at.into_iter().next(),
            as_of: intermediate_rep.as_of.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<RunningLocation> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<RunningLocation>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<RunningLocation>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for RunningLocation - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<RunningLocation> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <RunningLocation as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into RunningLocation - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// `matched` when its digest is the digest of an `image` in scope (never by tag), `unmatched` when no such image has it, `unresolved` without a digest.
/// Enumeration of values.
/// Since this enum's variants do not hold data, we can easily define them as `#[repr(C)]`
/// which helps with FFI.
#[allow(non_camel_case_types, clippy::large_enum_variant)]
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "conversion", derive(frunk_enum_derive::LabelledGenericEnum))]
pub enum RunningMatch {
    #[serde(rename = "matched")]
    Matched,
    #[serde(rename = "unmatched")]
    Unmatched,
    #[serde(rename = "unresolved")]
    Unresolved,
}

impl validator::Validate for RunningMatch
{
    fn validate(&self) -> std::result::Result<(), validator::ValidationErrors> {
        std::result::Result::Ok(())
    }
}

impl std::fmt::Display for RunningMatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            RunningMatch::Matched => write!(f, "matched"),
            RunningMatch::Unmatched => write!(f, "unmatched"),
            RunningMatch::Unresolved => write!(f, "unresolved"),
        }
    }
}

impl std::str::FromStr for RunningMatch {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "matched" => std::result::Result::Ok(RunningMatch::Matched),
            "unmatched" => std::result::Result::Ok(RunningMatch::Unmatched),
            "unresolved" => std::result::Result::Ok(RunningMatch::Unresolved),
            _ => std::result::Result::Err(format!(r#"Value not valid: {s}"#)),
        }
    }
}


/// How complete the running inventory is. `reporting`, `stale` and `disconnected` count the enrolled clusters by connection (pending and revoked ones are not counted). `running`, `matched` and `unmatched` count distinct running image digests (`running` = `matched` + `unmatched`) among the running containers of clusters that are not revoked; `unresolved` counts those running containers without a digest.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct RuntimeCoverage {
    #[serde(rename = "reporting")]
    pub reporting: i64,

    #[serde(rename = "stale")]
    pub stale: i64,

    #[serde(rename = "disconnected")]
    pub disconnected: i64,

    #[serde(rename = "running")]
    pub running: i64,

    #[serde(rename = "matched")]
    pub matched: i64,

    #[serde(rename = "unmatched")]
    pub unmatched: i64,

    #[serde(rename = "unresolved")]
    pub unresolved: i64,

}



impl RuntimeCoverage {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(reporting: i64, stale: i64, disconnected: i64, running: i64, matched: i64, unmatched: i64, unresolved: i64, ) -> RuntimeCoverage {
        RuntimeCoverage {
 reporting,
 stale,
 disconnected,
 running,
 matched,
 unmatched,
 unresolved,
        }
    }
}

/// Converts the RuntimeCoverage value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for RuntimeCoverage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("reporting".to_string()),
            Some(self.reporting.to_string()),


            Some("stale".to_string()),
            Some(self.stale.to_string()),


            Some("disconnected".to_string()),
            Some(self.disconnected.to_string()),


            Some("running".to_string()),
            Some(self.running.to_string()),


            Some("matched".to_string()),
            Some(self.matched.to_string()),


            Some("unmatched".to_string()),
            Some(self.unmatched.to_string()),


            Some("unresolved".to_string()),
            Some(self.unresolved.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a RuntimeCoverage value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for RuntimeCoverage {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub reporting: Vec<i64>,
            pub stale: Vec<i64>,
            pub disconnected: Vec<i64>,
            pub running: Vec<i64>,
            pub matched: Vec<i64>,
            pub unmatched: Vec<i64>,
            pub unresolved: Vec<i64>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing RuntimeCoverage".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "reporting" => intermediate_rep.reporting.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "stale" => intermediate_rep.stale.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "disconnected" => intermediate_rep.disconnected.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "running" => intermediate_rep.running.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "matched" => intermediate_rep.matched.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "unmatched" => intermediate_rep.unmatched.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "unresolved" => intermediate_rep.unresolved.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing RuntimeCoverage".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(RuntimeCoverage {
            reporting: intermediate_rep.reporting.into_iter().next().ok_or_else(|| "reporting missing in RuntimeCoverage".to_string())?,
            stale: intermediate_rep.stale.into_iter().next().ok_or_else(|| "stale missing in RuntimeCoverage".to_string())?,
            disconnected: intermediate_rep.disconnected.into_iter().next().ok_or_else(|| "disconnected missing in RuntimeCoverage".to_string())?,
            running: intermediate_rep.running.into_iter().next().ok_or_else(|| "running missing in RuntimeCoverage".to_string())?,
            matched: intermediate_rep.matched.into_iter().next().ok_or_else(|| "matched missing in RuntimeCoverage".to_string())?,
            unmatched: intermediate_rep.unmatched.into_iter().next().ok_or_else(|| "unmatched missing in RuntimeCoverage".to_string())?,
            unresolved: intermediate_rep.unresolved.into_iter().next().ok_or_else(|| "unresolved missing in RuntimeCoverage".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<RuntimeCoverage> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<RuntimeCoverage>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<RuntimeCoverage>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for RuntimeCoverage - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<RuntimeCoverage> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <RuntimeCoverage as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into RuntimeCoverage - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The session that a sign-in created.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct Session {
    #[serde(rename = "username")]
          #[validate(custom(function = "check_xss_string"))]
    pub username: String,

    #[serde(rename = "role")]
          #[validate(nested)]
    pub role: models::Role,

}



impl Session {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(username: String, role: models::Role, ) -> Session {
        Session {
 username,
 role,
        }
    }
}

/// Converts the Session value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("username".to_string()),
            Some(self.username.to_string()),

            // Skipping role in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a Session value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for Session {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub username: Vec<String>,
            pub role: Vec<models::Role>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing Session".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "username" => intermediate_rep.username.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "role" => intermediate_rep.role.push(<models::Role as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing Session".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(Session {
            username: intermediate_rep.username.into_iter().next().ok_or_else(|| "username missing in Session".to_string())?,
            role: intermediate_rep.role.into_iter().next().ok_or_else(|| "role missing in Session".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<Session> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<Session>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<Session>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for Session - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<Session> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <Session as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into Session - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct SessionConfig {
    #[serde(rename = "idle_timeout_seconds")]
    pub idle_timeout_seconds: i64,

    #[serde(rename = "max_lifetime_seconds")]
    pub max_lifetime_seconds: i64,

}



impl SessionConfig {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(idle_timeout_seconds: i64, max_lifetime_seconds: i64, ) -> SessionConfig {
        SessionConfig {
 idle_timeout_seconds,
 max_lifetime_seconds,
        }
    }
}

/// Converts the SessionConfig value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for SessionConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("idle_timeout_seconds".to_string()),
            Some(self.idle_timeout_seconds.to_string()),


            Some("max_lifetime_seconds".to_string()),
            Some(self.max_lifetime_seconds.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a SessionConfig value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for SessionConfig {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub idle_timeout_seconds: Vec<i64>,
            pub max_lifetime_seconds: Vec<i64>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing SessionConfig".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "idle_timeout_seconds" => intermediate_rep.idle_timeout_seconds.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "max_lifetime_seconds" => intermediate_rep.max_lifetime_seconds.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing SessionConfig".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(SessionConfig {
            idle_timeout_seconds: intermediate_rep.idle_timeout_seconds.into_iter().next().ok_or_else(|| "idle_timeout_seconds missing in SessionConfig".to_string())?,
            max_lifetime_seconds: intermediate_rep.max_lifetime_seconds.into_iter().next().ok_or_else(|| "max_lifetime_seconds missing in SessionConfig".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<SessionConfig> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<SessionConfig>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<SessionConfig>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for SessionConfig - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<SessionConfig> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <SessionConfig as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into SessionConfig - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The severity group of a finding group: `licence`, or the highest severity among its places; `negligible` is Grype's Negligible and `unrated` Grype's Unknown or no severity (UI \"Not rated yet\").
/// Enumeration of values.
/// Since this enum's variants do not hold data, we can easily define them as `#[repr(C)]`
/// which helps with FFI.
#[allow(non_camel_case_types, clippy::large_enum_variant)]
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "conversion", derive(frunk_enum_derive::LabelledGenericEnum))]
pub enum SeverityGroup {
    #[serde(rename = "licence")]
    Licence,
    #[serde(rename = "critical")]
    Critical,
    #[serde(rename = "high")]
    High,
    #[serde(rename = "medium")]
    Medium,
    #[serde(rename = "low")]
    Low,
    #[serde(rename = "negligible")]
    Negligible,
    #[serde(rename = "unrated")]
    Unrated,
}

impl validator::Validate for SeverityGroup
{
    fn validate(&self) -> std::result::Result<(), validator::ValidationErrors> {
        std::result::Result::Ok(())
    }
}

impl std::fmt::Display for SeverityGroup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            SeverityGroup::Licence => write!(f, "licence"),
            SeverityGroup::Critical => write!(f, "critical"),
            SeverityGroup::High => write!(f, "high"),
            SeverityGroup::Medium => write!(f, "medium"),
            SeverityGroup::Low => write!(f, "low"),
            SeverityGroup::Negligible => write!(f, "negligible"),
            SeverityGroup::Unrated => write!(f, "unrated"),
        }
    }
}

impl std::str::FromStr for SeverityGroup {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "licence" => std::result::Result::Ok(SeverityGroup::Licence),
            "critical" => std::result::Result::Ok(SeverityGroup::Critical),
            "high" => std::result::Result::Ok(SeverityGroup::High),
            "medium" => std::result::Result::Ok(SeverityGroup::Medium),
            "low" => std::result::Result::Ok(SeverityGroup::Low),
            "negligible" => std::result::Result::Ok(SeverityGroup::Negligible),
            "unrated" => std::result::Result::Ok(SeverityGroup::Unrated),
            _ => std::result::Result::Err(format!(r#"Value not valid: {s}"#)),
        }
    }
}


/// The finding groups in each group.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct SeverityGroupCounts {
    #[serde(rename = "licence")]
    pub licence: i64,

    #[serde(rename = "critical")]
    pub critical: i64,

    #[serde(rename = "high")]
    pub high: i64,

    #[serde(rename = "medium")]
    pub medium: i64,

    #[serde(rename = "low")]
    pub low: i64,

    #[serde(rename = "negligible")]
    pub negligible: i64,

    #[serde(rename = "unrated")]
    pub unrated: i64,

}



impl SeverityGroupCounts {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(licence: i64, critical: i64, high: i64, medium: i64, low: i64, negligible: i64, unrated: i64, ) -> SeverityGroupCounts {
        SeverityGroupCounts {
 licence,
 critical,
 high,
 medium,
 low,
 negligible,
 unrated,
        }
    }
}

/// Converts the SeverityGroupCounts value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for SeverityGroupCounts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("licence".to_string()),
            Some(self.licence.to_string()),


            Some("critical".to_string()),
            Some(self.critical.to_string()),


            Some("high".to_string()),
            Some(self.high.to_string()),


            Some("medium".to_string()),
            Some(self.medium.to_string()),


            Some("low".to_string()),
            Some(self.low.to_string()),


            Some("negligible".to_string()),
            Some(self.negligible.to_string()),


            Some("unrated".to_string()),
            Some(self.unrated.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a SeverityGroupCounts value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for SeverityGroupCounts {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub licence: Vec<i64>,
            pub critical: Vec<i64>,
            pub high: Vec<i64>,
            pub medium: Vec<i64>,
            pub low: Vec<i64>,
            pub negligible: Vec<i64>,
            pub unrated: Vec<i64>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing SeverityGroupCounts".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "licence" => intermediate_rep.licence.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "critical" => intermediate_rep.critical.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "high" => intermediate_rep.high.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "medium" => intermediate_rep.medium.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "low" => intermediate_rep.low.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "negligible" => intermediate_rep.negligible.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "unrated" => intermediate_rep.unrated.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing SeverityGroupCounts".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(SeverityGroupCounts {
            licence: intermediate_rep.licence.into_iter().next().ok_or_else(|| "licence missing in SeverityGroupCounts".to_string())?,
            critical: intermediate_rep.critical.into_iter().next().ok_or_else(|| "critical missing in SeverityGroupCounts".to_string())?,
            high: intermediate_rep.high.into_iter().next().ok_or_else(|| "high missing in SeverityGroupCounts".to_string())?,
            medium: intermediate_rep.medium.into_iter().next().ok_or_else(|| "medium missing in SeverityGroupCounts".to_string())?,
            low: intermediate_rep.low.into_iter().next().ok_or_else(|| "low missing in SeverityGroupCounts".to_string())?,
            negligible: intermediate_rep.negligible.into_iter().next().ok_or_else(|| "negligible missing in SeverityGroupCounts".to_string())?,
            unrated: intermediate_rep.unrated.into_iter().next().ok_or_else(|| "unrated missing in SeverityGroupCounts".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<SeverityGroupCounts> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<SeverityGroupCounts>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<SeverityGroupCounts>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for SeverityGroupCounts - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<SeverityGroupCounts> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <SeverityGroupCounts as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into SeverityGroupCounts - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct SignIn {
    #[serde(rename = "username")]
    #[validate(
            length(max = 256),
          custom(function = "check_xss_string"),
    )]
    pub username: String,

    #[serde(rename = "password")]
    #[validate(
            length(max = 1024),
          custom(function = "check_xss_string"),
    )]
    pub password: String,

}



impl SignIn {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(username: String, password: String, ) -> SignIn {
        SignIn {
 username,
 password,
        }
    }
}

/// Converts the SignIn value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for SignIn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("username".to_string()),
            Some(self.username.to_string()),


            Some("password".to_string()),
            Some(self.password.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a SignIn value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for SignIn {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub username: Vec<String>,
            pub password: Vec<String>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing SignIn".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "username" => intermediate_rep.username.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "password" => intermediate_rep.password.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing SignIn".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(SignIn {
            username: intermediate_rep.username.into_iter().next().ok_or_else(|| "username missing in SignIn".to_string())?,
            password: intermediate_rep.password.into_iter().next().ok_or_else(|| "password missing in SignIn".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<SignIn> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<SignIn>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<SignIn>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for SignIn - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<SignIn> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <SignIn as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into SignIn - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct SignInLimitsConfig {
    #[serde(rename = "username_failures")]
    pub username_failures: i64,

    #[serde(rename = "username_window_seconds")]
    pub username_window_seconds: i64,

    #[serde(rename = "username_block_seconds")]
    pub username_block_seconds: i64,

    #[serde(rename = "address_attempts")]
    pub address_attempts: i64,

    #[serde(rename = "address_window_seconds")]
    pub address_window_seconds: i64,

}



impl SignInLimitsConfig {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(username_failures: i64, username_window_seconds: i64, username_block_seconds: i64, address_attempts: i64, address_window_seconds: i64, ) -> SignInLimitsConfig {
        SignInLimitsConfig {
 username_failures,
 username_window_seconds,
 username_block_seconds,
 address_attempts,
 address_window_seconds,
        }
    }
}

/// Converts the SignInLimitsConfig value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for SignInLimitsConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("username_failures".to_string()),
            Some(self.username_failures.to_string()),


            Some("username_window_seconds".to_string()),
            Some(self.username_window_seconds.to_string()),


            Some("username_block_seconds".to_string()),
            Some(self.username_block_seconds.to_string()),


            Some("address_attempts".to_string()),
            Some(self.address_attempts.to_string()),


            Some("address_window_seconds".to_string()),
            Some(self.address_window_seconds.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a SignInLimitsConfig value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for SignInLimitsConfig {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub username_failures: Vec<i64>,
            pub username_window_seconds: Vec<i64>,
            pub username_block_seconds: Vec<i64>,
            pub address_attempts: Vec<i64>,
            pub address_window_seconds: Vec<i64>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing SignInLimitsConfig".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "username_failures" => intermediate_rep.username_failures.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "username_window_seconds" => intermediate_rep.username_window_seconds.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "username_block_seconds" => intermediate_rep.username_block_seconds.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "address_attempts" => intermediate_rep.address_attempts.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "address_window_seconds" => intermediate_rep.address_window_seconds.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing SignInLimitsConfig".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(SignInLimitsConfig {
            username_failures: intermediate_rep.username_failures.into_iter().next().ok_or_else(|| "username_failures missing in SignInLimitsConfig".to_string())?,
            username_window_seconds: intermediate_rep.username_window_seconds.into_iter().next().ok_or_else(|| "username_window_seconds missing in SignInLimitsConfig".to_string())?,
            username_block_seconds: intermediate_rep.username_block_seconds.into_iter().next().ok_or_else(|| "username_block_seconds missing in SignInLimitsConfig".to_string())?,
            address_attempts: intermediate_rep.address_attempts.into_iter().next().ok_or_else(|| "address_attempts missing in SignInLimitsConfig".to_string())?,
            address_window_seconds: intermediate_rep.address_window_seconds.into_iter().next().ok_or_else(|| "address_window_seconds missing in SignInLimitsConfig".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<SignInLimitsConfig> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<SignInLimitsConfig>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<SignInLimitsConfig>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for SignInLimitsConfig - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<SignInLimitsConfig> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <SignInLimitsConfig as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into SignInLimitsConfig - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The fleet-wide signature policy: the signers whose signatures Armoury trusts. `source` is `helm` when the Helm list `control-plane.signatures.trustedSigners` sets it (read-only), else `settings`. Version 0 has no signer: nothing is checked.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct SignaturePolicy {
    #[serde(rename = "version")]
    pub version: i64,

    /// Note: inline enums are not fully supported by openapi-generator
    #[serde(rename = "source")]
          #[validate(custom(function = "check_xss_string"))]
    pub source: String,

    #[serde(rename = "signers")]
          #[validate(nested)]
    pub signers: Vec<models::Signer>,

    #[serde(rename = "changed_at")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub changed_at: Option<jiff::Timestamp>,

    /// The user name of the admin who saved it; absent for a Helm version.
    #[serde(rename = "changed_by")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub changed_by: Option<String>,

}



impl SignaturePolicy {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(version: i64, source: String, signers: Vec<models::Signer>, ) -> SignaturePolicy {
        SignaturePolicy {
 version,
 source,
 signers,
 changed_at: None,
 changed_by: None,
        }
    }
}

/// Converts the SignaturePolicy value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for SignaturePolicy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("version".to_string()),
            Some(self.version.to_string()),


            Some("source".to_string()),
            Some(self.source.to_string()),

            // Skipping signers in query parameter serialization

            // Skipping changed_at in query parameter serialization


            self.changed_by.as_ref().map(|changed_by| {
                [
                    "changed_by".to_string(),
                    changed_by.to_string(),
                ].join(",")
            }),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a SignaturePolicy value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for SignaturePolicy {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub version: Vec<i64>,
            pub source: Vec<String>,
            pub signers: Vec<Vec<models::Signer>>,
            pub changed_at: Vec<jiff::Timestamp>,
            pub changed_by: Vec<String>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing SignaturePolicy".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "version" => intermediate_rep.version.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "source" => intermediate_rep.source.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    "signers" => return std::result::Result::Err("Parsing a container in this style is not supported in SignaturePolicy".to_string()),
                    #[allow(clippy::redundant_clone)]
                    "changed_at" => intermediate_rep.changed_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "changed_by" => intermediate_rep.changed_by.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing SignaturePolicy".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(SignaturePolicy {
            version: intermediate_rep.version.into_iter().next().ok_or_else(|| "version missing in SignaturePolicy".to_string())?,
            source: intermediate_rep.source.into_iter().next().ok_or_else(|| "source missing in SignaturePolicy".to_string())?,
            signers: intermediate_rep.signers.into_iter().next().ok_or_else(|| "signers missing in SignaturePolicy".to_string())?,
            changed_at: intermediate_rep.changed_at.into_iter().next(),
            changed_by: intermediate_rep.changed_by.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<SignaturePolicy> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<SignaturePolicy>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<SignaturePolicy>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for SignaturePolicy - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<SignaturePolicy> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <SignaturePolicy as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into SignaturePolicy - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The full signer list that replaces the policy `version`, the current one.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct SignaturePolicyInput {
    #[serde(rename = "version")]
    pub version: i64,

    #[serde(rename = "signers")]
    #[validate(
            length(max = 100),
          nested,
    )]
    pub signers: Vec<models::Signer>,

}



impl SignaturePolicyInput {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(version: i64, signers: Vec<models::Signer>, ) -> SignaturePolicyInput {
        SignaturePolicyInput {
 version,
 signers,
        }
    }
}

/// Converts the SignaturePolicyInput value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for SignaturePolicyInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("version".to_string()),
            Some(self.version.to_string()),

            // Skipping signers in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a SignaturePolicyInput value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for SignaturePolicyInput {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub version: Vec<i64>,
            pub signers: Vec<Vec<models::Signer>>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing SignaturePolicyInput".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "version" => intermediate_rep.version.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    "signers" => return std::result::Result::Err("Parsing a container in this style is not supported in SignaturePolicyInput".to_string()),
                    _ => return std::result::Result::Err("Unexpected key while parsing SignaturePolicyInput".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(SignaturePolicyInput {
            version: intermediate_rep.version.into_iter().next().ok_or_else(|| "version missing in SignaturePolicyInput".to_string())?,
            signers: intermediate_rep.signers.into_iter().next().ok_or_else(|| "signers missing in SignaturePolicyInput".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<SignaturePolicyInput> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<SignaturePolicyInput>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<SignaturePolicyInput>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for SignaturePolicyInput - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<SignaturePolicyInput> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <SignaturePolicyInput as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into SignaturePolicyInput - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// A trusted signer: `key`, an ECDSA P-256 PEM public key (`public_key`; the answer adds its `sha256:` `fingerprint`), or `keyless`, an exact OIDC `issuer` and certificate `subject`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct Signer {
    /// Note: inline enums are not fully supported by openapi-generator
    #[serde(rename = "kind")]
          #[validate(custom(function = "check_xss_string"))]
    pub kind: String,

    #[serde(rename = "public_key")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub public_key: Option<String>,

    #[serde(rename = "fingerprint")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub fingerprint: Option<String>,

    #[serde(rename = "issuer")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub issuer: Option<String>,

    #[serde(rename = "subject")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub subject: Option<String>,

}



impl Signer {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(kind: String, ) -> Signer {
        Signer {
 kind,
 public_key: None,
 fingerprint: None,
 issuer: None,
 subject: None,
        }
    }
}

/// Converts the Signer value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for Signer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("kind".to_string()),
            Some(self.kind.to_string()),


            self.public_key.as_ref().map(|public_key| {
                [
                    "public_key".to_string(),
                    public_key.to_string(),
                ].join(",")
            }),


            self.fingerprint.as_ref().map(|fingerprint| {
                [
                    "fingerprint".to_string(),
                    fingerprint.to_string(),
                ].join(",")
            }),


            self.issuer.as_ref().map(|issuer| {
                [
                    "issuer".to_string(),
                    issuer.to_string(),
                ].join(",")
            }),


            self.subject.as_ref().map(|subject| {
                [
                    "subject".to_string(),
                    subject.to_string(),
                ].join(",")
            }),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a Signer value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for Signer {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub kind: Vec<String>,
            pub public_key: Vec<String>,
            pub fingerprint: Vec<String>,
            pub issuer: Vec<String>,
            pub subject: Vec<String>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing Signer".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "kind" => intermediate_rep.kind.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "public_key" => intermediate_rep.public_key.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "fingerprint" => intermediate_rep.fingerprint.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "issuer" => intermediate_rep.issuer.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "subject" => intermediate_rep.subject.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing Signer".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(Signer {
            kind: intermediate_rep.kind.into_iter().next().ok_or_else(|| "kind missing in Signer".to_string())?,
            public_key: intermediate_rep.public_key.into_iter().next(),
            fingerprint: intermediate_rep.fingerprint.into_iter().next(),
            issuer: intermediate_rep.issuer.into_iter().next(),
            subject: intermediate_rep.subject.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<Signer> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<Signer>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<Signer>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for Signer - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<Signer> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <Signer as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into Signer - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// Storage health of the shared Postgres (R9); `healthz` stays the liveness probe.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct StorageHealth {
    /// `warning` when `warnings` is not empty.
    /// Note: inline enums are not fully supported by openapi-generator
    #[serde(rename = "status")]
          #[validate(custom(function = "check_xss_string"))]
    pub status: String,

    #[serde(rename = "warnings")]
          #[validate(nested)]
    pub warnings: Vec<models::HealthWarning>,

    #[serde(rename = "storage")]
          #[validate(nested)]
    pub storage: models::StorageSizes,

}



impl StorageHealth {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(status: String, warnings: Vec<models::HealthWarning>, storage: models::StorageSizes, ) -> StorageHealth {
        StorageHealth {
 status,
 warnings,
 storage,
        }
    }
}

/// Converts the StorageHealth value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for StorageHealth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("status".to_string()),
            Some(self.status.to_string()),

            // Skipping warnings in query parameter serialization

            // Skipping storage in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a StorageHealth value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for StorageHealth {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub status: Vec<String>,
            pub warnings: Vec<Vec<models::HealthWarning>>,
            pub storage: Vec<models::StorageSizes>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing StorageHealth".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "status" => intermediate_rep.status.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    "warnings" => return std::result::Result::Err("Parsing a container in this style is not supported in StorageHealth".to_string()),
                    #[allow(clippy::redundant_clone)]
                    "storage" => intermediate_rep.storage.push(<models::StorageSizes as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing StorageHealth".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(StorageHealth {
            status: intermediate_rep.status.into_iter().next().ok_or_else(|| "status missing in StorageHealth".to_string())?,
            warnings: intermediate_rep.warnings.into_iter().next().ok_or_else(|| "warnings missing in StorageHealth".to_string())?,
            storage: intermediate_rep.storage.into_iter().next().ok_or_else(|| "storage missing in StorageHealth".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<StorageHealth> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<StorageHealth>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<StorageHealth>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for StorageHealth - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<StorageHealth> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <StorageHealth as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into StorageHealth - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct StorageSizes {
    #[serde(rename = "ledger_bytes")]
    pub ledger_bytes: i64,

    /// All history tables together.
    #[serde(rename = "history_bytes")]
    pub history_bytes: i64,

    /// `pg_database_size` of the Armoury database.
    #[serde(rename = "database_bytes")]
    pub database_bytes: i64,

    /// The bundled database volume, or the external budget; absent when unknown.
    #[serde(rename = "capacity_bytes")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub capacity_bytes: Option<i64>,

    /// `database_bytes` as a percentage of `capacity_bytes`; absent when the capacity is unknown.
    #[serde(rename = "used_percent")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub used_percent: Option<f64>,

    /// Why the headroom is unknown, for example `no budget set — headroom unknown`.
    #[serde(rename = "note")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub note: Option<String>,

}



impl StorageSizes {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(ledger_bytes: i64, history_bytes: i64, database_bytes: i64, ) -> StorageSizes {
        StorageSizes {
 ledger_bytes,
 history_bytes,
 database_bytes,
 capacity_bytes: None,
 used_percent: None,
 note: None,
        }
    }
}

/// Converts the StorageSizes value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for StorageSizes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("ledger_bytes".to_string()),
            Some(self.ledger_bytes.to_string()),


            Some("history_bytes".to_string()),
            Some(self.history_bytes.to_string()),


            Some("database_bytes".to_string()),
            Some(self.database_bytes.to_string()),


            self.capacity_bytes.as_ref().map(|capacity_bytes| {
                [
                    "capacity_bytes".to_string(),
                    capacity_bytes.to_string(),
                ].join(",")
            }),


            self.used_percent.as_ref().map(|used_percent| {
                [
                    "used_percent".to_string(),
                    used_percent.to_string(),
                ].join(",")
            }),


            self.note.as_ref().map(|note| {
                [
                    "note".to_string(),
                    note.to_string(),
                ].join(",")
            }),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a StorageSizes value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for StorageSizes {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub ledger_bytes: Vec<i64>,
            pub history_bytes: Vec<i64>,
            pub database_bytes: Vec<i64>,
            pub capacity_bytes: Vec<i64>,
            pub used_percent: Vec<f64>,
            pub note: Vec<String>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing StorageSizes".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "ledger_bytes" => intermediate_rep.ledger_bytes.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "history_bytes" => intermediate_rep.history_bytes.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "database_bytes" => intermediate_rep.database_bytes.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "capacity_bytes" => intermediate_rep.capacity_bytes.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "used_percent" => intermediate_rep.used_percent.push(<f64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "note" => intermediate_rep.note.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing StorageSizes".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(StorageSizes {
            ledger_bytes: intermediate_rep.ledger_bytes.into_iter().next().ok_or_else(|| "ledger_bytes missing in StorageSizes".to_string())?,
            history_bytes: intermediate_rep.history_bytes.into_iter().next().ok_or_else(|| "history_bytes missing in StorageSizes".to_string())?,
            database_bytes: intermediate_rep.database_bytes.into_iter().next().ok_or_else(|| "database_bytes missing in StorageSizes".to_string())?,
            capacity_bytes: intermediate_rep.capacity_bytes.into_iter().next(),
            used_percent: intermediate_rep.used_percent.into_iter().next(),
            note: intermediate_rep.note.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<StorageSizes> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<StorageSizes>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<StorageSizes>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for StorageSizes - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<StorageSizes> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <StorageSizes as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into StorageSizes - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// Enumeration of values.
/// Since this enum's variants do not hold data, we can easily define them as `#[repr(C)]`
/// which helps with FFI.
#[allow(non_camel_case_types, clippy::large_enum_variant)]
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "conversion", derive(frunk_enum_derive::LabelledGenericEnum))]
pub enum Theme {
    #[serde(rename = "light")]
    Light,
    #[serde(rename = "dark")]
    Dark,
}

impl validator::Validate for Theme
{
    fn validate(&self) -> std::result::Result<(), validator::ValidationErrors> {
        std::result::Result::Ok(())
    }
}

impl std::fmt::Display for Theme {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            Theme::Light => write!(f, "light"),
            Theme::Dark => write!(f, "dark"),
        }
    }
}

impl std::str::FromStr for Theme {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "light" => std::result::Result::Ok(Theme::Light),
            "dark" => std::result::Result::Ok(Theme::Dark),
            _ => std::result::Result::Err(format!(r#"Value not valid: {s}"#)),
        }
    }
}


/// The open finding groups at one point in time.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct TrendPoint {
    #[serde(rename = "at")]
    pub at: jiff::Timestamp,

    /// The finding groups open at `at`.
    #[serde(rename = "open")]
    pub open: i64,

}



impl TrendPoint {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(at: jiff::Timestamp, open: i64, ) -> TrendPoint {
        TrendPoint {
 at,
 open,
        }
    }
}

/// Converts the TrendPoint value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for TrendPoint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping at in query parameter serialization


            Some("open".to_string()),
            Some(self.open.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a TrendPoint value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for TrendPoint {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub at: Vec<jiff::Timestamp>,
            pub open: Vec<i64>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing TrendPoint".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "at" => intermediate_rep.at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "open" => intermediate_rep.open.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing TrendPoint".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(TrendPoint {
            at: intermediate_rep.at.into_iter().next().ok_or_else(|| "at missing in TrendPoint".to_string())?,
            open: intermediate_rep.open.into_iter().next().ok_or_else(|| "open missing in TrendPoint".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<TrendPoint> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<TrendPoint>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<TrendPoint>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for TrendPoint - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<TrendPoint> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <TrendPoint as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into TrendPoint - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// One recorded decision; it never changes.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct TriageDecision {
    /// A UUIDv7, the ID of the decision's evidence ledger entry.
    #[serde(rename = "id")]
    pub id: uuid::Uuid,

    #[serde(rename = "status")]
          #[validate(nested)]
    pub status: models::DecisionStatus,

    /// As the author wrote it; absent when a `fix_planned` decision has none.
    #[serde(rename = "justification")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub justification: Option<String>,

    #[serde(rename = "scope")]
          #[validate(nested)]
    pub scope: models::DecisionScope,

    /// The software that the decision covers; `artifact` only.
    #[serde(rename = "artifact_id")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub artifact_id: Option<uuid::Uuid>,

    /// The name and version that this software has now; `artifact` only.
    #[serde(rename = "software")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub software: Option<models::FindingPlace>,

    /// The key ID that the decision was made on; it stays attached to the finding group when the key ID changes.
    #[serde(rename = "vulnerability_id")]
          #[validate(custom(function = "check_xss_string"))]
    pub vulnerability_id: String,

    /// The user name of the person who recorded it.
    #[serde(rename = "author")]
          #[validate(custom(function = "check_xss_string"))]
    pub author: String,

    #[serde(rename = "decided_at")]
    pub decided_at: jiff::Timestamp,

}



impl TriageDecision {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(id: uuid::Uuid, status: models::DecisionStatus, scope: models::DecisionScope, vulnerability_id: String, author: String, decided_at: jiff::Timestamp, ) -> TriageDecision {
        TriageDecision {
 id,
 status,
 justification: None,
 scope,
 artifact_id: None,
 software: None,
 vulnerability_id,
 author,
 decided_at,
        }
    }
}

/// Converts the TriageDecision value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for TriageDecision {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping id in query parameter serialization

            // Skipping status in query parameter serialization


            self.justification.as_ref().map(|justification| {
                [
                    "justification".to_string(),
                    justification.to_string(),
                ].join(",")
            }),

            // Skipping scope in query parameter serialization

            // Skipping artifact_id in query parameter serialization

            // Skipping software in query parameter serialization


            Some("vulnerability_id".to_string()),
            Some(self.vulnerability_id.to_string()),


            Some("author".to_string()),
            Some(self.author.to_string()),

            // Skipping decided_at in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a TriageDecision value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for TriageDecision {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub id: Vec<uuid::Uuid>,
            pub status: Vec<models::DecisionStatus>,
            pub justification: Vec<String>,
            pub scope: Vec<models::DecisionScope>,
            pub artifact_id: Vec<uuid::Uuid>,
            pub software: Vec<models::FindingPlace>,
            pub vulnerability_id: Vec<String>,
            pub author: Vec<String>,
            pub decided_at: Vec<jiff::Timestamp>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing TriageDecision".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "id" => intermediate_rep.id.push(<uuid::Uuid as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "status" => intermediate_rep.status.push(<models::DecisionStatus as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "justification" => intermediate_rep.justification.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "scope" => intermediate_rep.scope.push(<models::DecisionScope as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "artifact_id" => intermediate_rep.artifact_id.push(<uuid::Uuid as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "software" => intermediate_rep.software.push(<models::FindingPlace as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "vulnerability_id" => intermediate_rep.vulnerability_id.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "author" => intermediate_rep.author.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "decided_at" => intermediate_rep.decided_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing TriageDecision".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(TriageDecision {
            id: intermediate_rep.id.into_iter().next().ok_or_else(|| "id missing in TriageDecision".to_string())?,
            status: intermediate_rep.status.into_iter().next().ok_or_else(|| "status missing in TriageDecision".to_string())?,
            justification: intermediate_rep.justification.into_iter().next(),
            scope: intermediate_rep.scope.into_iter().next().ok_or_else(|| "scope missing in TriageDecision".to_string())?,
            artifact_id: intermediate_rep.artifact_id.into_iter().next(),
            software: intermediate_rep.software.into_iter().next(),
            vulnerability_id: intermediate_rep.vulnerability_id.into_iter().next().ok_or_else(|| "vulnerability_id missing in TriageDecision".to_string())?,
            author: intermediate_rep.author.into_iter().next().ok_or_else(|| "author missing in TriageDecision".to_string())?,
            decided_at: intermediate_rep.decided_at.into_iter().next().ok_or_else(|| "decided_at missing in TriageDecision".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<TriageDecision> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<TriageDecision>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<TriageDecision>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for TriageDecision - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<TriageDecision> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <TriageDecision as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into TriageDecision - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// A decision to record; another field refuses it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
#[serde(deny_unknown_fields)]
pub struct TriageDecisionInput {
    #[serde(rename = "status")]
          #[validate(nested)]
    pub status: models::DecisionStatus,

    /// Why; required for `not_affected`, `mitigated` and `accepted`. Stored as written, without the outer whitespace, which the limit does not count; null or blank is none.
    #[serde(rename = "justification")]
    #[validate(
            length(max = 4000),
          custom(function = "check_xss_string"),
    )]
    #[serde(skip_serializing_if="Option::is_none")]
    pub justification: Option<String>,

    /// `all_places` when omitted.
    #[serde(rename = "scope")]
          #[validate(nested)]
    #[serde(skip_serializing_if="Option::is_none")]
    pub scope: Option<models::DecisionScope>,

    /// The piece of software that the decision covers; it must have the finding now. Required for the scope `artifact`, refused for any other.
    #[serde(rename = "artifact_id")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub artifact_id: Option<uuid::Uuid>,

    /// The ID of the decision of the same scope that the author saw (`decision` of the finding group, or for `artifact` that of the place), or null when there was none. When another one applies by then, nothing is stored (409). Absent: no check.
    #[serde(rename = "supersedes")]
    #[serde(deserialize_with = "deserialize_optional_nullable")]
    #[serde(default = "default_optional_nullable")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub supersedes: Option<Nullable<uuid::Uuid>>,

}



impl TriageDecisionInput {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(status: models::DecisionStatus, ) -> TriageDecisionInput {
        TriageDecisionInput {
 status,
 justification: None,
 scope: None,
 artifact_id: None,
 supersedes: None,
        }
    }
}

/// Converts the TriageDecisionInput value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for TriageDecisionInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping status in query parameter serialization


            self.justification.as_ref().map(|justification| {
                [
                    "justification".to_string(),
                    justification.to_string(),
                ].join(",")
            }),

            // Skipping scope in query parameter serialization

            // Skipping artifact_id in query parameter serialization

            // Skipping supersedes in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a TriageDecisionInput value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for TriageDecisionInput {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub status: Vec<models::DecisionStatus>,
            pub justification: Vec<String>,
            pub scope: Vec<models::DecisionScope>,
            pub artifact_id: Vec<uuid::Uuid>,
            pub supersedes: Vec<uuid::Uuid>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing TriageDecisionInput".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "status" => intermediate_rep.status.push(<models::DecisionStatus as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "justification" => intermediate_rep.justification.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "scope" => intermediate_rep.scope.push(<models::DecisionScope as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "artifact_id" => intermediate_rep.artifact_id.push(<uuid::Uuid as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    "supersedes" => return std::result::Result::Err("Parsing a nullable type in this style is not supported in TriageDecisionInput".to_string()),
                    _ => return std::result::Result::Err("Unexpected key while parsing TriageDecisionInput".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(TriageDecisionInput {
            status: intermediate_rep.status.into_iter().next().ok_or_else(|| "status missing in TriageDecisionInput".to_string())?,
            justification: intermediate_rep.justification.into_iter().next(),
            scope: intermediate_rep.scope.into_iter().next(),
            artifact_id: intermediate_rep.artifact_id.into_iter().next(),
            supersedes: std::result::Result::Err("Nullable types not supported in TriageDecisionInput".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<TriageDecisionInput> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<TriageDecisionInput>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<TriageDecisionInput>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for TriageDecisionInput - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<TriageDecisionInput> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <TriageDecisionInput as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into TriageDecisionInput - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// A review status; `untriaged` until a person records a decision.
/// Enumeration of values.
/// Since this enum's variants do not hold data, we can easily define them as `#[repr(C)]`
/// which helps with FFI.
#[allow(non_camel_case_types, clippy::large_enum_variant)]
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "conversion", derive(frunk_enum_derive::LabelledGenericEnum))]
pub enum TriageStatus {
    #[serde(rename = "untriaged")]
    Untriaged,
    #[serde(rename = "not_affected")]
    NotAffected,
    #[serde(rename = "mitigated")]
    Mitigated,
    #[serde(rename = "accepted")]
    Accepted,
    #[serde(rename = "fix_planned")]
    FixPlanned,
}

impl validator::Validate for TriageStatus
{
    fn validate(&self) -> std::result::Result<(), validator::ValidationErrors> {
        std::result::Result::Ok(())
    }
}

impl std::fmt::Display for TriageStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            TriageStatus::Untriaged => write!(f, "untriaged"),
            TriageStatus::NotAffected => write!(f, "not_affected"),
            TriageStatus::Mitigated => write!(f, "mitigated"),
            TriageStatus::Accepted => write!(f, "accepted"),
            TriageStatus::FixPlanned => write!(f, "fix_planned"),
        }
    }
}

impl std::str::FromStr for TriageStatus {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "untriaged" => std::result::Result::Ok(TriageStatus::Untriaged),
            "not_affected" => std::result::Result::Ok(TriageStatus::NotAffected),
            "mitigated" => std::result::Result::Ok(TriageStatus::Mitigated),
            "accepted" => std::result::Result::Ok(TriageStatus::Accepted),
            "fix_planned" => std::result::Result::Ok(TriageStatus::FixPlanned),
            _ => std::result::Result::Err(format!(r#"Value not valid: {s}"#)),
        }
    }
}


/// The finding groups with any place in each status, so one can count in more than one status. With `artifact_id`, `page.matching` counts each one time, by its status at that artifact.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct TriageStatusCounts {
    #[serde(rename = "untriaged")]
    pub untriaged: i64,

    #[serde(rename = "not_affected")]
    pub not_affected: i64,

    #[serde(rename = "mitigated")]
    pub mitigated: i64,

    #[serde(rename = "accepted")]
    pub accepted: i64,

    #[serde(rename = "fix_planned")]
    pub fix_planned: i64,

}



impl TriageStatusCounts {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(untriaged: i64, not_affected: i64, mitigated: i64, accepted: i64, fix_planned: i64, ) -> TriageStatusCounts {
        TriageStatusCounts {
 untriaged,
 not_affected,
 mitigated,
 accepted,
 fix_planned,
        }
    }
}

/// Converts the TriageStatusCounts value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for TriageStatusCounts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("untriaged".to_string()),
            Some(self.untriaged.to_string()),


            Some("not_affected".to_string()),
            Some(self.not_affected.to_string()),


            Some("mitigated".to_string()),
            Some(self.mitigated.to_string()),


            Some("accepted".to_string()),
            Some(self.accepted.to_string()),


            Some("fix_planned".to_string()),
            Some(self.fix_planned.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a TriageStatusCounts value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for TriageStatusCounts {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub untriaged: Vec<i64>,
            pub not_affected: Vec<i64>,
            pub mitigated: Vec<i64>,
            pub accepted: Vec<i64>,
            pub fix_planned: Vec<i64>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing TriageStatusCounts".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "untriaged" => intermediate_rep.untriaged.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "not_affected" => intermediate_rep.not_affected.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "mitigated" => intermediate_rep.mitigated.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "accepted" => intermediate_rep.accepted.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "fix_planned" => intermediate_rep.fix_planned.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing TriageStatusCounts".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(TriageStatusCounts {
            untriaged: intermediate_rep.untriaged.into_iter().next().ok_or_else(|| "untriaged missing in TriageStatusCounts".to_string())?,
            not_affected: intermediate_rep.not_affected.into_iter().next().ok_or_else(|| "not_affected missing in TriageStatusCounts".to_string())?,
            mitigated: intermediate_rep.mitigated.into_iter().next().ok_or_else(|| "mitigated missing in TriageStatusCounts".to_string())?,
            accepted: intermediate_rep.accepted.into_iter().next().ok_or_else(|| "accepted missing in TriageStatusCounts".to_string())?,
            fix_planned: intermediate_rep.fix_planned.into_iter().next().ok_or_else(|| "fix_planned missing in TriageStatusCounts".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<TriageStatusCounts> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<TriageStatusCounts>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<TriageStatusCounts>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for TriageStatusCounts - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<TriageStatusCounts> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <TriageStatusCounts as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into TriageStatusCounts - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The signed-in user.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct User {
    #[serde(rename = "username")]
          #[validate(custom(function = "check_xss_string"))]
    pub username: String,

    #[serde(rename = "role")]
          #[validate(nested)]
    pub role: models::Role,

}



impl User {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(username: String, role: models::Role, ) -> User {
        User {
 username,
 role,
        }
    }
}

/// Converts the User value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for User {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("username".to_string()),
            Some(self.username.to_string()),

            // Skipping role in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a User value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for User {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub username: Vec<String>,
            pub role: Vec<models::Role>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing User".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "username" => intermediate_rep.username.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "role" => intermediate_rep.role.push(<models::Role as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing User".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(User {
            username: intermediate_rep.username.into_iter().next().ok_or_else(|| "username missing in User".to_string())?,
            role: intermediate_rep.role.into_iter().next().ok_or_else(|| "role missing in User".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<User> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<User>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<User>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for User - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<User> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <User as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into User - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// What a vendor says now about a finding group, at the places that the statement covers. Display-only: it never sets a status, a count, a filter match or Needs attention.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct VendorClaim {
    #[serde(rename = "vendor")]
          #[validate(custom(function = "check_xss_string"))]
    pub vendor: String,

    #[serde(rename = "status")]
          #[validate(nested)]
    pub status: models::VendorStatus,

    /// The vendor's own word, for example `false_positive` or `exploitable`.
    #[serde(rename = "stated_status")]
          #[validate(custom(function = "check_xss_string"))]
    pub stated_status: String,

    /// The format's code for the reason, for example `vulnerable_code_not_present`.
    #[serde(rename = "justification")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub justification: Option<String>,

    /// The vendor's own text, unchanged.
    #[serde(rename = "text")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub text: Option<String>,

    /// The ID that the vendor names; it can be another alias than the key ID.
    #[serde(rename = "vulnerability_id")]
          #[validate(custom(function = "check_xss_string"))]
    pub vulnerability_id: String,

    /// The statement's own time, else the document's; the import's without one, or when it is later than the import.
    #[serde(rename = "stated_at")]
    pub stated_at: jiff::Timestamp,

    #[serde(rename = "document")]
          #[validate(nested)]
    pub document: models::VexDocument,

    #[serde(rename = "rule")]
          #[validate(nested)]
    pub rule: models::VexMatchRule,

    /// The places of the finding group that this claim covers.
    #[serde(rename = "places")]
    pub places: i64,

}



impl VendorClaim {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(vendor: String, status: models::VendorStatus, stated_status: String, vulnerability_id: String, stated_at: jiff::Timestamp, document: models::VexDocument, rule: models::VexMatchRule, places: i64, ) -> VendorClaim {
        VendorClaim {
 vendor,
 status,
 stated_status,
 justification: None,
 text: None,
 vulnerability_id,
 stated_at,
 document,
 rule,
 places,
        }
    }
}

/// Converts the VendorClaim value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for VendorClaim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("vendor".to_string()),
            Some(self.vendor.to_string()),

            // Skipping status in query parameter serialization


            Some("stated_status".to_string()),
            Some(self.stated_status.to_string()),


            self.justification.as_ref().map(|justification| {
                [
                    "justification".to_string(),
                    justification.to_string(),
                ].join(",")
            }),


            self.text.as_ref().map(|text| {
                [
                    "text".to_string(),
                    text.to_string(),
                ].join(",")
            }),


            Some("vulnerability_id".to_string()),
            Some(self.vulnerability_id.to_string()),

            // Skipping stated_at in query parameter serialization

            // Skipping document in query parameter serialization

            // Skipping rule in query parameter serialization


            Some("places".to_string()),
            Some(self.places.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a VendorClaim value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for VendorClaim {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub vendor: Vec<String>,
            pub status: Vec<models::VendorStatus>,
            pub stated_status: Vec<String>,
            pub justification: Vec<String>,
            pub text: Vec<String>,
            pub vulnerability_id: Vec<String>,
            pub stated_at: Vec<jiff::Timestamp>,
            pub document: Vec<models::VexDocument>,
            pub rule: Vec<models::VexMatchRule>,
            pub places: Vec<i64>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing VendorClaim".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "vendor" => intermediate_rep.vendor.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "status" => intermediate_rep.status.push(<models::VendorStatus as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "stated_status" => intermediate_rep.stated_status.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "justification" => intermediate_rep.justification.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "text" => intermediate_rep.text.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "vulnerability_id" => intermediate_rep.vulnerability_id.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "stated_at" => intermediate_rep.stated_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "document" => intermediate_rep.document.push(<models::VexDocument as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "rule" => intermediate_rep.rule.push(<models::VexMatchRule as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "places" => intermediate_rep.places.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing VendorClaim".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(VendorClaim {
            vendor: intermediate_rep.vendor.into_iter().next().ok_or_else(|| "vendor missing in VendorClaim".to_string())?,
            status: intermediate_rep.status.into_iter().next().ok_or_else(|| "status missing in VendorClaim".to_string())?,
            stated_status: intermediate_rep.stated_status.into_iter().next().ok_or_else(|| "stated_status missing in VendorClaim".to_string())?,
            justification: intermediate_rep.justification.into_iter().next(),
            text: intermediate_rep.text.into_iter().next(),
            vulnerability_id: intermediate_rep.vulnerability_id.into_iter().next().ok_or_else(|| "vulnerability_id missing in VendorClaim".to_string())?,
            stated_at: intermediate_rep.stated_at.into_iter().next().ok_or_else(|| "stated_at missing in VendorClaim".to_string())?,
            document: intermediate_rep.document.into_iter().next().ok_or_else(|| "document missing in VendorClaim".to_string())?,
            rule: intermediate_rep.rule.into_iter().next().ok_or_else(|| "rule missing in VendorClaim".to_string())?,
            places: intermediate_rep.places.into_iter().next().ok_or_else(|| "places missing in VendorClaim".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<VendorClaim> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<VendorClaim>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<VendorClaim>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for VendorClaim - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<VendorClaim> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <VendorClaim as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into VendorClaim - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// What a vendor says about a vulnerability in its product. It is never a review status: only a person's decision is.
/// Enumeration of values.
/// Since this enum's variants do not hold data, we can easily define them as `#[repr(C)]`
/// which helps with FFI.
#[allow(non_camel_case_types, clippy::large_enum_variant)]
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "conversion", derive(frunk_enum_derive::LabelledGenericEnum))]
pub enum VendorStatus {
    #[serde(rename = "not_affected")]
    NotAffected,
    #[serde(rename = "affected")]
    Affected,
    #[serde(rename = "fixed")]
    Fixed,
    #[serde(rename = "under_investigation")]
    UnderInvestigation,
}

impl validator::Validate for VendorStatus
{
    fn validate(&self) -> std::result::Result<(), validator::ValidationErrors> {
        std::result::Result::Ok(())
    }
}

impl std::fmt::Display for VendorStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            VendorStatus::NotAffected => write!(f, "not_affected"),
            VendorStatus::Affected => write!(f, "affected"),
            VendorStatus::Fixed => write!(f, "fixed"),
            VendorStatus::UnderInvestigation => write!(f, "under_investigation"),
        }
    }
}

impl std::str::FromStr for VendorStatus {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "not_affected" => std::result::Result::Ok(VendorStatus::NotAffected),
            "affected" => std::result::Result::Ok(VendorStatus::Affected),
            "fixed" => std::result::Result::Ok(VendorStatus::Fixed),
            "under_investigation" => std::result::Result::Ok(VendorStatus::UnderInvestigation),
            _ => std::result::Result::Err(format!(r#"Value not valid: {s}"#)),
        }
    }
}


/// One imported vendor VEX document; it never changes.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct VexDocument {
    #[serde(rename = "id")]
    pub id: uuid::Uuid,

    /// The author that the document names; Armoury does not check a signature.
    #[serde(rename = "vendor")]
          #[validate(custom(function = "check_xss_string"))]
    pub vendor: String,

    #[serde(rename = "format")]
          #[validate(nested)]
    pub format: models::VexFormat,

    /// The document's own ID (OpenVEX `@id`, CycloneDX `serialNumber`); absent when it has none.
    #[serde(rename = "document_id")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub document_id: Option<String>,

    /// The document's own version.
    #[serde(rename = "version")]
    pub version: i64,

    /// The document's own time; absent when it names none.
    #[serde(rename = "issued_at")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub issued_at: Option<jiff::Timestamp>,

    /// `sha256:<hex>` of the document as it was sent.
    #[serde(rename = "digest")]
          #[validate(custom(function = "check_xss_string"))]
    pub digest: String,

    #[serde(rename = "statements")]
    pub statements: i64,

    #[serde(rename = "imported_at")]
    pub imported_at: jiff::Timestamp,

    /// The user name of the person who imported it.
    #[serde(rename = "imported_by")]
          #[validate(custom(function = "check_xss_string"))]
    pub imported_by: String,

    /// The document that replaced this one; absent while its statements are current.
    #[serde(rename = "replaced_by")]
    #[serde(skip_serializing_if="Option::is_none")]
    pub replaced_by: Option<uuid::Uuid>,

}



impl VexDocument {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(id: uuid::Uuid, vendor: String, format: models::VexFormat, version: i64, digest: String, statements: i64, imported_at: jiff::Timestamp, imported_by: String, ) -> VexDocument {
        VexDocument {
 id,
 vendor,
 format,
 document_id: None,
 version,
 issued_at: None,
 digest,
 statements,
 imported_at,
 imported_by,
 replaced_by: None,
        }
    }
}

/// Converts the VexDocument value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for VexDocument {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping id in query parameter serialization


            Some("vendor".to_string()),
            Some(self.vendor.to_string()),

            // Skipping format in query parameter serialization


            self.document_id.as_ref().map(|document_id| {
                [
                    "document_id".to_string(),
                    document_id.to_string(),
                ].join(",")
            }),


            Some("version".to_string()),
            Some(self.version.to_string()),

            // Skipping issued_at in query parameter serialization


            Some("digest".to_string()),
            Some(self.digest.to_string()),


            Some("statements".to_string()),
            Some(self.statements.to_string()),

            // Skipping imported_at in query parameter serialization


            Some("imported_by".to_string()),
            Some(self.imported_by.to_string()),

            // Skipping replaced_by in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a VexDocument value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for VexDocument {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub id: Vec<uuid::Uuid>,
            pub vendor: Vec<String>,
            pub format: Vec<models::VexFormat>,
            pub document_id: Vec<String>,
            pub version: Vec<i64>,
            pub issued_at: Vec<jiff::Timestamp>,
            pub digest: Vec<String>,
            pub statements: Vec<i64>,
            pub imported_at: Vec<jiff::Timestamp>,
            pub imported_by: Vec<String>,
            pub replaced_by: Vec<uuid::Uuid>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing VexDocument".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "id" => intermediate_rep.id.push(<uuid::Uuid as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "vendor" => intermediate_rep.vendor.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "format" => intermediate_rep.format.push(<models::VexFormat as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "document_id" => intermediate_rep.document_id.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "version" => intermediate_rep.version.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "issued_at" => intermediate_rep.issued_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "digest" => intermediate_rep.digest.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "statements" => intermediate_rep.statements.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "imported_at" => intermediate_rep.imported_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "imported_by" => intermediate_rep.imported_by.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "replaced_by" => intermediate_rep.replaced_by.push(<uuid::Uuid as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing VexDocument".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(VexDocument {
            id: intermediate_rep.id.into_iter().next().ok_or_else(|| "id missing in VexDocument".to_string())?,
            vendor: intermediate_rep.vendor.into_iter().next().ok_or_else(|| "vendor missing in VexDocument".to_string())?,
            format: intermediate_rep.format.into_iter().next().ok_or_else(|| "format missing in VexDocument".to_string())?,
            document_id: intermediate_rep.document_id.into_iter().next(),
            version: intermediate_rep.version.into_iter().next().ok_or_else(|| "version missing in VexDocument".to_string())?,
            issued_at: intermediate_rep.issued_at.into_iter().next(),
            digest: intermediate_rep.digest.into_iter().next().ok_or_else(|| "digest missing in VexDocument".to_string())?,
            statements: intermediate_rep.statements.into_iter().next().ok_or_else(|| "statements missing in VexDocument".to_string())?,
            imported_at: intermediate_rep.imported_at.into_iter().next().ok_or_else(|| "imported_at missing in VexDocument".to_string())?,
            imported_by: intermediate_rep.imported_by.into_iter().next().ok_or_else(|| "imported_by missing in VexDocument".to_string())?,
            replaced_by: intermediate_rep.replaced_by.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<VexDocument> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<VexDocument>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<VexDocument>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for VexDocument - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<VexDocument> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <VexDocument as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into VexDocument - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The stored document and how many of its statements match the fleet now.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct VexDocumentImport {
    #[serde(rename = "document")]
          #[validate(nested)]
    pub document: models::VexDocument,

    /// The statements that match a piece of software in scope or a package in one.
    #[serde(rename = "matched")]
    pub matched: i64,

}



impl VexDocumentImport {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(document: models::VexDocument, matched: i64, ) -> VexDocumentImport {
        VexDocumentImport {
 document,
 matched,
        }
    }
}

/// Converts the VexDocumentImport value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for VexDocumentImport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping document in query parameter serialization


            Some("matched".to_string()),
            Some(self.matched.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a VexDocumentImport value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for VexDocumentImport {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub document: Vec<models::VexDocument>,
            pub matched: Vec<i64>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing VexDocumentImport".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "document" => intermediate_rep.document.push(<models::VexDocument as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "matched" => intermediate_rep.matched.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing VexDocumentImport".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(VexDocumentImport {
            document: intermediate_rep.document.into_iter().next().ok_or_else(|| "document missing in VexDocumentImport".to_string())?,
            matched: intermediate_rep.matched.into_iter().next().ok_or_else(|| "matched missing in VexDocumentImport".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<VexDocumentImport> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<VexDocumentImport>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<VexDocumentImport>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for VexDocumentImport - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<VexDocumentImport> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <VexDocumentImport as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into VexDocumentImport - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct VexDocumentList {
    #[serde(rename = "items")]
          #[validate(nested)]
    pub items: Vec<models::VexDocument>,

    #[serde(rename = "page")]
          #[validate(nested)]
    pub page: models::Page,

}



impl VexDocumentList {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(items: Vec<models::VexDocument>, page: models::Page, ) -> VexDocumentList {
        VexDocumentList {
 items,
 page,
        }
    }
}

/// Converts the VexDocumentList value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for VexDocumentList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping items in query parameter serialization

            // Skipping page in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a VexDocumentList value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for VexDocumentList {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub items: Vec<Vec<models::VexDocument>>,
            pub page: Vec<models::Page>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing VexDocumentList".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    "items" => return std::result::Result::Err("Parsing a container in this style is not supported in VexDocumentList".to_string()),
                    #[allow(clippy::redundant_clone)]
                    "page" => intermediate_rep.page.push(<models::Page as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing VexDocumentList".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(VexDocumentList {
            items: intermediate_rep.items.into_iter().next().ok_or_else(|| "items missing in VexDocumentList".to_string())?,
            page: intermediate_rep.page.into_iter().next().ok_or_else(|| "page missing in VexDocumentList".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<VexDocumentList> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<VexDocumentList>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<VexDocumentList>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for VexDocumentList - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<VexDocumentList> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <VexDocumentList as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into VexDocumentList - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// The VEX formats that Armoury writes and reads.
/// Enumeration of values.
/// Since this enum's variants do not hold data, we can easily define them as `#[repr(C)]`
/// which helps with FFI.
#[allow(non_camel_case_types, clippy::large_enum_variant)]
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "conversion", derive(frunk_enum_derive::LabelledGenericEnum))]
pub enum VexFormat {
    #[serde(rename = "openvex")]
    Openvex,
    #[serde(rename = "cyclonedx")]
    Cyclonedx,
}

impl validator::Validate for VexFormat
{
    fn validate(&self) -> std::result::Result<(), validator::ValidationErrors> {
        std::result::Result::Ok(())
    }
}

impl std::fmt::Display for VexFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            VexFormat::Openvex => write!(f, "openvex"),
            VexFormat::Cyclonedx => write!(f, "cyclonedx"),
        }
    }
}

impl std::str::FromStr for VexFormat {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "openvex" => std::result::Result::Ok(VexFormat::Openvex),
            "cyclonedx" => std::result::Result::Ok(VexFormat::Cyclonedx),
            _ => std::result::Result::Err(format!(r#"Value not valid: {s}"#)),
        }
    }
}


#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct VexMatch {
    #[serde(rename = "rule")]
          #[validate(nested)]
    pub rule: models::VexMatchRule,

    /// The pieces of software in scope that this rule matched.
    #[serde(rename = "software")]
    pub software: i64,

}



impl VexMatch {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(rule: models::VexMatchRule, software: i64, ) -> VexMatch {
        VexMatch {
 rule,
 software,
        }
    }
}

/// Converts the VexMatch value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for VexMatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping rule in query parameter serialization


            Some("software".to_string()),
            Some(self.software.to_string()),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a VexMatch value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for VexMatch {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub rule: Vec<models::VexMatchRule>,
            pub software: Vec<i64>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing VexMatch".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "rule" => intermediate_rep.rule.push(<models::VexMatchRule as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "software" => intermediate_rep.software.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing VexMatch".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(VexMatch {
            rule: intermediate_rep.rule.into_iter().next().ok_or_else(|| "rule missing in VexMatch".to_string())?,
            software: intermediate_rep.software.into_iter().next().ok_or_else(|| "software missing in VexMatch".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<VexMatch> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<VexMatch>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<VexMatch>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for VexMatch - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<VexMatch> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <VexMatch as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into VexMatch - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// How a vendor's product was matched, by exact identifiers only, the most specific rule first.
/// Enumeration of values.
/// Since this enum's variants do not hold data, we can easily define them as `#[repr(C)]`
/// which helps with FFI.
#[allow(non_camel_case_types, clippy::large_enum_variant)]
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "conversion", derive(frunk_enum_derive::LabelledGenericEnum))]
pub enum VexMatchRule {
    #[serde(rename = "image_digest")]
    ImageDigest,
    #[serde(rename = "purl_with_version")]
    PurlWithVersion,
    #[serde(rename = "purl_without_version")]
    PurlWithoutVersion,
}

impl validator::Validate for VexMatchRule
{
    fn validate(&self) -> std::result::Result<(), validator::ValidationErrors> {
        std::result::Result::Ok(())
    }
}

impl std::fmt::Display for VexMatchRule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            VexMatchRule::ImageDigest => write!(f, "image_digest"),
            VexMatchRule::PurlWithVersion => write!(f, "purl_with_version"),
            VexMatchRule::PurlWithoutVersion => write!(f, "purl_without_version"),
        }
    }
}

impl std::str::FromStr for VexMatchRule {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "image_digest" => std::result::Result::Ok(VexMatchRule::ImageDigest),
            "purl_with_version" => std::result::Result::Ok(VexMatchRule::PurlWithVersion),
            "purl_without_version" => std::result::Result::Ok(VexMatchRule::PurlWithoutVersion),
            _ => std::result::Result::Err(format!(r#"Value not valid: {s}"#)),
        }
    }
}


/// What a statement is about, as the vendor names it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct VexProduct {
    #[serde(rename = "name")]
          #[validate(custom(function = "check_xss_string"))]
    pub name: String,

    /// The component of the product that the statement is about; absent for the whole product.
    #[serde(rename = "component")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub component: Option<String>,

}



impl VexProduct {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(name: String, ) -> VexProduct {
        VexProduct {
 name,
 component: None,
        }
    }
}

/// Converts the VexProduct value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for VexProduct {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("name".to_string()),
            Some(self.name.to_string()),


            self.component.as_ref().map(|component| {
                [
                    "component".to_string(),
                    component.to_string(),
                ].join(",")
            }),

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a VexProduct value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for VexProduct {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub name: Vec<String>,
            pub component: Vec<String>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing VexProduct".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "name" => intermediate_rep.name.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "component" => intermediate_rep.component.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing VexProduct".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(VexProduct {
            name: intermediate_rep.name.into_iter().next().ok_or_else(|| "name missing in VexProduct".to_string())?,
            component: intermediate_rep.component.into_iter().next(),
        })
    }
}

// Methods for converting between header::IntoHeaderValue<VexProduct> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<VexProduct>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<VexProduct>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for VexProduct - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<VexProduct> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <VexProduct as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into VexProduct - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



/// One statement of a vendor's document, and what it matches in the fleet now.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct VexStatement {
    /// The ID that the vendor names first.
    #[serde(rename = "vulnerability_id")]
          #[validate(custom(function = "check_xss_string"))]
    pub vulnerability_id: String,

    /// The other IDs that the statement names.
    #[serde(rename = "aliases")]
          #[validate(custom(function = "check_xss_vec_string"))]
    pub aliases: Vec<String>,

    #[serde(rename = "status")]
          #[validate(nested)]
    pub status: models::VendorStatus,

    /// The vendor's own word, for example `false_positive` or `exploitable`.
    #[serde(rename = "stated_status")]
          #[validate(custom(function = "check_xss_string"))]
    pub stated_status: String,

    /// The format's code for the reason, for example `vulnerable_code_not_present`.
    #[serde(rename = "justification")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub justification: Option<String>,

    /// The vendor's own text, unchanged.
    #[serde(rename = "text")]
          #[validate(custom(function = "check_xss_string"))]
    #[serde(skip_serializing_if="Option::is_none")]
    pub text: Option<String>,

    /// The statement's own time, else the document's; the import's without one, or when it is later than the import.
    #[serde(rename = "stated_at")]
    pub stated_at: jiff::Timestamp,

    /// The first 10 products, as the vendor names them.
    #[serde(rename = "products")]
          #[validate(nested)]
    pub products: Vec<models::VexProduct>,

    /// All products of the statement; each named component of a product counts.
    #[serde(rename = "product_count")]
    pub product_count: i64,

    /// The pieces of software that it matches, by rule; empty: no fleet match. Software that two rules match counts under the more specific one.
    #[serde(rename = "matches")]
          #[validate(nested)]
    pub matches: Vec<models::VexMatch>,

}



impl VexStatement {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(vulnerability_id: String, aliases: Vec<String>, status: models::VendorStatus, stated_status: String, stated_at: jiff::Timestamp, products: Vec<models::VexProduct>, product_count: i64, matches: Vec<models::VexMatch>, ) -> VexStatement {
        VexStatement {
 vulnerability_id,
 aliases,
 status,
 stated_status,
 justification: None,
 text: None,
 stated_at,
 products,
 product_count,
 matches,
        }
    }
}

/// Converts the VexStatement value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for VexStatement {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![

            Some("vulnerability_id".to_string()),
            Some(self.vulnerability_id.to_string()),


            Some("aliases".to_string()),
            Some(self.aliases.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")),

            // Skipping status in query parameter serialization


            Some("stated_status".to_string()),
            Some(self.stated_status.to_string()),


            self.justification.as_ref().map(|justification| {
                [
                    "justification".to_string(),
                    justification.to_string(),
                ].join(",")
            }),


            self.text.as_ref().map(|text| {
                [
                    "text".to_string(),
                    text.to_string(),
                ].join(",")
            }),

            // Skipping stated_at in query parameter serialization

            // Skipping products in query parameter serialization


            Some("product_count".to_string()),
            Some(self.product_count.to_string()),

            // Skipping matches in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a VexStatement value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for VexStatement {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub vulnerability_id: Vec<String>,
            pub aliases: Vec<Vec<String>>,
            pub status: Vec<models::VendorStatus>,
            pub stated_status: Vec<String>,
            pub justification: Vec<String>,
            pub text: Vec<String>,
            pub stated_at: Vec<jiff::Timestamp>,
            pub products: Vec<Vec<models::VexProduct>>,
            pub product_count: Vec<i64>,
            pub matches: Vec<Vec<models::VexMatch>>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing VexStatement".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    #[allow(clippy::redundant_clone)]
                    "vulnerability_id" => intermediate_rep.vulnerability_id.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    "aliases" => return std::result::Result::Err("Parsing a container in this style is not supported in VexStatement".to_string()),
                    #[allow(clippy::redundant_clone)]
                    "status" => intermediate_rep.status.push(<models::VendorStatus as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "stated_status" => intermediate_rep.stated_status.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "justification" => intermediate_rep.justification.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "text" => intermediate_rep.text.push(<String as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    #[allow(clippy::redundant_clone)]
                    "stated_at" => intermediate_rep.stated_at.push(<jiff::Timestamp as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    "products" => return std::result::Result::Err("Parsing a container in this style is not supported in VexStatement".to_string()),
                    #[allow(clippy::redundant_clone)]
                    "product_count" => intermediate_rep.product_count.push(<i64 as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    "matches" => return std::result::Result::Err("Parsing a container in this style is not supported in VexStatement".to_string()),
                    _ => return std::result::Result::Err("Unexpected key while parsing VexStatement".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(VexStatement {
            vulnerability_id: intermediate_rep.vulnerability_id.into_iter().next().ok_or_else(|| "vulnerability_id missing in VexStatement".to_string())?,
            aliases: intermediate_rep.aliases.into_iter().next().ok_or_else(|| "aliases missing in VexStatement".to_string())?,
            status: intermediate_rep.status.into_iter().next().ok_or_else(|| "status missing in VexStatement".to_string())?,
            stated_status: intermediate_rep.stated_status.into_iter().next().ok_or_else(|| "stated_status missing in VexStatement".to_string())?,
            justification: intermediate_rep.justification.into_iter().next(),
            text: intermediate_rep.text.into_iter().next(),
            stated_at: intermediate_rep.stated_at.into_iter().next().ok_or_else(|| "stated_at missing in VexStatement".to_string())?,
            products: intermediate_rep.products.into_iter().next().ok_or_else(|| "products missing in VexStatement".to_string())?,
            product_count: intermediate_rep.product_count.into_iter().next().ok_or_else(|| "product_count missing in VexStatement".to_string())?,
            matches: intermediate_rep.matches.into_iter().next().ok_or_else(|| "matches missing in VexStatement".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<VexStatement> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<VexStatement>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<VexStatement>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for VexStatement - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<VexStatement> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <VexStatement as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into VexStatement - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, validator::Validate)]
#[cfg_attr(feature = "conversion", derive(frunk::LabelledGeneric))]
pub struct VexStatementList {
    #[serde(rename = "items")]
          #[validate(nested)]
    pub items: Vec<models::VexStatement>,

    #[serde(rename = "page")]
          #[validate(nested)]
    pub page: models::Page,

}



impl VexStatementList {
    #[allow(clippy::new_without_default, clippy::too_many_arguments)]
    pub fn new(items: Vec<models::VexStatement>, page: models::Page, ) -> VexStatementList {
        VexStatementList {
 items,
 page,
        }
    }
}

/// Converts the VexStatementList value to the Query Parameters representation (style=form, explode=false)
/// specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde serializer
impl std::fmt::Display for VexStatementList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let params: Vec<Option<String>> = vec![
            // Skipping items in query parameter serialization

            // Skipping page in query parameter serialization

        ];

        write!(f, "{}", params.into_iter().flatten().collect::<Vec<_>>().join(","))
    }
}

/// Converts Query Parameters representation (style=form, explode=false) to a VexStatementList value
/// as specified in https://swagger.io/docs/specification/serialization/
/// Should be implemented in a serde deserializer
impl std::str::FromStr for VexStatementList {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        /// An intermediate representation of the struct to use for parsing.
        #[derive(Default)]
        #[allow(dead_code)]
        struct IntermediateRep {
            pub items: Vec<Vec<models::VexStatement>>,
            pub page: Vec<models::Page>,
        }

        let mut intermediate_rep = IntermediateRep::default();

        // Parse into intermediate representation
        let mut string_iter = s.split(',');
        let mut key_result = string_iter.next();

        while key_result.is_some() {
            let val = match string_iter.next() {
                Some(x) => x,
                None => return std::result::Result::Err("Missing value while parsing VexStatementList".to_string())
            };

            if let Some(key) = key_result {
                #[allow(clippy::match_single_binding)]
                match key {
                    "items" => return std::result::Result::Err("Parsing a container in this style is not supported in VexStatementList".to_string()),
                    #[allow(clippy::redundant_clone)]
                    "page" => intermediate_rep.page.push(<models::Page as std::str::FromStr>::from_str(val).map_err(|x| x.to_string())?),
                    _ => return std::result::Result::Err("Unexpected key while parsing VexStatementList".to_string())
                }
            }

            // Get the next key
            key_result = string_iter.next();
        }

        // Use the intermediate representation to return the struct
        std::result::Result::Ok(VexStatementList {
            items: intermediate_rep.items.into_iter().next().ok_or_else(|| "items missing in VexStatementList".to_string())?,
            page: intermediate_rep.page.into_iter().next().ok_or_else(|| "page missing in VexStatementList".to_string())?,
        })
    }
}

// Methods for converting between header::IntoHeaderValue<VexStatementList> and HeaderValue

#[cfg(feature = "server")]
impl std::convert::TryFrom<header::IntoHeaderValue<VexStatementList>> for HeaderValue {
    type Error = String;

    fn try_from(hdr_value: header::IntoHeaderValue<VexStatementList>) -> std::result::Result<Self, Self::Error> {
        let hdr_value = hdr_value.to_string();
        match HeaderValue::from_str(&hdr_value) {
             std::result::Result::Ok(value) => std::result::Result::Ok(value),
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Invalid header value for VexStatementList - value: {hdr_value} is invalid {e}"#))
        }
    }
}

#[cfg(feature = "server")]
impl std::convert::TryFrom<HeaderValue> for header::IntoHeaderValue<VexStatementList> {
    type Error = String;

    fn try_from(hdr_value: HeaderValue) -> std::result::Result<Self, Self::Error> {
        match hdr_value.to_str() {
             std::result::Result::Ok(value) => {
                    match <VexStatementList as std::str::FromStr>::from_str(value) {
                        std::result::Result::Ok(value) => std::result::Result::Ok(header::IntoHeaderValue(value)),
                        std::result::Result::Err(err) => std::result::Result::Err(format!(r#"Unable to convert header value '{value}' into VexStatementList - {err}"#))
                    }
             },
             std::result::Result::Err(e) => std::result::Result::Err(format!(r#"Unable to convert header: {hdr_value:?} to string: {e}"#))
        }
    }
}



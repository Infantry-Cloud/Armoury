use async_trait::async_trait;
use axum::extract::*;
use axum_extra::extract::CookieJar;
use bytes::Bytes;
use headers::Host;
use http::Method;
use serde::{Deserialize, Serialize};

use crate::{models, types::*};

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[must_use]
#[allow(clippy::large_enum_variant)]
pub enum ListFindingsResponse {
    /// One page of issues: group rank, actively exploited first, most places first, then key ID, package name, version and type.
    Status200_OnePageOfIssues
    (models::FindingGroupList)
    ,
    /// The cursor or limit is not valid (code `invalid_request`).
    Status400_TheCursorOrLimitIsNotValid
    (models::Error)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
}




/// Findings
#[async_trait]
#[allow(clippy::ptr_arg)]
pub trait Findings<E: std::fmt::Debug + Send + Sync + 'static = ()>: super::ErrorHandler<E> {
    type Claims;

    /// List the issues (finding groups) of the software in scope, with fleet-wide counts.
    ///
    /// ListFindings - GET /api/v1/findings
    async fn list_findings(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
      query_params: &models::ListFindingsQueryParams,
    ) -> Result<ListFindingsResponse, E>;
}

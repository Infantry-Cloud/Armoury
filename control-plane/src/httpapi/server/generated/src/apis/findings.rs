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
pub enum GetFindingResponse {
    /// The finding group and why it has its place in the order.
    Status200_TheFindingGroupAndWhyItHasItsPlaceInTheOrder
    (models::FindingDetail)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
    ,
    /// No finding group in scope has this ID (code `not_found`).
    Status404_NoFindingGroupInScopeHasThisID
    (models::Error)
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[must_use]
#[allow(clippy::large_enum_variant)]
pub enum ListFindingsResponse {
    /// One page of finding groups: by group (Licences, Critical to Negligible, Not rated yet), actively exploited first (in Licences, violations first), the highest EPSS value, finding groups without one after every finding group with one, the most places, then key ID, package name, version and type byte by byte.
    Status200_OnePageOfFindingGroups
    (models::FindingGroupList)
    ,
    /// The list parameters are not valid (code `invalid_request`).
    Status400_TheListParametersAreNotValid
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

    /// One finding group of the software in scope, and why it has its place in the order.
    ///
    /// GetFinding - GET /api/v1/findings/{id}
    async fn get_finding(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
      path_params: &models::GetFindingPathParams,
    ) -> Result<GetFindingResponse, E>;

    /// List the finding groups of the software in scope, with fleet-wide counts.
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

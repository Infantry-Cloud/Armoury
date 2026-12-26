//! The findings operations of the generated API (`GET /api/v1/findings` and `/{id}`, auditor and above).

use armoury_httpapi::{
    apis::findings::{Findings, GetFindingResponse, ListFindingsResponse},
    models,
};
use async_trait::async_trait;
use axum_extra::extract::CookieJar;
use headers::Host;
use http::Method;

use super::store::Filters;
use crate::{
    auth::Claims,
    httpapi::{Api, error_body},
};

const DEFAULT_PAGE: u32 = 25;

#[async_trait]
impl Findings for Api {
    type Claims = Claims;

    async fn list_findings(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
        query: &models::ListFindingsQueryParams,
    ) -> Result<ListFindingsResponse, ()> {
        let limit = query.limit.unwrap_or(DEFAULT_PAGE).clamp(1, 100);
        let filters = Filters {
            needs_attention: query.needs_attention.unwrap_or(false),
            artifact: query.artifact_id,
            kind: query.kind,
            status: query.status,
            group: query.group,
            search: query.q.clone(),
        };
        match self
            .issues
            .page(query.cursor.as_deref(), limit, filters)
            .await
        {
            Ok(Some(list)) => Ok(ListFindingsResponse::Status200_OnePageOfFindingGroups(list)),
            Ok(None) => Ok(
                ListFindingsResponse::Status400_TheListParametersAreNotValid(error_body(
                    "invalid_request",
                    "The findings list is not valid: this list did not give the cursor, or the search has a character it cannot read.",
                )),
            ),
            Err(error) => {
                tracing::error!(%error, user_id = claims.user_id, "listing the issues failed");
                Err(())
            }
        }
    }
    async fn get_finding(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
        path: &models::GetFindingPathParams,
    ) -> Result<GetFindingResponse, ()> {
        match self.issues.detail(&path.id).await {
            Ok(Some(detail)) => Ok(
                GetFindingResponse::Status200_TheFindingGroupAndWhyItHasItsPlaceInTheOrder(detail),
            ),
            Ok(None) => Ok(
                GetFindingResponse::Status404_NoFindingGroupInScopeHasThisID(error_body(
                    "not_found",
                    "No finding in scope has this ID.",
                )),
            ),
            Err(error) => {
                tracing::error!(%error, user_id = claims.user_id, "reading the issue failed");
                Err(())
            }
        }
    }
}

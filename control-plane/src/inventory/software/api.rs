//! HTTP entrypoint of Software: the list, detail, packages and audit trail (auditor and above), and
//! Check again and Try again (analyst and above).

use armoury_httpapi::{
    apis::software::{
        CheckArtifactResponse, GetArtifactResponse, ListArtifactAuditTrailResponse,
        ListArtifactPackagesResponse, ListArtifactsResponse, RetryConnectionResponse, Software,
    },
    models,
};
use async_trait::async_trait;
use axum_extra::extract::CookieJar;
use headers::Host;
use http::Method;

use super::{Read, Requester};
use crate::{
    auth::Claims,
    httpapi::{Api, error_body},
};

const DEFAULT_PAGE: u32 = 25;

fn limit(asked: Option<u32>) -> u32 {
    asked.unwrap_or(DEFAULT_PAGE).clamp(1, 100)
}

fn bad_cursor() -> models::Error {
    error_body(
        "invalid_request",
        "The list request is not valid: the cursor is not one this list gave.",
    )
}

fn not_found() -> models::Error {
    error_body("not_found", "No software in scope has this ID.")
}

#[async_trait]
impl Software for Api {
    type Claims = Claims;

    async fn list_artifacts(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
        query: &models::ListArtifactsQueryParams,
    ) -> Result<ListArtifactsResponse, ()> {
        match self
            .software
            .list(query.cursor.as_deref(), limit(query.limit))
            .await
        {
            Ok(Read::Found(list)) => Ok(ListArtifactsResponse::Status200_OnePageOfSoftware(list)),
            Ok(_) => Ok(ListArtifactsResponse::Status400_TheCursorOrLimitIsNotValid(
                bad_cursor(),
            )),
            Err(error) => {
                tracing::error!(%error, user_id = claims.user_id, "listing the software failed");
                Err(())
            }
        }
    }

    async fn get_artifact(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
        path: &models::GetArtifactPathParams,
    ) -> Result<GetArtifactResponse, ()> {
        match self.software.detail(path.id).await {
            Ok(Read::Found(detail)) => {
                Ok(GetArtifactResponse::Status200_TheSoftwareAndHowItsAnswerWasMade(detail))
            }
            Ok(_) => Ok(GetArtifactResponse::Status404_NoSoftwareInScopeHasThisID(
                not_found(),
            )),
            Err(error) => {
                tracing::error!(%error, artifact_id = %path.id, user_id = claims.user_id, "reading the software failed");
                Err(())
            }
        }
    }

    async fn list_artifact_packages(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
        path: &models::ListArtifactPackagesPathParams,
        query: &models::ListArtifactPackagesQueryParams,
    ) -> Result<ListArtifactPackagesResponse, ()> {
        let read = self
            .software
            .packages(path.id, query.cursor.as_deref(), limit(query.limit))
            .await;
        match read {
            Ok(Read::Found(list)) => {
                Ok(ListArtifactPackagesResponse::Status200_OnePageOfDistinctPackages(list))
            }
            Ok(Read::BadCursor) => {
                Ok(ListArtifactPackagesResponse::Status400_TheCursorOrLimitIsNotValid(bad_cursor()))
            }
            Ok(Read::NotFound) => {
                Ok(ListArtifactPackagesResponse::Status404_NoSoftwareInScopeHasThisID(not_found()))
            }
            Err(error) => {
                tracing::error!(%error, artifact_id = %path.id, user_id = claims.user_id, "listing the packages failed");
                Err(())
            }
        }
    }

    async fn list_artifact_audit_trail(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
        path: &models::ListArtifactAuditTrailPathParams,
        query: &models::ListArtifactAuditTrailQueryParams,
    ) -> Result<ListArtifactAuditTrailResponse, ()> {
        let read = self
            .software
            .audit_trail(path.id, query.cursor.as_deref(), limit(query.limit))
            .await;
        match read {
            Ok(Read::Found(list)) => {
                Ok(ListArtifactAuditTrailResponse::Status200_OnePageOfLedgerEntries(list))
            }
            Ok(Read::BadCursor) => Ok(
                ListArtifactAuditTrailResponse::Status400_TheCursorOrLimitIsNotValid(bad_cursor()),
            ),
            Ok(Read::NotFound) => Ok(
                ListArtifactAuditTrailResponse::Status404_NoSoftwareInScopeHasThisID(not_found()),
            ),
            Err(error) => {
                tracing::error!(%error, artifact_id = %path.id, user_id = claims.user_id, "listing the audit trail failed");
                Err(())
            }
        }
    }

    async fn check_artifact(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
        path: &models::CheckArtifactPathParams,
    ) -> Result<CheckArtifactResponse, ()> {
        let requester = Requester {
            user_id: &claims.user_id,
            name: &claims.username,
        };
        match self.software.check(path.id, &requester).await {
            Ok(true) => {
                tracing::info!(artifact_id = %path.id, user_id = claims.user_id, "check again requested");
                Ok(CheckArtifactResponse::Status202_Queued)
            }
            Ok(false) => Ok(CheckArtifactResponse::Status404_NoSoftwareInScopeHasThisID(
                not_found(),
            )),
            Err(error) => {
                tracing::error!(%error, artifact_id = %path.id, user_id = claims.user_id, "queueing a check again failed");
                Err(())
            }
        }
    }

    async fn retry_connection(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
        path: &models::RetryConnectionPathParams,
    ) -> Result<RetryConnectionResponse, ()> {
        match self.software.retry(path.id).await {
            Ok(true) => {
                tracing::info!(connection_id = %path.id, user_id = claims.user_id, "enumeration retried");
                Ok(RetryConnectionResponse::Status202_Queued)
            }
            Ok(false) => Ok(RetryConnectionResponse::Status404_NoConnectionHasThisID(
                error_body("not_found", "No connection has this ID."),
            )),
            Err(error) => {
                tracing::error!(%error, connection_id = %path.id, user_id = claims.user_id, "retrying the enumeration failed");
                Err(())
            }
        }
    }
}

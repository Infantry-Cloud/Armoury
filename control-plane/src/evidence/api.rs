//! HTTP entrypoint of the evidence ledger (auditor and above): its entries, one entry with its content
//! and the verification. Every operation only reads.

use armoury_httpapi::{
    apis::evidence::{
        Evidence, GetAuditEntryResponse, GetEvidenceVerificationResponse, ListAuditEntriesResponse,
    },
    models,
};
use async_trait::async_trait;
use axum_extra::extract::CookieJar;
use headers::Host;
use http::Method;

use crate::{
    auth::Claims,
    httpapi::{Api, error_body},
};

const DEFAULT_PAGE: u32 = 25;

#[async_trait]
impl Evidence for Api {
    type Claims = Claims;

    async fn list_audit_entries(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
        query: &models::ListAuditEntriesQueryParams,
    ) -> Result<ListAuditEntriesResponse, ()> {
        let limit = query.limit.unwrap_or(DEFAULT_PAGE).clamp(1, 100);
        match self.ledger.entries(query, limit).await {
            Ok(Ok(list)) => Ok(ListAuditEntriesResponse::Status200_OnePageOfTheLedger(list)),
            Ok(Err(reason)) => Ok(ListAuditEntriesResponse::Status400_TheCursor(error_body(
                "invalid_request",
                &format!("The audit trail request is not valid: {reason}."),
            ))),
            Err(error) => {
                tracing::error!(%error, user_id = claims.user_id, "listing the ledger failed");
                Err(())
            }
        }
    }

    async fn get_audit_entry(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
        path: &models::GetAuditEntryPathParams,
    ) -> Result<GetAuditEntryResponse, ()> {
        match self.ledger.entry(path.id).await {
            Ok(Some(entry)) => Ok(GetAuditEntryResponse::Status200_TheEntryAndItsContent(
                entry,
            )),
            Ok(None) => Ok(
                GetAuditEntryResponse::Status404_TheLedgerHasNoEntryWithThisID(error_body(
                    "not_found",
                    "The audit trail has no entry with this ID.",
                )),
            ),
            Err(error) => {
                tracing::error!(%error, entry_id = %path.id, user_id = claims.user_id, "reading the ledger entry failed");
                Err(())
            }
        }
    }

    async fn get_evidence_verification(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
    ) -> Result<GetEvidenceVerificationResponse, ()> {
        match self.ledger.verification().await {
            Ok(body) => {
                if let Some(broken) = &body.first_broken {
                    tracing::warn!(
                        seq = broken.seq,
                        id = broken.id,
                        reason = broken.reason,
                        "the evidence ledger does not verify"
                    );
                }
                Ok(GetEvidenceVerificationResponse::Status200_TheResultOfTheRecomputation(body))
            }
            Err(error) => {
                tracing::error!(%error, user_id = claims.user_id, "verifying the ledger failed");
                Err(())
            }
        }
    }
}

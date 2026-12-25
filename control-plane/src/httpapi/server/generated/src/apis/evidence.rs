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
pub enum GetAuditEntryResponse {
    /// The entry and its content.
    Status200_TheEntryAndItsContent
    (models::AuditEntryDetail)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
    ,
    /// The ledger has no entry with this ID (code `not_found`).
    Status404_TheLedgerHasNoEntryWithThisID
    (models::Error)
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[must_use]
#[allow(clippy::large_enum_variant)]
pub enum GetEvidenceVerificationResponse {
    /// The result of the recomputation.
    Status200_TheResultOfTheRecomputation
    (models::EvidenceVerification)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[must_use]
#[allow(clippy::large_enum_variant)]
pub enum ListAuditEntriesResponse {
    /// One page of the ledger, newest first; the total counts what the filters match.
    Status200_OnePageOfTheLedger
    (models::AuditEntryList)
    ,
    /// The cursor, the limit or a filter is not valid, or `from` is after `to` (code `invalid_request`).
    Status400_TheCursor
    (models::Error)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
}




/// Evidence
#[async_trait]
#[allow(clippy::ptr_arg)]
pub trait Evidence<E: std::fmt::Debug + Send + Sync + 'static = ()>: super::ErrorHandler<E> {
    type Claims;

    /// Read one evidence ledger entry with what it recorded.
    ///
    /// GetAuditEntry - GET /api/v1/evidence/entries/{id}
    async fn get_audit_entry(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
      path_params: &models::GetAuditEntryPathParams,
    ) -> Result<GetAuditEntryResponse, E>;

    /// Recompute the ledger's hash chain, check its signed checkpoints, and report it intact or its first broken entry.
    ///
    /// GetEvidenceVerification - GET /api/v1/evidence/verification
    async fn get_evidence_verification(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
    ) -> Result<GetEvidenceVerificationResponse, E>;

    /// List the evidence ledger entries of the whole fleet or of one subject, newest first.
    ///
    /// ListAuditEntries - GET /api/v1/evidence/entries
    async fn list_audit_entries(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
      query_params: &models::ListAuditEntriesQueryParams,
    ) -> Result<ListAuditEntriesResponse, E>;
}

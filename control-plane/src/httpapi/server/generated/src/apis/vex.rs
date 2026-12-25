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
pub enum ExportVexResponse {
    /// The document, OpenVEX 0.2.0 or CycloneDX 1.6 JSON as its published schema describes it.
    Status200_TheDocument
    (crate::types::Object)
    ,
    /// The format or the ID is not valid (code `invalid_request`).
    Status400_TheFormatOrTheIDIsNotValid
    (models::Error)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
    ,
    /// No software in scope has this ID (code `not_found`).
    Status404_NoSoftwareInScopeHasThisID
    (models::Error)
    ,
    /// No finding in the scope is reviewed, so there is no document (code `no_decisions`).
    Status409_NoFindingInTheScopeIsReviewed
    (models::Error)
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[must_use]
#[allow(clippy::large_enum_variant)]
pub enum ImportVexDocumentResponse {
    /// The document as stored, together with its evidence ledger entry.
    Status201_TheDocumentAsStored
    (models::VexDocumentImport)
    ,
    /// The upload stopped before its end (code `invalid_request`).
    Status400_TheUploadStoppedBeforeItsEnd
    (models::Error)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
    ,
    /// The document is not newer than the stored one with its vendor and ID, or its bytes are stored already (code `vex_not_newer`). Nothing is stored.
    Status409_TheDocumentIsNotNewerThanTheStoredOneWithItsVendorAndID
    (models::Error)
    ,
    /// The document is larger than 10 MiB (code `payload_too_large`).
    Status413_TheDocumentIsLargerThan
    (models::Error)
    ,
    /// The body is not `application/json` (code `unsupported_media_type`).
    Status415_TheBodyIsNot
    (models::Error)
    ,
    /// The document is not valid (code `invalid_vex`); the message gives the reason. Nothing is stored.
    Status422_TheDocumentIsNotValid
    (models::Error)
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[must_use]
#[allow(clippy::large_enum_variant)]
pub enum ListVexDocumentsResponse {
    /// One page of documents; a replaced one stays in the list.
    Status200_OnePageOfDocuments
    (models::VexDocumentList)
    ,
    /// The cursor or limit is not valid (code `invalid_request`).
    Status400_TheCursorOrLimitIsNotValid
    (models::Error)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[must_use]
#[allow(clippy::large_enum_variant)]
pub enum ListVexStatementsResponse {
    /// One page of statements, in the order of the document.
    Status200_OnePageOfStatements
    (models::VexStatementList)
    ,
    /// The cursor or limit is not valid (code `invalid_request`).
    Status400_TheCursorOrLimitIsNotValid
    (models::Error)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
    ,
    /// No document has this ID (code `not_found`).
    Status404_NoDocumentHasThisID
    (models::Error)
}




/// Vex
#[async_trait]
#[allow(clippy::ptr_arg)]
pub trait Vex<E: std::fmt::Debug + Send + Sync + 'static = ()>: super::ErrorHandler<E> {
    type Claims;

    /// Export the review decisions of the fleet or of one piece of software as a VEX document.
    ///
    /// ExportVex - GET /api/v1/vex
    async fn export_vex(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
      query_params: &models::ExportVexQueryParams,
    ) -> Result<ExportVexResponse, E>;

    /// Import a vendor's VEX document; its statements show beside the findings that they match.
    ///
    /// ImportVexDocument - POST /api/v1/vex-documents
    async fn import_vex_document(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
            body: &crate::types::Object,
    ) -> Result<ImportVexDocumentResponse, E>;

    /// List the imported vendor VEX documents, the newest import first.
    ///
    /// ListVexDocuments - GET /api/v1/vex-documents
    async fn list_vex_documents(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
      query_params: &models::ListVexDocumentsQueryParams,
    ) -> Result<ListVexDocumentsResponse, E>;

    /// List the statements of one vendor VEX document and what they match in the fleet now.
    ///
    /// ListVexStatements - GET /api/v1/vex-documents/{id}/statements
    async fn list_vex_statements(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
      path_params: &models::ListVexStatementsPathParams,
      query_params: &models::ListVexStatementsQueryParams,
    ) -> Result<ListVexStatementsResponse, E>;
}

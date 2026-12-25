//! The `vex` operations: `GET /api/v1/vex` (`exportVex`, every role) gives the export as one document;
//! those of `/api/v1/vex-documents` are in `triage/vendor/api.rs`.

use armoury_httpapi::{
    apis::vex::{
        ExportVexResponse, ImportVexDocumentResponse, ListVexDocumentsResponse,
        ListVexStatementsResponse, Vex,
    },
    models,
    types::Object,
};
use async_trait::async_trait;
use axum_extra::extract::CookieJar;
use headers::Host;
use http::Method;

use super::Export;
use crate::{
    auth::Claims,
    httpapi::{Api, error_body},
};

#[async_trait]
impl Vex for Api {
    type Claims = Claims;

    async fn export_vex(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
        query: &models::ExportVexQueryParams,
    ) -> Result<ExportVexResponse, ()> {
        let format = query.format.unwrap_or(models::VexFormat::Openvex);
        match self.triage.export(format, query.artifact_id).await {
            Ok(Export::Document(document)) => {
                Ok(ExportVexResponse::Status200_TheDocument(Object(document)))
            }
            Ok(Export::NoSoftware) => Ok(ExportVexResponse::Status404_NoSoftwareInScopeHasThisID(
                error_body("not_found", "No software in scope has this ID."),
            )),
            Ok(Export::NoDecisions) => Ok(
                ExportVexResponse::Status409_NoFindingInTheScopeIsReviewed(error_body(
                    "no_decisions",
                    "No finding is reviewed yet, so there is no file to download.",
                )),
            ),
            Err(error) => {
                tracing::error!(%error, %format, user_id = claims.user_id, "exporting the decisions failed");
                Err(())
            }
        }
    }

    /// NOTE: `take_over` answers every import first, so this stub never runs.
    async fn import_vex_document(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        _claims: &Claims,
        _body: &Object,
    ) -> Result<ImportVexDocumentResponse, ()> {
        tracing::error!("the generated VEX import ran; the triage route did not take over");
        Err(())
    }

    async fn list_vex_documents(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
        query: &models::ListVexDocumentsQueryParams,
    ) -> Result<ListVexDocumentsResponse, ()> {
        self.triage.list_documents(claims, query).await
    }

    async fn list_vex_statements(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
        path: &models::ListVexStatementsPathParams,
        query: &models::ListVexStatementsQueryParams,
    ) -> Result<ListVexStatementsResponse, ()> {
        self.triage.list_statements(claims, path, query).await
    }
}

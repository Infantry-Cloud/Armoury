//! `/api/v1/vex-documents`: the import of a vendor's document (analyst and above), a hand-written route
//! that keeps the bytes as they were sent, and the reads of documents and statements (every role).

use armoury_httpapi::{
    apis::vex::{ListVexDocumentsResponse, ListVexStatementsResponse},
    models,
};
use axum::{
    Json,
    body::Bytes,
    extract::{DefaultBodyLimit, FromRequest, Request},
    response::{IntoResponse, Response},
};
use http::{
    HeaderMap, StatusCode,
    header::{CONTENT_LENGTH, CONTENT_TYPE},
};

use super::{Imported, Triage};
use crate::{
    auth::{Claims, middleware::refuse},
    httpapi::{envelope, error_body, internal_error},
};

pub const PATH: &str = "/api/v1/vex-documents";
/// The most bytes of a document: 10 MiB.
const CAP: usize = 10 << 20;
const DEFAULT_PAGE: u32 = 25;

impl Triage {
    pub async fn answer_import(&self, mut request: Request) -> Response {
        let Some(author) = request.extensions().get::<Claims>().cloned() else {
            // RBAC admitted the request, so a session is there; fail closed all the same.
            return envelope(
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
                "Sign in to continue.",
            );
        };
        if !is_json(request.headers()) {
            let unsupported = envelope(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "unsupported_media_type",
                "Send the document as application/json.",
            );
            return refuse(request, unsupported).await;
        }
        let declared = request
            .headers()
            .get(CONTENT_LENGTH)
            .and_then(|value| value.to_str().ok()?.parse::<usize>().ok());
        if declared.is_some_and(|length| length > CAP) {
            return refuse(request, too_large()).await;
        }
        // A body without a length meets the limit while it is read.
        DefaultBodyLimit::max(CAP).apply(&mut request);
        let bytes = match Bytes::from_request(request, &()).await {
            Ok(bytes) => bytes.to_vec(),
            Err(rejection) => {
                let refused = rejection.into_response();
                return if refused.status() == StatusCode::PAYLOAD_TOO_LARGE {
                    too_large()
                } else {
                    // `httpapi::error_envelopes` gives a body that stopped its envelope.
                    refused
                };
            }
        };
        match self.import(bytes, &author).await {
            Ok(Imported::Stored(stored)) => (StatusCode::CREATED, Json(stored)).into_response(),
            Ok(Imported::Invalid(reason)) => {
                envelope(StatusCode::UNPROCESSABLE_ENTITY, "invalid_vex", &reason)
            }
            Ok(Imported::NotNewer) => envelope(
                StatusCode::CONFLICT,
                "vex_not_newer",
                "This document is not newer than the one that Armoury has. Nothing was imported.",
            ),
            Err(error) => {
                tracing::error!(%error, user_id = author.user_id, "importing a VEX document failed");
                internal_error()
            }
        }
    }

    pub async fn list_documents(
        &self,
        claims: &Claims,
        query: &models::ListVexDocumentsQueryParams,
    ) -> Result<ListVexDocumentsResponse, ()> {
        let limit = query.limit.unwrap_or(DEFAULT_PAGE).clamp(1, 100);
        match self.documents(query.cursor.as_deref(), limit).await {
            Ok(Some(list)) => Ok(ListVexDocumentsResponse::Status200_OnePageOfDocuments(list)),
            Ok(None) => {
                Ok(ListVexDocumentsResponse::Status400_TheCursorOrLimitIsNotValid(bad_cursor()))
            }
            Err(error) => {
                tracing::error!(%error, user_id = claims.user_id, "listing the VEX documents failed");
                Err(())
            }
        }
    }

    pub async fn list_statements(
        &self,
        claims: &Claims,
        path: &models::ListVexStatementsPathParams,
        query: &models::ListVexStatementsQueryParams,
    ) -> Result<ListVexStatementsResponse, ()> {
        let limit = query.limit.unwrap_or(DEFAULT_PAGE).clamp(1, 100);
        match self
            .statements(path.id, query.cursor.as_deref(), limit)
            .await
        {
            Ok(Some(Some(list))) => Ok(ListVexStatementsResponse::Status200_OnePageOfStatements(
                list,
            )),
            Ok(Some(None)) => {
                Ok(ListVexStatementsResponse::Status400_TheCursorOrLimitIsNotValid(bad_cursor()))
            }
            Ok(None) => Ok(ListVexStatementsResponse::Status404_NoDocumentHasThisID(
                error_body("not_found", "No VEX document has this ID."),
            )),
            Err(error) => {
                tracing::error!(%error, document_id = %path.id, user_id = claims.user_id, "listing the VEX statements failed");
                Err(())
            }
        }
    }
}

fn is_json(headers: &HeaderMap) -> bool {
    headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .is_some_and(|media| media.trim().eq_ignore_ascii_case("application/json"))
}

fn too_large() -> Response {
    envelope(
        StatusCode::PAYLOAD_TOO_LARGE,
        "payload_too_large",
        "The document is larger than 10 MiB.",
    )
}

fn bad_cursor() -> models::Error {
    error_body("invalid_request", "The cursor is not one this list gave.")
}

//! `POST /api/v1/findings/{id}/decisions` (`recordDecision`, analyst and above): a hand-written route
//! that takes over the generated one after RBAC, which refuses HTML in the reason and answers 400 for 422.

use armoury_httpapi::{
    apis::triage::{RecordDecisionResponse, Triage as TriageApi},
    models,
};
use async_trait::async_trait;
use axum::{
    Json, RequestExt,
    extract::{FromRequest, MatchedPath, Path, Request, State},
    middleware::Next,
    response::{IntoResponse, Response},
};
use axum_extra::extract::CookieJar;
use headers::Host;
use http::{Method, StatusCode};

use super::{New, Triage, store::Outcome, vendor::api as vendor};
use crate::{
    auth::Claims,
    httpapi::{Api, envelope, internal_error},
    posture::is_issue_id,
};

const PATH: &str = "/api/v1/findings/{id}/decisions";
/// The fields of `TriageDecisionInput`, which has no additional ones.
const FIELDS: [&str; 4] = ["status", "justification", "scope", "supersedes"];

/// Route layer inside RBAC: records a decision and imports a vendor's document itself; every other
/// request goes on.
pub async fn take_over(State(triage): State<Triage>, request: Request, next: Next) -> Response {
    let path = request.extensions().get::<MatchedPath>();
    match path.map(MatchedPath::as_str) {
        Some(PATH) if request.method() == Method::POST => triage.answer(request).await,
        Some(vendor::PATH) if request.method() == Method::POST => {
            triage.answer_import(request).await
        }
        _ => next.run(request).await,
    }
}

impl Triage {
    async fn answer(&self, mut request: Request) -> Response {
        let Some(author) = request.extensions().get::<Claims>().cloned() else {
            // RBAC admitted the request, so a session is there; fail closed all the same.
            return envelope(
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
                "Sign in to continue.",
            );
        };
        // An ID that is not UTF-8 names no issue either.
        let issue_id = request.extract_parts::<Path<String>>().await;
        // NOTE: JSON first, then its shape: serde_json calls a null or number as `status` a syntax error.
        let body = match Json::<serde_json::Value>::from_request(request, &()).await {
            Ok(Json(body)) => body,
            // `httpapi::error_envelopes` gives each (400, 413, 415) its envelope.
            Err(rejection) => return rejection.into_response(),
        };
        // A decision is permanent, so a misspelt or later field refuses it and is not ignored.
        let unknown = body
            .as_object()
            .and_then(|fields| fields.keys().find(|name| !FIELDS.contains(&name.as_str())));
        if unknown.is_some() {
            return invalid(
                "A decision has only a status, a justification, a scope and supersedes.",
            );
        }
        let Ok(input) = serde_json::from_value::<models::TriageDecisionInput>(body) else {
            return invalid(
                "The status must be not_affected, mitigated, accepted or fix_planned, the justification a text, the scope all_places and supersedes the ID of a decision or null.",
            );
        };
        let new = match New::checked(input) {
            Ok(new) => new,
            Err(reason) => return invalid(&reason),
        };
        let issue_id = match issue_id {
            Ok(Path(id)) if is_issue_id(&id) => id,
            _ => return no_such_issue(),
        };
        let recorded = match self.record(&issue_id, &new, &author).await {
            Ok(Outcome::Recorded(decision)) => decision.model(),
            Ok(Outcome::NoIssue) => return no_such_issue(),
            Ok(Outcome::Changed) => {
                return envelope(
                    StatusCode::CONFLICT,
                    "decision_changed",
                    "Another decision applies to this finding now. Nothing was recorded.",
                );
            }
            Err(error) => Err(error),
        };
        match recorded {
            Ok(decision) => (StatusCode::CREATED, Json(decision)).into_response(),
            Err(error) => {
                tracing::error!(%error, issue_id, user_id = author.user_id, "recording a decision failed");
                internal_error()
            }
        }
    }
}

fn invalid(reason: &str) -> Response {
    envelope(StatusCode::UNPROCESSABLE_ENTITY, "invalid_decision", reason)
}

fn no_such_issue() -> Response {
    envelope(
        StatusCode::NOT_FOUND,
        "not_found",
        "No finding in scope has this ID.",
    )
}

#[async_trait]
impl TriageApi for Api {
    type Claims = Claims;

    /// NOTE: `take_over` answers every decision first, so this stub never runs.
    async fn record_decision(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        _claims: &Self::Claims,
        _path: &models::RecordDecisionPathParams,
        _body: &models::TriageDecisionInput,
    ) -> Result<RecordDecisionResponse, ()> {
        tracing::error!("the generated decision route ran; the triage route did not take over");
        Err(())
    }
}

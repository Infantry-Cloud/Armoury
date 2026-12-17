//! `POST /api/v1/feed-bundles` (`importFeedBundle`): a hand-written route that takes over the generated
//! one after RBAC and caller resolution, so the body streams to a file and is never buffered.

use std::{io::Write, time::Duration};

use armoury_httpapi::{
    apis::feeds::{Feeds, ImportFeedBundleResponse},
    models,
};
use async_trait::async_trait;
use axum::{
    Json,
    body::{Body, Bytes},
    extract::{MatchedPath, Request, State},
    middleware::Next,
    response::{IntoResponse, Response},
};
use axum_extra::extract::CookieJar;

use futures::StreamExt;
use headers::Host;
use http::{
    HeaderMap, Method, StatusCode,
    header::{CONTENT_LENGTH, CONTENT_TYPE},
};
use serde_json::json;

use super::{Busy, CAP, Imported, Importer, NOT_NEWER, Outcome, Refusal};
use crate::{
    auth::{Claims, middleware::refuse},
    httpapi::{Api, envelope, internal_error},
};

pub const PATH: &str = "/api/v1/feed-bundles";
/// The uploaded tar in the import's run folder.
pub(super) const UPLOAD: &str = "bundle.tar";
/// An upload that sends nothing for this long is cut, so a lost client cannot hold the import slot.
const IDLE: Duration = Duration::from_secs(300);

/// Route layer inside RBAC: answers an admin's import itself; every other request goes on.
pub async fn take_over(State(importer): State<Importer>, request: Request, next: Next) -> Response {
    let matched = request
        .extensions()
        .get::<MatchedPath>()
        .is_some_and(|path| path.as_str() == PATH);
    if !matched || request.method() != Method::POST {
        return next.run(request).await;
    }
    importer.answer(request).await
}

impl Importer {
    async fn answer(&self, request: Request) -> Response {
        let Some(actor) = request
            .extensions()
            .get::<Claims>()
            .map(|claims| format!("user:{}", claims.user_id))
        else {
            // RBAC admitted the request, so a session is there; fail closed all the same.
            return envelope(
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
                "Sign in to continue.",
            );
        };
        // NOTE: a form of another page cannot send this type without CORS, as JSON routes rely on.
        if !octet_stream(request.headers()) {
            let unsupported = envelope(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "unsupported_media_type",
                "Send the bundle as application/octet-stream.",
            );
            return refuse(request, unsupported).await;
        }
        let declared = request
            .headers()
            .get(CONTENT_LENGTH)
            .and_then(|value| value.to_str().ok()?.parse::<u64>().ok());
        if declared.is_some_and(|length| length > CAP) {
            return refuse(request, too_large()).await;
        }
        let running = match self.begin() {
            Ok(running) => running,
            Err(Busy::Running) => {
                let busy = envelope(
                    StatusCode::CONFLICT,
                    "import_running",
                    "Another bundle import is running. Try again when it has finished.",
                );
                return refuse(request, busy).await;
            }
            Err(Busy::Folder(error)) => {
                tracing::error!(%error, "the feed bundle import has no run folder");
                return internal_error();
            }
        };
        let upload = running.folder.path().join(UPLOAD);
        match receive(request.into_body(), &upload, IDLE).await {
            Ok(()) => {}
            Err(Received::TooLarge) => return too_large(),
            Err(Received::Cut(reason)) => {
                tracing::info!(reason, "a feed bundle upload stopped");
                return envelope(
                    StatusCode::BAD_REQUEST,
                    "invalid_request",
                    "The bundle upload stopped before its end.",
                );
            }
            Err(Received::Io(error)) => {
                tracing::error!(%error, "writing a feed bundle upload failed");
                return internal_error();
            }
        }
        // Its own task, so a client or proxy that stops waiting cannot cancel it halfway.
        let importer = self.clone();
        let task = tokio::spawn(async move {
            let imported = importer.import(&running, &actor).await;
            drop(running);
            imported
        });
        let Ok(imported) = task.await else {
            tracing::error!("the feed bundle import task stopped");
            self.mark(Some("the import stopped unexpectedly"));
            return internal_error();
        };
        match imported {
            Ok(imported) => match model(imported) {
                Some(answer) => (StatusCode::CREATED, Json(answer)).into_response(),
                None => internal_error(),
            },
            Err(Refusal::Rejected(reason)) => {
                envelope(StatusCode::BAD_REQUEST, "bundle_rejected", &reason)
            }
            Err(Refusal::NotNewer { older, unchanged }) => {
                let body = json!({ "error": {
                    "code": "bundle_not_newer",
                    "message": NOT_NEWER,
                    "details": { "older": older, "unchanged": unchanged },
                }});
                (StatusCode::CONFLICT, Json(body)).into_response()
            }
            Err(Refusal::Failed(reason)) => {
                tracing::error!(reason, "the feed bundle import failed");
                internal_error()
            }
        }
    }
}

/// The answer as the contract shapes it; None when the verified `created_at` is not a time.
fn model(imported: Imported) -> Option<models::FeedBundleImport> {
    let created_at = imported.created_at.parse().ok()?;
    let components = imported
        .components
        .into_iter()
        .map(|component| {
            let outcome = match component.outcome {
                Outcome::Activated => "activated",
                Outcome::Unchanged => "unchanged",
            };
            models::FeedBundleComponent::new(component.name, component.version, outcome.to_owned())
        })
        .collect();
    Some(models::FeedBundleImport::new(
        imported.manifest_digest,
        created_at,
        components,
    ))
}

#[async_trait]
impl Feeds for Api {
    type Claims = Claims;

    /// NOTE: `take_over` answers every import first, so this buffering stub never runs.
    async fn import_feed_bundle(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        _claims: &Self::Claims,
        _body: &Bytes,
    ) -> Result<ImportFeedBundleResponse, ()> {
        tracing::error!(
            "the generated feed bundle import ran; the streaming route did not take over"
        );
        Err(())
    }
}

#[derive(Debug)]
pub(super) enum Received {
    TooLarge,
    Cut(String),
    Io(std::io::Error),
}

fn octet_stream(headers: &HeaderMap) -> bool {
    headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .is_some_and(|media| {
            media
                .trim()
                .eq_ignore_ascii_case("application/octet-stream")
        })
}

/// Streams `body` into the file `into`, at most `CAP` bytes, each chunk within `idle`.
pub(super) async fn receive(
    body: Body,
    into: &std::path::Path,
    idle: Duration,
) -> Result<(), Received> {
    let mut file = std::fs::File::create(into).map_err(Received::Io)?;
    let mut stream = body.into_data_stream();
    let mut size = 0_u64;
    // ponytail: blocking writes of one chunk each on the async worker; chunks are small.
    loop {
        let next = tokio::time::timeout(idle, stream.next())
            .await
            .map_err(|_| Received::Cut(format!("nothing arrived for {idle:?}")))?;
        let Some(chunk) = next else { break };
        let chunk = chunk.map_err(|error| Received::Cut(error.to_string()))?;
        size += chunk.len() as u64;
        if size > CAP {
            return Err(Received::TooLarge);
        }
        file.write_all(&chunk).map_err(Received::Io)?;
    }
    file.flush().map_err(Received::Io)
}

fn too_large() -> Response {
    envelope(
        StatusCode::PAYLOAD_TOO_LARGE,
        "payload_too_large",
        "The bundle is larger than 8 GiB.",
    )
}

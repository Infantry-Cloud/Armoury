//! The agent port's routes: enrol with a single-use token, renew with the client certificate.
//! Bodies are `proto/agent/v1` messages; every refusal answers an `IdentityError` code.

use std::time::Duration;

use agent_proto::{
    port::{ENROLL, PROTOBUF, RENEW},
    v1::{EnrollRequest, IdentityError, IdentityErrorCode, IdentityResponse, RenewRequest},
};
use axum::{
    Extension, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Request, State},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::post,
};
use http::{HeaderValue, StatusCode, header::CONTENT_TYPE};
use prost::Message;
use uuid::Uuid;

use super::{
    Error, Gateway,
    authority::{self, Authority, Issued},
    store::{self, TokenRefusal},
    token,
};

/// A CSR and a token fit many times over.
const BODY_LIMIT: usize = 64 * 1024;
/// The header timeout ends a silent client; this ends one that trickles its body.
const REQUEST_DEADLINE: Duration = Duration::from_secs(30);

/// The cluster and generation of the connection's client certificate; `None` without one.
#[derive(Clone, Copy, Debug)]
pub struct Peer(pub Option<(Uuid, i64)>);

/// Why a call gave no certificate.
enum Refusal {
    Code(StatusCode, IdentityErrorCode),
    Internal(Error),
}

impl<E: Into<Error>> From<E> for Refusal {
    fn from(error: E) -> Self {
        Self::Internal(error.into())
    }
}

const fn refused(status: StatusCode, code: IdentityErrorCode) -> Refusal {
    Refusal::Code(status, code)
}

const INVALID_REQUEST: Refusal =
    refused(StatusCode::BAD_REQUEST, IdentityErrorCode::RequestInvalid);
const CERTIFICATE_REFUSED: Refusal =
    refused(StatusCode::FORBIDDEN, IdentityErrorCode::CertificateRefused);

/// The routes of one connection; `peer` comes from its TLS handshake.
pub fn routes(gateway: Gateway) -> Router {
    Router::new()
        .route(ENROLL, post(enroll))
        .route(RENEW, post(renew))
        .route_layer(middleware::from_fn_with_state(gateway.clone(), admit))
        .route_layer(middleware::from_fn(deadline))
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
        .with_state(gateway)
}

/// A late request ends without a code, so the agent tries it again; its transaction rolls back.
async fn deadline(request: Request, next: Next) -> Response {
    match tokio::time::timeout(REQUEST_DEADLINE, next.run(request)).await {
        Ok(response) => response,
        Err(_) => answer(Err(refused(
            StatusCode::REQUEST_TIMEOUT,
            IdentityErrorCode::Unspecified,
        ))),
    }
}

/// Each request checks the certificate again, so a revocation also ends an open connection.
async fn admit(
    State(gateway): State<Gateway>,
    Extension(peer): Extension<Peer>,
    request: Request,
    next: Next,
) -> Response {
    let Some((cluster, generation)) = peer.0 else {
        return next.run(request).await;
    };
    let admitted = async {
        let mut sql = gateway.pool.acquire().await?;
        store::admitted(&mut sql, cluster, generation).await
    };
    match admitted.await {
        Ok(true) => next.run(request).await,
        Ok(false) => answer(Err(CERTIFICATE_REFUSED)),
        Err(error) => answer(Err(Refusal::Internal(error))),
    }
}

async fn enroll(State(gateway): State<Gateway>, body: Bytes) -> Response {
    answer(gateway.enrol(&body).await)
}

async fn renew(
    State(gateway): State<Gateway>,
    Extension(peer): Extension<Peer>,
    body: Bytes,
) -> Response {
    answer(gateway.renew(peer, &body).await)
}

fn answer(result: Result<IdentityResponse, Refusal>) -> Response {
    let (status, body) = match result {
        Ok(identity) => (StatusCode::OK, identity.encode_to_vec()),
        Err(Refusal::Code(status, code)) => (status, error_body(code)),
        Err(Refusal::Internal(error)) => {
            tracing::error!(%error, "an agent identity call failed");
            let code = IdentityErrorCode::Unspecified;
            (StatusCode::INTERNAL_SERVER_ERROR, error_body(code))
        }
    };
    let mut response = (status, body).into_response();
    let protobuf = HeaderValue::from_static(PROTOBUF);
    response.headers_mut().insert(CONTENT_TYPE, protobuf);
    response
}

fn error_body(code: IdentityErrorCode) -> Vec<u8> {
    IdentityError {
        code: code.into(),
        ..Default::default()
    }
    .encode_to_vec()
}

fn identity(issued: Issued, authority: &Authority) -> IdentityResponse {
    IdentityResponse {
        certificate_der: issued.der,
        ca_der: authority.ca_der().to_vec(),
        not_after: issued.not_after,
        ..Default::default()
    }
}

impl Gateway {
    /// Consumes the token and issues the first certificate of a new generation, in one transaction.
    async fn enrol(&self, body: &[u8]) -> Result<IdentityResponse, Refusal> {
        let request = EnrollRequest::decode(body).map_err(|_| INVALID_REQUEST)?;
        let authority = self.authority().await?;
        let token_invalid = refused(StatusCode::FORBIDDEN, IdentityErrorCode::TokenInvalid);
        let hash =
            token::presented_hash(&request.token, authority.fingerprint()).ok_or(token_invalid)?;
        let public_key = authority::csr_public_key(&request.csr_der).ok_or(INVALID_REQUEST)?;
        let mut transaction = self.pool.begin().await?;
        let cluster = match store::consume(&mut transaction, &hash).await? {
            Ok(cluster) => cluster,
            Err(refusal) => {
                let code = match refusal {
                    TokenRefusal::Unknown => IdentityErrorCode::TokenInvalid,
                    TokenRefusal::Used => IdentityErrorCode::TokenUsed,
                    TokenRefusal::Expired => IdentityErrorCode::TokenExpired,
                };
                tracing::info!(reason = ?refusal, "an enrollment token was refused");
                return Err(refused(StatusCode::FORBIDDEN, code));
            }
        };
        let generation = store::enrolled(&mut transaction, cluster).await?;
        let lifetime = self.config.certificate_lifetime;
        let issued = authority.issue_client(&public_key, cluster, generation, lifetime)?;
        store::record_certificate(
            &mut transaction,
            "cluster.enrolled",
            cluster,
            generation,
            &issued,
        )
        .await?;
        transaction.commit().await?;
        tracing::info!(cluster_id = %cluster, generation, not_after = issued.not_after, "agent enrolled");
        Ok(identity(issued, &authority))
    }

    /// A new certificate for a new key, same cluster and generation; the old one keeps working.
    async fn renew(&self, peer: Peer, body: &[u8]) -> Result<IdentityResponse, Refusal> {
        let Some((cluster, generation)) = peer.0 else {
            let code = IdentityErrorCode::CertificateRequired;
            return Err(refused(StatusCode::UNAUTHORIZED, code));
        };
        let request = RenewRequest::decode(body).map_err(|_| INVALID_REQUEST)?;
        let public_key = authority::csr_public_key(&request.csr_der).ok_or(INVALID_REQUEST)?;
        let authority = self.authority().await?;
        let mut transaction = self.pool.begin().await?;
        // The row lock orders a renewal and a revocation, so none issues after a revocation.
        let current = store::lock(&mut transaction, cluster).await?;
        if !current.is_some_and(|row| row.state == "enrolled" && row.generation == generation) {
            tracing::info!(cluster_id = %cluster, generation, "a renewal was refused");
            return Err(CERTIFICATE_REFUSED);
        }
        let lifetime = self.config.certificate_lifetime;
        let issued = authority.issue_client(&public_key, cluster, generation, lifetime)?;
        let entry = "cluster.certificate_renewed";
        store::record_certificate(&mut transaction, entry, cluster, generation, &issued).await?;
        transaction.commit().await?;
        tracing::info!(cluster_id = %cluster, generation, not_after = issued.not_after, "agent certificate renewed");
        Ok(identity(issued, &authority))
    }
}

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
pub enum GetSignaturePolicyResponse {
    /// The current policy; version 0 with no signer until one is set.
    Status200_TheCurrentPolicy
    (models::SignaturePolicy)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[must_use]
#[allow(clippy::large_enum_variant)]
pub enum UpdateSignaturePolicyResponse {
    /// The current policy. A list that changes nothing writes nothing; a change is the next version, a `signature.policy.changed` entry, and a check of every artifact in scope.
    Status200_TheCurrentPolicy
    (models::SignaturePolicy)
    ,
    /// A signer is not valid (code `invalid_request`): a key that is no ECDSA P-256 PEM public key, an empty issuer or subject, or the same signer twice. Nothing is stored.
    Status400_ASignerIsNotValid
    (models::Error)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
    ,
    /// `version` is not the current one (code `policy_changed`), or the policy comes from the Helm values (code `policy_from_helm`). Nothing is stored.
    Status409
    (models::Error)
}




/// Signatures
#[async_trait]
#[allow(clippy::ptr_arg)]
pub trait Signatures<E: std::fmt::Debug + Send + Sync + 'static = ()>: super::ErrorHandler<E> {
    type Claims;

    /// The fleet-wide signature policy, the signers whose signatures Armoury trusts.
    ///
    /// GetSignaturePolicy - GET /api/v1/signature-policy
    async fn get_signature_policy(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
    ) -> Result<GetSignaturePolicyResponse, E>;

    /// Replace the signer list; a change is the next version and checks every artifact again.
    ///
    /// UpdateSignaturePolicy - PUT /api/v1/signature-policy
    async fn update_signature_policy(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
            body: &models::SignaturePolicyInput,
    ) -> Result<UpdateSignaturePolicyResponse, E>;
}

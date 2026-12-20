//! HTTP entrypoint of the signature policy (D1): every role reads it, an admin replaces it unless
//! the Helm values set it.

use armoury_httpapi::{
    apis::signatures::{
        GetSignaturePolicyResponse, Signatures as SignaturesApi, UpdateSignaturePolicyResponse,
    },
    models,
};
use async_trait::async_trait;
use axum_extra::extract::CookieJar;
use headers::Host;
use http::Method;

use super::{
    Signatures,
    policy::{self, Change, Changed, Policy, Source},
    signer::{Named, validate},
};
use crate::{
    auth::Claims,
    httpapi::{Api, error_body},
    inventory::Error,
};

impl Signatures {
    /// The current policy as shown: the source follows the Helm list, also while the start still
    /// records it as a version.
    async fn policy(&self) -> Result<Policy, Error> {
        let mut connection = self.inventory.store.pool().acquire().await?;
        let mut current = policy::current(&mut connection).await?;
        current.source = if self.helm.is_empty() {
            Source::Settings
        } else {
            Source::Helm
        };
        Ok(current)
    }
}

fn from_helm() -> models::Error {
    error_body(
        "policy_from_helm",
        "The signature policy is set in Helm values (control-plane.signatures.trustedSigners). Change it there.",
    )
}

fn stale() -> models::Error {
    error_body(
        "policy_changed",
        "Another admin changed the signature policy. Read it again, then save.",
    )
}

#[async_trait]
impl SignaturesApi for Api {
    type Claims = Claims;

    async fn get_signature_policy(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
    ) -> Result<GetSignaturePolicyResponse, ()> {
        match self
            .signatures
            .policy()
            .await
            .and_then(|policy| policy.shown())
        {
            Ok(shown) => Ok(GetSignaturePolicyResponse::Status200_TheCurrentPolicy(
                shown,
            )),
            Err(error) => {
                tracing::error!(%error, user_id = claims.user_id, "reading the signature policy failed");
                Err(())
            }
        }
    }

    async fn update_signature_policy(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
        body: &models::SignaturePolicyInput,
    ) -> Result<UpdateSignaturePolicyResponse, ()> {
        if !self.signatures.helm.is_empty() {
            return Ok(UpdateSignaturePolicyResponse::Status409(from_helm()));
        }
        let signers = match validate(body.signers.iter().map(Named::from)) {
            Ok(signers) => signers,
            Err(reason) => {
                let message = format!("The signature policy is not valid: {reason}.");
                return Ok(UpdateSignaturePolicyResponse::Status400_ASignerIsNotValid(
                    error_body("invalid_request", &message),
                ));
            }
        };
        let actor = format!("user:{}", claims.user_id);
        let request = Change {
            source: Source::Settings,
            signers,
            replaces: Some(body.version),
            actor: &actor,
            user_name: Some(&claims.username),
        };
        let pool = self.signatures.inventory.store.pool();
        let changed = policy::change(pool, &self.queue, request).await;
        let shown = match changed {
            Ok(Changed::Stale) => return Ok(UpdateSignaturePolicyResponse::Status409(stale())),
            // Helm sets no list here, so a stored Helm version reads as Settings (as on `GET`).
            Ok(Changed::Unchanged(policy)) => Policy {
                source: Source::Settings,
                ..policy
            }
            .shown(),
            Ok(Changed::Saved(policy)) => {
                tracing::info!(
                    version = policy.version,
                    signers = policy.signers.len(),
                    user_id = claims.user_id,
                    "signature policy changed"
                );
                policy.shown()
            }
            Err(error) => Err(error),
        };
        match shown {
            Ok(shown) => Ok(UpdateSignaturePolicyResponse::Status200_TheCurrentPolicy(
                shown,
            )),
            Err(error) => {
                tracing::error!(%error, user_id = claims.user_id, "saving the signature policy failed");
                Err(())
            }
        }
    }
}

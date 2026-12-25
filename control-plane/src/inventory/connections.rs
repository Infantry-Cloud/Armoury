//! The connection coordinator: check a body, test it against the registry or feed, then seal and save it.

use armoury_httpapi::models::{self, AuthType, ConnectionTestResult, FailureCode};
use reqwest::Url;
use uuid::Uuid;

use super::{
    Credentials, Error, Failure, Inventory, Target,
    connector::Connector,
    store::CredentialChange,
    validate::{self, Supplied},
};
use crate::evidence::Person;

/// Why a save or a test cannot go on: the 4xx it answers, or a logged 500.
pub enum Refusal {
    Invalid(String),
    NotFound,
    TestFailed(ConnectionTestResult),
    Internal(Error),
}

impl From<Error> for Refusal {
    fn from(error: Error) -> Self {
        Self::Internal(error)
    }
}

/// A checked body: its target and the credentials to test and to store.
pub struct Checked {
    pub target: Target,
    credentials: Credentials,
    change: Option<Credentials>,
}

impl Inventory {
    /// Checks `input`; omitted credentials come from the stored connection `stored`.
    pub async fn check(
        &self,
        input: &models::ConnectionInput,
        stored: Option<Uuid>,
    ) -> Result<Checked, Refusal> {
        let target = validate::target(input).map_err(Refusal::Invalid)?;
        let saved = match stored {
            Some(id) => Some(self.store.target(id).await?.ok_or(Refusal::NotFound)?),
            None => None,
        };
        if let Some((saved, _)) = &saved
            && saved.kind != target.kind
        {
            return Err(Refusal::Invalid(format!(
                "the connection is a {} connection; its kind never changes",
                saved.kind
            )));
        }
        match validate::credentials(input).map_err(Refusal::Invalid)? {
            Supplied::New(credentials) => Ok(Checked {
                target,
                change: Some(credentials.clone()),
                credentials,
            }),
            Supplied::Keep => {
                let (Some(id), Some((saved, sealed))) = (stored, saved) else {
                    return Err(Refusal::Invalid(format!(
                        "auth type {} needs credentials",
                        input.auth_type
                    )));
                };
                if saved.auth_type != input.auth_type {
                    return Err(Refusal::Invalid(
                        "a new auth type needs new credentials".to_owned(),
                    ));
                }
                // The stored secret goes only to the address it was given for.
                if !same_origin(&saved.url, &target.url) {
                    return Err(Refusal::Invalid(
                        "a new address needs new credentials".to_owned(),
                    ));
                }
                let credentials = sealed
                    .and_then(|sealed| self.keys.open(id, &sealed).ok())
                    .and_then(|plain| serde_json::from_slice(&plain).ok())
                    .ok_or_else(|| Refusal::TestFailed(failed_test(&unreadable())))?;
                Ok(Checked {
                    target,
                    credentials,
                    change: None,
                })
            }
        }
    }

    pub async fn test(&self, checked: &Checked) -> ConnectionTestResult {
        let mut secrets = checked.credentials.secrets();
        let mut result =
            match Connector::open(&checked.target, &checked.credentials, &self.endpoints).await {
                Ok(mut connector) => {
                    let result = connector.test(&checked.target).await;
                    secrets.extend(connector.secrets());
                    result
                }
                Err(failure) => failed_test(&failure),
            };
        if let (Some(code), Some(message)) = (result.code, result.message.take()) {
            result.message = Some(Failure::new(code, message).redacted(&secrets).message);
        }
        result
    }

    /// Tests, then seals and saves: `create` without an ID, else `update`.
    pub async fn save(
        &self,
        queue: &riverqueue::Client,
        input: &models::ConnectionInput,
        existing: Option<Uuid>,
        person: &Person,
    ) -> Result<models::Connection, Refusal> {
        let checked = self.check(input, existing).await?;
        let result = self.test(&checked).await;
        if !result.ok {
            return Err(Refusal::TestFailed(result));
        }
        let id = existing.unwrap_or_else(Uuid::now_v7);
        let change = match &checked.change {
            None => CredentialChange::Keep,
            Some(_) if checked.target.auth_type == AuthType::Anonymous => CredentialChange::Remove,
            Some(credentials) => {
                let plain = serde_json::to_vec(credentials).map_err(Error::Json)?;
                CredentialChange::Replace(self.keys.seal(id, &plain).map_err(Error::from)?)
            }
        };
        match existing {
            None => Ok(self
                .store
                .create(queue, id, &checked.target, change, person)
                .await?),
            Some(id) => self
                .store
                .update(queue, id, &checked.target, change, person)
                .await?
                .ok_or(Refusal::NotFound),
        }
    }
}

fn unreadable() -> Failure {
    Failure::new(
        FailureCode::CredentialsUnreadable,
        "the stored credentials do not open with the configured master key",
    )
}

fn failed_test(failure: &Failure) -> ConnectionTestResult {
    let mut result = ConnectionTestResult::new(false, false);
    result.code = Some(failure.code);
    result.message = Some(failure.message.clone());
    result
}

/// Scheme, host and port: what decides where a request, and its credentials, go.
pub(super) fn same_origin(stored: &Url, new: &Url) -> bool {
    stored.scheme() == new.scheme()
        && stored.host_str() == new.host_str()
        && stored.port_or_known_default() == new.port_or_known_default()
}

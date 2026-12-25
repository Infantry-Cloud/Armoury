//! HTTP entrypoint of the connections: list, test, create, update and delete (admin for writes),
//! and Try again after a failed enumeration (analyst).

use armoury_httpapi::{
    apis::connections::{
        Connections, CreateConnectionResponse, DeleteConnectionResponse, ListConnectionsResponse,
        RetryConnectionResponse, TestConnectionResponse, UpdateConnectionResponse,
    },
    models::{self, ConnectionTestResult},
    types::Object,
};
use async_trait::async_trait;
use axum_extra::extract::CookieJar;
use headers::Host;
use http::Method;
use uuid::Uuid;

use super::connections::Refusal;
use crate::{
    auth::Claims,
    evidence::Person,
    httpapi::{Api, error_body},
};

const DEFAULT_PAGE: u32 = 50;
const INVALID: &str = "invalid_request";
const NOT_FOUND: &str = "not_found";
const TEST_FAILED: &str = "connection_test_failed";

/// The 422 envelope: the test result in `error.details.test`.
fn test_failed(result: &ConnectionTestResult) -> models::Error {
    let mut body = error_body(
        TEST_FAILED,
        "The connection test failed, so nothing was saved.",
    );
    if let Ok(test) = serde_json::to_value(result) {
        body.error.details = Some([("test".to_owned(), Object(test))].into_iter().collect());
    }
    body
}

fn invalid(reason: &str) -> models::Error {
    error_body(INVALID, &format!("The connection is not valid: {reason}."))
}

fn not_found() -> models::Error {
    error_body(NOT_FOUND, "No connection has this ID.")
}

#[async_trait]
impl Connections for Api {
    type Claims = Claims;

    async fn list_connections(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
        query: &models::ListConnectionsQueryParams,
    ) -> Result<ListConnectionsResponse, ()> {
        let after = match query.cursor.as_deref().map(Uuid::parse_str).transpose() {
            Ok(after) => after,
            Err(_) => {
                return Ok(
                    ListConnectionsResponse::Status400_TheCursorOrLimitIsNotValid(invalid(
                        "the cursor is not one this list gave",
                    )),
                );
            }
        };
        let limit = query.limit.unwrap_or(DEFAULT_PAGE).clamp(1, 100);
        match self.inventory.store.list(after, i64::from(limit)).await {
            Ok((items, total)) => {
                let mut page = models::Page::new(total);
                if items.len() == limit as usize {
                    page.next_cursor = items.last().map(|item| item.id.to_string());
                }
                Ok(ListConnectionsResponse::Status200_OnePageOfConnections(
                    models::ConnectionList::new(items, page),
                ))
            }
            Err(error) => {
                tracing::error!(%error, user_id = claims.user_id, "listing connections failed");
                Err(())
            }
        }
    }

    async fn test_connection(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
        query: &models::TestConnectionQueryParams,
        body: &models::ConnectionInput,
    ) -> Result<TestConnectionResponse, ()> {
        let checked = match self.inventory.check(body, query.connection_id).await {
            Ok(checked) => checked,
            Err(Refusal::Invalid(reason)) => {
                return Ok(
                    TestConnectionResponse::Status400_TheBodyIsNotAValidConnection(invalid(
                        &reason,
                    )),
                );
            }
            Err(Refusal::NotFound) => {
                return Ok(TestConnectionResponse::Status404_NoConnectionHasThe(
                    not_found(),
                ));
            }
            Err(Refusal::TestFailed(result)) => {
                return Ok(TestConnectionResponse::Status200_TheTestResult(result));
            }
            Err(Refusal::Internal(error)) => {
                tracing::error!(%error, user_id = claims.user_id, "testing a connection failed");
                return Err(());
            }
        };
        let result = self.inventory.test(&checked).await;
        tracing::info!(url = %checked.target.url, ok = result.ok, code = ?result.code, "connection tested");
        Ok(TestConnectionResponse::Status200_TheTestResult(result))
    }

    async fn create_connection(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
        body: &models::ConnectionInput,
    ) -> Result<CreateConnectionResponse, ()> {
        match self
            .inventory
            .save(&self.queue, body, None, &Person::of(claims))
            .await
        {
            Ok(saved) => {
                tracing::info!(connection_id = %saved.id, url = saved.url, user_id = claims.user_id, "connection created");
                Ok(CreateConnectionResponse::Status201_TheSavedConnection(
                    saved,
                ))
            }
            Err(Refusal::Invalid(reason)) => Ok(
                CreateConnectionResponse::Status400_TheBodyIsNotAValidConnection(invalid(&reason)),
            ),
            Err(Refusal::TestFailed(result)) => Ok(
                CreateConnectionResponse::Status422_TheConnectionTestFailedAndNothingIsSaved(
                    test_failed(&result),
                ),
            ),
            // Only an update names a stored connection.
            Err(Refusal::NotFound) => Err(()),
            Err(Refusal::Internal(error)) => {
                tracing::error!(%error, user_id = claims.user_id, "saving a connection failed");
                Err(())
            }
        }
    }

    async fn update_connection(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
        path: &models::UpdateConnectionPathParams,
        body: &models::ConnectionInput,
    ) -> Result<UpdateConnectionResponse, ()> {
        match self
            .inventory
            .save(&self.queue, body, Some(path.id), &Person::of(claims))
            .await
        {
            Ok(saved) => {
                tracing::info!(connection_id = %saved.id, url = saved.url, user_id = claims.user_id, "connection updated");
                Ok(UpdateConnectionResponse::Status200_TheSavedConnection(
                    saved,
                ))
            }
            Err(Refusal::Invalid(reason)) => Ok(
                UpdateConnectionResponse::Status400_TheBodyIsNotAValidConnection(invalid(&reason)),
            ),
            Err(Refusal::NotFound) => Ok(
                UpdateConnectionResponse::Status404_NoConnectionHasThisID(not_found()),
            ),
            Err(Refusal::TestFailed(result)) => Ok(
                UpdateConnectionResponse::Status422_TheConnectionTestFailedAndNothingIsChanged(
                    test_failed(&result),
                ),
            ),
            Err(Refusal::Internal(error)) => {
                tracing::error!(%error, connection_id = %path.id, "updating a connection failed");
                Err(())
            }
        }
    }

    async fn delete_connection(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
        path: &models::DeleteConnectionPathParams,
    ) -> Result<DeleteConnectionResponse, ()> {
        match self
            .inventory
            .store
            .delete(path.id, &Person::of(claims))
            .await
        {
            Ok(true) => {
                tracing::info!(connection_id = %path.id, user_id = claims.user_id, "connection deleted");
                Ok(DeleteConnectionResponse::Status204_Deleted)
            }
            Ok(false) => Ok(DeleteConnectionResponse::Status404_NoConnectionHasThisID(
                not_found(),
            )),
            Err(error) => {
                tracing::error!(%error, connection_id = %path.id, "deleting a connection failed");
                Err(())
            }
        }
    }

    async fn retry_connection(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
        path: &models::RetryConnectionPathParams,
    ) -> Result<RetryConnectionResponse, ()> {
        match self.software.retry(path.id).await {
            Ok(true) => {
                tracing::info!(connection_id = %path.id, user_id = claims.user_id, "enumeration retried");
                Ok(RetryConnectionResponse::Status202_Queued)
            }
            Ok(false) => Ok(RetryConnectionResponse::Status404_NoConnectionHasThisID(
                not_found(),
            )),
            Err(error) => {
                tracing::error!(%error, connection_id = %path.id, user_id = claims.user_id, "retrying the enumeration failed");
                Err(())
            }
        }
    }
}

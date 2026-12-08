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
pub enum CreateConnectionResponse {
    /// The saved connection; its enumeration is queued.
    Status201_TheSavedConnection
    (models::Connection)
    ,
    /// The body is not a valid connection (code `invalid_request`).
    Status400_TheBodyIsNotAValidConnection
    (models::Error)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
    ,
    /// The connection test failed and nothing is saved (code `connection_test_failed`); `error.details.test` holds the `ConnectionTestResult`.
    Status422_TheConnectionTestFailedAndNothingIsSaved
    (models::Error)
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[must_use]
#[allow(clippy::large_enum_variant)]
pub enum DeleteConnectionResponse {
    /// Deleted.
    Status204_Deleted
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
    ,
    /// No connection has this ID (code `not_found`).
    Status404_NoConnectionHasThisID
    (models::Error)
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[must_use]
#[allow(clippy::large_enum_variant)]
pub enum ListConnectionsResponse {
    /// One page of connections, oldest first.
    Status200_OnePageOfConnections
    (models::ConnectionList)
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
pub enum RetryConnectionResponse {
    /// Queued. The connection's enumeration is due now.
    Status202_Queued
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
    ,
    /// No connection has this ID (code `not_found`).
    Status404_NoConnectionHasThisID
    (models::Error)
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[must_use]
#[allow(clippy::large_enum_variant)]
pub enum TestConnectionResponse {
    /// The test result; `ok` is false when the registry refused or did not answer.
    Status200_TheTestResult
    (models::ConnectionTestResult)
    ,
    /// The body is not a valid connection (code `invalid_request`).
    Status400_TheBodyIsNotAValidConnection
    (models::Error)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
    ,
    /// No connection has the `connection_id` (code `not_found`).
    Status404_NoConnectionHasThe
    (models::Error)
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[must_use]
#[allow(clippy::large_enum_variant)]
pub enum UpdateConnectionResponse {
    /// The saved connection; its enumeration runs now.
    Status200_TheSavedConnection
    (models::Connection)
    ,
    /// The body is not a valid connection (code `invalid_request`).
    Status400_TheBodyIsNotAValidConnection
    (models::Error)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
    ,
    /// No connection has this ID (code `not_found`).
    Status404_NoConnectionHasThisID
    (models::Error)
    ,
    /// The connection test failed and nothing is changed (code `connection_test_failed`); `error.details.test` holds the `ConnectionTestResult`.
    Status422_TheConnectionTestFailedAndNothingIsChanged
    (models::Error)
}




/// Connections
#[async_trait]
#[allow(clippy::ptr_arg)]
pub trait Connections<E: std::fmt::Debug + Send + Sync + 'static = ()>: super::ErrorHandler<E> {
    type Claims;

    /// Test a registry connection, then save it and start its enumeration.
    ///
    /// CreateConnection - POST /api/v1/connections
    async fn create_connection(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
            body: &models::ConnectionInput,
    ) -> Result<CreateConnectionResponse, E>;

    /// Delete a connection; its artifacts stay without a connection.
    ///
    /// DeleteConnection - DELETE /api/v1/connections/{id}
    async fn delete_connection(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
      path_params: &models::DeleteConnectionPathParams,
    ) -> Result<DeleteConnectionResponse, E>;

    /// List the registry connections with their enumeration status.
    ///
    /// ListConnections - GET /api/v1/connections
    async fn list_connections(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
      query_params: &models::ListConnectionsQueryParams,
    ) -> Result<ListConnectionsResponse, E>;

    /// Enumerate a connection again now, after a failure.
    ///
    /// RetryConnection - POST /api/v1/connections/{id}/retries
    async fn retry_connection(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
      path_params: &models::RetryConnectionPathParams,
    ) -> Result<RetryConnectionResponse, E>;

    /// Test a registry connection without saving it.
    ///
    /// TestConnection - POST /api/v1/connections/test
    async fn test_connection(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
      query_params: &models::TestConnectionQueryParams,
            body: &models::ConnectionInput,
    ) -> Result<TestConnectionResponse, E>;

    /// Test and replace a connection; omitted credentials keep the stored ones.
    ///
    /// UpdateConnection - PUT /api/v1/connections/{id}
    async fn update_connection(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
      path_params: &models::UpdateConnectionPathParams,
            body: &models::ConnectionInput,
    ) -> Result<UpdateConnectionResponse, E>;
}

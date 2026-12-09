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
pub enum CreateClusterResponse {
    /// The pending cluster and its token; this is the only answer that shows the token.
    Status201_ThePendingClusterAndItsToken
    (models::ClusterEnrollment)
    ,
    /// The name is blank or not valid (code `invalid_request`).
    Status400_TheNameIsBlankOrNotValid
    (models::Error)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
    ,
    /// Another cluster has this name (code `name_in_use`).
    Status409_AnotherClusterHasThisName
    (models::Error)
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[must_use]
#[allow(clippy::large_enum_variant)]
pub enum CreateClusterEnrollmentResponse {
    /// The cluster and its new token. Enrolling with it keeps the cluster's ID and ends every earlier certificate, also after a revocation.
    Status201_TheClusterAndItsNewToken
    (models::ClusterEnrollment)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
    ,
    /// No cluster has this ID (code `not_found`).
    Status404_NoClusterHasThisID
    (models::Error)
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[must_use]
#[allow(clippy::large_enum_variant)]
pub enum ListClusterContainersResponse {
    /// One page of the running containers, by namespace, pod and container, with the time of the agent's last heartbeat. A revoked cluster keeps its rows, stale as of its revocation.
    Status200_OnePageOfTheRunningContainers
    (models::RunningContainerList)
    ,
    /// The cursor or limit is not valid (code `invalid_request`).
    Status400_TheCursorOrLimitIsNotValid
    (models::Error)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
    ,
    /// No cluster has this ID (code `not_found`).
    Status404_NoClusterHasThisID
    (models::Error)
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[must_use]
#[allow(clippy::large_enum_variant)]
pub enum ListClustersResponse {
    /// Every cluster, oldest first (ten at most at the scale anchor, so no pages).
    Status200_EveryCluster
    (models::ClusterList)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[must_use]
#[allow(clippy::large_enum_variant)]
pub enum RevokeClusterResponse {
    /// The revoked cluster with its revocation time.
    Status200_TheRevokedClusterWithItsRevocationTime
    (models::Cluster)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
    ,
    /// No cluster has this ID (code `not_found`).
    Status404_NoClusterHasThisID
    (models::Error)
}




/// Clusters
#[async_trait]
#[allow(clippy::ptr_arg)]
pub trait Clusters<E: std::fmt::Debug + Send + Sync + 'static = ()>: super::ErrorHandler<E> {
    type Claims;

    /// Add a pending cluster and issue its first enrollment token.
    ///
    /// CreateCluster - POST /api/v1/clusters
    async fn create_cluster(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
            body: &models::ClusterInput,
    ) -> Result<CreateClusterResponse, E>;

    /// Issue a new enrollment token for a cluster; it replaces an unused one.
    ///
    /// CreateClusterEnrollment - POST /api/v1/clusters/{id}/enrollments
    async fn create_cluster_enrollment(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
      path_params: &models::CreateClusterEnrollmentPathParams,
    ) -> Result<CreateClusterEnrollmentResponse, E>;

    /// List the containers that run in a cluster, as its agent reports them; never a secret.
    ///
    /// ListClusterContainers - GET /api/v1/clusters/{id}/containers
    async fn list_cluster_containers(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
      path_params: &models::ListClusterContainersPathParams,
      query_params: &models::ListClusterContainersQueryParams,
    ) -> Result<ListClusterContainersResponse, E>;

    /// List the clusters whose agents enrol, with their state; never a token.
    ///
    /// ListClusters - GET /api/v1/clusters
    async fn list_clusters(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
    ) -> Result<ListClustersResponse, E>;

    /// Revoke a cluster; its agent is refused at once and the cluster keeps its row and data.
    ///
    /// RevokeCluster - POST /api/v1/clusters/{id}/revocations
    async fn revoke_cluster(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
      path_params: &models::RevokeClusterPathParams,
    ) -> Result<RevokeClusterResponse, E>;
}

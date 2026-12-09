//! HTTP entrypoint of the clusters: list them and their running containers (every role), and create,
//! new token and revoke (admin). The token is in the answer that creates it and nowhere else.

use armoury_httpapi::{
    apis::clusters::{
        Clusters, CreateClusterEnrollmentResponse, CreateClusterResponse,
        ListClusterContainersResponse, ListClustersResponse, RevokeClusterResponse,
    },
    models,
};
use async_trait::async_trait;
use axum_extra::extract::CookieJar;
use headers::Host;
use http::Method;
use uuid::Uuid;

use super::{
    Error, Gateway,
    running::{Page, Row},
    store::{self, Cluster},
    token::Token,
};
use crate::{
    auth::Claims,
    httpapi::{Api, error_body},
};

const NAME_LIMIT: usize = 63;
const DEFAULT_PAGE: u32 = 100;

fn actor(claims: &Claims) -> String {
    format!("user:{}", claims.user_id)
}

fn not_found() -> models::Error {
    error_body("not_found", "No cluster has this ID.")
}

fn timestamp(microseconds: i64) -> Result<jiff::Timestamp, Error> {
    jiff::Timestamp::from_microsecond(microseconds).map_err(|_| Error::Validity)
}

fn model(cluster: &Cluster) -> Result<models::Cluster, Error> {
    let state = match cluster.state.as_str() {
        "enrolled" => models::ClusterState::Enrolled,
        "revoked" => models::ClusterState::Revoked,
        _ => models::ClusterState::Pending,
    };
    let created_at = timestamp(cluster.created_us)?;
    let mut shown = models::Cluster::new(cluster.id, cluster.name.clone(), state, created_at);
    shown.revoked_at = cluster.revoked_us.map(timestamp).transpose()?;
    Ok(shown)
}

fn running(row: Row) -> Result<models::RunningContainer, Error> {
    let mut shown = models::RunningContainer::new(
        row.namespace,
        row.workload_kind,
        row.workload_name,
        row.pod,
        row.container,
        row.image,
        row.digest.is_none(),
        timestamp(row.first_seen_us)?,
    );
    shown.digest = row.digest;
    Ok(shown)
}

fn running_list(page: Page) -> Result<models::RunningContainerList, Error> {
    let items = page
        .rows
        .into_iter()
        .map(running)
        .collect::<Result<_, _>>()?;
    let mut cursor = models::RunningContainerPage::new();
    cursor.next_cursor = page.next;
    let mut list = models::RunningContainerList::new(items, cursor);
    list.last_heartbeat_at = page.last_heartbeat_us.map(timestamp).transpose()?;
    list.stale_as_of = page.revoked_us.map(timestamp).transpose()?;
    Ok(list)
}

/// The outer spaces removed; `None` when the name is blank, too long or holds a control character.
fn cluster_name(name: &str) -> Option<&str> {
    let name = name.trim();
    let valid = !name.is_empty()
        && name.chars().count() <= NAME_LIMIT
        && !name.chars().any(char::is_control);
    valid.then_some(name)
}

impl Gateway {
    async fn list(&self) -> Result<Vec<models::Cluster>, Error> {
        let mut sql = self.pool.acquire().await?;
        store::list(&mut sql).await?.iter().map(model).collect()
    }

    /// A pending cluster and its first token; `None` when the name is in use.
    async fn create(
        &self,
        name: &str,
        actor: &str,
    ) -> Result<Option<models::ClusterEnrollment>, Error> {
        let authority = self.authority().await?;
        let mut transaction = self.pool.begin().await?;
        let Some(cluster) = store::create(&mut transaction, name, actor).await? else {
            return Ok(None);
        };
        let token = Token::generate().map_err(|_| Error::Random)?;
        let lifetime = self.config.token_lifetime;
        let expires =
            store::add_token(&mut transaction, &cluster, &token.hash(), lifetime, actor).await?;
        transaction.commit().await?;
        let text = token.text(authority.fingerprint());
        Ok(Some(models::ClusterEnrollment::new(
            model(&cluster)?,
            text,
            timestamp(expires)?,
        )))
    }

    /// A new token for the cluster `id`; it replaces an unused one.
    async fn new_token(
        &self,
        id: Uuid,
        actor: &str,
    ) -> Result<Option<models::ClusterEnrollment>, Error> {
        let authority = self.authority().await?;
        let mut transaction = self.pool.begin().await?;
        let Some(cluster) = store::lock(&mut transaction, id).await? else {
            return Ok(None);
        };
        let token = Token::generate().map_err(|_| Error::Random)?;
        let lifetime = self.config.token_lifetime;
        let expires =
            store::add_token(&mut transaction, &cluster, &token.hash(), lifetime, actor).await?;
        transaction.commit().await?;
        let text = token.text(authority.fingerprint());
        Ok(Some(models::ClusterEnrollment::new(
            model(&cluster)?,
            text,
            timestamp(expires)?,
        )))
    }

    /// Revokes the cluster `id`; a revoked cluster keeps its revocation and loses an unused token.
    async fn revoke(&self, id: Uuid, actor: &str) -> Result<Option<models::Cluster>, Error> {
        let mut transaction = self.pool.begin().await?;
        let Some(cluster) = store::lock(&mut transaction, id).await? else {
            return Ok(None);
        };
        let revoked = if cluster.state == "revoked" {
            // A token issued after the revocation is withdrawn; the revocation itself stays as it was.
            store::remove_unused_tokens(&mut transaction, cluster.id).await?;
            cluster
        } else {
            store::revoke(&mut transaction, &cluster, actor).await?
        };
        transaction.commit().await?;
        model(&revoked).map(Some)
    }
}

#[async_trait]
impl Clusters for Api {
    type Claims = Claims;

    async fn list_clusters(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
    ) -> Result<ListClustersResponse, ()> {
        match self.agents.list().await {
            Ok(items) => Ok(ListClustersResponse::Status200_EveryCluster(
                models::ClusterList::new(items),
            )),
            Err(error) => {
                tracing::error!(%error, user_id = claims.user_id, "listing clusters failed");
                Err(())
            }
        }
    }

    async fn create_cluster(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
        body: &models::ClusterInput,
    ) -> Result<CreateClusterResponse, ()> {
        let Some(name) = cluster_name(&body.name) else {
            let message = "The cluster name is blank, too long or holds a control character.";
            return Ok(CreateClusterResponse::Status400_TheNameIsBlankOrNotValid(
                error_body("invalid_request", message),
            ));
        };
        match self.agents.create(name, &actor(claims)).await {
            Ok(Some(created)) => {
                tracing::info!(cluster_id = %created.cluster.id, user_id = claims.user_id, "cluster created");
                Ok(CreateClusterResponse::Status201_ThePendingClusterAndItsToken(created))
            }
            Ok(None) => Ok(CreateClusterResponse::Status409_AnotherClusterHasThisName(
                error_body("name_in_use", "Another cluster has this name."),
            )),
            Err(error) => {
                tracing::error!(%error, user_id = claims.user_id, "creating a cluster failed");
                Err(())
            }
        }
    }

    async fn create_cluster_enrollment(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
        path: &models::CreateClusterEnrollmentPathParams,
    ) -> Result<CreateClusterEnrollmentResponse, ()> {
        match self.agents.new_token(path.id, &actor(claims)).await {
            Ok(Some(created)) => {
                tracing::info!(cluster_id = %path.id, user_id = claims.user_id, "enrollment token issued");
                Ok(CreateClusterEnrollmentResponse::Status201_TheClusterAndItsNewToken(created))
            }
            Ok(None) => {
                Ok(CreateClusterEnrollmentResponse::Status404_NoClusterHasThisID(not_found()))
            }
            Err(error) => {
                tracing::error!(%error, cluster_id = %path.id, "issuing an enrollment token failed");
                Err(())
            }
        }
    }

    async fn list_cluster_containers(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
        path: &models::ListClusterContainersPathParams,
        query: &models::ListClusterContainersQueryParams,
    ) -> Result<ListClusterContainersResponse, ()> {
        let limit = query.limit.unwrap_or(DEFAULT_PAGE).clamp(1, 500);
        let namespace = query.namespace.as_deref();
        let read = self
            .agents
            .containers(path.id, namespace, query.cursor.as_deref(), limit)
            .await;
        let failed = |error: Error| {
            tracing::error!(%error, cluster_id = %path.id, user_id = claims.user_id, "listing running containers failed");
        };
        match read.and_then(|page| page.map(running_list).transpose().map_err(Some)) {
            Ok(Some(list)) => {
                Ok(ListClusterContainersResponse::Status200_OnePageOfTheRunningContainers(list))
            }
            Ok(None) => Ok(ListClusterContainersResponse::Status404_NoClusterHasThisID(
                not_found(),
            )),
            Err(None) => Ok(
                ListClusterContainersResponse::Status400_TheCursorOrLimitIsNotValid(error_body(
                    "invalid_request",
                    "The running containers list is not valid: the cursor is not one this list gave.",
                )),
            ),
            Err(Some(error)) => {
                failed(error);
                Err(())
            }
        }
    }

    async fn revoke_cluster(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
        path: &models::RevokeClusterPathParams,
    ) -> Result<RevokeClusterResponse, ()> {
        match self.agents.revoke(path.id, &actor(claims)).await {
            Ok(Some(revoked)) => {
                tracing::info!(cluster_id = %path.id, user_id = claims.user_id, "cluster revoked");
                Ok(
                    RevokeClusterResponse::Status200_TheRevokedClusterWithItsRevocationTime(
                        revoked,
                    ),
                )
            }
            Ok(None) => Ok(RevokeClusterResponse::Status404_NoClusterHasThisID(
                not_found(),
            )),
            Err(error) => {
                tracing::error!(%error, cluster_id = %path.id, "revoking a cluster failed");
                Err(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::cluster_name;

    #[test]
    fn a_cluster_name_is_trimmed_and_never_blank() {
        assert_eq!(cluster_name("  prod-eu-west "), Some("prod-eu-west"));
        assert_eq!(cluster_name(" "), None);
        assert_eq!(cluster_name("a\u{7}b"), None);
        assert_eq!(cluster_name(&"x".repeat(64)), None);
    }
}

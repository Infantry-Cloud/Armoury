//! Health capability: liveness (`healthz`) and readiness (`readyz`) of the control plane.

use armoury_httpapi::{
    apis::health::{GetHealthzResponse, GetReadyzResponse, Health},
    models,
};
use async_trait::async_trait;
use axum_extra::extract::CookieJar;
use headers::Host;
use http::Method;
use sqlx::PgPool;

use crate::{
    blob,
    httpapi::Api,
    postgres::{self, SchemaVersionError},
};

/// The dependencies that `readyz` checks on every request.
#[derive(Clone, Debug)]
pub struct Readiness {
    pool: PgPool,
    store: blob::Store,
    database: String,
    needed_version: i64,
}

impl Readiness {
    /// `database` names the database in logs (`host:port`); it must hold no credential.
    pub fn new(pool: PgPool, store: blob::Store, database: String, needed_version: i64) -> Self {
        Self {
            pool,
            store,
            database,
            needed_version,
        }
    }

    /// The applied schema version, or a message that names the first dependency that is not ready.
    /// NOTE: `readyz` is unauthenticated, so messages hold no host, port or endpoint; the log does.
    pub async fn check(&self) -> Result<i64, String> {
        let version = match postgres::schema_version(&self.pool).await {
            Ok(version) => version,
            Err(SchemaVersionError::Unavailable) => {
                tracing::info!(database = %self.database, "database check failed");
                return Err("the database does not answer or refuses the login".to_owned());
            }
            Err(SchemaVersionError::NotMigrated) => 0,
        };
        if version < self.needed_version {
            return Err(format!(
                "the schema is at version {version}, this control plane needs {}; the migration Job has not finished",
                self.needed_version
            ));
        }
        match self.store.bucket_exists().await {
            Ok(true) => Ok(version),
            Ok(false) => Err(format!(
                "the bucket {} does not exist in the object store",
                self.store.bucket_name()
            )),
            Err(error) => {
                tracing::info!(%error, endpoint = self.store.endpoint(), "bucket check failed");
                Err(format!(
                    "the object store does not answer or refuses the check of the bucket {}",
                    self.store.bucket_name()
                ))
            }
        }
    }
}

#[async_trait]
impl Health for Api {
    async fn get_healthz(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
    ) -> Result<GetHealthzResponse, ()> {
        Ok(
            GetHealthzResponse::Status200_TheControlPlaneIsServingRequests(models::Health::new(
                "ok".to_owned(),
            )),
        )
    }

    async fn get_readyz(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
    ) -> Result<GetReadyzResponse, ()> {
        Ok(match self.readiness.check().await {
            Ok(version) => GetReadyzResponse::Status200_TheDatabaseAnswers(models::Readiness::new(
                "ready".to_owned(),
                version,
            )),
            Err(message) => {
                tracing::info!(%message, "not ready");
                GetReadyzResponse::Status503_ADependencyIsNotReady(models::Error::new(
                    models::ErrorBody::new("not_ready".to_owned(), message),
                ))
            }
        })
    }
}

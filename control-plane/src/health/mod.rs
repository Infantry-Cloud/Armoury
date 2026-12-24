//! Health capability: liveness (`healthz`), readiness (`readyz`) and storage health (`health`).

mod storage;

use armoury_httpapi::{
    apis::health::{GetHealthResponse, GetHealthzResponse, GetReadyzResponse, Health},
    models,
};
use async_trait::async_trait;
use axum_extra::extract::CookieJar;
use headers::Host;
use http::Method;
use sqlx::PgPool;

use crate::{auth::Claims, blob, httpapi::Api, postgres};

pub use storage::{Capacity, Storage, StorageConfig};

/// How long `readyz` waits for the database; the chart's probe timeout (10 s) also covers S3.
const DATABASE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(3);

/// Why the control plane is not ready, or the storage health cannot be read.
/// NOTE: `readyz` is unauthenticated, so the readiness messages hold no host, port or endpoint.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the database does not answer or refuses the login")]
    DatabaseUnavailable,
    #[error(
        "the schema is at version {version}, this control plane needs {needed}; the migration Job has not finished"
    )]
    SchemaBehind { version: i64, needed: i64 },
    #[error("the bucket {0} does not exist in the object store")]
    BucketMissing(String),
    #[error("the object store does not answer or refuses the check of the bucket {0}")]
    StoreUnavailable(String),
    #[error("{name} has an invalid value {value:?}")]
    InvalidSetting { name: &'static str, value: String },
    #[error("reading the storage sizes failed: {0}")]
    Sql(#[from] sqlx::Error),
}

impl Error {
    /// The `readyz` code: the review panel names a database outage by it (Story 5.4).
    fn code(&self) -> &'static str {
        match self {
            Self::DatabaseUnavailable => "database_unavailable",
            _ => "not_ready",
        }
    }
}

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

    /// The applied schema version, or the first dependency that is not ready.
    pub async fn check(&self) -> Result<i64, Error> {
        let answer =
            tokio::time::timeout(DATABASE_TIMEOUT, postgres::schema_version(&self.pool)).await;
        let version = match answer {
            Ok(Ok(version)) => version,
            Ok(Err(postgres::Error::NotMigrated)) => 0,
            Err(_) => {
                tracing::info!(database = %self.database, waited = ?DATABASE_TIMEOUT, "database check timed out");
                return Err(Error::DatabaseUnavailable);
            }
            Ok(Err(error)) => {
                tracing::info!(database = %self.database, %error, "database check failed");
                return Err(Error::DatabaseUnavailable);
            }
        };
        if version < self.needed_version {
            return Err(Error::SchemaBehind {
                version,
                needed: self.needed_version,
            });
        }
        let bucket = self.store.bucket_name().to_owned();
        match self.store.bucket_exists().await {
            Ok(true) => Ok(version),
            Ok(false) => Err(Error::BucketMissing(bucket)),
            Err(error) => {
                tracing::info!(%error, endpoint = self.store.endpoint(), "bucket check failed");
                Err(Error::StoreUnavailable(bucket))
            }
        }
    }
}

#[async_trait]
impl Health for Api {
    type Claims = Claims;

    async fn get_health(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
    ) -> Result<GetHealthResponse, ()> {
        match self.storage.report().await {
            Ok(report) => Ok(GetHealthResponse::Status200_TheStorageSizes(report)),
            Err(error) => {
                tracing::error!(%error, user_id = claims.user_id, "reading the storage health failed");
                Err(())
            }
        }
    }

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
            Err(error) => {
                tracing::info!(%error, "not ready");
                GetReadyzResponse::Status503_ADependencyIsNotReady(models::Error::new(
                    models::ErrorBody::new(error.code().to_owned(), error.to_string()),
                ))
            }
        })
    }
}

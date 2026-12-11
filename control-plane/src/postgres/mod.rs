//! Database capability: connection settings, the application pool and the schema version.

mod migrate;

use std::{str::FromStr, time::Duration};

use sqlx::{
    PgPool,
    migrate::Migrator,
    postgres::{PgConnectOptions, PgPoolOptions, PgSslMode},
};

use migrate::RIVER_SCHEMA;
pub use migrate::{maintain, migrate, parse_timeout};

/// How long a caller waits for a pooled connection; `readyz` has its own shorter bound.
/// NOTE: a new connection through a port-forward or a slow network can take 2 to 3 s (DW-90).
const ACQUIRE_TIMEOUT: Duration = Duration::from_secs(10);
/// Connections for River's producers, leader and maintenance and for HTTP requests.
const SHARED_CONNECTIONS: u32 = 8;
/// sqlx records applied migrations here; the application login may only read it.
const SCHEMA_VERSION_TABLE: &str = "public._sqlx_migrations";

/// The River queue on the application pool, in its own schema.
/// NOTE: no reindexer: `REINDEX` needs table ownership, which the application login lacks.
pub fn queue_database(pool: PgPool) -> Result<riverqueue::database::PostgresDatabase, Error> {
    let schema = riverqueue::database::SchemaName::new(RIVER_SCHEMA)
        .map_err(|error| Error::Precondition(error.to_string()))?;
    Ok(riverqueue::database::PostgresDatabase::new(pool)
        .with_schema(schema)
        .with_reindex(
            riverqueue::database::PostgresReindexConfig::default()
                .with_index_names(Vec::<String>::new()),
        ))
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0} is not set")]
    MissingSetting(&'static str),
    #[error("{name} has an invalid value {value:?}")]
    InvalidSetting { name: &'static str, value: String },
    #[error(
        "no database answered at {host}:{port} within {waited:?} (ARMOURY_MIGRATE_TIMEOUT); last error: {last}"
    )]
    Unreachable {
        host: String,
        port: u16,
        waited: Duration,
        last: sqlx::Error,
    },
    #[error("database precondition not met: {0}")]
    Precondition(String),
    #[error("River migrations failed: {0}")]
    River(#[from] riverqueue_migrate::Error),
    #[error("schema migrations failed: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
    #[error("database statement failed: {0}")]
    Sql(#[from] sqlx::Error),
    /// The database answered, but the schema is not migrated or not readable.
    #[error("the schema is not migrated or not readable")]
    NotMigrated,
    /// The database did not answer or refused the login.
    #[error("the database does not answer or refuses the login: {0}")]
    Unavailable(#[source] sqlx::Error),
}

/// Connection settings from `ARMOURY_DB_*`. The password never appears in `Debug` output.
#[derive(Clone)]
pub struct Config {
    pub host: String,
    pub port: u16,
    pub database: String,
    pub user: String,
    password: String,
    ssl_mode: PgSslMode,
    /// The application login that `migrate` grants to (`ARMOURY_DB_APP_USER`, Job only).
    pub app_user: Option<String>,
}

impl std::fmt::Debug for Config {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Config")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("database", &self.database)
            .field("user", &self.user)
            .field("ssl_mode", &self.ssl_mode)
            .field("app_user", &self.app_user)
            .finish_non_exhaustive()
    }
}

impl Config {
    pub fn from_env() -> Result<Self, Error> {
        let port = optional("ARMOURY_DB_PORT").unwrap_or_else(|| "5432".to_owned());
        let ssl_mode = optional("ARMOURY_DB_SSLMODE").unwrap_or_else(|| "prefer".to_owned());
        Ok(Self {
            host: required("ARMOURY_DB_HOST")?,
            port: port.parse().map_err(|_| Error::InvalidSetting {
                name: "ARMOURY_DB_PORT",
                value: port.clone(),
            })?,
            database: required("ARMOURY_DB_NAME")?,
            user: required("ARMOURY_DB_USER")?,
            password: required("ARMOURY_DB_PASSWORD")?,
            ssl_mode: PgSslMode::from_str(&ssl_mode).map_err(|_| Error::InvalidSetting {
                name: "ARMOURY_DB_SSLMODE",
                value: ssl_mode.clone(),
            })?,
            app_user: optional("ARMOURY_DB_APP_USER"),
        })
    }

    fn connect_options(&self) -> PgConnectOptions {
        PgConnectOptions::new()
            .host(&self.host)
            .port(self.port)
            .database(&self.database)
            .username(&self.user)
            .password(&self.password)
            .ssl_mode(self.ssl_mode)
            .application_name("armoury")
            // NOTE: a role-level search_path must not move `_sqlx_migrations` out of `public`.
            .options([("search_path", "public")])
    }

    /// A pool that connects on first use, so the control plane serves while the database is down.
    /// It has one connection for each of the `workers` job slots, plus the shared connections.
    pub fn lazy_pool(&self, workers: usize) -> PgPool {
        PgPoolOptions::new()
            .max_connections(pool_size(workers))
            .acquire_timeout(ACQUIRE_TIMEOUT)
            .connect_lazy_with(self.connect_options())
    }
}

/// The connection limit of the application pool for `workers` job slots.
fn pool_size(workers: usize) -> u32 {
    u32::try_from(workers)
        .unwrap_or(u32::MAX)
        .saturating_add(SHARED_CONNECTIONS)
}

/// The forward-only migrations in `control-plane/migrations`, compiled into the binary.
pub fn migrator() -> Migrator {
    sqlx::migrate!("./migrations")
}

/// The schema version that this binary needs: its highest compiled migration.
pub fn compiled_schema_version() -> i64 {
    migrator()
        .iter()
        .map(|migration| migration.version)
        .max()
        .unwrap_or(0)
}

/// The highest applied migration, as the application login sees it: `NotMigrated` or `Unavailable`
/// when it cannot be read.
pub async fn schema_version(pool: &PgPool) -> Result<i64, Error> {
    let query = format!("SELECT max(version) FROM {SCHEMA_VERSION_TABLE} WHERE success");
    match sqlx::query_scalar::<_, Option<i64>>(sqlx::AssertSqlSafe(query))
        .fetch_one(pool)
        .await
    {
        Ok(version) => Ok(version.unwrap_or(0)),
        Err(sqlx::Error::Database(error))
            if matches!(error.code().as_deref(), Some("42P01" | "42501")) =>
        {
            Err(Error::NotMigrated)
        }
        Err(error) => Err(Error::Unavailable(error)),
    }
}

/// An interval setting `name`, like `30s`, `15m` or `6h`; `default` when unset; Err for zero, no unit
/// or an unreadable value, naming the setting and `examples`.
pub fn interval_setting(
    name: &str,
    value: Option<&str>,
    default: Duration,
    examples: &str,
) -> Result<Duration, String> {
    let Some(value) = value else {
        return Ok(default);
    };
    // `parse_timeout` reads a bare number as seconds; the documented form always has a unit.
    let has_unit = value.trim().ends_with(['s', 'm', 'h']);
    parse_timeout(value)
        .filter(|interval| has_unit && !interval.is_zero())
        .ok_or_else(|| format!("{name} {value:?} is not a positive time like {examples}"))
}

fn optional(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

fn required(name: &'static str) -> Result<String, Error> {
    optional(name).ok_or(Error::MissingSetting(name))
}

/// A Postgres identifier, quoted; names come from configuration, never from requests.
fn quote_identifier(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_identifiers() {
        assert_eq!(quote_identifier("armoury_app"), "\"armoury_app\"");
        assert_eq!(quote_identifier("a\"b"), "\"a\"\"b\"");
    }

    #[test]
    fn the_pool_has_a_connection_per_job_slot_and_the_shared_ones() {
        assert_eq!(pool_size(6), 14);
        assert_eq!(pool_size(usize::MAX), u32::MAX);
    }

    #[test]
    fn the_compiled_version_is_the_highest_migration() {
        assert!(compiled_schema_version() >= 1);
    }
}

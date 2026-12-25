//! `armoury migrate`, database part: connect with retry, check preconditions, run River and sqlx
//! migrations, month partitions, then (re-)apply the application login's grants.

use std::time::{Duration, Instant};

use riverqueue_migrate::{PostgresMigrator, SchemaName};
use sqlx::{AssertSqlSafe, PgPool, postgres::PgPoolOptions};

use super::{Config, Error, migrator, quote_identifier};

/// River's tables live in their own schema, so the application grants stay narrow.
pub const RIVER_SCHEMA: &str = "river";
/// The AGE graph; `create_graph` makes a schema of the same name.
const GRAPH_SCHEMA: &str = "armoury";
/// Month partitions that exist ahead of the current month after `migrate` and `maintain`.
const MONTHS_AHEAD: i32 = 3;
const RETRY_DELAY: Duration = Duration::from_secs(1);
const ATTEMPT_TIMEOUT: Duration = Duration::from_secs(10);

/// Prepares the database as the owner login and returns the applied schema version.
pub async fn migrate(config: &Config, timeout: Duration) -> Result<i64, Error> {
    let app_user = config
        .app_user
        .clone()
        .ok_or(Error::MissingSetting("ARMOURY_DB_APP_USER"))?;
    let pool = connect_with_retry(config, timeout).await?;
    check_preconditions(&pool, config, &app_user).await?;

    sqlx::query(AssertSqlSafe(format!(
        "CREATE SCHEMA IF NOT EXISTS {}",
        quote_identifier(RIVER_SCHEMA)
    )))
    .execute(&pool)
    .await?;
    let schema =
        SchemaName::new(RIVER_SCHEMA).map_err(|error| Error::Precondition(error.to_string()))?;
    let river = PostgresMigrator::new(pool.clone())
        .with_schema(schema)
        .migrate_up()
        .await?;
    tracing::info!(applied = ?river, "River migrations done");

    migrator().run(&pool).await?;
    let version = super::schema_version(&pool).await.map_err(|error| {
        Error::Precondition(format!(
            "the owner login cannot read the schema version: {error}"
        ))
    })?;
    tracing::info!(version, "schema migrations done");

    let created = ensure_partitions(&pool).await?;
    tracing::info!(
        created,
        months_ahead = MONTHS_AHEAD,
        "month partitions ready"
    );
    grant(&pool, &config.database, &app_user).await?;
    tracing::info!(app_user, "grants applied");
    pool.close().await;
    Ok(version)
}

/// `armoury maintain` (the daily CronJob), as the owner login: the missing month partitions.
pub async fn maintain(config: &Config) -> Result<i32, Error> {
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(ATTEMPT_TIMEOUT)
        .connect_with(config.connect_options())
        .await?;
    let created = ensure_partitions(&pool).await;
    pool.close().await;
    created
}

/// Creates the month partitions of the ledger and every history table up to `MONTHS_AHEAD`.
async fn ensure_partitions(pool: &PgPool) -> Result<i32, Error> {
    Ok(sqlx::query_scalar("SELECT evidence.ensure_partitions($1)")
        .bind(MONTHS_AHEAD)
        .fetch_one(pool)
        .await?)
}

/// Parses `ARMOURY_MIGRATE_TIMEOUT`: a whole number with `s`, `m` or `h`, or plain seconds.
pub fn parse_timeout(value: &str) -> Option<Duration> {
    let value = value.trim();
    let (number, unit) = match value.char_indices().last()? {
        (index, 's') => (&value[..index], 1),
        (index, 'm') => (&value[..index], 60),
        (index, 'h') => (&value[..index], 3600),
        _ => (value, 1),
    };
    number
        .parse::<u64>()
        .ok()
        .and_then(|count| count.checked_mul(unit))
        .map(Duration::from_secs)
}

/// The database may still be starting (a post-install hook runs beside it), so keep trying.
async fn connect_with_retry(config: &Config, timeout: Duration) -> Result<PgPool, Error> {
    let deadline = Instant::now() + timeout;
    let mut attempt = 0_u32;
    loop {
        attempt += 1;
        let remaining = deadline.saturating_duration_since(Instant::now());
        let connect = PgPoolOptions::new()
            .max_connections(2)
            .connect_with(config.connect_options());
        let last = match tokio::time::timeout(
            remaining.clamp(RETRY_DELAY, ATTEMPT_TIMEOUT),
            connect,
        )
        .await
        {
            Ok(Ok(pool)) => return Ok(pool),
            Ok(Err(error)) => error,
            Err(_) => sqlx::Error::PoolTimedOut,
        };
        tracing::warn!(attempt, host = %config.host, port = config.port, error = %last, "database not answering yet");
        let now = Instant::now();
        if now >= deadline {
            return Err(Error::Unreachable {
                host: config.host.clone(),
                port: config.port,
                waited: timeout,
                last,
            });
        }
        tokio::time::sleep(RETRY_DELAY.min(deadline - now)).await;
    }
}

/// The external-database rights that the chart documentation lists, each with a clear message.
async fn check_preconditions(pool: &PgPool, config: &Config, app_user: &str) -> Result<(), Error> {
    let can_create_schemas: bool =
        sqlx::query_scalar("SELECT has_database_privilege(current_database(), 'CREATE')")
            .fetch_one(pool)
            .await?;
    if !can_create_schemas {
        return Err(Error::Precondition(format!(
            "the owner login {} cannot create schemas in database {}; make it the database owner",
            config.user, config.database
        )));
    }
    let age_installed: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM pg_extension WHERE extname = 'age')")
            .fetch_one(pool)
            .await?;
    if !age_installed {
        return Err(Error::Precondition(format!(
            "the AGE extension (age) is not installed in database {}; an administrator runs CREATE EXTENSION age",
            config.database
        )));
    }
    // NOTE: without GRANT OPTION the later GRANT to the application login only warns.
    let can_use_age: bool =
        sqlx::query_scalar("SELECT has_schema_privilege('ag_catalog', 'USAGE WITH GRANT OPTION')")
            .fetch_one(pool)
            .await?;
    if !can_use_age {
        return Err(Error::Precondition(format!(
            "the owner login {} cannot use and grant the AGE extension (age); an administrator runs GRANT USAGE ON SCHEMA ag_catalog TO {} WITH GRANT OPTION",
            config.user, config.user
        )));
    }
    let app_exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = $1 AND rolcanlogin)",
    )
    .bind(app_user)
    .fetch_one(pool)
    .await?;
    if !app_exists {
        return Err(Error::Precondition(format!(
            "the application login {app_user} does not exist or cannot log in; an administrator creates it with LOGIN"
        )));
    }
    Ok(())
}

/// Re-applied on every run, so a replaced application login gets its rights again.
async fn grant(pool: &PgPool, database: &str, app_user: &str) -> Result<(), Error> {
    let app = quote_identifier(app_user);
    let database = quote_identifier(database);
    let river = quote_identifier(RIVER_SCHEMA);
    let graph = quote_identifier(GRAPH_SCHEMA);
    let statements = [
        // NOTE: keeps PostgreSQL 15+ closed; before 15 the owner login does not own `public`, so
        // this only warns there (the documented minimum is 15).
        "REVOKE CREATE ON SCHEMA public FROM PUBLIC".to_owned(),
        // NOTE: PUBLIC keeps TEMPORARY on a new database, so the application could create tables.
        format!("REVOKE TEMPORARY ON DATABASE {database} FROM PUBLIC"),
        format!("GRANT SELECT ON {} TO {app}", super::SCHEMA_VERSION_TABLE),
        format!("GRANT SELECT, INSERT, UPDATE, DELETE ON public.sessions TO {app}"),
        format!("GRANT SELECT, INSERT, UPDATE, DELETE ON public.user_preferences TO {app}"),
        format!("GRANT USAGE ON SCHEMA {river} TO {app}"),
        format!("GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA {river} TO {app}"),
        format!("GRANT USAGE, SELECT, UPDATE ON ALL SEQUENCES IN SCHEMA {river} TO {app}"),
        format!("GRANT USAGE ON SCHEMA ag_catalog TO {app}"),
        format!("GRANT USAGE ON SCHEMA {graph} TO {app}"),
        format!("GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA {graph} TO {app}"),
        format!("GRANT USAGE, SELECT, UPDATE ON ALL SEQUENCES IN SCHEMA {graph} TO {app}"),
        // Evidence: append through the one definer function, read the ledger and history; the
        // database, not the application, keeps the entries and versions as they were written.
        "REVOKE EXECUTE ON ALL FUNCTIONS IN SCHEMA evidence FROM PUBLIC".to_owned(),
        format!("GRANT USAGE ON SCHEMA evidence TO {app}"),
        format!(
            "GRANT EXECUTE ON FUNCTION evidence.append(text, text, jsonb, text, jsonb, text, uuid) TO {app}"
        ),
        format!("GRANT EXECUTE ON FUNCTION evidence.partition_runway() TO {app}"),
        format!("GRANT EXECUTE ON FUNCTION evidence.month_partitioned_tables() TO {app}"),
        format!(
            "GRANT EXECUTE ON FUNCTION evidence.partition_covers(regclass, timestamptz) TO {app}"
        ),
        format!("GRANT EXECUTE ON FUNCTION evidence.month_start(timestamptz, integer) TO {app}"),
        // Inventory: rows only, no ownership; the history tables get their reads with the month tables.
        format!("GRANT USAGE ON SCHEMA inventory TO {app}"),
        format!(
            "GRANT SELECT, INSERT, UPDATE, DELETE ON inventory.connections, \
             inventory.connection_credentials, inventory.enumeration_progress, inventory.artifacts, \
             inventory.sboms, inventory.sbom_packages, inventory.sbom_match_keys, \
             inventory.repository_visits TO {app}"
        ),
        // Signatures (Story 4.10): a policy version is never changed; a check replaces its row.
        format!("GRANT SELECT, INSERT ON inventory.signature_policies TO {app}"),
        format!("GRANT SELECT, INSERT, UPDATE ON inventory.signature_checks TO {app}"),
        // Feeds and scans: an activated DB is recorded once; only a row from before Story 4.1 gets
        // its checksum and retrieval time once. Scans replace findings.
        format!("GRANT USAGE ON SCHEMA feeds, scan TO {app}"),
        format!("GRANT SELECT, INSERT ON feeds.grype_databases TO {app}"),
        format!("GRANT UPDATE (checksum, retrieved_at) ON feeds.grype_databases TO {app}"),
        // Bundle imports (Story 4.6): a row is never changed.
        format!("GRANT SELECT, INSERT ON feeds.bundle_imports TO {app}"),
        format!("GRANT SELECT, INSERT, UPDATE, DELETE ON scan.scans, scan.findings TO {app}"),
        format!("GRANT EXECUTE ON FUNCTION scan.backlog() TO {app}"),
        // Re-evaluation (Story 4.2): a resolved finding and a run's selection are never changed.
        format!("GRANT SELECT, INSERT ON scan.resolved_findings TO {app}"),
        format!("GRANT SELECT ON scan.evaluations TO {app}"),
        format!("GRANT USAGE ON SCHEMA reeval TO {app}"),
        format!("GRANT SELECT, INSERT, UPDATE ON reeval.runs TO {app}"),
        format!("GRANT SELECT, INSERT ON reeval.selected TO {app}"),
        // OSV passes (Story 4.13): a pass is inserted at its start and updated once at its finish.
        format!("GRANT SELECT, INSERT, UPDATE ON scan.osv_runs TO {app}"),
        // Enrichment (Story 4.3): a snapshot row is never changed; only its entries are replaced.
        format!("GRANT USAGE ON SCHEMA enrichment TO {app}"),
        format!("GRANT SELECT, INSERT ON enrichment.snapshots TO {app}"),
        format!(
            "GRANT SELECT, INSERT, DELETE ON enrichment.kev, enrichment.epss, enrichment.end_of_life TO {app}"
        ),
        // CVE List and OSV records (Story 4.4): never deleted; an update keeps the old version in history.
        format!(
            "GRANT SELECT, INSERT, UPDATE ON enrichment.cve_records, enrichment.osv_records TO {app}"
        ),
        // Triage (Story 5.3): a decision is never changed or deleted; a new one supersedes it.
        format!("GRANT USAGE ON SCHEMA triage TO {app}"),
        format!("GRANT SELECT, INSERT ON triage.decisions TO {app}"),
        // Vendor VEX (Story 5.7): a document and what it states are never changed or deleted.
        format!(
            "GRANT SELECT, INSERT ON triage.vex_documents, triage.vex_statements, \
             triage.vex_products TO {app}"
        ),
        format!("GRANT EXECUTE ON FUNCTION inventory.purl_base(text) TO {app}"),
        // Agent gateway: a cluster row is never deleted (a revocation keeps it); the CA is made once,
        // and a master-key rotation updates only its sealed key.
        format!("GRANT USAGE ON SCHEMA agentgw TO {app}"),
        format!("GRANT SELECT, INSERT, UPDATE ON agentgw.clusters TO {app}"),
        format!("GRANT SELECT, INSERT, UPDATE, DELETE ON agentgw.enrollment_tokens TO {app}"),
        format!("GRANT SELECT, INSERT, UPDATE ON agentgw.authority TO {app}"),
        // Running rows are never deleted: a stopped container gets an end time (Story 3.2).
        format!("GRANT SELECT, INSERT, UPDATE ON agentgw.containers TO {app}"),
        format!("GRANT SELECT, INSERT, UPDATE ON agentgw.heartbeats TO {app}"),
    ];
    let month_tables: Vec<String> =
        sqlx::query_scalar("SELECT t::text FROM evidence.month_partitioned_tables() AS t")
            .fetch_all(pool)
            .await?;
    // NOTE: the parent's grant covers reads through it; partitions get no grant of their own.
    let reads = month_tables
        .iter()
        .map(|table| format!("GRANT SELECT ON {table} TO {app}"));
    let mut transaction = pool.begin().await?;
    for statement in statements.into_iter().chain(reads) {
        sqlx::query(AssertSqlSafe(statement))
            .execute(&mut *transaction)
            .await?;
    }
    transaction.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_timeouts() {
        assert_eq!(parse_timeout("3s"), Some(Duration::from_secs(3)));
        assert_eq!(parse_timeout("10m"), Some(Duration::from_secs(600)));
        assert_eq!(parse_timeout("1h"), Some(Duration::from_secs(3600)));
        assert_eq!(parse_timeout("45"), Some(Duration::from_secs(45)));
        assert_eq!(parse_timeout("soon"), None);
        assert_eq!(parse_timeout(""), None);
    }
}

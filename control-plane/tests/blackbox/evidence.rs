//! Story 2.1 evidence helpers: ledger appends, month partitions, the test clock, a fixture table
//! with history, and the `maintain` and `store-check` commands.

use std::time::Duration;

use serde_json::{Value, json};
use sqlx::{
    AssertSqlSafe, PgConnection, PgPool, query, query_as, query_scalar, raw_sql, types::Uuid,
};

use super::{Finished, Settings, TestResult, database::Database, run_to_exit};

pub const LEDGER: &str = "evidence.ledger";
/// The evidence-bearing fixture table of `fixture_table` and its history table.
pub const FIXTURE: &str = "fixture.connection";
pub const FIXTURE_HISTORY: &str = "fixture.connection_history";

/// Named arguments: the tests fix the argument names of `evidence.append`, not their order.
const APPEND: &str = "SELECT evidence.append(entry_type => $1, subject => $2, payload => $3::jsonb, \
     payload_digest => $4, tool_versions => $5::jsonb, actor => $6, supersedes => $7)";
const ENTRIES: &str = "SELECT seq, id, entry_type, subject, payload::text AS payload, payload_digest, \
     tool_versions::text AS tool_versions, actor, supersedes, encode(prev_hash, 'hex') AS prev_hash, \
     encode(hash, 'hex') AS hash FROM evidence.ledger ORDER BY seq";
/// The partitions of the table `$1` with their bounds, read from the catalogue and not from names.
const BOUNDS: &str = r"SELECT c.oid::regclass::text AS name,
        (regexp_match(pg_get_expr(c.relpartbound, c.oid), $$FROM \('([^']+)'\)$$))[1]::timestamptz AS lower,
        (regexp_match(pg_get_expr(c.relpartbound, c.oid), $$TO \('([^']+)'\)$$))[1]::timestamptz AS upper
    FROM pg_inherits i JOIN pg_class c ON c.oid = i.inhrelid
    WHERE i.inhparent = $1::regclass";

/// One ledger entry as a capability gives it to `evidence.append`.
pub struct Entry<'a> {
    pub entry_type: &'a str,
    pub subject: &'a str,
    /// The full content, when the event is itself the fact.
    pub payload: Option<Value>,
    /// The digest of large content in the object store.
    pub payload_digest: Option<&'a str>,
    pub tool_versions: Value,
    pub actor: &'a str,
    pub supersedes: Option<Uuid>,
}

impl<'a> Entry<'a> {
    /// An entry that keeps its full content.
    pub fn fact(subject: &'a str, payload: Value) -> Self {
        Self {
            entry_type: "fixture.fact",
            subject,
            payload: Some(payload),
            payload_digest: None,
            tool_versions: json!({}),
            actor: "system:test",
            supersedes: None,
        }
    }
}

/// One stored entry: hashes in hex, JSON as PostgreSQL text.
#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Stored {
    pub seq: i64,
    pub id: Uuid,
    pub entry_type: String,
    pub subject: String,
    pub payload: Option<String>,
    pub payload_digest: Option<String>,
    pub tool_versions: String,
    pub actor: String,
    pub supersedes: Option<Uuid>,
    pub prev_hash: String,
    pub hash: String,
}

/// Appends through the one append function and returns the entry ID.
pub async fn append(connection: &mut PgConnection, entry: &Entry<'_>) -> sqlx::Result<Uuid> {
    query_scalar(APPEND)
        .bind(entry.entry_type)
        .bind(entry.subject)
        .bind(entry.payload.as_ref().map(Value::to_string))
        .bind(entry.payload_digest)
        .bind(entry.tool_versions.to_string())
        .bind(entry.actor)
        .bind(entry.supersedes)
        .fetch_one(connection)
        .await
}

/// The whole ledger in chain order.
pub async fn entries(connection: &mut PgConnection) -> sqlx::Result<Vec<Stored>> {
    query_as(ENTRIES).fetch_all(connection).await
}

/// Asserts one linear chain: `seq` 1..n without a gap, and each entry holds the hash before it.
pub fn assert_one_chain(entries: &[Stored]) {
    let mut previous = "0".repeat(64);
    for (index, entry) in entries.iter().enumerate() {
        let seq = entry.seq;
        assert_eq!(usize::try_from(seq).ok(), Some(index + 1), "seq has no gap");
        assert_eq!(entry.hash.len(), 64, "entry {seq}: a SHA-256 hash");
        assert_eq!(
            entry.prev_hash, previous,
            "entry {seq} holds the hash of the entry before it (32 zero bytes for the first)"
        );
        assert_ne!(entry.hash, entry.prev_hash, "entry {seq}: its own hash");
        previous.clone_from(&entry.hash);
    }
    let mut hashes: Vec<&str> = entries.iter().map(|entry| entry.hash.as_str()).collect();
    hashes.sort_unstable();
    hashes.dedup();
    assert_eq!(hashes.len(), entries.len(), "every entry has its own hash");
}

/// Asserts that no entry is older than the entry before it: `append` reads the time under its
/// lock, and an archive by month needs the entry time to follow `seq`.
pub async fn assert_time_follows_seq(connection: &mut PgConnection) -> TestResult {
    let back: i64 = query_scalar(
        "SELECT count(*) FROM (SELECT recorded_at < lag(recorded_at) OVER (ORDER BY seq) AS back \
         FROM evidence.ledger) AS chain WHERE back",
    )
    .fetch_one(connection)
    .await?;
    assert_eq!(back, 0, "no entry is older than the entry before it");
    Ok(())
}

/// Waits past a UTC month change that is closer than 10 minutes on the database clock: the month
/// tests compare months that they read with months that the product reads later.
pub async fn clear_of_month_change(superuser: &PgPool) -> sqlx::Result<()> {
    query(
        "SELECT pg_sleep(CASE WHEN left_s < 600 THEN left_s + 1 ELSE 0 END) FROM (SELECT extract(epoch FROM \
         date_trunc('month', clock_timestamp() AT TIME ZONE 'UTC') + interval '1 month' \
         - (clock_timestamp() AT TIME ZONE 'UTC')) AS left_s) AS until_next_month",
    )
    .execute(superuser)
    .await?;
    Ok(())
}

/// SQL for the first instant (UTC) of the month `months` (an SQL expression) after the current one.
fn month_start_sql(months: &str) -> String {
    format!(
        "((date_trunc('month', now() AT TIME ZONE 'UTC') + make_interval(months => {months})) AT TIME ZONE 'UTC')"
    )
}

/// The first instant (UTC) of the month `months` after the current one, as timestamptz text.
/// NOTE: a test that compares this month with one that the product reads calls `clear_of_month_change`.
pub async fn month_start(connection: &mut PgConnection, months: i32) -> sqlx::Result<String> {
    let statement = format!("SELECT {}::text", month_start_sql("$1"));
    query_scalar(AssertSqlSafe(statement))
        .bind(months)
        .fetch_one(connection)
        .await
}

/// Which of the months 0 (current) to 6 ahead have a partition of `table` (`clear_of_month_change`).
pub async fn months_covered(connection: &mut PgConnection, table: &str) -> sqlx::Result<Vec<i32>> {
    // A day in the middle of each month, so a bound in another time zone cannot hide a month.
    let statement = format!(
        "WITH bounds AS ({BOUNDS}), months AS (
            SELECT ahead, {} + interval '14 days' AS probe FROM generate_series(0, 6) AS ahead)
        SELECT ahead FROM months
        WHERE EXISTS (SELECT 1 FROM bounds WHERE lower <= probe AND probe < upper) ORDER BY ahead",
        month_start_sql("ahead")
    );
    query_scalar(AssertSqlSafe(statement))
        .bind(table)
        .fetch_all(connection)
        .await
}

/// The partitions of `table` that are not exactly one calendar month (UTC), default ones included.
pub async fn odd_partitions(
    connection: &mut PgConnection,
    table: &str,
) -> sqlx::Result<Vec<String>> {
    let statement = format!(
        "WITH bounds AS ({BOUNDS}) SELECT name FROM bounds
        WHERE lower IS NULL OR upper IS NULL OR upper <> lower + interval '1 month'
           OR lower <> date_trunc('month', lower AT TIME ZONE 'UTC') AT TIME ZONE 'UTC'"
    );
    query_scalar(AssertSqlSafe(statement))
        .bind(table)
        .fetch_all(connection)
        .await
}

/// The partition names of `table`, in order.
pub async fn partitions(connection: &mut PgConnection, table: &str) -> sqlx::Result<Vec<String>> {
    let statement = format!("WITH bounds AS ({BOUNDS}) SELECT name FROM bounds ORDER BY name");
    query_scalar(AssertSqlSafe(statement))
        .bind(table)
        .fetch_all(connection)
        .await
}

/// Drops (as a superuser) the partitions of `table` from the month `from` months ahead; returns
/// their names (`clear_of_month_change`).
pub async fn drop_months(
    connection: &mut PgConnection,
    table: &str,
    from: i32,
) -> sqlx::Result<Vec<String>> {
    let statement = format!(
        "WITH bounds AS ({BOUNDS}) SELECT name FROM bounds WHERE lower >= {}",
        month_start_sql("$2")
    );
    let names: Vec<String> = query_scalar(AssertSqlSafe(statement))
        .bind(table)
        .bind(from)
        .fetch_all(&mut *connection)
        .await?;
    for name in &names {
        // The name is `regclass` text: quoted and schema-qualified by PostgreSQL.
        query(AssertSqlSafe(format!("DROP TABLE {name}")))
            .execute(&mut *connection)
            .await?;
    }
    Ok(names)
}

/// Sets the test clock of this superuser session (`armoury.clock`) to `base + offset`.
pub async fn set_clock(
    connection: &mut PgConnection,
    base: &str,
    offset: &str,
) -> sqlx::Result<()> {
    query("SELECT set_config('armoury.clock', ($1::timestamptz + $2::interval)::text, false)")
        .bind(base)
        .bind(offset)
        .execute(connection)
        .await?;
    Ok(())
}

/// An evidence-bearing table with history in its own schema, as a later migration and the grants
/// of `armoury migrate` make one: the owner creates it, the application login writes its rows.
pub async fn fixture_table(database: &Database) -> TestResult {
    let app = &database.app;
    let script = format!(
        r#"CREATE SCHEMA fixture;
        CREATE TABLE fixture.connection (id int PRIMARY KEY, name text NOT NULL, endpoint text NOT NULL);
        SELECT evidence.enable_history('fixture.connection'::regclass);
        SELECT evidence.ensure_partitions(3);
        GRANT USAGE ON SCHEMA fixture TO "{app}";
        GRANT SELECT, INSERT, UPDATE, DELETE ON fixture.connection TO "{app}";
        GRANT SELECT ON fixture.connection_history TO "{app}";"#
    );
    raw_sql(AssertSqlSafe(script))
        .execute(&mut database.owner().await?)
        .await?;
    Ok(())
}

impl Settings {
    /// Runs `armoury maintain` to its exit, as the daily CronJob does: no object store settings.
    pub fn maintain(&self, limit: Duration) -> TestResult<Finished> {
        let mut command = self.command();
        command.arg("maintain");
        for name in [
            "ARMOURY_S3_ENDPOINT",
            "ARMOURY_S3_BUCKET",
            "ARMOURY_S3_REGION",
            "ARMOURY_S3_PATH_STYLE",
            "ARMOURY_S3_ACCESS_KEY_ID",
            "ARMOURY_S3_SECRET_ACCESS_KEY",
        ] {
            command.env_remove(name);
        }
        run_to_exit(command, "maintain", limit)
    }

    /// Runs `armoury store-check` to its exit: one content-addressed object, written and read back.
    pub fn store_check(&self, limit: Duration) -> TestResult<Finished> {
        let mut command = self.command();
        command.arg("store-check");
        run_to_exit(command, "store-check", limit)
    }
}

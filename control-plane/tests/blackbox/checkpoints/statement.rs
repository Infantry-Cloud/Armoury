//! The signed checkpoint statement of architecture.md (Retention, item 2), the ledger entry that
//! it names, and what a database superuser can do to the chain.

use serde_json::Value;
use sqlx::{AssertSqlSafe, PgConnection, query_as, query_scalar, raw_sql};

use super::super::TestResult;

/// The fields of a statement, and no other.
const FIELDS: [&str; 8] = [
    "entries",
    "format",
    "from",
    "head",
    "key_fingerprint",
    "made_at",
    "to",
    "version",
];
/// An entry time as the hash format and the statement write it: UTC with microseconds.
const TIME: &str = r#"to_char(recorded_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"')"#;

/// One ledger entry as a checkpoint names it: the hash in hex, the time as in the hash format.
#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Head {
    pub seq: i64,
    pub id: String,
    pub hash: String,
    pub recorded_at: String,
}

/// The entry at `seq`, or the newest entry.
pub async fn head(sql: &mut PgConnection, seq: Option<i64>) -> TestResult<Head> {
    let statement = format!(
        "SELECT seq, id::text AS id, encode(hash, 'hex') AS hash, {TIME} AS recorded_at \
         FROM evidence.ledger WHERE seq = coalesce($1, (SELECT max(seq) FROM evidence.ledger))"
    );
    Ok(query_as(AssertSqlSafe(statement))
        .bind(seq)
        .fetch_one(sql)
        .await?)
}

/// A parsed statement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Statement {
    pub head_seq: i64,
    pub head_id: String,
    pub head_hash: String,
    pub entries: i64,
    pub from: String,
    pub to: String,
    pub made_at: String,
    pub key_fingerprint: String,
}

/// Reads a statement; an error unless it is one compact JSON object with exactly the fields of
/// format `armoury-ledger-checkpoint`, version 1.
pub fn parse(text: &str) -> TestResult<Statement> {
    let json: Value = serde_json::from_str(text)?;
    let wrong = || format!("not a checkpoint statement: {text}");
    let fields: Vec<&str> = json
        .as_object()
        .ok_or_else(wrong)?
        .keys()
        .map(String::as_str)
        .collect();
    let head: Vec<&str> = json["head"]
        .as_object()
        .ok_or_else(wrong)?
        .keys()
        .map(String::as_str)
        .collect();
    let compact = !text.contains(['\n', ' ']);
    let known = json["format"] == "armoury-ledger-checkpoint" && json["version"] == 1;
    if fields != FIELDS || head != ["hash", "id", "seq"] || !compact || !known {
        return Err(wrong().into());
    }
    let text_of = |value: &Value| value.as_str().map(str::to_owned).ok_or_else(wrong);
    Ok(Statement {
        head_seq: json["head"]["seq"].as_i64().ok_or_else(wrong)?,
        head_id: text_of(&json["head"]["id"])?,
        head_hash: text_of(&json["head"]["hash"])?,
        entries: json["entries"].as_i64().ok_or_else(wrong)?,
        from: text_of(&json["from"])?,
        to: text_of(&json["to"])?,
        made_at: text_of(&json["made_at"])?,
        key_fingerprint: text_of(&json["key_fingerprint"])?,
    })
}

/// True when `later` is `interval` or more after `earlier` (PostgreSQL reads the three values).
pub async fn follows_by(
    sql: &mut PgConnection,
    earlier: &str,
    later: &str,
    interval: &str,
) -> TestResult<bool> {
    Ok(
        query_scalar("SELECT $2::timestamptz >= $1::timestamptz + $3::interval")
            .bind(earlier)
            .bind(later)
            .bind(interval)
            .fetch_one(sql)
            .await?,
    )
}

/// As a superuser that skips the append-only trigger: runs `change`, then gives every entry from
/// `seq` on the hashes that `evidence.append` would give it, so the chain links again.
pub async fn change_and_recompute(sql: &mut PgConnection, change: &str, seq: i64) -> TestResult {
    let script = format!(
        r"SET session_replication_role = replica;
        {change};
        DO $$ DECLARE previous bytea; entry record; BEGIN
            SELECT hash INTO previous FROM evidence.ledger WHERE seq < {seq} ORDER BY seq DESC LIMIT 1;
            previous := coalesce(previous, decode(repeat('00', 32), 'hex'));
            FOR entry IN SELECT * FROM evidence.ledger WHERE seq >= {seq} ORDER BY seq LOOP
                UPDATE evidence.ledger SET prev_hash = previous, hash = sha256(previous
                    || evidence.hash_field(entry.seq::text) || evidence.hash_field(entry.id::text)
                    || evidence.hash_field({TIME})
                    || evidence.hash_field(entry.entry_type) || evidence.hash_field(entry.subject)
                    || evidence.hash_field(entry.payload::text) || evidence.hash_field(entry.payload_digest)
                    || evidence.hash_field(entry.tool_versions::text) || evidence.hash_field(entry.actor)
                    || evidence.hash_field(entry.supersedes::text))
                WHERE seq = entry.seq RETURNING hash INTO previous;
            END LOOP;
        END $$;
        SET session_replication_role = origin;"
    );
    raw_sql(AssertSqlSafe(script)).execute(sql).await?;
    Ok(())
}

/// As a superuser that skips the append-only trigger: removes every entry from `seq` on.
pub async fn remove_from(sql: &mut PgConnection, seq: i64) -> TestResult<u64> {
    raw_sql("SET session_replication_role = replica")
        .execute(&mut *sql)
        .await?;
    let removed = sqlx::query("DELETE FROM evidence.ledger WHERE seq >= $1")
        .bind(seq)
        .execute(&mut *sql)
        .await?
        .rows_affected();
    raw_sql("SET session_replication_role = origin")
        .execute(sql)
        .await?;
    Ok(removed)
}

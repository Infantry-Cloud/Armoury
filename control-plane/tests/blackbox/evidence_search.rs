//! Story 2.1 AC 6 helper: the ledger and the history tables that hold a value, for the tests that
//! search them for a credential; Story 4.11 searches every table for the signing key.

use sqlx::{AssertSqlSafe, PgConnection, query_scalar};

use super::{TestResult, evidence::LEDGER};

/// The history table of the connections (Story 2.2).
pub const CONNECTIONS_HISTORY: &str = "inventory.connections_history";

/// The ledger and every history table: the partitioned parents, so each month is read.
const EVIDENCE_TABLES: &str = "SELECT format('%I.%I', n.nspname, c.relname) \
     FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace \
     WHERE c.relkind = 'p' AND NOT c.relispartition \
       AND ((n.nspname = 'evidence' AND c.relname = 'ledger') OR c.relname LIKE '%\\_history') \
     ORDER BY 1";

/// The ledger and every history table that holds `value` in the text of a row.
pub async fn evidence_holding(sql: &mut PgConnection, value: &str) -> TestResult<Vec<String>> {
    let tables: Vec<String> = query_scalar(EVIDENCE_TABLES).fetch_all(&mut *sql).await?;
    for searched in [LEDGER, CONNECTIONS_HISTORY, "inventory.artifacts_history"] {
        assert!(
            tables.iter().any(|name| name == searched),
            "the search reads {searched}: {tables:?}"
        );
    }
    // The name is `format('%I.%I')` text; `strpos` matches literally, so base64url `_` is no wildcard.
    let mut holding = Vec::new();
    for table in tables {
        let statement =
            format!("SELECT count(*) FROM {table} AS stored WHERE strpos(stored::text, $1) > 0");
        let rows: i64 = query_scalar(AssertSqlSafe(statement))
            .bind(value)
            .fetch_one(&mut *sql)
            .await?;
        if rows > 0 {
            holding.push(table);
        }
    }
    Ok(holding)
}

/// Every table outside the system schemas, partitions as their own tables.
const ALL_TABLES: &str = "SELECT format('%I.%I', n.nspname, c.relname) \
     FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace \
     WHERE c.relkind = 'r' AND n.nspname NOT IN ('pg_catalog', 'information_schema') \
     ORDER BY 1";

/// Every (table, position in `values`) where a row of any table holds that value in its text
/// (Story 4.11); one statement, because a database behind a port-forward answers slowly.
pub async fn tables_holding(
    sql: &mut PgConnection,
    values: &[&str],
) -> TestResult<Vec<(String, i64)>> {
    let tables: Vec<String> = query_scalar(ALL_TABLES).fetch_all(&mut *sql).await?;
    // Each name is `format('%I.%I')` text; `strpos` matches literally.
    let searches: Vec<String> = tables
        .iter()
        .map(|table| {
            format!(
                "SELECT DISTINCT '{table}' AS name, needle.position FROM {table} AS stored, \
                 unnest($1::text[]) WITH ORDINALITY AS needle(value, position) \
                 WHERE strpos(stored::text, needle.value) > 0"
            )
        })
        .collect();
    let statement = format!("{} ORDER BY 1, 2", searches.join(" UNION ALL "));
    let values: Vec<String> = values.iter().map(|value| (*value).to_owned()).collect();
    Ok(sqlx::query_as(AssertSqlSafe(statement))
        .bind(values)
        .fetch_all(sql)
        .await?)
}

//! Story 2.1 coverage tests (`test-db` step; AC 4, AC 6): every table has history or a
//! "not evidence" marker, and no credential reaches the ledger or a history table.

mod blackbox;

use blackbox::{
    TestResult,
    database::Store,
    evidence::{Entry, FIXTURE_HISTORY, LEDGER, append, fixture_table},
    secret,
};
use serde_json::json;
use sqlx::{AssertSqlSafe, PgConnection, PgPool, query, query_scalar, raw_sql};

/// Application tables: not a partition, not a system schema, not a member of an extension.
const TABLES: &str = "SELECT c.oid, c.relnamespace, c.relname, c.relkind, \
        format('%I.%I', n.nspname, c.relname) AS name, \
        coalesce(obj_description(c.oid, 'pg_class'), '') ILIKE '%not evidence%' AS marked \
     FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace \
     WHERE c.relkind IN ('r', 'p') AND NOT c.relispartition \
       AND n.nspname NOT IN ('information_schema', 'ag_catalog') AND n.nspname NOT LIKE 'pg\\_%' \
       AND NOT EXISTS (SELECT 1 FROM pg_depend d WHERE d.classid = 'pg_class'::regclass \
            AND d.objid = c.oid AND d.deptype = 'e')";
/// The coverage rule (rule 2): a table is covered when it is the ledger, is marked, is a history
/// table, or has a history table and the enabled history trigger. The query gives the others.
const UNCOVERED: &str = "SELECT t.name FROM tables t \
     WHERE NOT t.marked AND t.name <> 'evidence.ledger' \
       AND NOT (t.relkind = 'p' AND EXISTS (SELECT 1 FROM tables base \
            WHERE base.relnamespace = t.relnamespace AND base.relname || '_history' = t.relname)) \
       AND NOT (EXISTS (SELECT 1 FROM tables history WHERE history.relkind = 'p' \
            AND history.relnamespace = t.relnamespace AND history.relname = t.relname || '_history') \
            AND EXISTS (SELECT 1 FROM pg_trigger g WHERE g.tgrelid = t.oid AND g.tgenabled <> 'D' \
                AND g.tgfoid = 'evidence.write_history'::regproc)) \
     ORDER BY t.name";

async fn names(sql: &mut PgConnection, select: &str) -> sqlx::Result<Vec<String>> {
    query_scalar(AssertSqlSafe(format!("WITH tables AS ({TABLES}) {select}")))
        .fetch_all(sql)
        .await
}

#[sqlx::test(migrations = false)]
async fn every_table_has_history_or_a_not_evidence_marker(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "coverage").await?;
    let mut sql = store.sql().await?;
    let mut owner = store.database.owner().await?;
    let none = Vec::<String>::new();

    let all = names(&mut sql, "SELECT name FROM tables ORDER BY name").await?;
    assert!(
        all.iter().any(|name| name == LEDGER),
        "the check sees the ledger: {all:?}"
    );
    assert_eq!(
        names(&mut sql, UNCOVERED).await?,
        none,
        "tables with neither a history table nor a `not evidence` marker"
    );

    // The operational tables that exist before this story carry the marker.
    let marked = names(
        &mut sql,
        "SELECT name FROM tables WHERE marked ORDER BY name",
    )
    .await?;
    for table in [
        "public.sessions",
        "public.user_preferences",
        "public._sqlx_migrations",
        "river.river_job",
        "river.river_migration",
        "armoury._ag_label_vertex",
        "armoury._ag_label_edge",
    ] {
        assert!(
            marked.iter().any(|name| name == table),
            "{table} is marked `not evidence`: {marked:?}"
        );
    }
    let unmarked_queue = names(
        &mut sql,
        "SELECT name FROM tables WHERE name LIKE 'river.%' AND NOT marked",
    )
    .await?;
    assert_eq!(
        unmarked_queue, none,
        "every River queue table is marked `not evidence`"
    );

    // The check can fail: it reports a new table until that table has a marker or history.
    raw_sql(
        "CREATE TABLE public.coverage_marker (id int PRIMARY KEY, note text); \
         CREATE TABLE public.coverage_history (id int PRIMARY KEY, note text);",
    )
    .execute(&mut owner)
    .await?;
    assert_eq!(
        names(&mut sql, UNCOVERED).await?,
        ["public.coverage_history", "public.coverage_marker"]
    );
    query(
        "COMMENT ON TABLE public.coverage_marker IS 'Coverage probe: operational, not evidence.'",
    )
    .execute(&mut owner)
    .await?;
    assert_eq!(
        names(&mut sql, UNCOVERED).await?,
        ["public.coverage_history"]
    );
    query("SELECT evidence.enable_history('public.coverage_history'::regclass)")
        .execute(&mut owner)
        .await?;
    assert_eq!(
        names(&mut sql, UNCOVERED).await?,
        none,
        "enable_history covers the table and its history table"
    );
    // A history table alone does not cover: the trigger that writes it must be on.
    query("ALTER TABLE public.coverage_history DISABLE TRIGGER history")
        .execute(&mut owner)
        .await?;
    assert_eq!(
        names(&mut sql, UNCOVERED).await?,
        ["public.coverage_history"]
    );
    Ok(())
}

/// The ledger and every history table that holds `value` in the text of a row.
async fn evidence_holding(sql: &mut PgConnection, value: &str) -> TestResult<Vec<String>> {
    let tables = names(
        sql,
        "SELECT name FROM tables WHERE relkind = 'p' \
         AND (name = 'evidence.ledger' OR relname LIKE '%\\_history') ORDER BY name",
    )
    .await?;
    for searched in [LEDGER, FIXTURE_HISTORY] {
        assert!(
            tables.iter().any(|name| name == searched),
            "the search reads {searched}: {tables:?}"
        );
    }
    let mut holding = Vec::new();
    for table in tables {
        // The name is `format('%I.%I')` text; the value is hexadecimal, so LIKE reads it literally.
        let statement = format!(
            "SELECT count(*) FROM {table} AS stored WHERE stored::text LIKE '%' || $1 || '%'"
        );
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

#[sqlx::test(migrations = false)]
async fn no_credential_reaches_ledger_or_history(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "secrets").await?;
    fixture_table(&store.database).await?;
    // A fixture connection type: its row is evidence, its credential is operational data.
    let script = format!(
        "CREATE TABLE fixture.connection_credential (connection_id int PRIMARY KEY, credential text NOT NULL); \
         COMMENT ON TABLE fixture.connection_credential IS 'Connection credentials: operational, not evidence.'; \
         GRANT SELECT, INSERT, UPDATE, DELETE ON fixture.connection_credential TO \"{}\";",
        store.database.app
    );
    raw_sql(AssertSqlSafe(script))
        .execute(&mut store.database.owner().await?)
        .await?;
    let mut app = store.database.application().await?;
    let mut sql = store.sql().await?;
    let (first, rotated) = (secret(), secret());

    // The connection is made, changed, has its credential rotated, and is removed.
    query("INSERT INTO fixture.connection (id, name, endpoint) VALUES (1, 'registry', 'https://registry.example')")
        .execute(&mut app)
        .await?;
    query("INSERT INTO fixture.connection_credential (connection_id, credential) VALUES (1, $1)")
        .bind(&first)
        .execute(&mut app)
        .await?;
    let created = json!({"id": 1, "name": "registry", "endpoint": "https://registry.example"});
    for (entry_type, payload) in [
        ("connection.created", created),
        ("connection.credential_rotated", json!({"id": 1})),
    ] {
        let entry = Entry {
            entry_type,
            ..Entry::fact("connection:1", payload)
        };
        append(&mut app, &entry).await?;
    }
    query("UPDATE fixture.connection_credential SET credential = $1 WHERE connection_id = 1")
        .bind(&rotated)
        .execute(&mut app)
        .await?;
    query("UPDATE fixture.connection SET endpoint = 'https://mirror.example' WHERE id = 1")
        .execute(&mut app)
        .await?;
    query("DELETE FROM fixture.connection WHERE id = 1")
        .execute(&mut app)
        .await?;
    for credential in [&first, &rotated] {
        assert_eq!(
            evidence_holding(&mut sql, credential).await?,
            Vec::<String>::new(),
            "a credential is in the ledger or in history"
        );
    }

    // Control: the search finds a secret that an evidence row or an entry does hold.
    let planted = secret();
    let endpoint = format!("https://user:{planted}@registry.example");
    query("INSERT INTO fixture.connection (id, name, endpoint) VALUES (2, 'leaky', $1)")
        .bind(&endpoint)
        .execute(&mut app)
        .await?;
    query("UPDATE fixture.connection SET endpoint = 'https://clean.example' WHERE id = 2")
        .execute(&mut app)
        .await?;
    append(
        &mut app,
        &Entry::fact("connection:2", json!({"endpoint": endpoint})),
    )
    .await?;
    assert_eq!(
        evidence_holding(&mut sql, &planted).await?,
        [LEDGER, FIXTURE_HISTORY]
    );
    Ok(())
}

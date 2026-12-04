//! Story 2.1 rights tests (`test-db` step; AC 1, AC 2): the application login appends and reads, but
//! cannot change, remove or back-date ledger entries and history versions, and owns nothing.

mod blackbox;

use blackbox::{
    TestResult,
    database::Store,
    evidence::{
        Entry, FIXTURE_HISTORY, LEDGER, append, entries, fixture_table, month_start, partitions,
        set_clock,
    },
};
use serde_json::json;
use sqlx::{AssertSqlSafe, PgConnection, PgPool, query, query_as, query_scalar};

const WRITES: [&str; 4] = ["INSERT", "UPDATE", "DELETE", "TRUNCATE"];
/// Every function of the `evidence` schema: signature, owner, SECURITY DEFINER, its settings,
/// EXECUTE for PUBLIC and EXECUTE for the role `$1`.
const FUNCTIONS: &str = "SELECT p.oid::regprocedure::text, pg_get_userbyid(p.proowner)::text, p.prosecdef, \
        coalesce(array_to_string(p.proconfig, ','), ''), \
        has_function_privilege('public', p.oid, 'EXECUTE'), has_function_privilege($1, p.oid, 'EXECUTE') \
     FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace WHERE n.nspname = 'evidence' ORDER BY 1";
/// Everything that the role `$1` owns.
const OWNED: &str = "SELECT 'schema ' || nspname FROM pg_namespace WHERE pg_get_userbyid(nspowner) = $1 \
     UNION ALL SELECT 'relation ' || oid::regclass::text FROM pg_class WHERE pg_get_userbyid(relowner) = $1 \
     UNION ALL SELECT 'function ' || oid::regprocedure::text FROM pg_proc WHERE pg_get_userbyid(proowner) = $1 \
     UNION ALL SELECT 'type ' || oid::regtype::text FROM pg_type WHERE pg_get_userbyid(typowner) = $1";

/// Runs `statement` as the application login and asserts SQLSTATE 42501 (insufficient privilege).
async fn assert_denied(app: &mut PgConnection, statement: &str) -> TestResult {
    let result = query(AssertSqlSafe(statement.to_owned()))
        .execute(app)
        .await;
    let code = match &result {
        Err(sqlx::Error::Database(error)) => error.code().map(|code| code.into_owned()),
        _ => None,
    };
    assert_eq!(
        code.as_deref(),
        Some("42501"),
        "`{statement}` must be denied: {result:?}"
    );
    Ok(())
}

/// Asserts (in the catalogue) that `role` has no write privilege on `table` or on a partition of it.
async fn assert_no_write_privilege(
    sql: &mut PgConnection,
    role: &str,
    table: &str,
) -> TestResult<Vec<String>> {
    let parts = partitions(sql, table).await?;
    assert!(!parts.is_empty(), "{table} has partitions");
    for relation in parts.iter().map(String::as_str).chain([table]) {
        for privilege in WRITES {
            let held: bool = query_scalar("SELECT has_table_privilege($1, $2::regclass, $3)")
                .bind(role)
                .bind(relation)
                .bind(privilege)
                .fetch_one(&mut *sql)
                .await?;
            assert!(!held, "{role} must not have {privilege} on {relation}");
        }
        for privilege in ["INSERT", "UPDATE"] {
            let held: bool = query_scalar("SELECT has_any_column_privilege($1, $2::regclass, $3)")
                .bind(role)
                .bind(relation)
                .bind(privilege)
                .fetch_one(&mut *sql)
                .await?;
            assert!(
                !held,
                "{role} must not have {privilege} on a column of {relation}"
            );
        }
    }
    Ok(parts)
}

#[sqlx::test(migrations = false)]
async fn application_login_cannot_update_or_delete_ledger_rows(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "ledgerrights").await?;
    let mut app = store.database.application().await?;
    let mut sql = store.sql().await?;

    // What it may do: append through the function, and read.
    append(
        &mut app,
        &Entry::fact("rights:ledger", json!({"kept": true})),
    )
    .await?;
    let before = entries(&mut app).await?;
    assert_eq!(before.len(), 1, "the application login reads the ledger");

    for statement in [
        "UPDATE evidence.ledger SET actor = 'user:mallory'",
        "DELETE FROM evidence.ledger",
        "INSERT INTO evidence.ledger SELECT * FROM evidence.ledger",
        "TRUNCATE evidence.ledger",
    ] {
        assert_denied(&mut app, statement).await?;
    }
    // A partition is a table with its own rights: the same holds for the one that stores the entry.
    let parts = assert_no_write_privilege(&mut sql, &store.database.app, LEDGER).await?;
    let current: String = query_scalar("SELECT tableoid::regclass::text FROM evidence.ledger")
        .fetch_one(&mut sql)
        .await?;
    assert!(parts.contains(&current), "{current} is one of {parts:?}");
    for statement in [
        format!("UPDATE {current} SET actor = 'user:mallory'"),
        format!("DELETE FROM {current}"),
        format!("INSERT INTO {current} SELECT * FROM {current}"),
        format!("TRUNCATE {current}"),
    ] {
        assert_denied(&mut app, &statement).await?;
    }
    assert_eq!(
        entries(&mut sql).await?,
        before,
        "the entry is as it was appended"
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn application_login_cannot_update_or_delete_history(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "historyrights").await?;
    fixture_table(&store.database).await?;
    let mut app = store.database.application().await?;
    let mut sql = store.sql().await?;

    // The application login changes a row; only the trigger writes the closed version.
    query("INSERT INTO fixture.connection (id, name, endpoint) VALUES (1, 'registry', 'https://registry.example')")
        .execute(&mut app)
        .await?;
    query("UPDATE fixture.connection SET endpoint = 'https://mirror.example' WHERE id = 1")
        .execute(&mut app)
        .await?;
    let versions = "SELECT count(*) FROM fixture.connection_history WHERE endpoint = 'https://registry.example'";
    let closed: i64 = query_scalar(versions).fetch_one(&mut app).await?;
    assert_eq!(
        closed, 1,
        "the trigger wrote the old version for the application login"
    );

    for statement in [
        "UPDATE fixture.connection_history SET endpoint = 'https://forged.example'",
        "DELETE FROM fixture.connection_history",
        "INSERT INTO fixture.connection_history SELECT * FROM fixture.connection_history",
        "TRUNCATE fixture.connection_history",
        "ALTER TABLE fixture.connection DISABLE TRIGGER ALL",
    ] {
        assert_denied(&mut app, statement).await?;
    }
    let parts = assert_no_write_privilege(&mut sql, &store.database.app, FIXTURE_HISTORY).await?;
    let current: String =
        query_scalar("SELECT tableoid::regclass::text FROM fixture.connection_history")
            .fetch_one(&mut sql)
            .await?;
    assert!(parts.contains(&current), "{current} is one of {parts:?}");
    assert_denied(&mut app, &format!("DELETE FROM {current}")).await?;
    assert_denied(
        &mut app,
        &format!("UPDATE {current} SET valid_to = valid_from"),
    )
    .await?;
    let closed: i64 = query_scalar(versions).fetch_one(&mut sql).await?;
    assert_eq!(closed, 1, "the version is as the trigger wrote it");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn application_login_cannot_back_date_an_entry_or_a_version(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "clock").await?;
    fixture_table(&store.database).await?;
    let mut app = store.database.application().await?;
    let mut sql = store.sql().await?;
    let recent = "BETWEEN now() - interval '5 minutes' AND now() + interval '5 seconds'";

    // The application login sets the test clock; the entry and the row still get the real time.
    query("SELECT set_config('armoury.clock', '2001-01-01 00:00:00+00', false)")
        .execute(&mut app)
        .await?;
    let entry = append(&mut app, &Entry::fact("clock:application", json!({}))).await?;
    let real_time: bool = query_scalar(AssertSqlSafe(format!(
        "SELECT recorded_at {recent} FROM evidence.ledger WHERE id = $1"
    )))
    .bind(entry)
    .fetch_one(&mut sql)
    .await?;
    assert!(
        real_time,
        "the application login cannot back-date a ledger entry"
    );

    // Control: the setting is the test clock, and a superuser session can set it.
    let next_month = month_start(&mut sql, 1).await?;
    set_clock(&mut sql, &next_month, "1 day").await?;
    let later = append(&mut sql, &Entry::fact("clock:superuser", json!({}))).await?;
    let at_clock: bool = query_scalar(
        "SELECT recorded_at = $1::timestamptz + interval '1 day' FROM evidence.ledger WHERE id = $2",
    )
    .bind(&next_month)
    .bind(later)
    .fetch_one(&mut sql)
    .await?;
    assert!(
        at_clock,
        "a superuser session sets the entry time with armoury.clock"
    );

    // Its own `valid_from` values do not count either: an error or the real time, never the past.
    query("INSERT INTO fixture.connection (id, name, endpoint) VALUES (1, 'registry', 'https://one.example')")
        .execute(&mut app)
        .await?;
    let _ = query("INSERT INTO fixture.connection (id, name, endpoint, valid_from) VALUES (2, 'mirror', 'https://two.example', '2001-01-01 00:00:00+00')")
        .execute(&mut app)
        .await;
    let _ =
        query("UPDATE fixture.connection SET valid_from = '2001-01-01 00:00:00+00' WHERE id = 1")
            .execute(&mut app)
            .await;
    let _ = query("UPDATE fixture.connection SET endpoint = 'https://three.example', valid_from = '2001-01-01 00:00:00+00' WHERE id = 1")
        .execute(&mut app)
        .await;
    let (rows, current_real, closed_real): (i64, bool, bool) = query_as(AssertSqlSafe(format!(
        "SELECT (SELECT count(*) FROM fixture.connection WHERE id = 1), \
                (SELECT coalesce(bool_and(valid_from {recent}), false) FROM fixture.connection), \
                (SELECT coalesce(bool_and(valid_from {recent} AND valid_to {recent}), true) FROM fixture.connection_history)"
    )))
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(rows, 1, "the row of the first insert is there");
    assert!(
        current_real,
        "no current row starts in the past: valid_from is the database's, not the caller's"
    );
    assert!(closed_real, "no closed version starts or ends in the past");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn application_login_owns_nothing(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "owns").await?;
    fixture_table(&store.database).await?;
    let (owner, app) = (&store.database.owner, &store.database.app);
    let mut sql = store.sql().await?;

    let functions: Vec<(String, String, bool, String, bool, bool)> =
        query_as(FUNCTIONS).bind(app).fetch_all(&mut sql).await?;
    let definers: Vec<_> = functions.iter().filter(|function| function.2).collect();
    assert!(
        definers
            .iter()
            .any(|function| function.0.starts_with("evidence.append(")),
        "evidence.append is SECURITY DEFINER: {functions:?}"
    );
    for (signature, function_owner, ..) in &functions {
        assert_eq!(
            function_owner, owner,
            "{signature} belongs to the owner login"
        );
    }
    // A function that runs with the owner's rights is closed to PUBLIC and fixes its search path.
    for (signature, _, _, settings, public, _) in definers.iter().copied() {
        assert!(!public, "PUBLIC must not have EXECUTE on {signature}");
        assert!(
            settings.contains("search_path="),
            "{signature} sets search_path: {settings}"
        );
    }
    // Of the functions that run with the owner's rights, the application login may call one.
    let callable: Vec<&str> = definers
        .iter()
        .filter(|function| function.5)
        .map(|function| function.0.split('(').next().unwrap_or_default())
        .collect();
    assert_eq!(callable, ["evidence.append"]);

    let owned: Vec<String> = query_scalar(OWNED).bind(app).fetch_all(&mut sql).await?;
    assert_eq!(
        owned,
        Vec::<String>::new(),
        "the application login owns nothing"
    );
    let schema_owner: String = query_scalar(
        "SELECT pg_get_userbyid(nspowner)::text FROM pg_namespace WHERE nspname = 'evidence'",
    )
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(
        &schema_owner, owner,
        "the owner login owns the evidence schema"
    );
    Ok(())
}

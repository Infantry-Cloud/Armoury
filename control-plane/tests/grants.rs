//! `armoury migrate` grants the application login what it needs on the River and graph schemas,
//! and refuses an owner or application login that lacks a precondition the README lists.
//!
//! Not an acceptance test (no VAL ID); it runs in the `test-db` gate step with the database tests.

mod blackbox;

use std::time::Duration;

use blackbox::{
    TestResult,
    database::{Database, Missing},
    s3_stub::S3Stub,
};
use sqlx::{AssertSqlSafe, PgPool, query, query_scalar};

const RUN_LIMIT: Duration = Duration::from_secs(120);

#[sqlx::test(migrations = false)]
async fn migrate_grants_the_application_login_the_queue_and_graph(superuser: PgPool) -> TestResult {
    let database = Database::create(&superuser, "grants", Missing::Nothing).await?;
    let store = S3Stub::start(true)?;
    let run = database
        .owner_settings(&store.endpoint())
        .migrate("30s", RUN_LIMIT)?;
    assert_eq!(run.code, Some(0), "migrate:\n{}", run.output);

    let mut app = database.application().await?;
    let jobs: i64 = query_scalar("SELECT count(*) FROM river.river_job")
        .fetch_one(&mut app)
        .await?;
    assert_eq!(jobs, 0, "the application login reads river.river_job");
    // One privilege per call: `has_table_privilege` is true when any listed privilege is held.
    for privilege in ["INSERT", "UPDATE", "DELETE"] {
        let held: bool = query_scalar("SELECT has_table_privilege('river.river_job', $1)")
            .bind(privilege)
            .fetch_one(&mut app)
            .await?;
        assert!(
            held,
            "the application login has {privilege} on river.river_job"
        );
    }
    // A real insert also needs the sequence grant, which `has_table_privilege` does not check.
    let id: i64 = query_scalar(
        "INSERT INTO river.river_job (args, kind, max_attempts) VALUES ('{}', 'grants', 1) RETURNING id",
    )
    .fetch_one(&mut app)
    .await?;
    query("DELETE FROM river.river_job WHERE id = $1")
        .bind(id)
        .execute(&mut app)
        .await?;
    for schema in ["armoury", "ag_catalog"] {
        let usage: bool = query_scalar("SELECT has_schema_privilege($1, 'USAGE')")
            .bind(schema)
            .fetch_one(&mut app)
            .await?;
        assert!(usage, "the application login has USAGE on schema {schema}");
    }
    for privilege in ["SELECT", "INSERT", "UPDATE", "DELETE"] {
        let held: bool = query_scalar("SELECT has_table_privilege('armoury._ag_label_vertex', $1)")
            .bind(privilege)
            .fetch_one(&mut app)
            .await?;
        assert!(
            held,
            "the application login has {privilege} on the graph's vertex table"
        );
    }
    let temporary = query("CREATE TEMP TABLE grants_probe (id int)")
        .execute(&mut app)
        .await;
    assert!(
        temporary.is_err(),
        "the application login must not create a temporary table"
    );
    Ok(())
}

/// Stories 1.3 and 1.5: the control plane reads and writes sessions and user preferences as the
/// application login; both tables are marked as operational data, not evidence.
#[sqlx::test(migrations = false)]
async fn migrate_grants_the_application_login_the_operational_tables(
    superuser: PgPool,
) -> TestResult {
    let database = Database::create(&superuser, "sessions", Missing::Nothing).await?;
    let store = S3Stub::start(true)?;
    let run = database
        .owner_settings(&store.endpoint())
        .migrate("30s", RUN_LIMIT)?;
    assert_eq!(run.code, Some(0), "migrate:\n{}", run.output);

    let mut app = database.application().await?;
    for table in ["public.sessions", "public.user_preferences"] {
        for privilege in ["SELECT", "INSERT", "UPDATE", "DELETE"] {
            let held: bool = query_scalar("SELECT has_table_privilege($1, $2)")
                .bind(table)
                .bind(privilege)
                .fetch_one(&mut app)
                .await?;
            assert!(held, "the application login has {privilege} on {table}");
        }
        let comment: Option<String> =
            query_scalar("SELECT obj_description($1::regclass, 'pg_class')")
                .bind(table)
                .fetch_one(&mut app)
                .await?;
        assert!(
            comment.is_some_and(|text| text.contains("operational, not evidence")),
            "{table} is marked as operational data"
        );
    }
    Ok(())
}

/// Runs `migrate` after `revoke` (as superuser) and returns its output; the run must fail.
async fn migrate_fails_after(superuser: &PgPool, label: &str, revoke: &str) -> TestResult<String> {
    let database = Database::create(superuser, label, Missing::Nothing).await?;
    let statement = revoke
        .replace("{owner}", &database.owner)
        .replace("{app}", &database.app);
    query(AssertSqlSafe(statement))
        .execute(&mut database.superuser().await?)
        .await?;
    let store = S3Stub::start(true)?;
    let run = database
        .owner_settings(&store.endpoint())
        .migrate("30s", RUN_LIMIT)?;
    assert!(
        run.code.is_some_and(|code| code != 0),
        "{label}: exit {:?}:\n{}",
        run.code,
        run.output
    );
    Ok(run
        .output
        .replace(&database.owner, "<owner>")
        .replace(&database.app, "<app>"))
}

#[sqlx::test(migrations = false)]
async fn migrate_needs_the_owner_to_grant_ag_catalog(superuser: PgPool) -> TestResult {
    let output = migrate_fails_after(
        &superuser,
        "grantopt",
        r#"REVOKE GRANT OPTION FOR USAGE ON SCHEMA ag_catalog FROM "{owner}""#,
    )
    .await?;
    assert!(
        output.contains("ag_catalog") && output.contains("WITH GRANT OPTION"),
        "the output names the missing grant option:\n{output}"
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn migrate_needs_an_application_login_that_can_log_in(superuser: PgPool) -> TestResult {
    let output =
        migrate_fails_after(&superuser, "nologin", r#"ALTER ROLE "{app}" NOLOGIN"#).await?;
    assert!(
        output.contains("<app>") && output.contains("LOGIN"),
        "the output names the application login and LOGIN:\n{output}"
    );
    Ok(())
}

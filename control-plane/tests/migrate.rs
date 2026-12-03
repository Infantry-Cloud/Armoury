//! Acceptance tests STORY-1.2 VAL-2, VAL-3 (AC-2) and VAL-9 (AC-7): `armoury migrate` as a black box.
//!
//! They run in the `test-db` gate step against the digest-pinned AGE Pod (`DATABASE_URL` is its
//! superuser). ATDD red phase: locked at contract approval. Tasks T1 and T2 activate each test by
//! removing its `#[ignore]` line only; any other edit needs Correct Course.

mod blackbox;

use std::time::Duration;

use blackbox::{
    APP_PASSWORD, OWNER_PASSWORD, S3_SECRET_ACCESS_KEY, Settings, TestResult,
    database::{Database, Missing},
    s3_stub::S3Stub,
};
use sqlx::{AssertSqlSafe, PgConnection, PgPool, query_scalar};

/// A run with a reachable database must end long before the 10-minute retry budget.
const RUN_LIMIT: Duration = Duration::from_secs(120);
const INSUFFICIENT_PRIVILEGE: &str = "42501";

async fn count(connection: &mut PgConnection, query: &'static str, name: &str) -> TestResult<i64> {
    Ok(query_scalar(query).bind(name).fetch_one(connection).await?)
}

/// The schema that holds `table`; the tests do not fix where migrations put their tables.
async fn schema_of(connection: &mut PgConnection, table: &str) -> TestResult<String> {
    Ok(
        query_scalar("SELECT schemaname::text FROM pg_tables WHERE tablename = $1")
            .bind(table)
            .fetch_one(connection)
            .await?,
    )
}

async fn rows(connection: &mut PgConnection, table: &str) -> TestResult<i64> {
    let schema = schema_of(connection, table).await?;
    let query = format!(r#"SELECT count(*) FROM "{schema}"."{table}""#);
    Ok(query_scalar(AssertSqlSafe(query))
        .fetch_one(connection)
        .await?)
}

/// The SQLSTATE of a statement that must fail for the application login.
async fn refused(connection: &mut PgConnection, statement: &str) -> Option<String> {
    let error = sqlx::query(AssertSqlSafe(statement.to_owned()))
        .execute(connection)
        .await
        .err()?;
    error
        .as_database_error()
        .and_then(|database| database.code().map(|code| code.into_owned()))
}

/// Lower-case words of the output, so `age` matches the extension name and not `message`.
fn words(output: &str) -> Vec<String> {
    output
        .to_lowercase()
        .split(|character: char| !character.is_alphanumeric() && character != '_')
        .map(str::to_owned)
        .collect()
}

#[sqlx::test(migrations = false)]
#[ignore = "ATDD red phase: tasks T1 and T2 activate this test"]
async fn val_2_migrate_prepares_the_database_once(superuser: PgPool) -> TestResult {
    let database = Database::create(&superuser, "val2", Missing::Nothing).await?;
    let store = S3Stub::start(false)?;
    let settings = database.owner_settings(&store.endpoint());

    let first = settings.migrate("30s", RUN_LIMIT)?;
    assert_eq!(first.code, Some(0), "first run:\n{}", first.output);

    let mut admin = database.superuser().await?;
    let tables = "SELECT count(*) FROM pg_tables WHERE tablename = $1";
    assert_eq!(
        count(&mut admin, tables, "river_job").await?,
        1,
        "River migrations create `river_job`"
    );
    assert_eq!(
        count(&mut admin, tables, "_sqlx_migrations").await?,
        1,
        "sqlx migrations create `_sqlx_migrations`"
    );
    let graphs = "SELECT count(*) FROM ag_catalog.ag_graph WHERE name = $1";
    assert_eq!(
        count(&mut admin, graphs, "armoury").await?,
        1,
        "the first migration creates the AGE graph `armoury`"
    );
    assert!(
        store.bucket_exists(),
        "migrate creates the absent bucket; requests: {:?}",
        store.requests()
    );

    // The application login reads the schema version, owns nothing and creates nothing.
    let schema = schema_of(&mut admin, "_sqlx_migrations").await?;
    let mut app = database.application().await?;
    let version: Option<i64> = query_scalar(AssertSqlSafe(format!(
        r#"SELECT max(version) FROM "{schema}"._sqlx_migrations"#
    )))
    .fetch_one(&mut app)
    .await?;
    assert!(
        version.is_some_and(|version| version >= 1),
        "the application login reads the schema version, got {version:?}"
    );
    let relations = "SELECT count(*) FROM pg_class c JOIN pg_roles r ON r.oid = c.relowner WHERE r.rolname = $1";
    assert_eq!(
        count(&mut admin, relations, &database.app).await?,
        0,
        "the application login owns no table, index or sequence"
    );
    let schemas = "SELECT count(*) FROM pg_namespace n JOIN pg_roles r ON r.oid = n.nspowner WHERE r.rolname = $1";
    assert_eq!(
        count(&mut admin, schemas, &database.app).await?,
        0,
        "the application login owns no schema"
    );
    for statement in [
        "CREATE SCHEMA val_2_probe".to_owned(),
        "CREATE TABLE val_2_probe (id integer)".to_owned(),
        format!(r#"CREATE TABLE "{schema}".val_2_probe (id integer)"#),
    ] {
        assert_eq!(
            refused(&mut app, &statement).await.as_deref(),
            Some(INSUFFICIENT_PRIVILEGE),
            "the application login must not run `{statement}`"
        );
    }

    // A second run changes nothing.
    let before = (
        rows(&mut admin, "_sqlx_migrations").await?,
        rows(&mut admin, "river_migration").await?,
    );
    let second = settings.migrate("30s", RUN_LIMIT)?;
    assert_eq!(second.code, Some(0), "second run:\n{}", second.output);
    let after = (
        rows(&mut admin, "_sqlx_migrations").await?,
        rows(&mut admin, "river_migration").await?,
    );
    assert_eq!(after, before, "the second run applies no migration");

    for run in [&first, &second] {
        for secret in [OWNER_PASSWORD, APP_PASSWORD, S3_SECRET_ACCESS_KEY] {
            assert!(
                !run.output.contains(secret),
                "a credential is in the output:\n{}",
                run.output
            );
        }
    }
    Ok(())
}

#[test]
#[ignore = "ATDD red phase: task T1 activates this test"]
fn val_3_migrate_retries_then_names_the_host() -> TestResult {
    // A listener that closes every connection: the database never answers, and each attempt counts.
    let listener = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))?;
    let port = listener.local_addr()?.port();
    let (attempt, attempts) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for connection in listener.incoming() {
            drop(connection);
            if attempt.send(()).is_err() {
                break;
            }
        }
    });

    // The object store is named `localhost`, so `127.0.0.1` in the output can only be the database.
    let mut settings = Settings::without_database("http://localhost:9")?;
    settings.db_port = port;
    settings.db_user = "armoury_owner".to_owned();
    settings.db_password = OWNER_PASSWORD.to_owned();

    let run = settings.migrate("3s", Duration::from_secs(60))?;

    assert!(
        run.code.is_some_and(|code| code != 0),
        "exit {:?}:\n{}",
        run.code,
        run.output
    );
    assert!(
        run.elapsed >= Duration::from_secs(3),
        "migrate gave up after {:?}, before its 3-second timeout",
        run.elapsed
    );
    assert!(
        attempts.try_iter().count() > 1,
        "migrate must retry the connection"
    );
    assert!(
        run.output.contains(&settings.db_host),
        "the output names the host {}:\n{}",
        settings.db_host,
        run.output
    );
    assert!(
        !run.output.contains(OWNER_PASSWORD),
        "the password is in the output:\n{}",
        run.output
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "ATDD red phase: tasks T1 and T2 activate this test"]
async fn val_9_external_owner_needs_exactly_the_documented_rights(superuser: PgPool) -> TestResult {
    let store = S3Stub::start(false)?;

    let documented = Database::create(&superuser, "val9_ok", Missing::Nothing).await?;
    let run = documented
        .owner_settings(&store.endpoint())
        .migrate("30s", RUN_LIMIT)?;
    assert_eq!(
        run.code,
        Some(0),
        "the documented rights are enough:\n{}",
        run.output
    );

    // Each database lacks one precondition. The message must name it: a whole word, then word stems.
    let cases: [(Missing, &[&str], &[&str]); 3] = [
        (
            Missing::OwnerCannotCreateSchemas,
            &[],
            &["create", "schema"],
        ),
        (Missing::AgeExtension, &["age"], &["extension"]),
        (Missing::ApplicationLogin, &[], &[]),
    ];
    for (missing, whole_words, stems) in cases {
        let database = Database::create(&superuser, "val9", missing).await?;
        let run = database
            .owner_settings(&store.endpoint())
            .migrate("30s", RUN_LIMIT)?;

        assert!(
            run.code.is_some_and(|code| code != 0),
            "{missing:?}: exit {:?}:\n{}",
            run.code,
            run.output
        );
        let words = words(&run.output);
        for word in whole_words {
            assert!(
                words.iter().any(|found| found == word),
                "{missing:?}: the output must name `{word}`:\n{}",
                run.output
            );
        }
        for stem in stems {
            assert!(
                words.iter().any(|found| found.starts_with(stem)),
                "{missing:?}: the output must name `{stem}`:\n{}",
                run.output
            );
        }
        if missing == Missing::ApplicationLogin {
            assert!(
                run.output.contains(&database.app),
                "the output must name the missing login {}:\n{}",
                database.app,
                run.output
            );
        }
        assert!(
            !run.output.contains(OWNER_PASSWORD),
            "the password is in the output:\n{}",
            run.output
        );
    }
    Ok(())
}

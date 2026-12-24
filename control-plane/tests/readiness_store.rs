//! `readyz` is 503 while the object store does not answer, and no 503 message holds a host, port
//! or endpoint (the route is unauthenticated). Not an acceptance test; it extends VAL-4.

use std::time::Duration;

use crate::blackbox::{
    Server, Settings, TestResult, becomes_true, closed_port,
    database::{Database, MIGRATE_LIMIT, Missing},
    s3_stub::S3Stub,
};
use sqlx::PgPool;

/// The lower-case `readyz` message; the response must be 503, with the code of the database or `not_ready`.
fn not_ready_message(server: &Server) -> TestResult<String> {
    let response = server.get("/api/v1/readyz")?;
    assert_eq!(response.status, 503, "readyz body: {}", response.body);
    let (code, message) = response.error()?;
    let message = message.to_lowercase();
    let expected = if message.contains("database") {
        "database_unavailable"
    } else {
        "not_ready"
    };
    assert_eq!(code, expected, "readyz body: {}", response.body);
    Ok(message)
}

/// How long the database check of `readyz` may take to pass on a loaded test database.
const DATABASE_ANSWERS_WITHIN: Duration = Duration::from_secs(60);

/// The `readyz` message once the database check passes.
/// NOTE: a loaded test database can exceed the 3 s check, which then names the database (CI run 47813050011).
fn message_past_the_database(server: &Server) -> TestResult<String> {
    let mut message = String::new();
    let passed = becomes_true(DATABASE_ANSWERS_WITHIN, || {
        message = not_ready_message(server)?;
        Ok(!message.contains("database"))
    })?;
    assert!(passed, "the database check never passed: {message}");
    Ok(message)
}

fn assert_no_address(message: &str, settings: &Settings) {
    for address in [
        settings.db_host.as_str(),
        &settings.db_port.to_string(),
        settings.s3_endpoint.as_str(),
    ] {
        assert!(
            !message.contains(address),
            "the public message holds {address}: {message}"
        );
    }
}

#[sqlx::test(migrations = false)]
async fn readyz_is_not_ready_while_the_object_store_does_not_answer(
    superuser: PgPool,
) -> TestResult {
    let database = Database::create(&superuser, "readystore", Missing::Nothing).await?;
    let store = S3Stub::start(true)?;
    let migrate = database
        .owner_settings(&store.endpoint())
        .migrate("30s", MIGRATE_LIMIT)?;
    assert_eq!(migrate.code, Some(0), "migrate:\n{}", migrate.output);

    let silent_store = database.app_settings(&format!("http://127.0.0.1:{}", closed_port()?));
    let server = silent_store.serve()?;
    let message = message_past_the_database(&server)?;
    assert!(
        message.contains("object store") && !message.contains("database"),
        "the message names the object store and not the database: {message}"
    );
    assert_no_address(&message, &silent_store);
    assert_eq!(server.get("/api/v1/healthz")?.status, 200);

    let mut no_database = Settings::without_database(&store.endpoint())?;
    no_database.db_name.clone_from(&database.name);
    let offline = no_database.serve()?;
    let message = not_ready_message(&offline)?;
    assert!(
        message.contains("database"),
        "the message names the database: {message}"
    );
    assert_no_address(&message, &no_database);
    Ok(())
}

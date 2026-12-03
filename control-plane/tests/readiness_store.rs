//! `readyz` is 503 while the object store does not answer, and no 503 message holds a host, port
//! or endpoint (the route is unauthenticated). Not an acceptance test; it extends VAL-4.

mod blackbox;

use std::time::Duration;

use blackbox::{
    Server, Settings, TestResult, closed_port,
    database::{Database, Missing},
    s3_stub::S3Stub,
};
use sqlx::PgPool;

/// The lower-case `readyz` message; the response must be 503 with code `not_ready`.
fn not_ready_message(server: &Server) -> TestResult<String> {
    let response = server.get("/api/v1/readyz")?;
    assert_eq!(response.status, 503, "readyz body: {}", response.body);
    let (code, message) = response.error()?;
    assert_eq!(code, "not_ready", "readyz body: {}", response.body);
    Ok(message.to_lowercase())
}

fn assert_no_address(message: &str, settings: &Settings) {
    for secret_place in [
        settings.db_host.as_str(),
        &settings.db_port.to_string(),
        settings.s3_endpoint.as_str(),
    ] {
        assert!(
            !message.contains(secret_place),
            "the public message holds {secret_place}: {message}"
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
        .migrate("30s", Duration::from_secs(120))?;
    assert_eq!(migrate.code, Some(0), "migrate:\n{}", migrate.output);

    let silent_store = database.app_settings(&format!("http://127.0.0.1:{}", closed_port()?));
    let server = silent_store.serve()?;
    let message = not_ready_message(&server)?;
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

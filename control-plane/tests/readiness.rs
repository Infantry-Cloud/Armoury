//! Acceptance test STORY-1.2 VAL-4 (AC-3): `GET /api/v1/readyz` follows the schema version, the
//! database and the bucket, while `GET /api/v1/healthz` stays 200.
//!
//! It runs in the `test-db` gate step against the digest-pinned AGE Pod. ATDD red phase: locked at
//! contract approval. Tasks T2 and T3 activate it by removing the `#[ignore]` line only.

mod blackbox;

use std::time::Duration;

use blackbox::{
    Server, Settings, TestResult, becomes_true,
    database::{Database, Missing},
    s3_stub::S3Stub,
};
use sqlx::{AssertSqlSafe, PgPool, query_scalar};

/// How long `readyz` may take to follow a change of a dependency.
const FOLLOWS_WITHIN: Duration = Duration::from_secs(30);

/// `readyz` must be 503 with code `not_ready`; returns the lower-case message.
fn not_ready_message(server: &Server) -> TestResult<String> {
    let response = server.get("/api/v1/readyz")?;
    assert_eq!(response.status, 503, "readyz body: {}", response.body);
    let (code, message) = response.error()?;
    assert_eq!(code, "not_ready", "readyz body: {}", response.body);
    Ok(message.to_lowercase())
}

fn assert_healthy(server: &Server, when: &str) -> TestResult {
    let response = server.get("/api/v1/healthz")?;
    assert_eq!(response.status, 200, "healthz {when}: {}", response.body);
    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "ATDD red phase: tasks T2 and T3 activate this test"]
async fn val_4_readyz_follows_the_schema_version(superuser: PgPool) -> TestResult {
    let database = Database::create(&superuser, "val4", Missing::Nothing).await?;
    // The bucket exists from the start, so only the schema is behind before `migrate`.
    let store = S3Stub::start(true)?;
    let server = database.app_settings(&store.endpoint()).serve()?;

    // Before `migrate`: the control plane serves, but is not ready, and names the schema.
    let message = not_ready_message(&server)?;
    assert!(
        message.contains("schema") && !message.contains("bucket"),
        "the message names the schema and not the bucket: {message}"
    );
    assert_healthy(&server, "before migrate")?;

    // After `migrate`: the same process becomes ready and reports the applied version.
    let migrate = database
        .owner_settings(&store.endpoint())
        .migrate("30s", Duration::from_secs(120))?;
    assert_eq!(migrate.code, Some(0), "migrate:\n{}", migrate.output);
    assert!(
        becomes_true(FOLLOWS_WITHIN, || Ok(
            server.get("/api/v1/readyz")?.status == 200
        ))?,
        "readyz stays not ready after migrate: {}",
        server.get("/api/v1/readyz")?.body
    );
    let mut admin = database.superuser().await?;
    let schema: String =
        query_scalar("SELECT schemaname::text FROM pg_tables WHERE tablename = '_sqlx_migrations'")
            .fetch_one(&mut admin)
            .await?;
    let applied: i64 = query_scalar(AssertSqlSafe(format!(
        r#"SELECT max(version) FROM "{schema}"._sqlx_migrations"#
    )))
    .fetch_one(&mut admin)
    .await?;
    let ready = server.get("/api/v1/readyz")?.json()?;
    assert_eq!(ready["status"], "ready", "readyz body: {ready}");
    assert_eq!(ready["schema_version"], applied, "readyz body: {ready}");
    assert_healthy(&server, "when ready")?;

    // The object store answers 404 for the bucket: not ready, and the message names the bucket.
    store.set_bucket_exists(false);
    assert!(
        becomes_true(FOLLOWS_WITHIN, || Ok(
            server.get("/api/v1/readyz")?.status == 503
        ))?,
        "readyz stays ready without the bucket"
    );
    let message = not_ready_message(&server)?;
    assert!(
        message.contains("bucket") && !message.contains("schema") && !message.contains("database"),
        "the message names the bucket and not the database or the schema: {message}"
    );
    assert_healthy(&server, "without the bucket")?;
    store.set_bucket_exists(true);

    // The database port is closed: the control plane still starts, and names the database.
    let mut unreachable = Settings::without_database(&store.endpoint())?;
    unreachable.db_name.clone_from(&database.name);
    unreachable.db_user.clone_from(&database.app);
    let offline = unreachable.serve()?;
    let message = not_ready_message(&offline)?;
    assert!(
        message.contains("database") && !message.contains("bucket"),
        "the message names the database and not the bucket: {message}"
    );
    assert_healthy(&offline, "without the database")?;
    Ok(())
}

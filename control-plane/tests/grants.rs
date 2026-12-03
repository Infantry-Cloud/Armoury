//! `armoury migrate` grants the application login what it needs on the River and graph schemas.
//!
//! Not an acceptance test (no VAL ID); it runs in the `test-db` gate step with the database tests.

mod blackbox;

use std::time::Duration;

use blackbox::{
    TestResult,
    database::{Database, Missing},
    s3_stub::S3Stub,
};
use sqlx::{PgPool, query_scalar};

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
    let graph: bool = query_scalar("SELECT has_schema_privilege('armoury', 'USAGE')")
        .fetch_one(&mut app)
        .await?;
    assert!(
        graph,
        "the application login has USAGE on the graph schema armoury"
    );
    Ok(())
}

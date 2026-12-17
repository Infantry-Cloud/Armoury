//! Story 4.6 posture tests (`test-db` step, served binary, a fake Grype, a real bundle): in air-gapped
//! mode the freshness entries name the bundle's age, stale before any import and after the 7-day
//! air-gapped limit; a connected instance has no bundle entry (AC 4).

use jiff::SignedDuration;
use sqlx::{PgPool, query};

use crate::blackbox::{
    TestResult,
    bundle::{
        effects::{entry, freshness},
        import::{Imports, assert_imported, import, manifest_of, time, trusting},
    },
    database::Store,
    scan::FakeGrype,
};

#[sqlx::test(migrations = false)]
async fn air_gapped_posture_names_the_bundle_age(superuser: PgPool) -> TestResult {
    let imports = Imports::ready("posturebundle")?;
    let first = imports.first()?;
    let mut store = Store::create(&superuser, "posturebundle").await?;
    let grype = FakeGrype::new()?;
    trusting(&mut store, &grype, &imports)?;
    let server = store.settings.serve()?;
    let auditor = store.session_for("auditor").await?;
    let admin = store.session_for("admin").await?;

    // Before any import: the bundle entry is stale without an age.
    let before = freshness(&server, &auditor)?;
    let bundle = entry(&before, "bundle")?;
    assert_eq!(bundle["stale"], true, "{bundle}");
    assert!(bundle.get("as_of").is_none(), "{bundle}");

    // After the import: its age is the bundle's creation time.
    assert_imported(&import(&server, &admin, &first)?, &first, ["activated"; 5])?;
    let created_at = time(&manifest_of(&first)?["created_at"])?;
    let imported = freshness(&server, &auditor)?;
    let bundle = entry(&imported, "bundle")?;
    assert_eq!(time(&bundle["as_of"])?, created_at);
    assert_eq!(bundle["stale"], false, "{bundle}");

    // Eight days later it is past the 7-day air-gapped limit.
    query("UPDATE feeds.bundle_imports SET created_at = created_at - interval '8 days'")
        .execute(&mut store.sql().await?)
        .await?;
    let old = freshness(&server, &auditor)?;
    let bundle = entry(&old, "bundle")?;
    assert_eq!(
        time(&bundle["as_of"])?,
        created_at - SignedDuration::from_hours(8 * 24)
    );
    assert_eq!(bundle["stale"], true, "{bundle}");
    drop(server);

    // Connected, the same instance has no bundle entry: the strip item is air-gapped only.
    store.settings.air_gapped = false;
    let server = store.settings.serve()?;
    let connected = freshness(&server, &auditor)?;
    assert!(entry(&connected, "bundle").is_err(), "{connected:?}");
    Ok(())
}

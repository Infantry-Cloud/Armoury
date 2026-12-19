//! Story 4.6 trust test (`test-db` step, served air-gapped binary, a fake Grype, real bundles): the
//! trusted bundle keys come from the chart value, and a bad key stops the start (AC 1).

use sqlx::PgPool;

use crate::blackbox::{
    TestResult,
    bundle::{
        effects::{assert_marked, freshness},
        import::{CHART_VALUE, Imports, TRUSTED_KEYS, assert_imported, import},
    },
    database::Store,
    scan::FakeGrype,
};

#[sqlx::test(migrations = false)]
async fn the_trusted_keys_come_from_the_chart_value(superuser: PgPool) -> TestResult {
    let imports = Imports::ready("importtrust")?;
    let first = imports.first()?;
    let mut store = Store::create(&superuser, "importtrust").await?;
    let grype = FakeGrype::new()?;
    store.settings.air_gapped = true;
    store.settings.serve_env.extend(grype.env());

    // No trusted key (the chart default `[]`): every import is rejected, naming the chart value.
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let response = import(&server, &admin, &first)?;
    assert_eq!(response.status, 400, "{}", response.body);
    let (code, message) = response.error()?;
    assert_eq!(code, "bundle_rejected");
    assert!(
        message.contains("trusts no bundle key") && message.contains(CHART_VALUE),
        "{message}"
    );
    assert_marked(&freshness(&server, &admin)?, CHART_VALUE, "no trusted key")?;
    drop(server);

    // A value that is not a PEM public key stops the start with the reason.
    let mut bad = store.settings.clone();
    bad.serve_env
        .push((TRUSTED_KEYS, Some("not a public key".to_owned())));
    let refused = bad
        .serve()
        .err()
        .ok_or("the control plane started with a bad trusted key")?;
    assert!(refused.to_string().contains(TRUSTED_KEYS), "{refused}");

    // The control: the operator's key from the setting is trusted.
    store.settings.serve_env.push(imports.trust()?);
    let server = store.settings.serve()?;
    assert_imported(&import(&server, &admin, &first)?, &first, ["activated"; 6])?;
    Ok(())
}

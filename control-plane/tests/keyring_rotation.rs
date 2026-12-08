//! Story 2.2 master-key rotation (`test-db` step, served binary): at start the control plane
//! re-wraps every data key of `ARMOURY_PREVIOUS_MASTER_KEY` under `ARMOURY_MASTER_KEY`.

use std::time::Duration;

use crate::blackbox::{
    TestResult,
    connections::{TEST, basic, body},
    database::Store,
    registry_stub::{Auth, RegistryStub, digest},
    secret,
};
use serde_json::Value;
use sqlx::{PgConnection, PgPool, query, query_as};

async fn credential_rows(sql: &mut PgConnection) -> TestResult<Vec<(String, Vec<u8>, Vec<u8>)>> {
    Ok(query_as(
        "SELECT key_id, wrapped_key, ciphertext FROM inventory.connection_credentials ORDER BY connection_id",
    )
    .fetch_all(sql)
    .await?)
}

#[sqlx::test(migrations = false)]
async fn start_rewraps_the_previous_key(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "rotation").await?;
    let password = secret();
    let registry = RegistryStub::start(Auth::Bearer, "reader", &password)?;
    registry.repository("team/app", &[("1", digest('a'))]);
    let saved = body(
        &registry.url(),
        "basic",
        "catalog",
        &[],
        basic("reader", &password),
    );
    let kept = body(&registry.url(), "basic", "catalog", &[], Value::Null);

    let first_key = store.settings.master_key.clone();
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let ids = [
        server.create_connection(&admin, &saved)?,
        server.create_connection(&admin, &saved)?,
    ];
    drop(server);
    let mut sql = store.sql().await?;
    let before = credential_rows(&mut sql).await?;
    assert_eq!(before.len(), 2);

    // Rotation: the new key, with the old one as the previous key.
    let second_key = format!("{}{}", secret(), secret());
    store.settings.master_key.clone_from(&second_key);
    store.settings.serve_env = vec![("ARMOURY_PREVIOUS_MASTER_KEY", Some(first_key))];
    let server = store.settings.serve()?;
    let mut after = Vec::new();
    for _ in 0..120 {
        after = credential_rows(&mut sql).await?;
        if after.iter().all(|(key_id, ..)| *key_id != before[0].0) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    assert!(
        after.iter().all(|(key_id, ..)| *key_id != before[0].0),
        "every row moves to the new key ID:\n{}",
        server.log()
    );
    for ((old_id, old_wrapped, old_cipher), (new_id, new_wrapped, new_cipher)) in
        before.iter().zip(&after)
    {
        assert_eq!(new_id, &after[0].0, "one current key ID");
        assert_ne!(old_id, new_id);
        assert_ne!(old_wrapped, new_wrapped, "the data key is wrapped again");
        assert_eq!(
            old_cipher, new_cipher,
            "the credential itself is not re-encrypted"
        );
    }
    drop(server);

    // Without the previous key, the re-wrapped credentials still open: the stored ones pass a test.
    store.settings.serve_env = Vec::new();
    let server = store.settings.serve()?;
    for id in &ids {
        let path = format!("{TEST}?connection_id={id}");
        let response = server.json_call(&admin, "POST", &path, &kept)?;
        assert_eq!(response.status, 200, "{}", response.body);
        assert_eq!(response.json()?["ok"], true, "{}", response.body);
    }
    drop(server);

    // An unknown key ID is a readable status, not a crash.
    store.settings.master_key = format!("{}{}", secret(), secret());
    let server = store.settings.serve()?;
    let path = format!("{TEST}?connection_id={}", ids[0]);
    let response = server.json_call(&admin, "POST", &path, &kept)?;
    assert_eq!(response.status, 200, "{}", response.body);
    assert_eq!(
        response.json()?["code"],
        "credentials_unreadable",
        "{}",
        response.body
    );
    assert_eq!(
        server.get("/api/v1/healthz")?.status,
        200,
        "the server keeps serving"
    );
    // The connection shows the code at its next check. Only the newest job: the start run may have
    // added a second row of the connection, and two `available` rows break River's unique index.
    query(
        "UPDATE river.river_job SET state = 'available', scheduled_at = now(), \
         finalized_at = NULL, attempt = 0 WHERE id = (SELECT max(id) FROM river.river_job \
         WHERE kind = 'inventory.enumerate' AND args->>'connection_id' = $1)",
    )
    .bind(&ids[0])
    .execute(&mut sql)
    .await?;
    let mut code = Value::Null;
    let shown =
        crate::blackbox::becomes_true(crate::blackbox::connections::ENUMERATES_WITHIN, || {
            code = server.connection(&admin, &ids[0])?["last_error"]["code"].clone();
            Ok(code == "credentials_unreadable")
        })?;
    assert!(shown, "last_error.code is {code}:\n{}", server.log());
    Ok(())
}

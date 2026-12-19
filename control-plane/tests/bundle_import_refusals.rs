//! Story 4.6 refusal tests (`test-db` step, served air-gapped binary, a fake Grype, real bundles): a
//! broken or untrusted bundle and a CVE List delta on another base are rejected as a whole and mark
//! every feed stale with the reason (AC 1), a bundle that is not newer is refused (AC 3), and only an
//! admin imports a tar stream, one at a time and within the cap; a signed end-of-life document that
//! fails validation is refused too (Story 4.9).

use std::io::Write;

use serde_json::json;
use sqlx::PgPool;

use crate::blackbox::{
    TestResult, becomes_true,
    bundle::{
        KeyPair,
        effects::{assert_marked, assert_no_failure, entry, feed_state, freshness},
        import::{
            CAP, IMPORTS, Imports, NOT_NEWER, UNTRUSTED, assert_imported, broken, changed_manifest,
            import, import_bytes, import_head, import_typed, trusting,
        },
        listed,
        resign::end_of_life_schema_two,
    },
    checkpoints,
    database::Store,
    http::answer,
    scan::FakeGrype,
    secret,
};

/// A served air-gapped store that trusts the operator key, after the first bundle's import.
async fn imported_first(
    superuser: &PgPool,
    label: &str,
    imports: &Imports,
) -> TestResult<(Store, crate::blackbox::Server, String, FakeGrype)> {
    let first = imports.first()?;
    let mut store = Store::create(superuser, label).await?;
    let grype = FakeGrype::new()?;
    trusting(&mut store, &grype, imports)?;
    let server = store.settings.serve()?;
    // The start's checkpoint signs in a run folder of its own in the scratch dir: let it finish.
    checkpoints::started(&store, &server).await?;
    let admin = store.session_for("admin").await?;
    assert_imported(&import(&server, &admin, &first)?, &first, ["activated"; 6])?;
    Ok((store, server, admin, grype))
}

#[sqlx::test(migrations = false)]
async fn a_tampered_partial_unsigned_or_untrusted_bundle_changes_nothing(
    superuser: PgPool,
) -> TestResult {
    let imports = Imports::ready("importbroken")?;
    let (store, server, admin, grype) =
        imported_first(&superuser, "importbroken", &imports).await?;
    let newer = imports.newer()?;
    let other = KeyPair::generate(&imports.operator.work.folder("other")?, "other", &secret())?;
    let untrusted = imports.on_base("untrusted", imports.operator.sources.day(1)?, &other)?;
    let mut sql = store.sql().await?;
    let before = feed_state(&mut sql, &server).await?;
    let scratch = listed(&server.temp)?;

    let mut cases = broken(&newer)?;
    cases.push((
        "another key",
        std::fs::read(&untrusted)?,
        UNTRUSTED.to_owned(),
    ));
    // The trusted key's hint over changed manifest bytes: only cosign's check refuses it.
    let changed = changed_manifest(&newer)?;
    cases.push(("a changed manifest", changed, "does not verify".to_owned()));
    for (what, tar, part) in cases {
        let part = part.as_str();
        let response = import_bytes(&server, &admin, &tar)?;
        assert_eq!(response.status, 400, "{what}: {}", response.body);
        let (code, message) = response.error()?;
        assert_eq!(code, "bundle_rejected", "{what}");
        assert!(
            !message.is_empty() && message.contains(part),
            "{what}: {message}"
        );
        // Rejected as a whole: the same rows, entries and DB folders, and no staging left.
        assert_eq!(feed_state(&mut sql, &server).await?, before, "{what}");
        assert_eq!(
            listed(&server.temp)?,
            scratch,
            "{what}: the staging is removed"
        );
        // The previous feeds stay active and report stale, with the reason.
        assert_marked(&freshness(&server, &admin)?, part, what)?;
    }

    // Signed and intact, but Grype refuses its DB: rejected after the staging, which goes too.
    grype.fail_import(true)?;
    let refused = import(&server, &admin, &newer)?;
    assert_eq!(refused.status, 400, "{}", refused.body);
    assert_eq!(refused.error()?.0, "bundle_rejected");
    assert_eq!(
        feed_state(&mut sql, &server).await?,
        before,
        "grype refused"
    );
    assert_marked(&freshness(&server, &admin)?, "grype_db", "grype refused")?;
    grype.fail_import(false)?;

    // The control: the intact bundle imports, and its success clears every failure.
    assert_imported(&import(&server, &admin, &newer)?, &newer, ["activated"; 6])?;
    let after = freshness(&server, &admin)?;
    assert_no_failure(&after, "after the intact import")?;
    assert_eq!(entry(&after, "bundle")?["stale"], false);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_bundle_not_newer_than_the_active_feeds_is_refused(superuser: PgPool) -> TestResult {
    let imports = Imports::ready("importolder")?;
    let (store, server, admin, _grype) =
        imported_first(&superuser, "importolder", &imports).await?;
    let first = imports.operator.out.join("first.tar");
    let mut sql = store.sql().await?;

    // The same bundle again: every component is equal.
    let before = feed_state(&mut sql, &server).await?;
    let again = import(&server, &admin, &first)?;
    assert_eq!(again.status, 409, "{}", again.body);
    let (code, message) = again.error()?;
    assert_eq!(
        (code.as_str(), message.as_str()),
        ("bundle_not_newer", NOT_NEWER)
    );
    let all = ["grype_db", "kev", "epss", "cve_list", "osv", "end_of_life"];
    assert_eq!(
        again.json()?["error"]["details"],
        json!({ "older": [], "unchanged": all })
    );
    assert_eq!(
        feed_state(&mut sql, &server).await?,
        before,
        "nothing written"
    );
    // A refusal is no failure: nothing turns stale.
    let refused = freshness(&server, &admin)?;
    assert_no_failure(&refused, "after the same bundle")?;
    assert_eq!(entry(&refused, "bundle")?["stale"], false);

    // After a newer bundle, the first is older: refused, with the older component named.
    let newer = imports.newer()?;
    assert_imported(&import(&server, &admin, &newer)?, &newer, ["activated"; 6])?;
    let before = feed_state(&mut sql, &server).await?;
    let older = import(&server, &admin, &first)?;
    assert_eq!(older.status, 409, "{}", older.body);
    assert_eq!(
        older.error()?,
        ("bundle_not_newer".to_owned(), NOT_NEWER.to_owned())
    );
    // The first bundle's DB folder is still kept as the previous one; it is older all the same.
    let older_names = &older.json()?["error"]["details"]["older"];
    assert!(
        older_names
            .as_array()
            .is_some_and(|names| names.iter().any(|name| name == "grype_db")),
        "{}",
        older.body
    );
    assert_eq!(
        feed_state(&mut sql, &server).await?,
        before,
        "nothing written"
    );
    assert_no_failure(&freshness(&server, &admin)?, "after the older bundle")?;
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_cve_list_delta_on_another_base_is_refused(superuser: PgPool) -> TestResult {
    let imports = Imports::ready("importbase")?;
    let (store, server, admin, _grype) = imported_first(&superuser, "importbase", &imports).await?;
    imports.newer()?;
    // The active CVE List is yesterday's baseline; this delta starts the day before.
    let sources = &imports.operator.sources;
    let (base, active) = (sources.day(2)?.to_string(), sources.day(1)?.to_string());
    let other_base = imports.on_base("otherbase", sources.day(2)?, &imports.operator.keys)?;
    let mut sql = store.sql().await?;
    let before = feed_state(&mut sql, &server).await?;

    let response = import(&server, &admin, &other_base)?;
    assert_eq!(response.status, 400, "{}", response.body);
    let (code, message) = response.error()?;
    assert_eq!(code, "bundle_rejected");
    assert!(
        message.contains(&base) && message.contains(&active),
        "{message}"
    );
    assert_eq!(
        feed_state(&mut sql, &server).await?,
        before,
        "nothing written"
    );
    assert_marked(
        &freshness(&server, &admin)?,
        &base,
        "a delta on another base",
    )?;
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_signed_bundle_with_an_invalid_end_of_life_document_is_refused(
    superuser: PgPool,
) -> TestResult {
    let imports = Imports::ready("importeol")?;
    let (store, server, admin, _grype) = imported_first(&superuser, "importeol", &imports).await?;
    let newer = imports.newer()?;
    let folder = imports.operator.work.folder("resigned")?;
    let tar = end_of_life_schema_two(&newer, &folder, &imports.operator.keys)?;
    let mut sql = store.sql().await?;
    let before = feed_state(&mut sql, &server).await?;

    let response = import_bytes(&server, &admin, &tar)?;
    assert_eq!(response.status, 400, "{}", response.body);
    let (code, message) = response.error()?;
    assert_eq!(code, "bundle_rejected");
    assert!(message.contains("schema_version"), "{message}");
    assert_eq!(
        feed_state(&mut sql, &server).await?,
        before,
        "nothing written"
    );
    assert_marked(
        &freshness(&server, &admin)?,
        "schema_version",
        "an invalid end-of-life document",
    )?;
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn only_an_admin_imports_one_bundle_at_a_time_within_the_cap(
    superuser: PgPool,
) -> TestResult {
    let imports = Imports::ready("importrights")?;
    let first = imports.first()?;
    let tar = std::fs::read(&first)?;
    let mut store = Store::create(&superuser, "importrights").await?;
    let grype = FakeGrype::new()?;
    trusting(&mut store, &grype, &imports)?;
    let server = store.settings.serve()?;
    // The start's checkpoint signs in a run folder of its own in the scratch dir: let it finish.
    checkpoints::started(&store, &server).await?;
    let admin = store.session_for("admin").await?;
    let mut sql = store.sql().await?;

    let octet = Some("application/octet-stream");
    for (role, content_type, status, code) in [
        ("analyst", octet, 403, "forbidden"),
        ("auditor", octet, 403, "forbidden"),
        // A form that another page can send without CORS is refused before it streams.
        ("admin", Some("text/plain"), 415, "unsupported_media_type"),
        ("admin", None, 415, "unsupported_media_type"),
    ] {
        let session = store.session_for(role).await?;
        let response = import_typed(&server, &session, content_type, b"not a bundle")?;
        assert_eq!(response.status, status, "{role}: {}", response.body);
        assert_eq!(response.error()?.0, code, "{role}");
    }
    let anonymous = server.send_on_continue("POST", IMPORTS, &[], b"not a bundle")?;
    anonymous.assert_unauthenticated("no session")?;
    // A fresh store: no refused upload wrote a feed row, entry, import or folder.
    let state = feed_state(&mut sql, &server).await?;
    let written =
        ["grype", "snapshots", "osv", "entries", "folders"].map(|part| state[part].clone());
    assert_eq!(
        written,
        [json!([]), json!([]), json!([]), json!([]), json!([])],
        "{state}"
    );
    assert_eq!(state["imports"], 0, "{state}");

    // Over the 8 GiB cap: refused by its declared length, with nothing staged.
    let scratch = listed(&server.temp)?;
    let oversized = answer(
        import_head(&server, &admin, CAP + 1)?,
        "an oversized import",
    )?;
    assert_eq!(oversized.status, 413, "{}", oversized.body);
    assert_eq!(oversized.error()?.0, "payload_too_large");
    assert_eq!(listed(&server.temp)?, scratch, "the staging is removed");

    // One import at a time: a second upload while the first one streams is refused.
    let mut streaming = import_head(&server, &admin, tar.len() as u64)?;
    streaming.write_all(&tar[..tar.len() / 2])?;
    let staged = becomes_true(std::time::Duration::from_secs(30), || {
        Ok(listed(&server.temp)? != scratch)
    })?;
    assert!(
        staged,
        "the first upload streams into a run folder:\n{}",
        server.log()
    );
    let second = import_bytes(&server, &admin, &tar)?;
    assert_eq!(second.status, 409, "{}", second.body);
    assert_eq!(second.error()?.0, "import_running");
    streaming.write_all(&tar[tar.len() / 2..])?;
    let done = answer(streaming, "the first import")?;
    assert_imported(&done, &first, ["activated"; 6])?;
    Ok(())
}

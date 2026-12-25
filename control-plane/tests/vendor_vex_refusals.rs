//! Story 5.7 (`test-db` step, served binary): the documents that are refused, and that store nothing: not
//! valid, too large, of another type, sent by an auditor, or whose rows cannot be written.

use serde_json::{Value, json};
use sqlx::{PgPool, query};

use crate::blackbox::{
    Server, TestResult,
    auth::COOKIE,
    database::{Store, sqlstate},
    findings::served,
    vendor_vex::{DOCUMENTS, PACKAGE, document, not_affected, stored},
};

const TIME: &str = "2026-11-12T09:00:00Z";
const CAP: usize = 10 << 20;

fn valid() -> Value {
    let products = json!([{ "@id": PACKAGE }]);
    document("Acme", 1, TIME, &json!([not_affected(&products)]))
}

/// Neither a row, a ledger entry nor an object of a document.
async fn nothing_stored(store: &Store) -> TestResult {
    let mut sql = store.sql().await?;
    assert_eq!(stored(&mut sql).await?, [0; 4]);
    let objects = store.object_store.objects();
    let documents = objects.iter().filter(|(key, _)| key.starts_with("sha256/"));
    assert_eq!(documents.count(), 0);
    Ok(())
}

fn send(
    server: &Server,
    session: &str,
    content_type: &str,
    body: &str,
) -> TestResult<(u16, String, String)> {
    let cookie = format!("{COOKIE}={session}");
    let headers = [("Cookie", cookie.as_str()), ("Content-Type", content_type)];
    let response = server.send("POST", DOCUMENTS, &headers, body)?;
    let (code, message) = response.error()?;
    Ok((response.status, code, message))
}

#[sqlx::test(migrations = false)]
async fn an_invalid_document_stores_nothing_and_says_why(superuser: PgPool) -> TestResult {
    let (store, server, _) = served(&superuser, "vendorbad").await?;
    let analyst = store.session_for("analyst").await?;
    let changed = |change: &dyn Fn(&mut Value)| {
        let mut document = valid();
        change(&mut document);
        document.to_string()
    };
    let text = valid().to_string();
    for (body, expected) in [
        (String::new(), "The document is not JSON"),
        (
            text[..text.len() / 2].to_owned(),
            "The document is not JSON",
        ),
        ("<bom/>".to_owned(), "The document is not JSON"),
        ("[]".to_owned(), "neither OpenVEX 0.2.0 nor CycloneDX"),
        (
            changed(&|one| one["@context"] = json!("https://openvex.dev/ns/v0.0.1")),
            "neither OpenVEX 0.2.0 nor CycloneDX",
        ),
        (changed(&|one| one["author"] = json!("")), "names no author"),
        (
            changed(&|one| one["statements"] = json!([])),
            "has no statement",
        ),
        (
            changed(&|one| one["statements"][0]["status"] = json!("safe")),
            "statements[0].status: unknown variant `safe`",
        ),
        (
            // The second statement refuses the whole document.
            changed(&|one| {
                let bare =
                    json!({ "vulnerability": { "name": "CVE-1" }, "status": "not_affected" });
                one["statements"] = json!([one["statements"][0], bare]);
            }),
            "statements[1]: `not_affected` needs a justification or an impact_statement",
        ),
        (
            changed(&|one| one["statements"][0]["vulnerability"]["name"] = json!("a\u{0}")),
            "vulnerability.name: it has a character that cannot be stored",
        ),
        (
            changed(&|one| one["statements"][0]["vulnerability"]["name"] = json!("C".repeat(201))),
            "vulnerability.name: it has more than 200 characters",
        ),
    ] {
        let (status, code, message) = send(&server, &analyst, "application/json", &body)?;
        assert_eq!((status, code.as_str()), (422, "invalid_vex"), "{message}");
        assert!(message.contains(expected), "{message:?}, not {expected:?}");
    }
    nothing_stored(&store).await
}

#[sqlx::test(migrations = false)]
async fn only_json_of_at_most_10_mib_is_taken(superuser: PgPool) -> TestResult {
    let (store, server, _) = served(&superuser, "vendorlarge").await?;
    let analyst = store.session_for("analyst").await?;
    let text = valid().to_string();
    for content_type in [
        "text/plain",
        "application/x-www-form-urlencoded",
        "application/xml",
    ] {
        let (status, code, _) = send(&server, &analyst, content_type, &text)?;
        assert_eq!((status, code.as_str()), (415, "unsupported_media_type"));
    }
    let sized = |size: usize| {
        let mut large = valid();
        large["tooling"] = json!("");
        let rest = size - large.to_string().len();
        large["tooling"] = json!("x".repeat(rest));
        large.to_string()
    };
    let cookie = format!("{COOKIE}={analyst}");
    let headers = [
        ("Cookie", cookie.as_str()),
        ("Content-Type", "application/json"),
    ];
    let above = sized(CAP + 1);
    let response = server.send_on_continue("POST", DOCUMENTS, &headers, above.as_bytes())?;
    assert_eq!(response.status, 413, "{}", response.body);
    let (code, message) = response.error()?;
    assert_eq!(code, "payload_too_large");
    assert_eq!(message, "The document is larger than 10 MiB.");
    nothing_stored(&store).await?;

    // Without a length, the limit holds while the body is read.
    let response = server.send_chunked("POST", DOCUMENTS, &headers, above.as_bytes())?;
    assert_eq!(response.status, 413, "{}", response.body);
    assert_eq!(response.error()?.1, "The document is larger than 10 MiB.");
    nothing_stored(&store).await?;
    let small = server.send_chunked("POST", DOCUMENTS, &headers, b"{}")?;
    assert_eq!(small.status, 422, "{}", small.body);

    let response = server.send("POST", DOCUMENTS, &headers, &sized(CAP))?;
    assert_eq!(response.status, 201, "{}", response.body);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn an_analyst_or_admin_imports_and_nobody_changes_a_document(
    superuser: PgPool,
) -> TestResult {
    let (store, server, auditor) = served(&superuser, "vendorroles").await?;
    let refused = server.import_vex(&auditor, &valid())?;
    assert_eq!(refused.status, 403, "{}", refused.body);
    assert_eq!(refused.error()?.0, "forbidden");
    let json_type = [("Content-Type", "application/json")];
    server
        .send("POST", DOCUMENTS, &json_type, &valid().to_string())?
        .assert_unauthenticated("no session")?;
    nothing_stored(&store).await?;

    for (role, vendor) in [("analyst", "Acme"), ("admin", "Beta")] {
        let session = store.session_for(role).await?;
        let mut sent = valid();
        sent["author"] = json!(vendor);
        let imported = server.imported_vex(&session, &sent)?;
        assert_eq!(imported["document"]["imported_by"], format!("{role}-user"));
        let id = imported["document"]["id"].as_str().unwrap_or_default();
        for method in ["PUT", "PATCH", "DELETE"] {
            let one = format!("{DOCUMENTS}/{id}");
            let of_one = server.json_call(&session, method, &one, &json!({}))?;
            assert_eq!(of_one.status, 404, "{method}: {}", of_one.body);
            let of_all = server.json_call(&session, method, DOCUMENTS, &json!({}))?;
            assert_eq!(of_all.status, 405, "{method}: {}", of_all.body);
        }
    }
    let mut app = store.database.application().await?;
    assert_eq!(stored(&mut app).await?, [2; 4], "it reads them");
    for table in ["vex_documents", "vex_statements", "vex_products"] {
        for statement in [
            format!("UPDATE triage.{table} SET document_id = document_id"),
            format!("DELETE FROM triage.{table}"),
            format!("TRUNCATE triage.{table}"),
        ] {
            let state = sqlstate(&mut app, &statement).await?;
            assert_eq!(state.as_deref(), Some("42501"), "{statement}");
        }
    }
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_document_is_stored_whole_or_not_at_all(superuser: PgPool) -> TestResult {
    let (store, server, _) = served(&superuser, "vendorwhole").await?;
    let analyst = store.session_for("analyst").await?;
    let mut sql = store.sql().await?;

    // The object goes first, so without it there is no row and no entry.
    store
        .object_store
        .refuse_when(|call| call.key.starts_with("sha256/"));
    let response = server.import_vex(&analyst, &valid())?;
    assert_eq!(response.status, 500, "{}", response.body);
    nothing_stored(&store).await?;
    store.object_store.refuse_nothing();

    // The products are written last; their failure takes back the entry and the other rows.
    query("ALTER TABLE triage.vex_products ADD CONSTRAINT refused CHECK (name = '')")
        .execute(&mut sql)
        .await?;
    let response = server.import_vex(&analyst, &valid())?;
    assert_eq!(response.status, 500, "{}", response.body);
    assert_eq!(response.error()?.0, "internal");
    assert_eq!(stored(&mut sql).await?, [0; 4]);
    query("ALTER TABLE triage.vex_products DROP CONSTRAINT refused")
        .execute(&mut sql)
        .await?;

    // Two people send the same document at once: one import, and the other is told.
    let start = std::sync::Barrier::new(2);
    let mut statuses = std::thread::scope(|scope| {
        let calls: Vec<_> = (0..2)
            .map(|_| {
                scope.spawn(|| {
                    start.wait();
                    let response = server.import_vex(&analyst, &valid());
                    response.map(|response| response.status).unwrap_or_default()
                })
            })
            .collect();
        calls
            .into_iter()
            .map(|call| call.join().unwrap_or_default())
            .collect::<Vec<_>>()
    });
    statuses.sort_unstable();
    assert_eq!(statuses, [201, 409], "{}", server.log());
    assert_eq!(stored(&mut sql).await?, [1; 4]);
    Ok(())
}

//! Story 5.7 (`test-db` step, served binary): a vendor's document is stored as it was sent with its ledger
//! entry, and its statements match the fleet by exact identifiers. What a finding shows is in
//! `vendor_vex_claims.rs`, what is refused in `vendor_vex_refusals.rs`.

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, query};

use crate::blackbox::{
    TestResult,
    auth::COOKIE,
    decisions::LOG4J,
    evidence::entries,
    findings::{get, served},
    posture::{connection, digest},
    software::packages,
    vendor_vex::{A, DOCUMENTS, GHSA, PACKAGE, document, fleet, found, not_affected, stored},
};

const TIME: &str = "2026-11-12T09:00:00Z";

#[sqlx::test(migrations = false)]
async fn a_document_is_stored_as_it_was_sent_with_its_ledger_entry(
    superuser: PgPool,
) -> TestResult {
    let (store, server, auditor) = served(&superuser, "vendorstored").await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql, 1).await?;
    let analyst = store
        .session_as("analyst", "https://idp.example#ana")
        .await?;

    // Spaces and a field that Armoury does not read are kept in the stored bytes.
    let mut sent = document(
        "Acme Security",
        2,
        TIME,
        &json!([not_affected(&json!([{ "@id": PACKAGE }]))]),
    );
    sent["tooling"] = json!("vexctl");
    let body = format!("\n {}\n\n", serde_json::to_string_pretty(&sent)?);
    let cookie = format!("{COOKIE}={analyst}");
    let headers = [
        ("Cookie", cookie.as_str()),
        ("Content-Type", "application/json; charset=utf-8"),
    ];
    let response = server.send("POST", DOCUMENTS, &headers, &body)?;
    assert_eq!(response.status, 201, "{}", response.body);
    let answer = response.json()?;
    let read = &answer["document"];
    let hex = hex::encode(Sha256::digest(body.as_bytes()));
    assert_eq!(
        answer,
        json!({ "matched": 1, "document": {
            "id": read["id"], "vendor": "Acme Security", "format": "openvex",
            "document_id": "https://vex.example/Acme Security", "version": 2, "issued_at": TIME,
            "digest": format!("sha256:{hex}"), "statements": 1,
            "imported_at": read["imported_at"], "imported_by": "analyst-user" } })
    );
    let object = (format!("sha256/{hex}"), body.into_bytes());
    assert!(store.object_store.objects().contains(&object));

    let ledger = entries(&mut sql).await?;
    let [entry] = &ledger
        .iter()
        .filter(|entry| entry.entry_type == "triage.vendor_vex_imported")
        .collect::<Vec<_>>()[..]
    else {
        return Err(format!("one entry: {ledger:?}").into());
    };
    let id = read["id"].as_str().unwrap_or_default();
    assert_eq!(entry.subject, format!("vex_document:{id}"));
    assert_eq!(entry.actor, "user:https://idp.example#ana");
    assert_eq!(entry.payload_digest, Some(format!("sha256:{hex}")));
    assert_eq!(entry.supersedes, None);
    let payload: Value = serde_json::from_str(entry.payload.as_deref().unwrap_or_default())?;
    assert_eq!(
        payload,
        json!({ "vendor": "Acme Security", "format": "openvex",
            "document_id": "https://vex.example/Acme Security", "version": 2, "issued_at": TIME,
            "statements": 1, "user_name": "analyst-user",
            "matched": { "image_digest": 0, "purl_with_version": 1, "purl_without_version": 0 } })
    );
    let verification = get(&server, "/api/v1/evidence/verification", &auditor)?;
    assert_eq!(verification["status"], "intact", "{verification}");
    let trail = get(
        &server,
        "/api/v1/evidence/entries?subject_kind=vendor_vex",
        &auditor,
    )?;
    assert_eq!(
        trail["items"][0]["subject_name"], "Acme Security",
        "{trail}"
    );
    assert_eq!(trail["page"]["total"], 1);

    // Every role reads the document and what it states.
    let list = get(&server, DOCUMENTS, &auditor)?;
    assert_eq!(list, json!({ "items": [read], "page": { "total": 1 } }));
    let statements = get(&server, &format!("{DOCUMENTS}/{id}/statements"), &auditor)?;
    assert_eq!(
        statements,
        json!({ "page": { "total": 1 }, "items": [{
            "vulnerability_id": LOG4J, "aliases": [], "status": "not_affected",
            "stated_status": "not_affected",
            "justification": "vulnerable_code_not_in_execute_path",
            "text": "We never call <it>.", "stated_at": TIME,
            "products": [{ "name": PACKAGE }], "product_count": 1,
            "matches": [{ "rule": "purl_with_version", "software": 1 }] }] })
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_statement_matches_the_fleet_by_exact_identifiers_only(superuser: PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "vendormatch").await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql, 3).await?;
    // Syft keeps the case of a PyPI name; a feed version is software of its own; one image is gone.
    let zope = (
        "Zope.Interface",
        "7.0",
        "python",
        Some("pkg:pypi/Zope.Interface@7.0"),
    );
    let scoped = ("@acme/ui", "1.0.0", "npm", Some("pkg:npm/%40acme/ui@1.0.0"));
    packages(&mut sql, 1, &[zope, scoped]).await?;
    query("UPDATE inventory.artifacts SET removed_at = now() WHERE digest = $1")
        .bind(digest(3))
        .execute(&mut sql)
        .await?;
    let feed = "00000000-0000-7000-8000-00000000000b";
    let ok = "kind = 'npm', status = 'ok', last_success_at = now()";
    connection(&mut sql, feed, "https://registry.npmjs.org", ok).await?;
    query(
        "INSERT INTO inventory.artifacts (id, connection_id, artifact_type, ecosystem, repository, \
         version, digest, discovered_at) VALUES ('00000000-0000-7000-8000-000000000009', $1::uuid, \
         'package', 'npm', '@acme/billing', '2.3.1', 'sha512:' || repeat('ef', 64), now())",
    )
    .bind(feed)
    .execute(&mut sql)
    .await?;
    let analyst = store.session_for("analyst").await?;

    let image = format!("pkg:oci/app-1@{}", digest(1));
    let gone = format!("pkg:oci/app-3@{}", digest(3));
    let matched = |rule: &str, software: i64| json!([{ "rule": rule, "software": software }]);
    let cases = [
        (json!([{ "@id": image }]), matched("image_digest", 1)),
        (
            json!([{ "@id": image, "subcomponents": [{ "@id": PACKAGE }] }]),
            matched("image_digest", 1),
        ),
        (
            json!([{ "@id": "https://acme.example/app", "hashes": { "sha-256": digest(2)[7..] } }]),
            matched("image_digest", 1),
        ),
        (
            json!([{ "@id": "pkg:oci/app-1?repository_url=ghcr.io/acme/app-1" }]),
            matched("purl_without_version", 1),
        ),
        (json!([{ "@id": PACKAGE }]), matched("purl_with_version", 2)),
        (
            json!([{ "@id": "pkg:maven/org.apache.logging.log4j/log4j-core" }]),
            matched("purl_without_version", 2),
        ),
        (
            json!([{ "@id": PACKAGE }, { "@id": image }]),
            json!([{ "rule": "image_digest", "software": 1 },
                { "rule": "purl_with_version", "software": 1 }]),
        ),
        (
            json!([{ "@id": "pkg:pypi/zope-interface@7.0" }]),
            matched("purl_with_version", 1),
        ),
        (
            json!([{ "@id": "pkg:npm/@acme/ui@1.0.0" }]),
            matched("purl_with_version", 1),
        ),
        (
            json!([{ "@id": "pkg:npm/%40acme/billing@2.3.1" }]),
            matched("purl_with_version", 1),
        ),
        // Not exact, or not in scope: stored, and no fleet match.
        (json!([{ "@id": gone }]), json!([])),
        (json!([{ "@id": "pkg:oci/app-1" }]), json!([])),
        (
            json!([{ "@id": "pkg:oci/app-1?repository_url=ghcr.io/acme/app-1&tag=1.0" }]),
            json!([]),
        ),
        (
            json!([{ "@id": "pkg:oci/app-1@1.0?repository_url=ghcr.io/acme/app-1" }]),
            json!([]),
        ),
        (
            json!([{ "identifiers": { "cpe23": "cpe:2.3:a:apache:log4j:2.17.0:*:*:*:*:*:*:*" } }]),
            json!([]),
        ),
        (json!([{ "@id": format!("{PACKAGE}?type=pom") }]), json!([])),
        (
            json!([{ "@id": "pkg:maven/org.apache.logging.log4j/log4j-core@2.17.1" }]),
            json!([]),
        ),
        (json!([]), json!([])),
    ];
    let statements: Vec<Value> = cases
        .iter()
        .map(|(products, _)| not_affected(products))
        .collect();
    let imported = server.imported_vex(&analyst, &document("Acme", 1, TIME, &json!(statements)))?;
    assert_eq!(imported["matched"], 10, "{imported}");
    let matches = server.matches(&auditor, &imported)?;
    assert_eq!(matches.len(), cases.len());
    for ((products, expected), found) in cases.iter().zip(&matches) {
        assert_eq!(found, expected, "{products}");
    }
    // By type: the server signs a ledger checkpoint in the background, also after the import.
    let entry = entries(&mut sql)
        .await?
        .into_iter()
        .find(|entry| entry.entry_type == "triage.vendor_vex_imported")
        .ok_or("no entry")?;
    let payload: Value = serde_json::from_str(entry.payload.as_deref().unwrap_or_default())?;
    assert_eq!(
        payload["matched"],
        json!({ "image_digest": 4, "purl_with_version": 4, "purl_without_version": 2 }),
        "each statement counts under its most specific rule"
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_stored_statement_matches_software_that_is_found_later(superuser: PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "vendorlater").await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql, 1).await?;
    let analyst = store.session_for("analyst").await?;
    let image = format!("ghcr.io/acme/app-2@{}", digest(2));
    let sent = document(
        "Acme",
        1,
        TIME,
        &json!([not_affected(&json!([{ "@id": image }]))]),
    );
    let imported = server.imported_vex(&analyst, &sent)?;
    assert_eq!(imported["matched"], 0);
    assert_eq!(server.matches(&auditor, &imported)?, [json!([])]);
    assert_eq!(server.claims(&auditor)?, []);

    let db = "v6.1.10_2026-12-06T06:20:24Z";
    found(&mut sql, db, 2).await?;
    let rule = json!([{ "rule": "image_digest", "software": 1 }]);
    assert_eq!(server.matches(&auditor, &imported)?, [rule]);
    assert_eq!(server.claims(&auditor)?.len(), 1);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn documents_and_statements_come_in_pages(superuser: PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "vendorpages").await?;
    let analyst = store.session_for("analyst").await?;
    // More statements than one insert takes, and more products than a page shows.
    let products: Vec<Value> = (0..12)
        .map(|n| json!({ "@id": format!("pkg:npm/p{n}@1") }))
        .collect();
    let mut statements = vec![not_affected(&json!(products))];
    for n in 1..1203 {
        let mut one = not_affected(&json!([{ "@id": "https://acme.example/app",
            "subcomponents": [{ "@id": format!("pkg:npm/q{n}@1") }] }]));
        one["vulnerability"] = json!({ "name": format!("ACME-{n}"), "aliases": [GHSA] });
        statements.push(one);
    }
    let large = server.imported_vex(&analyst, &document("a", 1, TIME, &json!(statements)))?;
    for vendor in ["b", "c"] {
        let one = json!([not_affected(&json!([{ "@id": PACKAGE }]))]);
        server.imported_vex(&analyst, &document(vendor, 1, TIME, &one))?;
    }
    let mut sql = store.sql().await?;
    assert_eq!(stored(&mut sql).await?, [3, 1205, 1216, 3]);

    let vendors = |list: &Value| -> Vec<Value> {
        let items = list["items"].as_array().cloned().unwrap_or_default();
        items
            .into_iter()
            .map(|item| item["vendor"].clone())
            .collect()
    };
    let first = get(&server, &format!("{DOCUMENTS}?limit=2"), &auditor)?;
    assert_eq!(vendors(&first), ["c", "b"], "the newest import first");
    assert_eq!(first["page"]["total"], 3);
    let next = first["page"]["next_cursor"].as_str().ok_or("no cursor")?;
    let path = format!("{DOCUMENTS}?limit=2&cursor={next}");
    let second = get(&server, &path, &auditor)?;
    assert_eq!(vendors(&second), ["a"]);
    assert_eq!(second["page"].get("next_cursor"), None);

    let id = large["document"]["id"].as_str().unwrap_or_default();
    let path = format!("{DOCUMENTS}/{id}/statements");
    let first = get(&server, &path, &auditor)?;
    assert_eq!(first["items"].as_array().map_or(0, Vec::len), 25);
    assert_eq!(first["page"]["total"], 1203);
    assert_eq!(first["items"][0]["product_count"], 12);
    assert_eq!(
        first["items"][0]["products"].as_array().map_or(0, Vec::len),
        10
    );
    assert_eq!(first["items"][0]["products"][9]["name"], "pkg:npm/p9@1");
    assert_eq!(first["items"][1]["aliases"], json!([GHSA]));
    assert_eq!(
        first["items"][1]["products"],
        json!([{ "name": "https://acme.example/app", "component": "pkg:npm/q1@1" }])
    );
    let next = first["page"]["next_cursor"].as_str().ok_or("no cursor")?;
    let second = get(
        &server,
        &format!("{path}?limit=100&cursor={next}"),
        &auditor,
    )?;
    assert_eq!(second["items"][0]["vulnerability_id"], "ACME-25");
    assert_eq!(second["items"][99]["vulnerability_id"], "ACME-124");

    for (path, status) in [
        (format!("{DOCUMENTS}?cursor=x"), 400),
        (format!("{DOCUMENTS}?limit=0"), 400),
        (format!("{path}?cursor=x"), 400),
        (format!("{path}?limit=101"), 400),
        (format!("{DOCUMENTS}/{A}/statements"), 404),
        (format!("{DOCUMENTS}/x/statements"), 400),
    ] {
        let response = server.with_session("GET", &path, &auditor)?;
        assert_eq!(response.status, status, "{path}: {}", response.body);
    }
    Ok(())
}

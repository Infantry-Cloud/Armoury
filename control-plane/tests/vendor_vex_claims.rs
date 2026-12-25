//! Story 5.7 (`test-db` step, served binary): the current claims of vendors about a finding, how a later
//! document changes them, and that a claim changes nothing else.

use serde_json::{Value, json};
use sqlx::{PgPool, query};

use crate::blackbox::{
    Server, TestResult,
    decisions::{LOG4J, detail, issue_id},
    evidence::{assert_one_chain, entries},
    findings::{get, served},
    posture::digest,
    vendor_vex::{DOCUMENTS, GHSA, PACKAGE, claim, document, fleet, not_affected, stored},
};

/// The answers that no claim may change; the counts, each filter, Needs attention and the software.
const ANSWERS: [&str; 6] = [
    "/api/v1/findings",
    "/api/v1/findings?needs_attention=true",
    "/api/v1/findings?status=untriaged",
    "/api/v1/findings?status=not_affected",
    "/api/v1/findings?artifact_id=00000000-0000-7000-8000-000000000001",
    "/api/v1/artifacts",
];

fn answers(server: &Server, session: &str) -> TestResult<Vec<Value>> {
    ANSWERS
        .iter()
        .map(|path| get(server, path, session))
        .collect()
}

fn image(n: u32) -> String {
    format!("pkg:oci/app-{n}@{}", digest(n))
}

#[sqlx::test(migrations = false)]
async fn a_claim_shows_with_its_source_and_changes_nothing_else(superuser: PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "claimonly").await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql, 3).await?;
    let analyst = store.session_for("analyst").await?;
    let issue = issue_id(&server, &auditor, LOG4J)?;
    let before = answers(&server, &auditor)?;
    let detail_before = detail(&server, &auditor, &issue)?;
    assert_eq!(detail_before["vendor_claims"], json!([]));

    // By the advisory's own ID (N6), for one package in one image.
    let time = "2026-11-12T09:00:00Z";
    let product = json!([{ "@id": image(1), "subcomponents": [{ "@id": PACKAGE }] }]);
    let mut said = not_affected(&product);
    said["vulnerability"] = json!({ "name": GHSA });
    said["timestamp"] = json!("2026-11-10T08:00:00Z");
    let imported = server.imported_vex(&analyst, &document("Acme", 4, time, &json!([said])))?;

    let read = detail(&server, &auditor, &issue)?;
    assert_eq!(
        read["vendor_claims"],
        json!([{ "vendor": "Acme", "status": "not_affected", "stated_status": "not_affected",
            "justification": "vulnerable_code_not_in_execute_path",
            "text": "We never call <it>.", "vulnerability_id": GHSA,
            "stated_at": "2026-11-10T08:00:00Z", "document": imported["document"],
            "rule": "image_digest", "places": 1 }])
    );
    let mut rest = read;
    rest["vendor_claims"] = json!([]);
    assert_eq!(rest, detail_before, "only the claims of the detail change");
    assert_eq!(answers(&server, &auditor)?, before);

    // Nobody decided, so there is nothing to export; after a decision, only the decision is there.
    let vex = server.with_session("GET", "/api/v1/vex", &auditor)?;
    assert_eq!(vex.status, 409, "{}", vex.body);
    server.decided(&analyst, &issue, "accepted")?;
    for format in ["openvex", "cyclonedx"] {
        let export = get(&server, &format!("/api/v1/vex?format={format}"), &auditor)?;
        let text = export.to_string();
        assert!(text.contains("accepted, as tested"), "{text}");
        assert!(!text.contains("We never call"), "{text}");
        assert!(!text.contains("Acme"), "{text}");
        let stated = &export["statements"];
        let affected = |one: &Value| one["status"] == "affected";
        assert!(stated.as_array().into_iter().flatten().all(affected));
    }
    assert_eq!(
        server.claims(&auditor)?,
        [claim("Acme", "not_affected", "image_digest", 1)],
        "a decision leaves the claim"
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn each_rule_covers_its_places_and_a_component_only_its_product(
    superuser: PgPool,
) -> TestResult {
    let (store, server, auditor) = served(&superuser, "claimrules").await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql, 3).await?;
    let analyst = store.session_for("analyst").await?;
    let time = "2026-11-12T09:00:00Z";
    let bare = "pkg:maven/org.apache.logging.log4j/log4j-core";
    let of = |products: Value| json!([not_affected(&products)]);
    for (vendor, statements) in [
        ("a", of(json!([{ "@id": PACKAGE }]))),
        ("b", of(json!([{ "@id": bare }]))),
        // One statement for each image reads as one claim about both.
        (
            "c",
            json!([
                not_affected(&json!([{ "@id": image(1) }])),
                not_affected(&json!([{ "@id": image(2) }]))
            ]),
        ),
        // The package in a product that is not in the fleet, and another package of one that is.
        (
            "d",
            of(
                json!([{ "@id": "pkg:oci/app@sha256:00", "subcomponents": [{ "@id": PACKAGE }] },
                { "@id": image(1), "subcomponents": [{ "@id": "pkg:npm/other@1" }] }]),
            ),
        ),
        ("e", of(json!([{ "@id": "pkg:npm/log4j-core@2.17.0" }]))),
    ] {
        server.imported_vex(&analyst, &document(vendor, 1, time, &statements))?;
    }
    assert_eq!(
        server.claims(&auditor)?,
        [
            claim("a", "not_affected", "purl_with_version", 3),
            claim("b", "not_affected", "purl_without_version", 3),
            claim("c", "not_affected", "image_digest", 2),
        ]
    );
    // Software that is no longer present is no place.
    query("UPDATE inventory.artifacts SET removed_at = now() WHERE digest = $1")
        .bind(digest(2))
        .execute(&mut sql)
        .await?;
    assert_eq!(
        server.claims(&auditor)?,
        [
            claim("a", "not_affected", "purl_with_version", 2),
            claim("b", "not_affected", "purl_without_version", 2),
            claim("c", "not_affected", "image_digest", 1),
        ]
    );
    Ok(())
}

/// CycloneDX: the package in the product of the document, and a statement read from Armoury's own export.
#[sqlx::test(migrations = false)]
async fn a_cyclonedx_document_gives_its_claims(superuser: PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "claimcyclonedx").await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql, 2).await?;
    let analyst = store.session_for("analyst").await?;
    let of = |n: u32| {
        json!({ "bomFormat": "CycloneDX", "specVersion": "1.5",
            "metadata": { "manufacture": { "name": format!("Vendor {n}") },
                "component": { "type": "container", "name": "app", "purl": image(n) } },
            "components": [{ "type": "library", "bom-ref": "l", "name": "log4j-core",
                "version": "2.17.0", "purl": PACKAGE }],
            "vulnerabilities": [{ "id": LOG4J, "affects": [{ "ref": "l" }],
                "analysis": { "state": "false_positive" } }] })
    };
    let imported = server.imported_vex(&analyst, &of(1))?;
    assert_eq!(imported["document"]["format"], "cyclonedx");
    assert_eq!(imported["document"]["version"], 1);
    for absent in ["document_id", "issued_at"] {
        assert_eq!(imported["document"].get(absent), None, "{absent}");
    }
    // Not in the fleet, so its package is not matched on its own.
    assert_eq!(server.imported_vex(&analyst, &of(9))?["matched"], 0);
    let read = detail(&server, &auditor, &issue_id(&server, &auditor, LOG4J)?)?;
    let [claimed] = &read["vendor_claims"]
        .as_array()
        .cloned()
        .unwrap_or_default()[..]
    else {
        return Err(format!("one claim: {read}").into());
    };
    assert_eq!(claimed["vendor"], "Vendor 1");
    assert_eq!(claimed["status"], "not_affected");
    assert_eq!(claimed["stated_status"], "false_positive");
    assert_eq!(
        (&claimed["rule"], &claimed["places"]),
        (&json!("image_digest"), &json!(1))
    );
    assert_eq!(
        claimed["stated_at"], imported["document"]["imported_at"],
        "without a time of its own, the import's"
    );

    // The serial number names the document: its next version replaces it, and the same version does not.
    let serial = |version: u32, state: &str| {
        let mut sent = of(1);
        sent["metadata"]["manufacture"]["name"] = json!("Serial");
        sent["serialNumber"] = json!("urn:uuid:3e671687-395b-41f5-a30f-a58921a69b79");
        sent["version"] = json!(version);
        sent["vulnerabilities"][0]["analysis"]["state"] = json!(state);
        // A time to come does not outlast what the vendor says later.
        sent["vulnerabilities"][0]["analysis"]["lastUpdated"] = json!("9000-01-01T00:00:00Z");
        sent
    };
    let first = server.imported_vex(&analyst, &serial(1, "not_affected"))?;
    let same = server.import_vex(&analyst, &serial(1, "exploitable"))?;
    assert_eq!(same.status, 409, "{}", same.body);
    server.imported_vex(&analyst, &serial(2, "exploitable"))?;
    let expected = claim("Serial", "affected", "image_digest", 1);
    assert!(server.claims(&auditor)?.contains(&expected));
    let list = get(&server, DOCUMENTS, &auditor)?;
    assert_eq!(list["items"][1]["id"], first["document"]["id"]);
    assert_eq!(list["items"][1]["replaced_by"], list["items"][0]["id"]);
    let read = detail(&server, &auditor, &issue_id(&server, &auditor, LOG4J)?)?;
    assert_eq!(
        read["vendor_claims"][0]["stated_at"], list["items"][0]["imported_at"],
        "a time after the import is the import's: {read}"
    );

    server.decided(
        &analyst,
        &issue_id(&server, &auditor, LOG4J)?,
        "not_affected",
    )?;
    for (format, places) in [("cyclonedx", 2), ("openvex", 2)] {
        let export = get(&server, &format!("/api/v1/vex?format={format}"), &auditor)?;
        let own = server.imported_vex(&analyst, &export)?;
        assert_eq!(own["matched"], 2, "{format}: {own}");
        let expected = claim("Armoury", "not_affected", "image_digest", places);
        assert!(server.claims(&auditor)?.contains(&expected), "{format}");
    }
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_later_document_changes_or_withdraws_a_claim_and_history_stays(
    superuser: PgPool,
) -> TestResult {
    let (store, server, auditor) = served(&superuser, "claimlater").await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql, 2).await?;
    let analyst = store.session_for("analyst").await?;
    let exact = not_affected(&json!([{ "@id": image(1) }, { "@id": image(2) }]));
    let affected = |time: &str| {
        json!({ "vulnerability": { "name": LOG4J }, "products": [{ "@id": PACKAGE }],
            "status": "affected", "action_statement": "Update.", "timestamp": time })
    };
    let other = json!({ "vulnerability": { "name": "CVE-2026-0001" }, "status": "fixed",
        "products": [{ "@id": PACKAGE }] });
    let day = |day: u32| format!("2026-11-{day:02}T00:00:00Z");

    let first = document("Acme", 1, &day(1), &json!([exact, other]));
    let one = server.imported_vex(&analyst, &first)?;
    let now = |expected: &[(String, String, String, i64)]| -> TestResult {
        assert_eq!(server.claims(&auditor)?, expected);
        Ok(())
    };
    now(&[claim("Acme", "not_affected", "image_digest", 2)])?;

    // Version 2 changes the claim; an exact earlier one does not outlive it.
    let changed = document("Acme", 2, &day(2), &json!([affected(&day(2))]));
    let two = server.imported_vex(&analyst, &changed)?;
    now(&[claim("Acme", "affected", "purl_with_version", 2)])?;

    // The same bytes, a lower version, and the same version at the same or an earlier time.
    let count = stored(&mut sql).await?;
    let objects = store.object_store.objects().len();
    for old in [
        &changed,
        &first,
        &document("Acme", 1, &day(9), &json!([exact])),
        &document("Acme", 2, &day(2), &json!([exact])),
        &document("Acme", 2, &day(1), &json!([exact])),
    ] {
        let response = server.import_vex(&analyst, old)?;
        assert_eq!(response.status, 409, "{old}: {}", response.body);
        assert_eq!(response.error()?.0, "vex_not_newer");
    }
    assert_eq!(stored(&mut sql).await?, count);
    assert_eq!(
        store.object_store.objects().len(),
        objects,
        "no object either"
    );
    now(&[claim("Acme", "affected", "purl_with_version", 2)])?;

    // The same version at a later time leaves the statement out: the claim is withdrawn.
    let withdrawn = document("Acme", 2, &day(3), &json!([other]));
    let three = server.imported_vex(&analyst, &withdrawn)?;
    now(&[])?;

    // Two vendors disagree; then another document of one vendor has a later word for one place.
    let acme = |id: &str, time: &str, statement: Value| {
        let mut sent = document("Acme", 1, time, &json!([statement]));
        sent["@id"] = json!(id);
        sent
    };
    let sent = acme("https://acme.example/b", &day(4), affected(&day(4)));
    server.imported_vex(&analyst, &sent)?;
    let beta = document("Beta", 1, &day(1), &json!([exact]));
    server.imported_vex(&analyst, &beta)?;
    now(&[
        claim("Acme", "affected", "purl_with_version", 2),
        claim("Beta", "not_affected", "image_digest", 2),
    ])?;
    let only = not_affected(&json!([{ "@id": image(1) }]));
    server.imported_vex(&analyst, &acme("https://acme.example/c", &day(5), only))?;
    now(&[
        claim("Acme", "not_affected", "image_digest", 1),
        claim("Acme", "affected", "purl_with_version", 1),
        claim("Beta", "not_affected", "image_digest", 2),
    ])?;

    // Each replaced document stays, reads as replaced, and its entry is superseded.
    let list = get(&server, DOCUMENTS, &auditor)?;
    let items = list["items"].as_array().cloned().unwrap_or_default();
    assert_eq!(items.len(), 6);
    let replaced_by = |one: &Value| {
        let id = &one["document"]["id"];
        let found = items.iter().find(|item| item["id"] == *id);
        found.map(|item| item["replaced_by"].clone())
    };
    assert_eq!(replaced_by(&one), Some(two["document"]["id"].clone()));
    assert_eq!(replaced_by(&two), Some(three["document"]["id"].clone()));
    assert_eq!(replaced_by(&three), Some(Value::Null));
    assert_eq!(server.matches(&auditor, &one)?.len(), 2, "still readable");
    let mut ledger = entries(&mut sql).await?;
    assert_one_chain(&ledger);
    ledger.retain(|entry| entry.entry_type == "triage.vendor_vex_imported");
    let supersedes: Vec<_> = ledger.iter().map(|entry| entry.supersedes).collect();
    let earlier = |at: usize| Some(ledger[at].id);
    assert_eq!(supersedes, [None, earlier(0), earlier(1), None, None, None]);
    // No status changed on the way.
    let list = get(&server, "/api/v1/findings?status=untriaged", &auditor)?;
    assert_eq!(list["page"]["total"], 1);
    Ok(())
}

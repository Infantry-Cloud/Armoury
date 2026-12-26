//! Story 5.6 (`test-db` step, served binary): the VEX export of the fleet and of one piece of software, each
//! document checked against its published schema; `src/triage/vex/tests.rs` has the mapping of each status.

use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, query};

use crate::blackbox::{
    Server, TestResult,
    decisions::{issue_id, software},
    findings::{Finding, aliased, checked, finding, get, grype_db, place, resolve, served},
    posture::{connection, digest},
};

#[path = "../src/triage/vex/schema.rs"]
mod schema;

const VEX: &str = "/api/v1/vex";
const A: &str = "00000000-0000-7000-8000-00000000000a";
const FEED: &str = "00000000-0000-7000-8000-00000000000b";
const AGAIN: &str = "00000000-0000-7000-8000-00000000000c";
const LOG4J: &str = "CVE-2021-44228";
const GHSA: &str = "GHSA-jfh8-c2jp-5v3q";
const OTHER: &str = "CVE-2021-45046";
const TWICE: &str = "CVE-2026-2222";

/// Artifacts 1 to `count`, checked, with no finding: `acme/app-<n>` in ghcr.io.
async fn fleet(sql: &mut PgConnection, count: u32) -> TestResult {
    let db = grype_db(sql).await?;
    let ok = "status = 'ok', last_success_at = now()";
    connection(sql, A, "https://ghcr.io", ok).await?;
    for n in 1..=count {
        checked(sql, &db, &[(n, A, false)]).await?;
        place(sql, n, &format!("acme/app-{n}"), &["1.0"]).await?;
    }
    Ok(())
}

fn log4j() -> Finding<'static> {
    Finding {
        name: "log4j-core",
        version: "2.17.0",
        package_type: "java-archive",
        purl: Some("pkg:maven/org.apache.logging.log4j/log4j-core@2.17.0?type=jar"),
        fix_state: "fixed",
        fix_versions: &["2.17.2"],
        ..Finding::new(LOG4J, "critical")
    }
}

/// The valid documents of both formats for the fleet, or for artifact `n`.
fn exported(server: &Server, session: &str, n: Option<u32>) -> TestResult<(Value, Value)> {
    let only = n.map_or(String::new(), |n| format!("&artifact_id={}", software(n)));
    let openvex = get(server, &format!("{VEX}?format=openvex{only}"), session)?;
    schema::openvex(&openvex)?;
    let cyclonedx = get(server, &format!("{VEX}?format=cyclonedx{only}"), session)?;
    schema::cyclonedx(&cyclonedx)?;
    Ok((openvex, cyclonedx))
}

/// Each OpenVEX statement as its vulnerability, the number of its artifact and its status notes up to the author.
fn stated(openvex: &Value) -> Vec<(String, u32, String)> {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    openvex["statements"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|statement| {
            let hash = text(&statement["products"][0]["hashes"]["sha-256"]);
            let n = (1..=9).find(|&n| digest(n) == format!("sha256:{hash}"));
            let notes = text(&statement["status_notes"]);
            let status = notes.split(',').next().unwrap_or_default();
            (
                text(&statement["vulnerability"]["name"]),
                n.unwrap_or_default(),
                status.replace("Armoury status ", ""),
            )
        })
        .collect()
}

fn is(vulnerability: &str, n: u32, status: &str) -> (String, u32, String) {
    (vulnerability.to_owned(), n, status.to_owned())
}

fn refused(server: &Server, session: &str, query: &str, expected: (u16, &str)) -> TestResult {
    let response = server.with_session("GET", &format!("{VEX}{query}"), session)?;
    assert_eq!(response.status, expected.0, "{query}: {}", response.body);
    assert_eq!(response.error()?.0, expected.1, "{query}");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn the_fleet_and_one_piece_of_software_have_a_statement_for_each_finding_and_place(
    superuser: PgPool,
) -> TestResult {
    let (store, server, auditor) = served(&superuser, "vexfleet").await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql, 3).await?;
    let analyst = store.session_for("analyst").await?;
    aliased(&mut sql, 1, &log4j(), &[GHSA]).await?;
    // Only this place has the advisory of Debian as an alias.
    aliased(&mut sql, 2, &log4j(), &["DSA-5020-1"]).await?;
    finding(&mut sql, 1, &Finding::new(OTHER, "high")).await?;
    // Not reviewed, so never stated.
    finding(&mut sql, 3, &Finding::new("CVE-2026-0001", "high")).await?;

    // Nothing is reviewed: no document in either format.
    for query in ["", "?format=openvex", "?format=cyclonedx"] {
        refused(&server, &auditor, query, (409, "no_decisions"))?;
    }

    let issue = issue_id(&server, &auditor, LOG4J)?;
    let decision = server.decide(&analyst, &issue, &json!({ "status": "fix_planned" }))?;
    assert_eq!(decision.status, 201, "{}", decision.body);
    let decision = decision.json()?["decision"].clone();
    server.decided(&analyst, &issue_id(&server, &auditor, OTHER)?, "accepted")?;

    let (openvex, cyclonedx) = exported(&server, &auditor, None)?;
    let expected = [
        is(LOG4J, 1, "fix_planned"),
        is(LOG4J, 2, "fix_planned"),
        is(OTHER, 1, "accepted"),
    ];
    assert_eq!(stated(&openvex), expected);
    let hash = digest(1).replace("sha256:", "");
    let id = decision["id"].as_str().unwrap_or_default();
    assert_eq!(
        openvex["statements"][0],
        json!({
            "vulnerability": { "name": LOG4J, "aliases": ["DSA-5020-1", GHSA] },
            "timestamp": decision["decided_at"], "status": "affected",
            "action_statement": "Update log4j-core to 2.17.2",
            "status_notes": format!("Armoury status fix_planned, decided by analyst-user (audit trail entry {id})"),
            "products": [{
                "@id": format!("pkg:oci/app-1@sha256%3A{hash}?repository_url=ghcr.io/acme/app-1"),
                "hashes": { "sha-256": hash },
                "subcomponents": [{ "@id": "pkg:maven/org.apache.logging.log4j/log4j-core@2.17.0" }],
            }],
        })
    );
    let found = cyclonedx["vulnerabilities"].as_array().map_or(0, Vec::len);
    assert_eq!(found, 3, "{cyclonedx}");
    let analysis = &cyclonedx["vulnerabilities"][0]["analysis"];
    assert_eq!(analysis["lastUpdated"], decision["decided_at"]);
    assert_eq!(analysis["response"], json!(["update"]));

    // OpenVEX is the default, and each request gives a new document.
    let default = get(&server, VEX, &auditor)?;
    assert_eq!(default["statements"], openvex["statements"]);
    assert_ne!(default["@id"], openvex["@id"]);

    // One piece of software: its statements only, with the aliases of every place.
    let (openvex, cyclonedx) = exported(&server, &auditor, Some(2))?;
    assert_eq!(stated(&openvex), [is(LOG4J, 2, "fix_planned")]);
    let aliases = &openvex["statements"][0]["vulnerability"]["aliases"];
    assert_eq!(aliases, &json!(["DSA-5020-1", GHSA]));
    assert_eq!(cyclonedx["components"][0]["bom-ref"], software(2));
    assert_eq!(cyclonedx["components"].as_array().map_or(0, Vec::len), 1);

    // Software 3 has a finding, and nobody reviewed it.
    let only = |n: u32| format!("?artifact_id={}", software(n));
    refused(&server, &auditor, &only(3), (409, "no_decisions"))?;
    refused(&server, &auditor, &only(9), (404, "not_found"))?;
    for query in ["?format=csaf", "?artifact_id=x"] {
        refused(&server, &auditor, query, (400, "invalid_request"))?;
    }

    // A resolved finding and software that is no longer present are not stated.
    resolve(&mut sql, 1, OTHER).await?;
    query("UPDATE inventory.artifacts SET removed_at = now() WHERE id = $1::uuid")
        .bind(software(2))
        .execute(&mut sql)
        .await?;
    let (openvex, _) = exported(&server, &auditor, None)?;
    assert_eq!(stated(&openvex), [is(LOG4J, 1, "fix_planned")]);
    let aliases = &openvex["statements"][0]["vulnerability"]["aliases"];
    assert_eq!(
        aliases,
        &json!([GHSA]),
        "the places in scope give the aliases"
    );
    refused(&server, &auditor, &only(2), (404, "not_found"))
}

#[sqlx::test(migrations = false)]
async fn a_statement_has_the_decision_that_applies_now_under_the_key_id_of_now(
    superuser: PgPool,
) -> TestResult {
    let (store, server, auditor) = served(&superuser, "vexnow").await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql, 1).await?;
    let analyst = store.session_for("analyst").await?;

    // All four statuses are in the file, each one time.
    let statuses = ["not_affected", "mitigated", "accepted", "fix_planned"];
    for (at, status) in statuses.into_iter().enumerate() {
        let id = format!("CVE-2026-000{at}");
        finding(&mut sql, 1, &Finding::new(&id, "high")).await?;
        server.decided(&analyst, &issue_id(&server, &auditor, &id)?, status)?;
    }
    let (openvex, cyclonedx) = exported(&server, &auditor, None)?;
    let expected: Vec<_> = (0..)
        .zip(statuses)
        .map(|(at, status)| is(&format!("CVE-2026-000{at}"), 1, status))
        .collect();
    assert_eq!(stated(&openvex), expected);
    for (at, status) in statuses.into_iter().enumerate() {
        let found = &cyclonedx["vulnerabilities"][at];
        assert_eq!(found["properties"][0]["value"], status);
        assert_eq!(found["analysis"]["detail"], format!("{status}, as tested"));
        resolve(&mut sql, 1, &format!("CVE-2026-000{at}")).await?;
    }

    // Two decisions on the advisory's own ID: the second one applies.
    finding(&mut sql, 1, &Finding::new(GHSA, "critical")).await?;
    let issue = issue_id(&server, &auditor, GHSA)?;
    server.decided(&analyst, &issue, "accepted")?;
    let second = server.decided(&analyst, &issue, "mitigated")?;
    let (openvex, _) = exported(&server, &auditor, None)?;
    assert_eq!(stated(&openvex), [is(GHSA, 1, "mitigated")]);

    // A rescan gives the finding its CVE ID; the decision stays, and its old ID is an alias.
    resolve(&mut sql, 1, GHSA).await?;
    aliased(&mut sql, 1, &Finding::new(LOG4J, "critical"), &[GHSA]).await?;
    let (openvex, cyclonedx) = exported(&server, &auditor, None)?;
    assert_eq!(stated(&openvex), [is(LOG4J, 1, "mitigated")]);
    let statement = &openvex["statements"][0];
    assert_eq!(statement["vulnerability"]["aliases"], json!([GHSA]));
    assert_eq!(statement["timestamp"], second["decided_at"]);
    let found = &cyclonedx["vulnerabilities"][0];
    assert_eq!(found["id"], LOG4J);
    assert_eq!(found["references"][0]["id"], GHSA);
    assert_eq!(found["properties"][2]["value"], second["id"]);
    Ok(())
}

/// Story 5.8: a place with its own decision states that one, also when no other place has any.
#[sqlx::test(migrations = false)]
async fn each_place_states_its_own_status(superuser: PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "vexscope").await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql, 3).await?;
    let analyst = store.session_for("analyst").await?;
    for n in 1..=3 {
        finding(&mut sql, n, &log4j()).await?;
    }
    let issue = issue_id(&server, &auditor, LOG4J)?;

    let own = server.decided_for(&analyst, &issue, 2, "not_affected")?;
    let (openvex, _) = exported(&server, &auditor, None)?;
    assert_eq!(stated(&openvex), [is(LOG4J, 2, "not_affected")]);
    let only_first = format!("?artifact_id={}", software(1));
    refused(&server, &auditor, &only_first, (409, "no_decisions"))?;

    let wide = server.decided(&analyst, &issue, "accepted")?;
    let (openvex, cyclonedx) = exported(&server, &auditor, None)?;
    let expected = [
        is(LOG4J, 1, "accepted"),
        is(LOG4J, 2, "not_affected"),
        is(LOG4J, 3, "accepted"),
    ];
    assert_eq!(stated(&openvex), expected);
    let ids: Vec<&Value> = cyclonedx["vulnerabilities"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|found| &found["properties"][2]["value"])
        .collect();
    assert_eq!(ids, [&wide["id"], &own["decision"]["id"], &wide["id"]]);
    let (openvex, _) = exported(&server, &auditor, Some(2))?;
    assert_eq!(stated(&openvex), [is(LOG4J, 2, "not_affected")]);
    Ok(())
}

/// One registry behind two connections, and a decision for one of the two copies of an image.
#[sqlx::test(migrations = false)]
async fn a_product_behind_two_connections_has_one_status(superuser: PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "vexcopies").await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql, 2).await?;
    connection(&mut sql, AGAIN, "https://ghcr.io", "status = 'ok'").await?;
    query(
        "UPDATE inventory.artifacts SET connection_id = $1::uuid, repository = 'acme/app-1', \
         digest = $2 WHERE repository = 'acme/app-2'",
    )
    .bind(AGAIN)
    .bind(digest(1))
    .execute(&mut sql)
    .await?;
    for n in 1..=2 {
        finding(&mut sql, n, &log4j()).await?;
    }
    let analyst = store.session_for("analyst").await?;
    let issue = issue_id(&server, &auditor, LOG4J)?;

    server.decided_for(&analyst, &issue, 2, "not_affected")?;
    server.decided(&analyst, &issue, "accepted")?;
    let (openvex, cyclonedx) = exported(&server, &auditor, None)?;
    assert_eq!(stated(&openvex), [is(LOG4J, 1, "not_affected")]);
    let copies = cyclonedx["vulnerabilities"].as_array().map(Vec::len);
    assert_eq!(copies, Some(2));
    // The file of one copy has the decision of that copy.
    let (openvex, _) = exported(&server, &auditor, Some(1))?;
    assert_eq!(stated(&openvex), [is(LOG4J, 1, "accepted")]);
    // Of two own decisions that both keep the match, the latest: first copy 1, then copy 2.
    for (n, status) in [(1, "mitigated"), (2, "fix_planned"), (1, "accepted")] {
        server.decided_for(&analyst, &issue, n, status)?;
        let (openvex, _) = exported(&server, &auditor, None)?;
        assert_eq!(stated(&openvex), [is(LOG4J, 1, status)]);
    }
    Ok(())
}

/// Two feeds with one name and version: equal contents share the purl, others have their digest in the ID.
#[sqlx::test(migrations = false)]
async fn a_feed_version_is_not_mistaken_for_one_that_nobody_reviewed(
    superuser: PgPool,
) -> TestResult {
    let (store, server, auditor) = served(&superuser, "vexfeeds").await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql, 2).await?;
    let ok = "status = 'ok'";
    connection(&mut sql, FEED, "https://pypi.org", ok).await?;
    connection(&mut sql, AGAIN, "https://pypi.acme.example", ok).await?;
    for (n, feed, name) in [(1, FEED, "Acme_Lib"), (2, AGAIN, "acme-lib")] {
        query(
            "UPDATE inventory.artifacts SET connection_id = $1::uuid, artifact_type = 'package', \
             ecosystem = 'pypi', repository = $2, version = '1.0', tags = '{}' WHERE id = $3::uuid",
        )
        .bind(feed)
        .bind(name)
        .bind(software(n))
        .execute(&mut sql)
        .await?;
        finding(&mut sql, n, &log4j()).await?;
    }
    let analyst = store.session_for("analyst").await?;
    let issue = issue_id(&server, &auditor, LOG4J)?;
    server.decided_for(&analyst, &issue, 1, "not_affected")?;

    let id = |only| -> TestResult<Value> {
        let (openvex, _) = exported(&server, &auditor, only)?;
        assert_eq!(stated(&openvex), [is(LOG4J, 1, "not_affected")]);
        Ok(openvex["statements"][0]["products"][0]["@id"].clone())
    };
    let own = format!("pkg:pypi/acme-lib@1.0?checksum={}", digest(1));
    assert_eq!(id(None)?, own);
    assert_eq!(id(Some(1))?, own);
    query("UPDATE inventory.artifacts SET digest = $1")
        .bind(digest(1))
        .execute(&mut sql)
        .await?;
    assert_eq!(id(None)?, "pkg:pypi/acme-lib@1.0");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn odd_packages_and_feed_versions_give_valid_documents(superuser: PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "vexodd").await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql, 2).await?;
    let analyst = store.session_for("analyst").await?;

    // Two copies of one package in one place, by their qualifiers and by their purl.
    let copies = [
        Some("pkg:deb/debian/lib@1%3A2.0%2Bdeb1?arch=amd64"),
        Some("pkg:deb/debian/lib@1%3A2.0%2Bdeb1?arch=arm64"),
        Some("pkg:deb/ubuntu/lib@1%3A2.0%2Bdeb1"),
        None,
    ];
    for purl in copies {
        let copy = Finding {
            version: "1:2.0+deb1",
            package_type: "deb",
            purl,
            ..Finding::new(LOG4J, "critical")
        };
        finding(&mut sql, 1, &copy).await?;
    }
    server.decided(&analyst, &issue_id(&server, &auditor, LOG4J)?, "accepted")?;
    let (openvex, cyclonedx) = exported(&server, &auditor, None)?;
    assert_eq!(stated(&openvex), [is(LOG4J, 1, "accepted")]);
    let mut parts: Vec<&str> = openvex["statements"][0]["products"][0]["subcomponents"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|part| part["@id"].as_str())
        .collect();
    parts.sort_unstable();
    assert_eq!(
        parts,
        [
            "pkg:deb/debian/lib@1%3A2.0%2Bdeb1",
            "pkg:deb/ubuntu/lib@1%3A2.0%2Bdeb1",
            "pkg:generic/lib@1%3A2.0%2Bdeb1",
        ]
    );
    let affects = &cyclonedx["vulnerabilities"][0]["affects"];
    assert_eq!(affects.as_array().map_or(0, Vec::len), 3, "{affects}");

    // Two versions of one package in one place: each has its own decision. Without the state `fixed`,
    // the versions of a merged match are no fix; with it, the copies give theirs together.
    let versions = [("1.0.0", "not-fixed", "9.9.9"), ("2.0.0", "fixed", "2.0.1")];
    for (version, fix_state, fixed_in) in versions {
        let found = Finding {
            name: "twice",
            version,
            fix_state,
            fix_versions: &[fixed_in],
            ..Finding::new(TWICE, "high")
        };
        finding(&mut sql, 1, &found).await?;
    }
    let other_copy = Finding {
        name: "twice",
        version: "2.0.0",
        purl: Some("pkg:generic/twice@2.0.0"),
        fix_state: "fixed",
        fix_versions: &["2.0.1", "2.1.0"],
        ..Finding::new(TWICE, "high")
    };
    finding(&mut sql, 1, &other_copy).await?;
    let list = get(&server, "/api/v1/findings?limit=100", &auditor)?;
    let mut decided = 0;
    for item in list["items"].as_array().into_iter().flatten() {
        if item["vulnerability_id"] == TWICE {
            let id = item["id"].as_str().unwrap_or_default();
            let body = json!({ "status": "fix_planned" });
            assert_eq!(server.decide(&analyst, id, &body)?.status, 201);
            decided += 1;
        }
    }
    assert_eq!(decided, 2, "{list}");
    let (openvex, cyclonedx) = exported(&server, &auditor, Some(1))?;
    let said: Vec<&Value> = openvex["statements"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|statement| statement["vulnerability"]["name"] == TWICE)
        .map(|statement| &statement["action_statement"])
        .collect();
    let words = [
        "A fix is planned. No fixed version of twice is known yet.",
        "Update twice to 2.0.1 or 2.1.0",
    ];
    assert_eq!(said, words);
    let responses: Vec<&Value> = cyclonedx["vulnerabilities"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|found| found["id"] == TWICE)
        .map(|found| &found["analysis"]["response"])
        .collect();
    assert_eq!(responses, [&Value::Null, &json!(["update"])]);

    // Artifact 2 as an npm version: its purl, and its SHA-512 under that name.
    let ok = "kind = 'npm', status = 'ok', last_success_at = now()";
    connection(&mut sql, FEED, "https://registry.npmjs.org", ok).await?;
    let hash = "ef".repeat(64);
    query(
        "UPDATE inventory.artifacts SET connection_id = $2::uuid, artifact_type = 'package', \
         ecosystem = 'npm', repository = '@acme/billing', version = '2.3.1', tags = '{}', \
         digest = 'sha512:' || $3 WHERE id = $1::uuid",
    )
    .bind(software(2))
    .bind(FEED)
    .bind(&hash)
    .execute(&mut sql)
    .await?;
    finding(&mut sql, 2, &Finding::new(OTHER, "high")).await?;
    server.decided(
        &analyst,
        &issue_id(&server, &auditor, OTHER)?,
        "not_affected",
    )?;
    let (openvex, cyclonedx) = exported(&server, &auditor, Some(2))?;
    let product = &openvex["statements"][0]["products"][0];
    assert_eq!(product["@id"], "pkg:npm/%40acme/billing@2.3.1");
    assert_eq!(product["hashes"], json!({ "sha-512": hash }));
    let component = &cyclonedx["components"][0];
    assert_eq!(component["name"], "@acme/billing");
    assert_eq!(component["version"], "2.3.1");
    assert_eq!(
        component["hashes"],
        json!([{ "alg": "SHA-512", "content": hash }])
    );
    Ok(())
}

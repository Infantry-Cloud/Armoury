//! Story 5.7 helpers: a fleet with one finding in three images, a vendor's OpenVEX document, its import, and
//! the claims and matches that the API gives.

use serde_json::{Value, json};
use sqlx::{PgConnection, query_scalar};

use super::{
    Response, Server, TestResult,
    decisions::{LOG4J, detail, issue_id},
    findings::{Finding, aliased, checked, get, grype_db, place},
    posture::connection,
    software::packages,
};

pub const DOCUMENTS: &str = "/api/v1/vex-documents";
pub const A: &str = "00000000-0000-7000-8000-00000000000a";
pub const GHSA: &str = "GHSA-jfh8-c2jp-5v3q";
/// The finding's package as a vendor names it.
pub const PACKAGE: &str = "pkg:maven/org.apache.logging.log4j/log4j-core@2.17.0";
/// The same package as Syft writes it.
const SYFT: &str = "pkg:maven/org.apache.logging.log4j/log4j-core@2.17.0?type=jar";

/// Software 1 to `count` (`acme/app-<n>` in ghcr.io), each with log4j-core 2.17.0 and its finding.
pub async fn fleet(sql: &mut PgConnection, count: u32) -> TestResult {
    let db = grype_db(sql).await?;
    let ok = "status = 'ok', last_success_at = now()";
    connection(sql, A, "https://ghcr.io", ok).await?;
    for n in 1..=count {
        found(sql, &db, n).await?;
    }
    Ok(())
}

/// Software `n` of `fleet`.
pub async fn found(sql: &mut PgConnection, db: &str, n: u32) -> TestResult {
    checked(sql, db, &[(n, A, false)]).await?;
    place(sql, n, &format!("acme/app-{n}"), &["1.0"]).await?;
    let package = ("log4j-core", "2.17.0", "java-archive", Some(SYFT));
    packages(sql, n, &[package]).await?;
    let log4j = Finding {
        name: "log4j-core",
        version: "2.17.0",
        package_type: "java-archive",
        purl: Some(SYFT),
        ..Finding::new(LOG4J, "critical")
    };
    aliased(sql, n, &log4j, &[GHSA]).await
}

/// Version `version` of an OpenVEX document of `vendor`, with its own ID and time.
pub fn document(vendor: &str, version: u32, time: &str, statements: &Value) -> Value {
    json!({
        "@context": "https://openvex.dev/ns/v0.2.0", "@id": format!("https://vex.example/{vendor}"),
        "author": vendor, "timestamp": time, "version": version, "statements": statements,
    })
}

/// A `not_affected` statement about log4j-core's CVE in `products`.
pub fn not_affected(products: &Value) -> Value {
    json!({ "vulnerability": { "name": LOG4J }, "products": products, "status": "not_affected",
        "justification": "vulnerable_code_not_in_execute_path",
        "impact_statement": "We never call <it>." })
}

/// The number of documents, statements and products stored, and of their ledger entries.
pub async fn stored(sql: &mut PgConnection) -> sqlx::Result<Vec<i64>> {
    query_scalar(
        "SELECT count(*) FROM triage.vex_documents \
         UNION ALL SELECT count(*) FROM triage.vex_statements \
         UNION ALL SELECT count(*) FROM triage.vex_products \
         UNION ALL SELECT count(*) FROM evidence.ledger \
         WHERE entry_type = 'triage.vendor_vex_imported'",
    )
    .fetch_all(sql)
    .await
}

impl Server {
    pub fn import_vex(&self, session: &str, document: &Value) -> TestResult<Response> {
        self.json_call(session, "POST", DOCUMENTS, document)
    }

    /// Imports `document` and gives the answer.
    pub fn imported_vex(&self, session: &str, document: &Value) -> TestResult<Value> {
        let response = self.import_vex(session, document)?;
        assert_eq!(response.status, 201, "{document}: {}", response.body);
        response.json()
    }

    /// The claims about the finding, each as its vendor, status, rule and number of places.
    pub fn claims(&self, session: &str) -> TestResult<Vec<(String, String, String, i64)>> {
        let read = detail(self, session, &issue_id(self, session, LOG4J)?)?;
        let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
        let claims = read["vendor_claims"].as_array().ok_or("no vendor_claims")?;
        Ok(claims
            .iter()
            .map(|claim| {
                let places = claim["places"].as_i64().unwrap_or_default();
                let [vendor, status, rule] = ["vendor", "status", "rule"].map(|key| &claim[key]);
                (text(vendor), text(status), text(rule), places)
            })
            .collect())
    }

    /// The matches of each statement of the document that `imported` stored.
    pub fn matches(&self, session: &str, imported: &Value) -> TestResult<Vec<Value>> {
        let id = imported["document"]["id"].as_str().unwrap_or_default();
        let path = format!("{DOCUMENTS}/{id}/statements?limit=100");
        let list = get(self, &path, session)?;
        let items = list["items"].as_array().cloned().unwrap_or_default();
        Ok(items
            .into_iter()
            .map(|item| item["matches"].clone())
            .collect())
    }
}

/// A claim as `Server::claims` gives it.
pub fn claim(vendor: &str, status: &str, rule: &str, places: i64) -> (String, String, String, i64) {
    (
        vendor.to_owned(),
        status.to_owned(),
        rule.to_owned(),
        places,
    )
}

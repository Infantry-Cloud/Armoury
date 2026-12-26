//! Copies of one product: one registry behind two connections, and feed versions with one purl.

use armoury_httpapi::models::{DecisionScope, DecisionStatus};
use serde_json::json;
use uuid::Uuid;

use super::{DECISION, LOG4J, REASON, documents, feed, package, statement};
use crate::triage::vex::{Statement, product::Software};

/// One registry behind two connections: two artifacts with one purl, and one decision.
#[test]
fn software_behind_two_connections_is_one_openvex_statement() {
    let first = statement(DecisionStatus::Accepted, Some(REASON), &[]);
    let mut again = first.clone();
    again.software.id = Uuid::from_u128(2);
    let mut elsewhere = first.clone();
    elsewhere.software.id = Uuid::from_u128(3);
    elsewhere.software.purl = "pkg:oci/other@sha256%3A00".to_owned();
    let (openvex, cyclonedx) = documents(&[first, elsewhere, again]);
    assert_eq!(openvex["statements"].as_array().unwrap().len(), 2);
    assert_eq!(cyclonedx["vulnerabilities"].as_array().unwrap().len(), 3);
}

/// Story 5.8: one of the two copies has its own decision, which is the status of the product.
#[test]
fn one_product_has_one_status_when_its_copies_differ() {
    let decided = |scope, status, n: u128, seq| {
        let mut statement = statement(status, Some(REASON), &[]);
        statement.software.id = Uuid::from_u128(n);
        statement.decision.scope = scope;
        statement.decision_seq = seq;
        statement
    };
    let wide = |seq| decided(DecisionScope::AllPlaces, DecisionStatus::Accepted, 1, seq);
    let own = |n, status, seq| decided(DecisionScope::Artifact, status, n, seq);
    let status = |copies: &[Statement]| {
        let (openvex, cyclonedx) = documents(copies);
        assert_eq!(openvex["statements"].as_array().unwrap().len(), 1);
        let copies = cyclonedx["vulnerabilities"].as_array().unwrap().len();
        assert_eq!(copies, 2, "a component for each copy");
        openvex["statements"][0]["status"].clone()
    };

    // The own decision goes first, in both orders of the ledger and of the list.
    for (first, second) in [(1, 2), (2, 1)] {
        let copies = [wide(first), own(2, DecisionStatus::NotAffected, second)];
        assert_eq!(status(&copies), "not_affected");
        let [wide, own] = copies;
        assert_eq!(status(&[own, wide]), "not_affected");
    }
    // Of two own decisions, the one that keeps the match in a scanner, also when it is the older one.
    let not_affected = own(1, DecisionStatus::NotAffected, 2);
    let mitigated = own(2, DecisionStatus::Mitigated, 1);
    assert_eq!(
        status(&[not_affected.clone(), mitigated.clone()]),
        "affected"
    );
    assert_eq!(status(&[mitigated, not_affected]), "affected");
}

/// The decision that the product does not have stays in the notes, and each purl of the copies stays.
#[test]
fn a_product_names_the_decision_and_the_packages_of_each_copy() {
    let first = statement(DecisionStatus::Accepted, Some(REASON), &[]);
    let mut own = statement(DecisionStatus::NotAffected, Some(REASON), &[]);
    own.software.id = Uuid::from_u128(2);
    own.decision.scope = DecisionScope::Artifact;
    own.decision.id = Uuid::from_u128(0xd2);
    own.packages = vec![package("log4j-core", "2.17.0", None)];
    let (openvex, _) = documents(&[first, own]);
    let stated = &openvex["statements"][0];
    assert_eq!(
        stated["status_notes"],
        format!(
            "Armoury status not_affected, decided by priya (audit trail entry {}); another copy: \
             Armoury status accepted, decided by priya (audit trail entry {DECISION})",
            Uuid::from_u128(0xd2)
        )
    );
    assert_eq!(
        stated["products"][0]["subcomponents"],
        json!([{ "@id": LOG4J }, { "@id": "pkg:generic/log4j-core@2.17.0" }])
    );
}

/// Two packages of one product keep a statement each.
#[test]
fn two_packages_of_one_product_keep_their_own_statement() {
    let first = statement(DecisionStatus::Accepted, Some(REASON), &[]);
    let mut second = statement(DecisionStatus::NotAffected, Some(REASON), &[]);
    second.packages = vec![package("log4j-api", "2.17.0", None)];
    let (openvex, _) = documents(&[first, second]);
    assert_eq!(openvex["statements"][0]["status"], "affected");
    assert_eq!(openvex["statements"][1]["status"], "not_affected");
}

/// A feed's purl does not name the feed, so a version that shares it has its digest in the ID.
#[test]
fn a_feed_version_that_shares_its_purl_has_its_digest_in_the_id() {
    let id = |shared, digest: &str| {
        let mut statement = statement(DecisionStatus::NotAffected, Some(REASON), &[]);
        statement.software =
            Software::try_from(feed("npm", "lib", "1.0.0", digest.to_owned())).unwrap();
        statement.purl_shared = shared;
        let (openvex, _) = documents(&[statement]);
        openvex["statements"][0]["products"][0]["@id"].clone()
    };
    for digest in [
        format!("sha256:{}", "aa".repeat(32)),
        format!("sha1:{}", "bb".repeat(20)),
        format!("sha512:{}", "cc".repeat(64)),
    ] {
        assert_eq!(
            id(true, &digest),
            format!("pkg:npm/lib@1.0.0?checksum={digest}")
        );
        assert_eq!(id(false, &digest), "pkg:npm/lib@1.0.0");
    }
}

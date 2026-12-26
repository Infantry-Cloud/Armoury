//! The decisions as an OpenVEX 0.2.0 document.

use std::{borrow::Cow, collections::HashMap};

use armoury_httpapi::models::{DecisionScope, DecisionStatus, TriageDecision};
use serde::Serialize;

use super::{
    AUTHOR, Issued, Statement, VERSION,
    product::{Algorithm, Software},
};

#[derive(Serialize)]
pub struct Document<'a> {
    #[serde(rename = "@context")]
    context: &'static str,
    #[serde(rename = "@id")]
    id: String,
    author: &'static str,
    timestamp: String,
    version: u32,
    tooling: String,
    statements: Vec<Entry<'a>>,
}

#[derive(Serialize)]
struct Entry<'a> {
    vulnerability: Vulnerability<'a>,
    timestamp: String,
    products: [Product<'a>; 1],
    #[serde(flatten)]
    answer: Answer,
    status_notes: String,
}

#[derive(Serialize)]
struct Vulnerability<'a> {
    name: &'a str,
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    aliases: &'a [String],
}

#[derive(Serialize)]
struct Product<'a> {
    #[serde(rename = "@id")]
    id: Cow<'a, str>,
    hashes: Hashes<'a>,
    subcomponents: Vec<Subcomponent>,
}

/// The hash under the name of its algorithm.
#[derive(Serialize)]
enum Hashes<'a> {
    #[serde(rename = "sha1")]
    Sha1(&'a str),
    #[serde(rename = "sha-256")]
    Sha256(&'a str),
    #[serde(rename = "sha-512")]
    Sha512(&'a str),
}

#[derive(Serialize)]
struct Subcomponent {
    #[serde(rename = "@id")]
    id: String,
}

/// The status with the text that it needs.
#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum Answer {
    NotAffected { impact_statement: String },
    Affected { action_statement: String },
}

pub fn document(statements: &[Statement], issued: Issued) -> Document<'_> {
    let entries = one_for_each_product(statements)
        .into_iter()
        .map(entry)
        .collect();
    Document {
        context: "https://openvex.dev/ns/v0.2.0",
        id: format!("urn:uuid:{}", issued.id),
        author: AUTHOR,
        timestamp: issued.at.to_string(),
        version: 1,
        tooling: format!("{AUTHOR} {VERSION}"),
        statements: entries,
    }
}

/// One finding in one product: one registry behind two connections gives two copies of a product.
struct Stated<'a> {
    /// The copy whose decision the product has.
    applies: &'a Statement,
    copies: Vec<&'a Statement>,
}

fn one_for_each_product(statements: &[Statement]) -> Vec<Stated<'_>> {
    let mut stated: Vec<Stated> = Vec::new();
    let mut places = HashMap::new();
    for statement in statements {
        let software = &statement.software;
        let package = statement
            .packages
            .first()
            .map(|package| (&package.package_type, &package.name, &package.version));
        let product = (&software.purl, software.algorithm, &software.hash);
        let place = *places
            .entry((&statement.vulnerability_id, product, package))
            .or_insert(stated.len());
        if let Some(product) = stated.get_mut(place) {
            product.copies.push(statement);
            if precedence(statement) > precedence(product.applies) {
                product.applies = statement;
            }
        } else {
            stated.push(Stated {
                applies: statement,
                copies: vec![statement],
            });
        }
    }
    stated
}

/// Its own decision goes before the All places one. Of two own ones, a scanner must not hide the match
/// when one says that it affects us; else the latest applies.
fn precedence(statement: &Statement) -> (bool, bool, i64) {
    let decision = &statement.decision;
    let own = decision.scope == DecisionScope::Artifact;
    let affected = decision.status != DecisionStatus::NotAffected;
    (own, affected, statement.decision_seq)
}

fn entry(stated: Stated<'_>) -> Entry<'_> {
    let statement = stated.applies;
    Entry {
        vulnerability: Vulnerability {
            name: &statement.vulnerability_id,
            aliases: &statement.aliases,
        },
        timestamp: statement.decision.decided_at.to_string(),
        products: [product(&stated)],
        answer: answer(statement),
        status_notes: notes(&stated),
    }
}

/// The locked status and who decided; then the decision of each other copy, so that none is lost.
fn notes(stated: &Stated) -> String {
    let words = |decision: &TriageDecision| {
        format!(
            "Armoury status {}, decided by {} (audit trail entry {})",
            decision.status, decision.author, decision.id
        )
    };
    let mut told = vec![stated.applies.decision.id];
    let mut notes = words(&stated.applies.decision);
    for copy in &stated.copies {
        if !told.contains(&copy.decision.id) {
            told.push(copy.decision.id);
            notes.push_str("; another copy: ");
            notes.push_str(&words(&copy.decision));
        }
    }
    notes
}

fn product<'a>(stated: &Stated<'a>) -> Product<'a> {
    let statement = stated.applies;
    let mut ids: Vec<String> = Vec::new();
    for package in stated.copies.iter().flat_map(|copy| &copy.packages) {
        let id = package.identifier();
        // Each subcomponent must differ, and a generic purl can equal a real one.
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    let software = &statement.software;
    let id = if statement.purl_shared {
        Cow::Owned(software.purl_with_checksum())
    } else {
        Cow::Borrowed(software.purl.as_str())
    };
    Product {
        id,
        hashes: hashes(software),
        subcomponents: ids.into_iter().map(|id| Subcomponent { id }).collect(),
    }
}

fn hashes(software: &Software) -> Hashes<'_> {
    match software.algorithm {
        Algorithm::Sha1 => Hashes::Sha1(&software.hash),
        Algorithm::Sha256 => Hashes::Sha256(&software.hash),
        Algorithm::Sha512 => Hashes::Sha512(&software.hash),
    }
}

/// NOTE: only `not_affected` hides a scanner's match, so a mitigated finding stays `affected`.
fn answer(statement: &Statement) -> Answer {
    let reason = statement.reason();
    match statement.decision.status {
        DecisionStatus::NotAffected => Answer::NotAffected {
            impact_statement: reason,
        },
        DecisionStatus::Mitigated | DecisionStatus::FixPlanned => Answer::Affected {
            action_statement: reason,
        },
        DecisionStatus::Accepted => Answer::Affected {
            action_statement: format!(
                "The risk is accepted and no fix is planned. Reason: {reason}"
            ),
        },
    }
}

//! The decisions as an OpenVEX 0.2.0 document.

use std::collections::HashSet;

use armoury_httpapi::models::DecisionStatus;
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

#[derive(Clone, PartialEq, Eq, Hash, Serialize)]
struct Entry<'a> {
    vulnerability: Vulnerability<'a>,
    timestamp: String,
    products: [Product<'a>; 1],
    #[serde(flatten)]
    answer: Answer,
    status_notes: String,
}

#[derive(Clone, PartialEq, Eq, Hash, Serialize)]
struct Vulnerability<'a> {
    name: &'a str,
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    aliases: &'a [String],
}

#[derive(Clone, PartialEq, Eq, Hash, Serialize)]
struct Product<'a> {
    #[serde(rename = "@id")]
    id: &'a str,
    hashes: Hashes<'a>,
    subcomponents: Vec<Subcomponent>,
}

/// The hash under the name of its algorithm.
#[derive(Clone, PartialEq, Eq, Hash, Serialize)]
enum Hashes<'a> {
    #[serde(rename = "sha1")]
    Sha1(&'a str),
    #[serde(rename = "sha-256")]
    Sha256(&'a str),
    #[serde(rename = "sha-512")]
    Sha512(&'a str),
}

#[derive(Clone, PartialEq, Eq, Hash, Serialize)]
struct Subcomponent {
    #[serde(rename = "@id")]
    id: String,
}

/// The status with the text that it needs.
#[derive(Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum Answer {
    NotAffected { impact_statement: String },
    Affected { action_statement: String },
}

pub fn document(statements: &[Statement], issued: Issued) -> Document<'_> {
    // One registry behind two connections gives one product, and the schema refuses equal statements.
    let mut seen = HashSet::new();
    let entries = statements
        .iter()
        .map(entry)
        .filter(|entry| seen.insert(entry.clone()))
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

fn entry(statement: &Statement) -> Entry<'_> {
    let decision = &statement.decision;
    Entry {
        vulnerability: Vulnerability {
            name: &statement.vulnerability_id,
            aliases: &statement.aliases,
        },
        timestamp: decision.decided_at.to_string(),
        products: [product(statement)],
        answer: answer(statement),
        status_notes: format!(
            "Armoury status {}, decided by {} (audit trail entry {})",
            decision.status, decision.author, decision.id
        ),
    }
}

fn product(statement: &Statement) -> Product<'_> {
    let mut ids: Vec<String> = Vec::new();
    for package in &statement.packages {
        let id = package.identifier();
        // Each subcomponent must differ, and a generic purl can equal a real one.
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    Product {
        id: &statement.software.purl,
        hashes: hashes(&statement.software),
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

//! The decisions as a CycloneDX 1.6 document: the software and its packages as components, and one
//! vulnerability with its analysis for each statement.

use std::collections::BTreeMap;

use armoury_httpapi::models::DecisionStatus;
use serde::Serialize;
use uuid::Uuid;

use super::{
    AUTHOR, Issued, Statement, VERSION,
    product::{Algorithm, Package, Software},
};
use crate::inventory::encoded_path;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Document<'a> {
    bom_format: &'static str,
    spec_version: &'static str,
    serial_number: String,
    version: u32,
    metadata: Metadata,
    components: Vec<Product<'a>>,
    vulnerabilities: Vec<Vulnerability<'a>>,
}

#[derive(Serialize)]
struct Metadata {
    timestamp: String,
    tools: Tools,
    authors: [Author; 1],
}

#[derive(Serialize)]
struct Tools {
    components: [Tool; 1],
}

#[derive(Serialize)]
struct Tool {
    #[serde(rename = "type")]
    kind: &'static str,
    name: &'static str,
    version: &'static str,
}

#[derive(Serialize)]
struct Author {
    name: &'static str,
}

/// A piece of software with its reviewed packages.
#[derive(Serialize)]
struct Product<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    #[serde(rename = "bom-ref")]
    reference: Uuid,
    name: &'a str,
    version: &'a str,
    purl: &'a str,
    hashes: [Hash<'a>; 1],
    components: Vec<Part<'a>>,
}

#[derive(Serialize)]
struct Hash<'a> {
    alg: &'static str,
    content: &'a str,
}

/// A package in a piece of software.
#[derive(Serialize)]
struct Part<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    #[serde(rename = "bom-ref")]
    reference: String,
    name: &'a str,
    #[serde(skip_serializing_if = "str::is_empty")]
    version: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    purl: Option<&'a str>,
}

#[derive(Serialize)]
struct Vulnerability<'a> {
    #[serde(flatten)]
    id: Named<'a>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    references: Vec<Named<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    recommendation: Option<String>,
    analysis: Analysis,
    affects: Vec<Affected>,
    properties: [Property; 3],
}

/// An ID with where it comes from.
#[derive(Serialize)]
struct Named<'a> {
    id: &'a str,
    source: Source<'a>,
}

#[derive(Serialize)]
struct Source<'a> {
    name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    url: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Analysis {
    state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    response: Option<[&'static str; 1]>,
    detail: String,
    last_updated: String,
}

#[derive(Serialize)]
struct Affected {
    #[serde(rename = "ref")]
    reference: String,
}

#[derive(Serialize)]
struct Property {
    name: &'static str,
    value: String,
}

pub fn document(statements: &[Statement], issued: Issued) -> Document<'_> {
    Document {
        bom_format: "CycloneDX",
        spec_version: "1.6",
        serial_number: format!("urn:uuid:{}", issued.id),
        version: 1,
        metadata: Metadata {
            timestamp: issued.at.to_string(),
            tools: Tools {
                components: [Tool {
                    kind: "application",
                    name: AUTHOR,
                    version: VERSION,
                }],
            },
            authors: [Author { name: AUTHOR }],
        },
        components: products(statements),
        vulnerabilities: statements.iter().map(vulnerability).collect(),
    }
}

/// Each piece of software one time, with each of its reviewed packages one time.
fn products(statements: &[Statement]) -> Vec<Product<'_>> {
    let mut found: BTreeMap<Uuid, (&Software, BTreeMap<String, &Package>)> = BTreeMap::new();
    for Statement {
        software, packages, ..
    } in statements
    {
        let (_, parts) = found
            .entry(software.id)
            .or_insert_with(|| (software, BTreeMap::new()));
        for package in packages {
            parts.entry(reference(software, package)).or_insert(package);
        }
    }
    found
        .into_values()
        .map(|(software, parts)| product(software, parts))
        .collect()
}

fn product<'a>(software: &'a Software, parts: BTreeMap<String, &'a Package>) -> Product<'a> {
    Product {
        kind: match software.artifact_type.as_str() {
            "image" => "container",
            "package" => "library",
            _ => "application",
        },
        reference: software.id,
        name: &software.name,
        version: &software.version,
        purl: &software.purl,
        hashes: [Hash {
            alg: match software.algorithm {
                Algorithm::Sha1 => "SHA-1",
                Algorithm::Sha256 => "SHA-256",
                Algorithm::Sha512 => "SHA-512",
            },
            content: &software.hash,
        }],
        components: parts
            .into_iter()
            .map(|(reference, package)| Part {
                kind: "library",
                reference,
                name: &package.name,
                version: &package.version,
                purl: package.purl.as_deref(),
            })
            .collect(),
    }
}

/// The `bom-ref` of a package: its purl in its software. Without a purl, its type tells it from
/// another package with this name and version.
fn reference(software: &Software, package: &Package) -> String {
    let id = software.id;
    match &package.purl {
        Some(purl) => format!("{id}/{purl}"),
        None => format!(
            "{id}/{}:{}@{}",
            package.package_type, package.name, package.version
        ),
    }
}

fn vulnerability(statement: &Statement) -> Vulnerability<'_> {
    let decision = &statement.decision;
    let fix_planned = decision.status == DecisionStatus::FixPlanned;
    let (state, response) = match decision.status {
        DecisionStatus::NotAffected => ("not_affected", None),
        DecisionStatus::Mitigated => ("exploitable", Some(["workaround_available"])),
        DecisionStatus::Accepted => ("exploitable", Some(["will_not_fix"])),
        DecisionStatus::FixPlanned if statement.fixed_in.is_empty() => ("exploitable", None),
        DecisionStatus::FixPlanned => ("exploitable", Some(["update"])),
    };
    let property = |name, value| Property { name, value };
    Vulnerability {
        id: named(&statement.vulnerability_id),
        references: statement.aliases.iter().map(|alias| named(alias)).collect(),
        recommendation: fix_planned.then(|| statement.planned_fix()),
        analysis: Analysis {
            state,
            response,
            detail: statement.reason(),
            last_updated: decision.decided_at.to_string(),
        },
        affects: statement
            .packages
            .iter()
            .map(|package| Affected {
                reference: reference(&statement.software, package),
            })
            .collect(),
        properties: [
            property("armoury:triage_status", decision.status.to_string()),
            property("armoury:decided_by", decision.author.clone()),
            property("armoury:decision_id", decision.id.to_string()),
        ],
    }
}

/// `id` with its prefix as the source: Armoury names no publisher that it does not know.
fn named(id: &str) -> Named<'_> {
    let name = id.split('-').next().unwrap_or(id);
    let url = match name {
        "CVE" => Some("https://www.cve.org/CVERecord?id="),
        "GHSA" => Some("https://github.com/advisories/"),
        _ => None,
    }
    .map(|address| format!("{address}{}", encoded_path(id)));
    Named {
        id,
        source: Source { name, url },
    }
}

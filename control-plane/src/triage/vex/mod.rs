//! The VEX export (FR15): the decisions that apply now as OpenVEX or CycloneDX, one statement for each
//! reviewed finding in each piece of software (OpenVEX: in each product). The mapping is architecture.md "VEX export".

mod api;
mod cyclonedx;
mod openvex;
pub(super) mod product;
#[cfg(test)]
pub(super) mod schema;
mod store;
#[cfg(test)]
mod tests;

use armoury_httpapi::models::{TriageDecision, VexFormat};
use jiff::Timestamp;
use serde::Serialize;
use serde_json::Value;
use uuid::Uuid;

use super::{Error, Triage};
use product::{Package, Software};

/// The author of a document; each statement names the person who decided.
const AUTHOR: &str = "Armoury";
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// One reviewed finding in one piece of software, with the decision that applies there.
#[derive(Clone, Debug)]
struct Statement {
    vulnerability_id: String,
    /// Every other ID of the finding, over all its places.
    aliases: Vec<String>,
    software: Software,
    /// Whether a feed version in scope with another digest has the same purl.
    purl_shared: bool,
    /// The packages of the finding in the software: one name and version, each with its own purl.
    packages: Vec<Package>,
    /// The versions that fix it there; empty when none is known.
    fixed_in: Vec<String>,
    decision: TriageDecision,
    /// The place of the decision in the ledger: the latest applies, whatever the clock said.
    decision_seq: i64,
}

impl Statement {
    fn package_name(&self) -> &str {
        self.packages.first().map_or("", |package| &package.name)
    }

    /// The planned fix in words, as the review panel has it (`web/src/lib/issues/review.ts`).
    fn planned_fix(&self) -> String {
        let name = self.package_name();
        if self.fixed_in.is_empty() {
            format!("A fix is planned. No fixed version of {name} is known yet.")
        } else {
            format!("Update {name} to {}", self.fixed_in.join(" or "))
        }
    }

    /// The recorded reason, unchanged; only a planned fix can have none, and then says the fix.
    fn reason(&self) -> String {
        self.decision
            .justification
            .clone()
            .unwrap_or_else(|| self.planned_fix())
    }
}

/// What makes one document its own: each request gives a new one.
#[derive(Clone, Copy, Debug)]
struct Issued {
    id: Uuid,
    at: Timestamp,
}

/// What became of a request for an export.
enum Export {
    Document(Value),
    /// The software is not in scope.
    NoSoftware,
    /// No finding in the scope has a decision.
    NoDecisions,
}

impl Triage {
    /// The decisions on the findings of `software`, or of the fleet, as one document.
    /// ponytail: built in memory, about 6 KB for each decision and place; the upgrade is a streamed body.
    async fn export(&self, format: VexFormat, software: Option<Uuid>) -> Result<Export, Error> {
        let statements = store::statements(&self.pool, software).await?;
        if statements.is_empty() {
            return Ok(match software {
                Some(id) if !store::in_scope(&self.pool, id).await? => Export::NoSoftware,
                _ => Export::NoDecisions,
            });
        }
        let issued = Issued {
            id: Uuid::now_v7(),
            at: Timestamp::now(),
        };
        Ok(Export::Document(document(format, &statements, issued)?))
    }
}

fn document(format: VexFormat, statements: &[Statement], issued: Issued) -> Result<Value, Error> {
    fn value(document: impl Serialize) -> Result<Value, Error> {
        Ok(serde_json::to_value(document)?)
    }
    match format {
        VexFormat::Openvex => value(openvex::document(statements, issued)),
        VexFormat::Cyclonedx => value(cyclonedx::document(statements, issued)),
    }
}

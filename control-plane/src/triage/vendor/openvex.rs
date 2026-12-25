//! Reads an OpenVEX 0.2.0 document of a vendor.

use std::collections::BTreeMap;

use armoury_httpapi::models::{VendorStatus, VexFormat};
use serde::Deserialize;

use super::{
    Document, Identity, Invalid, Product, Statement, bounded, distinct,
    fields::{Id, Object, Text, Time, present},
    read, vendor,
};

const JUSTIFICATIONS: [&str; 5] = [
    "component_not_present",
    "vulnerable_code_not_present",
    "vulnerable_code_not_in_execute_path",
    "vulnerable_code_cannot_be_controlled_by_adversary",
    "inline_mitigations_already_exist",
];

#[derive(Deserialize)]
struct Source {
    #[serde(rename = "@id")]
    id: Id<500>,
    #[serde(default, deserialize_with = "present")]
    author: Option<Text>,
    timestamp: Time,
    #[serde(default, deserialize_with = "present")]
    last_updated: Option<Time>,
    version: i64,
    statements: Vec<Object<Said>>,
}

#[derive(Deserialize)]
struct Said {
    vulnerability: Object<Vulnerability>,
    #[serde(default, deserialize_with = "present")]
    timestamp: Option<Time>,
    #[serde(default, deserialize_with = "present")]
    last_updated: Option<Time>,
    #[serde(default)]
    products: Vec<Object<Component>>,
    status: VendorStatus,
    #[serde(default, deserialize_with = "present")]
    status_notes: Option<Text>,
    #[serde(default, deserialize_with = "present")]
    justification: Option<Text>,
    #[serde(default, deserialize_with = "present")]
    impact_statement: Option<Text>,
    #[serde(default, deserialize_with = "present")]
    action_statement: Option<Text>,
}

#[derive(Deserialize)]
struct Vulnerability {
    name: Id<200>,
    #[serde(default)]
    aliases: Vec<Id<200>>,
}

/// A product, or a subcomponent, which has no `subcomponents` of its own.
#[derive(Deserialize)]
struct Component {
    #[serde(rename = "@id", default, deserialize_with = "present")]
    id: Option<Id<2000>>,
    #[serde(default, deserialize_with = "present")]
    identifiers: Option<Object<Identifiers>>,
    #[serde(default)]
    hashes: BTreeMap<String, Text>,
    #[serde(default)]
    subcomponents: Vec<Object<Component>>,
}

#[derive(Deserialize)]
struct Identifiers {
    #[serde(default, deserialize_with = "present")]
    purl: Option<Id<2000>>,
    #[serde(default, deserialize_with = "present")]
    cpe22: Option<Id<2000>>,
    #[serde(default, deserialize_with = "present")]
    cpe23: Option<Id<2000>>,
}

pub fn document(bytes: &[u8]) -> Result<Document, Invalid> {
    let source: Source = read(bytes)?;
    if source.version < 1 {
        return Err(Invalid("version: it must be 1 or higher".to_owned()));
    }
    let rows = source.statements.iter().map(|Object(said)| {
        let products = said.products.iter();
        1 + products
            .map(|Object(product)| product.subcomponents.len().max(1))
            .sum::<usize>()
    });
    bounded(rows.sum())?;
    let statements = source
        .statements
        .into_iter()
        .enumerate()
        .map(|(at, Object(said))| statement(at, said))
        .collect::<Result<_, _>>()?;
    Ok(Document {
        format: VexFormat::Openvex,
        vendor: vendor([source.author])?,
        document_id: Some(source.id.0),
        version: source.version,
        issued_at: Some(source.last_updated.unwrap_or(source.timestamp).0),
        statements,
    })
}

fn statement(at: usize, said: Said) -> Result<Statement, Invalid> {
    let place = format!("statements[{at}]");
    let filled = |text: Option<Text>| {
        text.map(|text| text.0)
            .filter(|text| !text.trim().is_empty())
    };
    let justification = filled(said.justification);
    let impact = filled(said.impact_statement);
    let action = filled(said.action_statement);
    if let Some(code) = &justification
        && !JUSTIFICATIONS.contains(&code.as_str())
    {
        return Err(Invalid(format!(
            "{place}.justification: `{code}` is not a justification of OpenVEX 0.2.0"
        )));
    }
    let own = match said.status {
        VendorStatus::NotAffected => {
            if justification.is_none() && impact.is_none() {
                return Err(Invalid(format!(
                    "{place}: `not_affected` needs a justification or an impact_statement"
                )));
            }
            impact
        }
        VendorStatus::Affected => {
            if action.is_none() {
                return Err(Invalid(format!(
                    "{place}: `affected` needs an action_statement"
                )));
            }
            action
        }
        VendorStatus::Fixed | VendorStatus::UnderInvestigation => None,
    };
    let Object(vulnerability) = said.vulnerability;
    let ids = std::iter::once(vulnerability.name)
        .chain(vulnerability.aliases)
        .map(|id| id.0);
    let mut products = Vec::new();
    for (index, Object(component)) in said.products.into_iter().enumerate() {
        add(
            &mut products,
            &format!("{place}.products[{index}]"),
            component,
        )?;
    }
    Ok(Statement {
        ids: distinct(ids),
        status: said.status,
        stated_status: said.status.to_string(),
        justification,
        text: own.or_else(|| filled(said.status_notes)),
        stated_at: said.last_updated.or(said.timestamp).map(|time| time.0),
        products,
    })
}

/// One product for the whole component, or one for each of its subcomponents.
fn add(products: &mut Vec<Product>, place: &str, mut component: Component) -> Result<(), Invalid> {
    let parts = std::mem::take(&mut component.subcomponents);
    let (name, identity) = component.named(place)?;
    if parts.is_empty() {
        products.push(Product {
            name,
            identity,
            part: None,
        });
        return Ok(());
    }
    for (at, Object(part)) in parts.into_iter().enumerate() {
        products.push(Product {
            name: name.clone(),
            identity: identity.clone(),
            part: Some(part.named(&format!("{place}.subcomponents[{at}]"))?),
        });
    }
    Ok(())
}

impl Component {
    /// Its name as the vendor gives it, and its exact identifiers; a CPE is a name only.
    fn named(self, place: &str) -> Result<(String, Identity), Invalid> {
        let identifiers = self.identifiers.map(|Object(identifiers)| identifiers);
        let (purl, cpe) = match identifiers {
            Some(found) => (found.purl, found.cpe23.or(found.cpe22)),
            None => (None, None),
        };
        let sha256 = self.hashes.get("sha-256").map(|hash| hash.0.as_str());
        let identity = Identity::new(
            [&self.id, &purl].into_iter().flatten().map(|id| &*id.0),
            sha256,
            !self.hashes.is_empty(),
        );
        let name = self.id.or(purl).or(cpe).ok_or_else(|| {
            Invalid(format!(
                "{place}: a product needs an @id or an identifier (purl, cpe22 or cpe23)"
            ))
        })?;
        Ok((name.0, identity))
    }
}

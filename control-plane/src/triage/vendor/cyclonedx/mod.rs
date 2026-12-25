//! Reads a CycloneDX 1.4, 1.5 or 1.6 document of a vendor: each analysed vulnerability is a statement
//! about the components that it affects.

mod source;

use std::collections::HashMap;

use super::{
    Document, Identity, Invalid, Product, Statement, bounded, distinct,
    fields::{Id, Object, Short, Text},
    read, vendor,
};
use armoury_httpapi::models::{VendorStatus, VexFormat};
use source::{AffectedVersion, Component, Source, VersionStatus, Vulnerability};

pub fn document(bytes: &[u8]) -> Result<Document, Invalid> {
    let source: Source = read(bytes)?;
    let version = source.version.unwrap_or(1);
    if version < 1 {
        return Err(Invalid("version: it must be 1 or higher".to_owned()));
    }
    let metadata = source.metadata.map(|Object(metadata)| metadata);
    let metadata = metadata.unwrap_or_default();
    let mut parts = Parts::default();
    let product = metadata.component.map(|Object(product)| product);
    let mut top = None;
    if let Some(product) = &product {
        top = Some(parts.add(product, None)?);
    }
    for Object(component) in &source.components {
        parts.add(component, top)?;
    }
    let rows = source.vulnerabilities.iter().map(|Object(found)| {
        let affects = found.affects.iter();
        1 + affects
            .map(|Object(affected)| affected.versions.len().max(1))
            .sum::<usize>()
    });
    bounded(rows.sum())?;
    let mut statements = Vec::new();
    for (at, Object(vulnerability)) in source.vulnerabilities.into_iter().enumerate() {
        statements.extend(stated(at, vulnerability, &parts)?);
    }
    let organisations = [
        metadata.supplier,
        metadata.manufacturer,
        metadata.manufacture,
    ];
    let parties = organisations.into_iter().flatten().chain(metadata.authors);
    Ok(Document {
        format: VexFormat::Cyclonedx,
        vendor: vendor(parties.map(|Object(party)| party.name))?,
        document_id: source.serial_number.map(|id| id.0),
        version,
        issued_at: metadata.timestamp.map(|time| time.0),
        statements,
    })
}

/// A component with the one that it is a part of.
struct Part {
    name: String,
    version: Option<String>,
    identity: Identity,
    holder: Option<usize>,
}

/// The components of a document, and where each `bom-ref` is.
#[derive(Default)]
struct Parts {
    all: Vec<Part>,
    by_reference: HashMap<String, usize>,
}

impl Parts {
    /// Adds the component and those in it.
    /// NOTE: serde_json reads at most 128 levels, so this recursion is bounded.
    fn add(&mut self, component: &Component, holder: Option<usize>) -> Result<usize, Invalid> {
        let at = self.all.len();
        self.all.push(Part::new(component, holder));
        if let Some(Text(reference)) = &component.reference
            && self
                .by_reference
                .insert(reference.trim().to_owned(), at)
                .is_some()
        {
            return Err(Invalid(format!(
                "components: two have the bom-ref `{reference}`"
            )));
        }
        for Object(part) in &component.components {
            self.add(part, Some(at))?;
        }
        Ok(at)
    }

    /// What `part` is a part of: the outermost component around it that has an exact identifier, as an
    /// image around its packages, else the one that holds it.
    fn product_of(&self, part: &Part) -> Option<&Part> {
        let holder = |of: &Part| of.holder.and_then(|at| self.all.get(at));
        let around = std::iter::successors(holder(part), |one| holder(one));
        around
            .filter(|one| one.identity.is_exact())
            .last()
            .or_else(|| holder(part))
    }

    /// The product of a reference; a BOM-Link or another unknown reference is a name only.
    fn product(&self, reference: &str, versions: Option<&AffectedVersion>) -> Product {
        let found = self
            .by_reference
            .get(reference)
            .and_then(|at| self.all.get(*at));
        let Some(part) = found else {
            return Product {
                name: reference.to_owned(),
                identity: Identity::default(),
                part: None,
            };
        };
        let (label, identity) = part.in_versions(versions);
        match self.product_of(part) {
            None => Product {
                name: label,
                identity,
                part: None,
            },
            Some(holder) => Product {
                name: holder.label(),
                identity: holder.identity.clone(),
                part: Some((label, identity)),
            },
        }
    }
}

impl Part {
    fn new(component: &Component, holder: Option<usize>) -> Self {
        let filled = |text: &Option<Short<2000>>| {
            text.as_ref()
                .map(|text| text.0.trim().to_owned())
                .filter(|text| !text.is_empty())
        };
        let sha256 = component
            .hashes
            .iter()
            .find(|Object(hash)| hash.alg.0 == "SHA-256")
            .map(|Object(hash)| hash.content.0.as_str());
        let hashed = !component.hashes.is_empty();
        let purl = component.purl.iter().map(|purl| &*purl.0);
        let version = filled(&component.version);
        let mut identity = Identity::new(purl, sha256, hashed);
        // The component names one version, so its purl must not stand for every version.
        if let Some(version) = &version {
            identity.complete(version);
        }
        let name = component.name.0.clone();
        Self {
            name: filled(&component.group).map_or(name.clone(), |group| format!("{group}/{name}")),
            version,
            identity,
            holder,
        }
    }

    fn label(&self) -> String {
        versioned(&self.name, self.version.as_deref())
    }

    /// The part in the versions that the vendor names, or as the document has it.
    fn in_versions(&self, versions: Option<&AffectedVersion>) -> (String, Identity) {
        let Some(stated) = versions else {
            return (self.label(), self.identity.clone());
        };
        let Some(Id(version)) = &stated.version else {
            // A range is not an exact identifier.
            let range = stated.range.as_ref().map(|range| range.0.as_str());
            return (versioned(&self.name, range), Identity::default());
        };
        let identity = if self.version.as_ref() == Some(version) {
            self.identity.clone()
        } else {
            self.identity.in_version(version)
        };
        (versioned(&self.name, Some(version)), identity)
    }
}

fn versioned(name: &str, version: Option<&str>) -> String {
    version.map_or_else(|| name.to_owned(), |version| format!("{name} {version}"))
}

/// The statements of one vulnerability: one for each status that its products have.
fn stated(at: usize, found: Vulnerability, parts: &Parts) -> Result<Vec<Statement>, Invalid> {
    let Some(Object(analysis)) = found.analysis else {
        return Ok(Vec::new());
    };
    let Some(state) = analysis.state else {
        return Ok(Vec::new());
    };
    let references = found.references.into_iter().map(|Object(other)| other.id);
    let ids = distinct(found.id.into_iter().chain(references).map(|id| id.0));
    if ids.is_empty() {
        return Err(Invalid(format!(
            "vulnerabilities[{at}]: it names no vulnerability (`id`)"
        )));
    }
    let mut by_status: Vec<((VendorStatus, &str), Vec<Product>)> = Vec::new();
    let mut add = |status, product| match by_status.iter_mut().find(|(known, _)| *known == status) {
        Some((_, products)) => products.push(product),
        None => by_status.push((status, vec![product])),
    };
    for (index, Object(affected)) in found.affects.iter().enumerate() {
        let reference = &affected.reference.0;
        if affected.versions.is_empty() {
            add(state.stated(), parts.product(reference, None));
        }
        for (n, Object(versions)) in affected.versions.iter().enumerate() {
            if versions.version.is_some() == versions.range.is_some() {
                return Err(Invalid(format!(
                    "vulnerabilities[{at}].affects[{index}].versions[{n}]: it needs a version or a range"
                )));
            }
            let status = match versions.status {
                Some(VersionStatus::Unaffected) => (VendorStatus::NotAffected, "unaffected"),
                Some(VersionStatus::Unknown) => (VendorStatus::UnderInvestigation, "unknown"),
                Some(VersionStatus::Affected) | None => state.stated(),
            };
            add(status, parts.product(reference, Some(versions)));
        }
    }
    if by_status.is_empty() {
        by_status.push((state.stated(), Vec::new()));
    }
    let text = analysis.detail.map(|text| text.0);
    let text = text.filter(|text| !text.trim().is_empty());
    let justification = analysis.justification.map(|code| code.code().to_owned());
    let time = analysis.last_updated.or(analysis.first_issued);
    Ok(by_status
        .into_iter()
        .map(|((status, word), products)| {
            // The reason is that of the analysis, not of a version with another status.
            let own = status == state.stated().0;
            Statement {
                ids: ids.clone(),
                status,
                stated_status: word.to_owned(),
                justification: justification.clone().filter(|_| own),
                text: text.clone().filter(|_| own),
                stated_at: time.map(|time| time.0),
                products,
            }
        })
        .collect())
}

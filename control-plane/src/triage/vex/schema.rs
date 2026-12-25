//! Checks a VEX document against the published schema of its format, offline. The tests here,
//! those of `triage/vendor/` and `tests/vex_export.rs` use it.

use std::{collections::BTreeSet, error::Error};

use jsonschema::{Registry, Validator};
use serde_json::Value;

type Checked = Result<(), Box<dyn Error + Send + Sync>>;

const OPENVEX: &str = include_str!("../../../tests/fixtures/vex/openvex-0.2.0.schema.json");
const CYCLONEDX: &str = include_str!("../../../tests/fixtures/vex/bom-1.6.schema.json");
/// The schemas that the CycloneDX one refers to, by their `$id`.
const PARTS: [(&str, &str); 2] = [
    (
        "http://cyclonedx.org/schema/spdx.schema.json",
        include_str!("../../../tests/fixtures/vex/spdx.schema.json"),
    ),
    (
        "http://cyclonedx.org/schema/jsf-0.82.schema.json",
        include_str!("../../../tests/fixtures/vex/jsf-0.82.schema.json"),
    ),
];

pub fn openvex(document: &Value) -> Checked {
    let schema: Value = serde_json::from_str(OPENVEX)?;
    let validator = jsonschema::options()
        .should_validate_formats(true)
        .build(&schema)?;
    valid(&validator, document)
}

/// The schema of CycloneDX 1.6 alone.
pub fn cyclonedx_schema(document: &Value) -> Checked {
    let schema: Value = serde_json::from_str(CYCLONEDX)?;
    let mut registry = Registry::new();
    for (id, part) in PARTS {
        registry = registry.add(id, serde_json::from_str::<Value>(part)?)?;
    }
    let registry = registry.prepare()?;
    let validator = jsonschema::options()
        .should_validate_formats(true)
        .with_registry(&registry)
        .build(&schema)?;
    valid(&validator, document)
}

/// Also checks what the schema cannot: each `bom-ref` is unique and each `affects` names one.
pub fn cyclonedx(document: &Value) -> Checked {
    cyclonedx_schema(document)?;
    let mut references = BTreeSet::new();
    for software in list(&document["components"]) {
        for component in std::iter::once(software).chain(list(&software["components"])) {
            let reference = component["bom-ref"].as_str().ok_or("no bom-ref")?;
            if !references.insert(reference) {
                return Err(format!("two components have the bom-ref {reference}").into());
            }
        }
    }
    for affected in list(&document["vulnerabilities"]).flat_map(|found| list(&found["affects"])) {
        let reference = affected["ref"].as_str().ok_or("no ref")?;
        if !references.contains(reference) {
            return Err(format!("no component has the bom-ref {reference}").into());
        }
    }
    Ok(())
}

fn list(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn valid(validator: &Validator, document: &Value) -> Checked {
    let errors: Vec<String> = validator
        .iter_errors(document)
        .map(|error| format!("{}: {error}", error.instance_path()))
        .collect();
    if errors.is_empty() {
        Ok(())
    } else {
        Err(format!("{}\n{document:#}", errors.join("\n")).into())
    }
}

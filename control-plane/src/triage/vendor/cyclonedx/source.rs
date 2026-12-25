//! The fields of a CycloneDX document that Armoury reads, as versions 1.4, 1.5 and 1.6 have them.

use armoury_httpapi::models::VendorStatus;
use serde::Deserialize;

use super::super::fields::{Id, Object, Short, Text, Time, present};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    #[serde(default, deserialize_with = "present")]
    pub serial_number: Option<Id<500>>,
    #[serde(default, deserialize_with = "present")]
    pub version: Option<i64>,
    #[serde(default, deserialize_with = "present")]
    pub metadata: Option<Object<Metadata>>,
    #[serde(default)]
    pub components: Vec<Object<Component>>,
    #[serde(default)]
    pub vulnerabilities: Vec<Object<Vulnerability>>,
}

#[derive(Default, Deserialize)]
pub struct Metadata {
    #[serde(default, deserialize_with = "present")]
    pub timestamp: Option<Time>,
    #[serde(default, deserialize_with = "present")]
    pub supplier: Option<Object<Party>>,
    #[serde(default, deserialize_with = "present")]
    pub manufacturer: Option<Object<Party>>,
    #[serde(default, deserialize_with = "present")]
    pub manufacture: Option<Object<Party>>,
    #[serde(default)]
    pub authors: Vec<Object<Party>>,
    #[serde(default, deserialize_with = "present")]
    pub component: Option<Object<Component>>,
}

/// An organisation or a person.
#[derive(Deserialize)]
pub struct Party {
    #[serde(default, deserialize_with = "present")]
    pub name: Option<Text>,
}

#[derive(Deserialize)]
pub struct Component {
    #[serde(rename = "bom-ref", default, deserialize_with = "present")]
    pub reference: Option<Text>,
    #[serde(default, deserialize_with = "present")]
    pub group: Option<Short<2000>>,
    pub name: Short<2000>,
    #[serde(default, deserialize_with = "present")]
    pub version: Option<Short<2000>>,
    #[serde(default, deserialize_with = "present")]
    pub purl: Option<Short<2000>>,
    #[serde(default)]
    pub hashes: Vec<Object<Hash>>,
    #[serde(default)]
    pub components: Vec<Object<Component>>,
}

#[derive(Deserialize)]
pub struct Hash {
    pub alg: Text,
    pub content: Text,
}

#[derive(Deserialize)]
pub struct Vulnerability {
    #[serde(default, deserialize_with = "present")]
    pub id: Option<Id<200>>,
    #[serde(default)]
    pub references: Vec<Object<Reference>>,
    #[serde(default, deserialize_with = "present")]
    pub analysis: Option<Object<Analysis>>,
    #[serde(default)]
    pub affects: Vec<Object<Affected>>,
}

#[derive(Deserialize)]
pub struct Reference {
    pub id: Id<200>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Analysis {
    #[serde(default, deserialize_with = "present")]
    pub state: Option<State>,
    #[serde(default, deserialize_with = "present")]
    pub justification: Option<Justification>,
    #[serde(default, deserialize_with = "present")]
    pub detail: Option<Text>,
    #[serde(default, deserialize_with = "present")]
    pub first_issued: Option<Time>,
    #[serde(default, deserialize_with = "present")]
    pub last_updated: Option<Time>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Resolved,
    ResolvedWithPedigree,
    Exploitable,
    InTriage,
    FalsePositive,
    NotAffected,
}

impl State {
    /// The status, and the vendor's own word for it.
    pub fn stated(self) -> (VendorStatus, &'static str) {
        match self {
            Self::Resolved => (VendorStatus::Fixed, "resolved"),
            Self::ResolvedWithPedigree => (VendorStatus::Fixed, "resolved_with_pedigree"),
            Self::Exploitable => (VendorStatus::Affected, "exploitable"),
            Self::InTriage => (VendorStatus::UnderInvestigation, "in_triage"),
            Self::FalsePositive => (VendorStatus::NotAffected, "false_positive"),
            Self::NotAffected => (VendorStatus::NotAffected, "not_affected"),
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Justification {
    CodeNotPresent,
    CodeNotReachable,
    RequiresConfiguration,
    RequiresDependency,
    RequiresEnvironment,
    ProtectedByCompiler,
    ProtectedAtRuntime,
    ProtectedAtPerimeter,
    ProtectedByMitigatingControl,
}

impl Justification {
    pub fn code(self) -> &'static str {
        match self {
            Self::CodeNotPresent => "code_not_present",
            Self::CodeNotReachable => "code_not_reachable",
            Self::RequiresConfiguration => "requires_configuration",
            Self::RequiresDependency => "requires_dependency",
            Self::RequiresEnvironment => "requires_environment",
            Self::ProtectedByCompiler => "protected_by_compiler",
            Self::ProtectedAtRuntime => "protected_at_runtime",
            Self::ProtectedAtPerimeter => "protected_at_perimeter",
            Self::ProtectedByMitigatingControl => "protected_by_mitigating_control",
        }
    }
}

#[derive(Deserialize)]
pub struct Affected {
    #[serde(rename = "ref")]
    pub reference: Id<2000>,
    #[serde(default)]
    pub versions: Vec<Object<AffectedVersion>>,
}

#[derive(Deserialize)]
pub struct AffectedVersion {
    #[serde(default, deserialize_with = "present")]
    pub version: Option<Id<2000>>,
    #[serde(default, deserialize_with = "present")]
    pub range: Option<Id<2000>>,
    #[serde(default, deserialize_with = "present")]
    pub status: Option<VersionStatus>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VersionStatus {
    Affected,
    Unaffected,
    Unknown,
}

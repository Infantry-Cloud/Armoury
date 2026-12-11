//! Syft's call for one image, OCI artifact or unpacked package (argv and its whole environment) and
//! what Armoury reads of its output.

use std::{
    collections::{BTreeSet, HashSet},
    path::Path,
};

use armoury_httpapi::models::FailureCode;
use base64::{Engine, engine::general_purpose::STANDARD};
use jiff::Timestamp;
use oci_client::{manifest::OciManifest, secrets::RegistryAuth};
use serde::Deserialize;

use super::{
    super::{Error, Failure, registry::PullAccess},
    keys::{cpe_texts, java_names, package_keys},
};
use crate::tools;

/// The platform taken from a multi-platform index that has it, so every node gets the same SBOM.
const PLATFORM: &str = "linux/amd64";
/// Syft's own rule for a Docker AI model (`--from oci-model`): its config media type prefix.
const MODEL_CONFIG_PREFIX: &str = "application/vnd.docker.ai.model.config.";
/// Longer values do not fit the btree indexes on name and purl (about 2.7 kB per entry).
const INDEXED_LIMIT: usize = 2000;

/// What the stored SBOM yields: its bytes, the Syft version that made it, its packages and their
/// match keys, when its image was built and how many packages no other package depends on.
pub struct Generated {
    pub bytes: Vec<u8>,
    pub syft_version: String,
    pub packages: Vec<Package>,
    pub keys: Vec<String>,
    pub built_at: Option<Timestamp>,
    pub direct_count: Option<i32>,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
pub struct Package {
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(rename = "type", default)]
    pub package_type: String,
    #[serde(default)]
    pub purl: Option<String>,
}

/// The parts of a `syft-json` document that Armoury reads; `source` varies by source type.
#[derive(Deserialize)]
struct Document {
    descriptor: Descriptor,
    #[serde(default)]
    artifacts: Vec<Listed>,
    #[serde(default)]
    source: serde_json::Value,
    #[serde(default, rename = "artifactRelationships")]
    relationships: Vec<Relationship>,
}

/// A package with its ID in the SBOM, which the relationships name, its CPEs and the Java names
/// Grype matches on; an unknown shape of either reads as none, never as a failed SBOM.
#[derive(Deserialize)]
struct Listed {
    #[serde(default)]
    id: String,
    #[serde(flatten)]
    package: Package,
    #[serde(default, deserialize_with = "cpe_texts")]
    cpes: Vec<String>,
    #[serde(default, rename = "metadata", deserialize_with = "java_names")]
    java_names: Vec<String>,
}

#[derive(Deserialize)]
struct Relationship {
    #[serde(default)]
    parent: String,
    #[serde(rename = "type", default)]
    kind: String,
}

#[derive(Deserialize)]
struct Descriptor {
    version: String,
}

/// Syft's `--from` source for an OCI artifact's media type; None when Syft cannot catalogue it.
pub fn artifact_source(media_type: &str) -> Option<&'static str> {
    media_type
        .starts_with(MODEL_CONFIG_PREFIX)
        .then_some("oci-model")
}

/// Syft's argv and environment for an image or an OCI artifact `source`: credentials only in the
/// environment, never argv; `HOME` in the run's folder keeps the host's configuration out.
pub fn syft_call(
    access: &PullAccess,
    repository: &str,
    digest: &str,
    platform: Option<&str>,
    source: Option<&str>,
    workdir: &Path,
) -> (Vec<String>, Vec<(String, String)>) {
    let reference = format!("{}/{repository}@{digest}", access.authority);
    let mut args = match source {
        Some(source) => vec![reference, "--from".to_owned(), source.to_owned()],
        None => vec![format!("registry:{reference}")],
    };
    args.extend(["-o".to_owned(), "syft-json".to_owned()]);
    if let Some(platform) = platform {
        args.extend(["--platform".to_owned(), platform.to_owned()]);
    }
    let folder = workdir.display().to_string();
    let mut env = vec![
        ("HOME", folder.clone()),
        ("TMPDIR", folder),
        ("SYFT_CHECK_FOR_APP_UPDATE", "false".to_owned()),
        ("SYFT_REGISTRY_AUTH_AUTHORITY", access.authority.clone()),
    ];
    match &access.auth {
        RegistryAuth::Basic(user, password) => {
            env.push(("SYFT_REGISTRY_AUTH_USERNAME", user.clone()));
            env.push(("SYFT_REGISTRY_AUTH_PASSWORD", password.clone()));
        }
        RegistryAuth::Bearer(token) => env.push(("SYFT_REGISTRY_AUTH_TOKEN", token.clone())),
        RegistryAuth::Anonymous => {}
    }
    if access.http {
        env.push(("SYFT_REGISTRY_INSECURE_USE_HTTP", "true".to_owned()));
    }
    let env = env
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value))
        .collect();
    (args, env)
}

/// The one Syft call of every package (`reference` is `dir:<folder>` or `file:<jar>`): the
/// JavaScript cataloger added, since Syft's directory defaults find nothing in an npm tarball; no
/// credential reaches Syft.
pub fn package_call(
    reference: &str,
    name: &str,
    version: &str,
    workdir: &Path,
) -> (Vec<String>, Vec<(String, String)>) {
    let args = [
        reference,
        "-o",
        "syft-json",
        "--select-catalogers",
        "+javascript-package-cataloger",
        "--source-name",
        name,
        "--source-version",
        version,
    ]
    .map(|arg| (*arg).to_owned())
    .to_vec();
    let folder = workdir.display().to_string();
    let env = [
        ("HOME", folder.clone()),
        ("TMPDIR", folder),
        ("SYFT_CHECK_FOR_APP_UPDATE", "false".to_owned()),
    ]
    .map(|(name, value)| (name.to_owned(), value))
    .to_vec();
    (args, env)
}

/// Syft's `--platform` for a manifest: none for a single image (Syft refuses any other platform),
/// `linux/amd64` when an index has it, else the platform of the index's first child.
pub fn platform(manifest: &OciManifest) -> Option<String> {
    let OciManifest::ImageIndex(index) = manifest else {
        return None;
    };
    let mut platforms = index
        .manifests
        .iter()
        .filter_map(|child| child.platform.as_ref());
    if platforms.any(|each| format!("{}/{}", each.os, each.architecture) == PLATFORM) {
        return Some(PLATFORM.to_owned());
    }
    let first = index.manifests.first()?.platform.as_ref()?;
    Some(match &first.variant {
        Some(variant) => format!("{}/{}/{variant}", first.os, first.architecture),
        None => format!("{}/{}", first.os, first.architecture),
    })
}

/// The Syft version and packages of a `syft-json` document; a package without a name is skipped.
pub fn parse(bytes: Vec<u8>) -> Result<Generated, Error> {
    let document: Document = serde_json::from_slice(&bytes).map_err(Error::Json)?;
    let syft_version = document.descriptor.version.trim().to_owned();
    if syft_version.is_empty() {
        return Err(Error::Json(serde::de::Error::custom(
            "the SBOM names no Syft version (descriptor.version)",
        )));
    }
    let built_at = built_at(&document.source);
    let listed: Vec<Listed> = document
        .artifacts
        .into_iter()
        .filter(|listed| !listed.package.name.is_empty())
        .collect();
    let found = listed.len();
    let mut keys = BTreeSet::new();
    for each in &listed {
        package_keys(
            &each.package.name,
            each.package.purl.as_deref(),
            &each.cpes,
            &each.java_names,
            &mut keys,
        );
    }
    let stored: Vec<(&str, Package)> = listed
        .iter()
        .filter_map(|listed| Some((listed.id.as_str(), storable(&listed.package)?)))
        .collect();
    let changed = listed
        .iter()
        .filter(|listed| storable(&listed.package).as_ref() != Some(&listed.package))
        .count();
    let ids: Vec<&str> = stored.iter().map(|(id, _)| *id).collect();
    let direct_count = direct_count(&ids, &document.relationships);
    let packages: Vec<Package> = stored.into_iter().map(|(_, package)| package).collect();
    if changed > 0 {
        tracing::warn!(
            changed,
            found,
            "SBOM packages with a NUL byte or an over-long name or purl were changed or skipped"
        );
    }
    Ok(Generated {
        bytes,
        syft_version,
        packages,
        keys: keys.into_iter().collect(),
        built_at,
        direct_count,
    })
}

/// The image config `created` time (Syft keeps the config as base64 in `source.metadata.config`).
/// NOTE: reproducible builds zero it (`0001-01-01` or the Unix epoch), which means not recorded.
fn built_at(source: &serde_json::Value) -> Option<Timestamp> {
    let encoded = source.pointer("/metadata/config")?.as_str()?;
    let config: serde_json::Value = serde_json::from_slice(&STANDARD.decode(encoded).ok()?).ok()?;
    let created: Timestamp = config.get("created")?.as_str()?.parse().ok()?;
    (created > Timestamp::UNIX_EPOCH).then_some(created)
}

/// The stored packages (by SBOM ID) that are no `dependency-of` parent, so no other package
/// depends on them; None when the SBOM records no such relationship.
fn direct_count(ids: &[&str], relationships: &[Relationship]) -> Option<i32> {
    let dependencies: HashSet<&str> = relationships
        .iter()
        .filter(|relationship| relationship.kind == "dependency-of")
        .map(|relationship| relationship.parent.as_str())
        .collect();
    if dependencies.is_empty() {
        return None;
    }
    let direct = ids.iter().filter(|id| !dependencies.contains(*id)).count();
    Some(i32::try_from(direct).unwrap_or(i32::MAX))
}

/// The package as the database stores it: no NUL byte (Postgres text refuses it), no purl too
/// long for its index, and no package at all when its name is too long for its index.
fn storable(package: &Package) -> Option<Package> {
    let clean = |value: &str| value.replace('\0', "");
    let name = clean(&package.name);
    if name.is_empty() || name.len() > INDEXED_LIMIT {
        return None;
    }
    let purl = package
        .purl
        .as_deref()
        .map(clean)
        .filter(|purl| !purl.is_empty() && purl.len() <= INDEXED_LIMIT);
    Some(Package {
        name,
        version: clean(&package.version),
        package_type: clean(&package.package_type),
        purl,
    })
}

/// A tool error whose stderr is the same on every attempt with the same cause and holds no
/// secret, cut to its last 500 bytes.
pub fn redact(error: tools::Error, secrets: &[String], workdir: &Path) -> tools::Error {
    match error {
        tools::Error::Exit { code, stderr } => tools::Error::Exit {
            code,
            stderr: Failure::new(FailureCode::ProviderError, tools::steady(&stderr, workdir))
                .redacted_tail(secrets)
                .message,
        },
        other => other,
    }
}

#[cfg(test)]
mod tests;

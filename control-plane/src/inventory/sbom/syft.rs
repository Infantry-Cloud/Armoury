//! Syft's call for one image (argv and its whole environment) and what Armoury reads of its output.

use std::path::Path;

use armoury_httpapi::models::FailureCode;
use oci_client::{manifest::OciManifest, secrets::RegistryAuth};
use serde::Deserialize;

use super::super::{Error, Failure, registry::PullAccess};
use crate::tools;

/// The platform taken from a multi-platform index that has it, so every node gets the same SBOM.
const PLATFORM: &str = "linux/amd64";
/// Longer values do not fit the btree indexes on name and purl (about 2.7 kB per entry).
const INDEXED_LIMIT: usize = 2000;

/// What the stored SBOM yields: its bytes, the Syft version that made it and its packages.
pub struct Generated {
    pub bytes: Vec<u8>,
    pub syft_version: String,
    pub packages: Vec<Package>,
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

/// The parts of a `syft-json` document that Armoury reads.
#[derive(Deserialize)]
struct Document {
    descriptor: Descriptor,
    #[serde(default)]
    artifacts: Vec<Package>,
}

#[derive(Deserialize)]
struct Descriptor {
    version: String,
}

/// Syft's argv and its whole environment: the credentials go in the environment, never in argv,
/// and `HOME` in the run's own folder keeps every configuration file of the host out.
pub fn syft_call(
    access: &PullAccess,
    repository: &str,
    digest: &str,
    platform: Option<&str>,
    workdir: &Path,
) -> (Vec<String>, Vec<(String, String)>) {
    let reference = format!("registry:{}/{repository}@{digest}", access.authority);
    let mut args = vec![reference, "-o".to_owned(), "syft-json".to_owned()];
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
    let named: Vec<Package> = document
        .artifacts
        .into_iter()
        .filter(|package| !package.name.is_empty())
        .collect();
    let found = named.len();
    let packages: Vec<Package> = named.iter().filter_map(storable).collect();
    let changed = named
        .iter()
        .filter(|package| storable(package).as_ref() != Some(*package))
        .count();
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
    })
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
            stderr: Failure::new(FailureCode::ProviderError, steady(&stderr, workdir))
                .redacted_tail(secrets)
                .message,
        },
        other => other,
    }
}

/// Stderr without what changes per run: Syft's elapsed-seconds prefix (`[0001] `) and the run folder.
fn steady(stderr: &str, workdir: &Path) -> String {
    let unprefixed: Vec<&str> = stderr
        .split('\n')
        .map(|line| {
            line.strip_prefix('[')
                .and_then(|rest| rest.split_once("] "))
                .filter(|(seconds, _)| {
                    !seconds.is_empty() && seconds.bytes().all(|byte| byte.is_ascii_digit())
                })
                .map_or(line, |(_, rest)| rest)
        })
        .collect();
    unprefixed
        .join("\n")
        .replace(&workdir.display().to_string(), "<run folder>")
}

#[cfg(test)]
mod tests;

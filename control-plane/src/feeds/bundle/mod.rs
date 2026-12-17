//! Offline feed bundles (ARCH20, architecture "Offline feed bundles"): `armoury bundle scope` exports
//! the air-gapped instance's scope, `create` builds and signs a bundle on a connected machine, and
//! `verify` checks one offline; `import` loads one into an instance (Story 4.6).

mod create;
mod import;
mod manifest;
mod scope;
mod sources;
mod verify;

pub use create::{Create, create};
pub use import::{Importer, take_over};
pub use scope::export;
pub use sources::Sources;
pub use verify::verify;

use std::path::{Path, PathBuf};

use crate::{
    enrichment, signing,
    tools::{self, RunFolder},
};

pub const USAGE: &str = "use `armoury bundle scope [--out <file>]`, \
`armoury bundle create --key <key> [--scope <file>] [--out <file>]` or \
`armoury bundle verify --key <public key> <bundle>`";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}; {USAGE}")]
    Usage(String),
    #[error(
        "bundle create refuses to run in an air-gapped instance (ARMOURY_AIR_GAPPED=true): run it on a connected machine"
    )]
    AirGapped,
    #[error(
        "COSIGN_PASSWORD is not set: set it to the key's password, or to empty for a key without one"
    )]
    NoPassword,
    #[error("the scope manifest {0}: {1}")]
    Scope(String, String),
    /// A source of the bundle failed: the component's manifest name and why.
    #[error("{0}: {1}")]
    Component(&'static str, String),
    #[error("sign: {0}")]
    Sign(signing::Error),
    /// A bundle entry (or a file of `create`) and why it is refused.
    #[error("{0}: {1}")]
    Entry(String, String),
    #[error("the database: {0}")]
    Database(#[from] enrichment::Error),
    #[error("interrupted: no bundle was written and the staging files were removed")]
    Interrupted,
    /// An import could not write a verified file into its folder (Story 4.6): not the bundle's fault.
    #[error("writing the bundle's files: {0}")]
    Extract(String),
}

/// A run folder in `parent`; the reason names the folder and its I/O error.
fn run_folder(parent: &Path, prefix: &str) -> Result<RunFolder, String> {
    RunFolder::create(parent, prefix).map_err(|error| match error {
        tools::Error::Io(error) => format!("creating a folder in {}: {error}", parent.display()),
        other => other.to_string(),
    })
}

/// One `armoury bundle` command.
#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Scope { out: Option<PathBuf> },
    Create(Create),
    Verify { key: PathBuf, bundle: PathBuf },
}

/// The command of the arguments after `armoury bundle`.
pub fn parse(args: &[String]) -> Result<Command, Error> {
    let usage = |reason: String| Err(Error::Usage(reason));
    let Some((command, rest)) = args.split_first() else {
        return usage("no bundle command".to_owned());
    };
    let mut options: Vec<(&str, &str)> = Vec::new();
    let mut operands = Vec::new();
    let mut rest = rest.iter();
    while let Some(arg) = rest.next() {
        if let Some(option) = arg.strip_prefix("--") {
            let Some(value) = rest.next() else {
                return usage(format!("--{option} needs a value"));
            };
            if options.iter().any(|(name, _)| *name == option) {
                return usage(format!("--{option} is given twice"));
            }
            options.push((option, value));
        } else {
            operands.push(PathBuf::from(arg));
        }
    }
    let allowed: &[&str] = match command.as_str() {
        "scope" => &["out"],
        "create" => &["key", "scope", "out"],
        "verify" => &["key"],
        other => return usage(format!("unknown bundle command {other:?}")),
    };
    if let Some((option, _)) = options.iter().find(|(name, _)| !allowed.contains(name)) {
        return usage(format!("bundle {command} takes no --{option}"));
    }
    let option = |name: &str| {
        options
            .iter()
            .find(|(found, _)| *found == name)
            .map(|(_, value)| (*value).to_owned())
    };
    let key = option("key");
    match (command.as_str(), operands.as_slice(), key) {
        ("scope", [], _) => Ok(Command::Scope {
            out: option("out").map(PathBuf::from),
        }),
        ("create", [], Some(key)) => Ok(Command::Create(Create {
            key,
            scope: option("scope").map(PathBuf::from),
            out: option("out").map(PathBuf::from),
        })),
        ("verify", [bundle], Some(key)) => Ok(Command::Verify {
            key: PathBuf::from(key),
            bundle: bundle.clone(),
        }),
        _ => usage(format!("bundle {command} has missing or extra arguments")),
    }
}

#[cfg(test)]
mod tests;

//! The bundle manifest (architecture "Offline feed bundles", item 3): its JSON, read strictly (an
//! unknown format, version, name or field refuses it) and checked, and the rules it shares with the scope.

use std::collections::HashSet;

use jiff::{Timestamp, Unit, civil::Date};
use serde::{Deserialize, Serialize};

pub const FORMAT: &str = "armoury-feed-bundle";
pub const FORMAT_VERSION: u32 = 1;
pub const MANIFEST: &str = "manifest.json";
pub const SIGNATURE: &str = "manifest.json.sigstore.json";
/// The components in their bundle order.
pub const NAMES: [&str; 6] = ["grype_db", "kev", "epss", "cve_list", "osv", "end_of_life"];
pub const MANIFEST_LIMIT: u64 = 1 << 20;
/// A delta for each day of the 30-day catch-up is the most files a component has.
const MAX_FILES: usize = 40;
const MAX_TEXT: usize = 2048;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub format: String,
    pub format_version: u32,
    pub created_at: String,
    pub created_by: String,
    pub scope: Option<ScopeUsed>,
    pub components: Vec<Component>,
}

/// The scope manifest that a bundle was created from.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScopeUsed {
    pub checksum: String,
    pub osv_mode: String,
    pub cve_list_base: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Component {
    pub name: String,
    pub source: String,
    pub version: String,
    pub published: String,
    pub retrieved_at: String,
    /// `cve_list` only: `baseline` or `delta`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// `cve_list` deltas only: the version that they apply to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    /// `osv` only: `ids`, `fleet` or `full`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    pub files: Vec<File>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct File {
    pub path: String,
    pub size: u64,
    pub checksum: String,
}

impl Manifest {
    /// The manifest of `bytes` when it keeps every rule of format version 1; else the reason.
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let manifest: Self = serde_json::from_slice(bytes)
            .map_err(|error| format!("it is not a bundle manifest: {error}"))?;
        manifest.check()?;
        Ok(manifest)
    }

    pub fn check(&self) -> Result<(), String> {
        if self.format != FORMAT {
            return Err(format!("its format {:?} is not {FORMAT}", self.format));
        }
        if self.format_version != FORMAT_VERSION {
            return Err(format!(
                "its format version {} is not {FORMAT_VERSION}",
                self.format_version
            ));
        }
        time(&self.created_at, "created_at")?;
        text(&self.created_by, "created_by")?;
        if let Some(scope) = &self.scope {
            checksum(&scope.checksum).map_err(|reason| format!("its scope {reason}"))?;
            mode(&scope.osv_mode)?;
            scope.cve_list_base.as_deref().map(date).transpose()?;
        }
        let names: Vec<&str> = self.components.iter().map(|c| c.name.as_str()).collect();
        if names != NAMES {
            return Err(format!("its components {names:?} are not {NAMES:?}"));
        }
        let mut paths = HashSet::new();
        for component in &self.components {
            component
                .check()
                .map_err(|reason| format!("{}: {reason}", component.name))?;
            for file in &component.files {
                if !paths.insert(file.path.as_str()) {
                    return Err(format!("{} is listed twice", file.path));
                }
            }
        }
        match self.components.as_slice() {
            [.., cve_list, osv, _end_of_life] => fits_scope(self.scope.as_ref(), cve_list, osv),
            _ => Ok(()),
        }
    }

    /// Every listed file, in bundle order.
    pub fn files(&self) -> impl Iterator<Item = &File> {
        self.components
            .iter()
            .flat_map(|component| &component.files)
    }
}

impl Component {
    fn check(&self) -> Result<(), String> {
        text(&self.source, "source")?;
        text(&self.version, "version")?;
        time(&self.published, "published")?;
        time(&self.retrieved_at, "retrieved_at")?;
        let files = self.files.len();
        let (kind, base, mode) = (
            self.kind.as_deref(),
            self.base.as_deref(),
            self.mode.as_deref(),
        );
        let allowed = match (self.name.as_str(), kind, base, mode) {
            ("grype_db" | "kev" | "epss" | "end_of_life", None, None, None) => files == 1,
            ("cve_list", Some("baseline"), None, None) => {
                date(&self.version)?;
                files == 1
            }
            ("cve_list", Some("delta"), Some(base), None) => {
                if date(&self.version)? < date(base)? {
                    return Err(format!(
                        "its version {} is before its base {base}",
                        self.version
                    ));
                }
                files <= MAX_FILES
            }
            ("osv", None, None, Some(osv_mode)) => {
                self::mode(osv_mode)?;
                files == 1
            }
            _ => false,
        };
        if !allowed {
            return Err(format!(
                "kind {kind:?}, base {base:?}, mode {mode:?} and {files} files do not fit it"
            ));
        }
        let within = format!("components/{}/", self.name);
        for file in &self.files {
            let name = file.path.strip_prefix(&within).unwrap_or_default();
            if !file_name(name) {
                return Err(format!("{:?} is not one file below {within}", file.path));
            }
            checksum(&file.checksum).map_err(|reason| format!("{}: {reason}", file.path))?;
        }
        Ok(())
    }
}

/// With a scope, OSV in its mode and a delta from its base; without one, a complete bundle.
fn fits_scope(
    scope: Option<&ScopeUsed>,
    cve_list: &Component,
    osv: &Component,
) -> Result<(), String> {
    let delta = cve_list.kind.as_deref() == Some("delta");
    let fits = match scope {
        Some(scope) => {
            osv.mode.as_deref() == Some(scope.osv_mode.as_str())
                && (!delta || cve_list.base == scope.cve_list_base)
        }
        None => !delta && osv.mode.as_deref() == Some("full"),
    };
    if fits {
        Ok(())
    } else {
        Err("its cve_list and osv components do not fit its scope".to_owned())
    }
}

/// One safe file name: `[A-Za-z0-9._-]`, not starting with a dot.
pub fn file_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && !name.starts_with('.')
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "._-".contains(character))
}

/// `sha256:<64 lowercase hex>`.
pub fn checksum(text: &str) -> Result<(), String> {
    let hex = text.strip_prefix("sha256:").unwrap_or_default();
    let lower_hex = |byte: u8| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte);
    if hex.len() == 64 && hex.bytes().all(lower_hex) {
        Ok(())
    } else {
        Err(format!("the checksum {text:?} is not sha256:<64 hex>"))
    }
}

pub(super) fn mode(text: &str) -> Result<(), String> {
    match text {
        "ids" | "fleet" | "full" => Ok(()),
        other => Err(format!("the OSV mode {other:?} is not ids, fleet or full")),
    }
}

pub(super) fn date(text: &str) -> Result<Date, String> {
    text.parse::<Date>()
        .ok()
        .filter(|_| text.len() == 10)
        .ok_or_else(|| format!("the CVE List version {text:?} is not a date"))
}

/// Now in whole seconds, as a manifest writes a time.
pub(super) fn now() -> Timestamp {
    let now = Timestamp::now();
    now.round(Unit::Second).unwrap_or(now)
}

pub(super) fn time(text: &str, field: &str) -> Result<Timestamp, String> {
    text.parse()
        .map_err(|_| format!("its {field} {text:?} is not a time"))
}

pub(super) fn text(value: &str, field: &str) -> Result<(), String> {
    if plain(value) {
        Ok(())
    } else {
        Err(format!(
            "its {field} is empty, too long or has control characters"
        ))
    }
}

/// Not empty, at most `MAX_TEXT` bytes, no control characters.
pub(super) fn plain(value: &str) -> bool {
    !value.trim().is_empty() && value.len() <= MAX_TEXT && !value.chars().any(char::is_control)
}

/// The JSON of a scope manifest or bundle manifest as written: pretty, with a final newline.
pub fn written<T: Serialize>(value: &T) -> serde_json::Result<Vec<u8>> {
    let mut bytes = serde_json::to_vec_pretty(value)?;
    bytes.push(b'\n');
    Ok(bytes)
}

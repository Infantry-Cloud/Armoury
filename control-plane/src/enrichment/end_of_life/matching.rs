//! The exact-identifier match (architecture, End-of-life data): a package's purl key, its longest
//! release cycle by version prefix, and that cycle's status on a date.

use std::collections::HashMap;

use jiff::civil::Date;

/// One release cycle of a product, as stored for a purl key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cycle {
    pub product: String,
    pub cycle: String,
    pub eol_from: Option<Date>,
    pub is_eol: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Past,
    Supported,
    Unknown,
}

/// `pkg:<type>/<namespace>/<name>` of `purl`: type in lower case, each segment percent-decoded,
/// version, qualifiers and subpath dropped; None when it has no type or name.
pub fn purl_key(purl: &str) -> Option<String> {
    let rest = purl.strip_prefix("pkg:")?.trim_start_matches('/');
    let rest = rest.split('#').next().unwrap_or_default();
    let path = rest.split('?').next().unwrap_or_default();
    let mut segments: Vec<&str> = path
        .split('/')
        .filter(|segment| !segment.is_empty())
        .collect();
    // The version is an `@` after the last `/`: a scoped npm name may leave its own `@` unencoded.
    if let Some(last) = segments.last_mut() {
        *last = last.split('@').next().unwrap_or_default();
    }
    let mut segments = segments.into_iter();
    let kind = segments.next()?.to_ascii_lowercase();
    let decoded: Vec<String> = segments.map(decode).collect();
    if kind.is_empty() || decoded.last().is_none_or(String::is_empty) {
        return None;
    }
    Some(format!("pkg:{kind}/{}", decoded.join("/")))
}

/// The package's status and matched cycle: the longest cycle of its purl key that its version
/// equals or continues; `Unknown` without a purl, product or cycle.
pub fn judge<'a>(
    purl: Option<&str>,
    version: &str,
    cycles: &'a HashMap<String, Vec<Cycle>>,
    today: Date,
) -> (Status, Option<&'a Cycle>) {
    let Some(candidates) = purl.and_then(purl_key).and_then(|key| cycles.get(&key)) else {
        return (Status::Unknown, None);
    };
    let version = release_version(version);
    let mut best: Option<&Cycle> = None;
    for candidate in candidates
        .iter()
        .filter(|candidate| continues(version, &candidate.cycle))
    {
        // Two products under one purl: the longer cycle, then the product name, decides.
        let better = best.is_none_or(|best| {
            (candidate.cycle.len(), std::cmp::Reverse(&candidate.product))
                > (best.cycle.len(), std::cmp::Reverse(&best.product))
        });
        if better {
            best = Some(candidate);
        }
    }
    match best {
        Some(cycle) => (status(cycle, today), Some(cycle)),
        None => (Status::Unknown, None),
    }
}

/// Past from `eolFrom` on, or when `isEol` has no date; any other matched cycle is supported.
fn status(cycle: &Cycle, today: Date) -> Status {
    let past = match cycle.eol_from {
        Some(from) => from <= today,
        None => cycle.is_eol,
    };
    if past {
        Status::Past
    } else {
        Status::Supported
    }
}

/// The version without its epoch (`N:`) and a leading `v`.
fn release_version(version: &str) -> &str {
    let version = match version.split_once(':') {
        Some((epoch, rest)) if !epoch.is_empty() && epoch.bytes().all(|b| b.is_ascii_digit()) => {
            rest
        }
        _ => version,
    };
    version.strip_prefix('v').unwrap_or(version)
}

/// The version is the cycle, or continues it with `.`, `-`, `+`, `~` or `_`.
fn continues(version: &str, cycle: &str) -> bool {
    version
        .strip_prefix(cycle)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '-', '+', '~', '_']))
}

/// Percent-decoding; an invalid escape stays as it is.
fn decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let escape = (bytes[index] == b'%')
            .then(|| value.get(index + 1..index + 3))
            .flatten()
            .filter(|hex| hex.bytes().all(|b| b.is_ascii_hexdigit()))
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match escape {
            Some(byte) => {
                decoded.push(byte);
                index += 3;
            }
            None => {
                decoded.push(bytes[index]);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

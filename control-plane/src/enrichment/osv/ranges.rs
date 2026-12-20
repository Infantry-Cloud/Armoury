//! The OSV event rules (Story 4.13): whether a `SEMVER` or `ECOSYSTEM` range holds a version, in its
//! ecosystem's order, and a record's verdict on one package; nothing that does not parse is guessed.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

use super::{
    Affected,
    ecosystem::{Ecosystem, Order, Package, Version},
};

/// One range's verdict for a version.
#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The range holds the version; the `fixed` bounds above it.
    Holds(Vec<String>),
    Clear,
    /// A `GIT` or unknown range type, or a version or bound that does not parse.
    NotEvaluated,
}

#[derive(Deserialize)]
struct Range {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    events: Vec<BTreeMap<String, String>>,
}

/// The OSV event rules: sorted by version (`introduced: "0"` lowest), `introduced` <= v affects,
/// `fixed` <= v and `last_affected` < v clear; with limits, v must be below one of them (`*`: none).
pub fn verdict(ecosystem: Ecosystem, version: &str, range: &Value) -> Verdict {
    let Ok(range) = Range::deserialize(range) else {
        return Verdict::NotEvaluated;
    };
    let Some(order) = Order::of(&range.kind, ecosystem) else {
        return Verdict::NotEvaluated;
    };
    let Some(version) = order.parse(version) else {
        return Verdict::NotEvaluated;
    };
    let mut events: Vec<(Option<Version>, &str, &str)> = Vec::new();
    for event in &range.events {
        let Some((kind, bound)) = event.iter().next().filter(|_| event.len() == 1) else {
            return Verdict::NotEvaluated;
        };
        let parsed = match (kind.as_str(), bound.as_str()) {
            ("introduced", "0") | ("limit", "*") => None,
            ("introduced" | "fixed" | "last_affected" | "limit", text) => match order.parse(text) {
                Some(parsed) => Some(parsed),
                None => return Verdict::NotEvaluated,
            },
            _ => return Verdict::NotEvaluated,
        };
        events.push((parsed, kind, bound));
    }
    events.sort_by(|left, right| left.0.cmp(&right.0));
    let mut affected = false;
    for (bound, kind, _) in &events {
        match (*kind, bound) {
            ("introduced", None) => affected = true,
            ("introduced", Some(bound)) if version >= *bound => affected = true,
            ("fixed", Some(bound)) if version >= *bound => affected = false,
            ("last_affected", Some(bound)) if version > *bound => affected = false,
            _ => {}
        }
    }
    let mut limits = events
        .iter()
        .filter(|(_, kind, _)| *kind == "limit")
        .peekable();
    let limited = limits.peek().is_some()
        && !limits.any(|(bound, _, _)| bound.as_ref().is_none_or(|b| version < *b));
    if !affected || limited {
        return Verdict::Clear;
    }
    let fixed = events
        .iter()
        .filter(|(bound, kind, _)| *kind == "fixed" && bound.as_ref().is_some_and(|b| *b > version))
        .map(|(_, _, text)| (*text).to_owned())
        .collect();
    Verdict::Holds(fixed)
}

/// A record's verdict on `package` from its `affected[]`: the fixed bounds of every range that holds
/// it; else not evaluated when it names the package and a range (or only a `versions` list) could not
/// be evaluated; else clear.
pub fn holds(affected: &[Affected], package: &Package) -> Verdict {
    let (mut fixed, mut holds, mut unevaluated) = (Vec::new(), false, false);
    for affected in affected {
        let named = affected.package.as_ref().is_some_and(|named| {
            named.ecosystem == package.ecosystem.osv_name()
                && package.ecosystem.same_name(&named.name, &package.name)
        });
        if !named {
            continue;
        }
        let ranges = affected.ranges.as_ref().and_then(Value::as_array);
        match ranges {
            Some(ranges) if !ranges.is_empty() => {
                for range in ranges {
                    match verdict(package.ecosystem, &package.version, range) {
                        Verdict::Holds(bounds) => {
                            holds = true;
                            fixed.extend(bounds);
                        }
                        Verdict::Clear => {}
                        Verdict::NotEvaluated => unevaluated = true,
                    }
                }
            }
            // Only a `versions` list, which is not stored.
            _ => unevaluated = true,
        }
    }
    match (holds, unevaluated) {
        (true, _) => Verdict::Holds(fixed),
        (false, true) => Verdict::NotEvaluated,
        (false, false) => Verdict::Clear,
    }
}

#[cfg(test)]
mod tests;

//! Packagist's version order: Composer's normalised version (`VersionParser::normalize` of
//! composer/semver 3.6), then PHP's `version_compare`.

/// A part of a normalised version, in the order of `version_compare`: `End` is where a version stops.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Dev,
    Alpha,
    Beta,
    Rc,
    End,
    Patch,
    Number(i64),
}

/// Four numbers, then a stability with its numbers, then `Dev`, and always `End`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(Vec<Part>);

/// Composer's stabilities, each longer text before its own prefix; None is the release itself.
const STABILITIES: [(&str, Option<Part>); 9] = [
    ("stable", None),
    ("beta", Some(Part::Beta)),
    ("b", Some(Part::Beta)),
    ("rc", Some(Part::Rc)),
    ("alpha", Some(Part::Alpha)),
    ("a", Some(Part::Alpha)),
    ("patch", Some(Part::Patch)),
    ("pl", Some(Part::Patch)),
    ("p", Some(Part::Patch)),
];

/// The digits that `text` starts with, as PHP reads them (at most `i64::MAX`), and the rest.
fn number(text: &str) -> Option<(Part, &str)> {
    let end = text
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(text.len());
    let (digits, rest) = text.split_at(end);
    (!digits.is_empty()).then(|| (Part::Number(digits.parse().unwrap_or(i64::MAX)), rest))
}

impl Version {
    /// None for a branch (`dev-main`, `1.x-dev`), a date version (`20230101`) and any text that
    /// Composer refuses.
    pub fn parse(text: &str) -> Option<Self> {
        let text = match text.split_once('+') {
            Some((_, metadata))
                if metadata.is_empty() || metadata.contains(char::is_whitespace) =>
            {
                return None;
            }
            Some((version, _)) => version,
            None => text,
        };
        let lower = text.to_ascii_lowercase();
        // Composer orders `1.0-Stable` before `1.0-dev`: a slip of its own, so not a version here.
        if lower.contains("stable") && !text.contains("stable") {
            return None;
        }
        let text = lower.strip_prefix('v').unwrap_or(&lower);
        let (first, mut rest) = number(text)?;
        // Composer reads a longer first number as a date.
        if text.len() - rest.len() > 5 {
            return None;
        }
        let mut parts = vec![first];
        while let Some((part, after)) = rest.strip_prefix('.').and_then(number)
            && parts.len() < 4
        {
            parts.push(part);
            rest = after;
        }
        parts.resize(4, Part::Number(0));
        parts.extend(modifier(rest)?);
        parts.push(Part::End);
        Some(Self(parts))
    }
}

/// What follows the numbers: a stability with its numbers, then `dev`; None when it is anything else.
fn modifier(text: &str) -> Option<Vec<Part>> {
    let after_separator = text.strip_prefix(['.', '_', '-']).unwrap_or(text);
    let stability = STABILITIES
        .iter()
        .find_map(|(word, part)| Some((part, after_separator.strip_prefix(word)?)));
    let Some((stability, mut rest)) = stability else {
        // The separator may belong to `dev` or stand alone (`1.0-dev`, `1.0--dev`, `1.0.`).
        return dev(after_separator);
    };
    let mut numbers = Vec::new();
    while let Some((part, after)) = number(rest.strip_prefix(['.', '-']).unwrap_or(rest)) {
        numbers.push(part);
        rest = after;
    }
    let dev = dev(rest)?;
    Some(match stability {
        // Composer drops all that follows `stable`.
        None => Vec::new(),
        Some(part) => [vec![part.clone()], numbers, dev].concat(),
    })
}

fn dev(text: &str) -> Option<Vec<Part>> {
    match text.strip_prefix(['.', '-']).unwrap_or(text) {
        "dev" => Some(vec![Part::Dev]),
        _ if text.is_empty() => Some(Vec::new()),
        _ => None,
    }
}

//! RubyGems' version order (`Gem::Version` since RubyGems 3.1): runs of digits and of letters, a letter
//! run before any number, and no zeros at the end of the numbers or of the version.

use std::cmp::Ordering;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Segment {
    Text(String),
    /// Without leading zeros, so a longer number is higher.
    Number(usize, String),
}

/// Its segments as `Gem::Version#canonical_segments`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version(Vec<Segment>);

impl Segment {
    fn new(run: &str) -> Self {
        if run.starts_with(|first: char| first.is_ascii_digit()) {
            let digits = run.trim_start_matches('0');
            Self::Number(digits.len(), digits.to_owned())
        } else {
            Self::Text(run.to_owned())
        }
    }

    fn is_zero(&self) -> bool {
        matches!(self, Self::Number(0, _))
    }
}

fn trim_zeros(segments: &mut Vec<Segment>) {
    while segments.last().is_some_and(Segment::is_zero) {
        segments.pop();
    }
}

impl Version {
    /// None for a text that `Gem::Version` refuses and for one with a `-`: that is a platform
    /// (`1.13.10-java`), which `Gem::Version` would read as a prerelease.
    pub fn parse(text: &str) -> Option<Self> {
        let well_formed = text.split('.').enumerate().all(|(place, part)| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (place > 0 && byte.is_ascii_alphabetic()))
        });
        if !well_formed {
            return None;
        }
        let (mut segments, mut numbers_only) = (Vec::new(), true);
        for part in text.split('.') {
            let runs = part
                .as_bytes()
                .chunk_by(|left, right| left.is_ascii_digit() == right.is_ascii_digit());
            for run in runs {
                let segment = Segment::new(std::str::from_utf8(run).ok()?);
                // The numbers end at the first text: `1.0.a` is `1.a`.
                if numbers_only && matches!(segment, Segment::Text(_)) {
                    trim_zeros(&mut segments);
                    numbers_only = false;
                }
                segments.push(segment);
            }
        }
        trim_zeros(&mut segments);
        Some(Self(segments))
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        let zero = Segment::Number(0, String::new());
        let longest = self.0.len().max(other.0.len());
        (0..longest)
            .map(|place| {
                let left = self.0.get(place).unwrap_or(&zero);
                left.cmp(other.0.get(place).unwrap_or(&zero))
            })
            .find(|order| order.is_ne())
            .unwrap_or(Ordering::Equal)
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

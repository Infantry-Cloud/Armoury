//! The EPSS scores: the gzipped CSV gunzipped and validated whole, else refused.

use std::{collections::HashSet, io::Read};

use flate2::read::MultiGzDecoder;
use jiff::Timestamp;

use super::{Error, is_cve_id, quoted};

/// The download is about 2.8 MB; a larger answer is refused before it is read.
pub const LIMIT: u64 = 64 << 20;
/// The CSV is about 14 MB; a larger one is refused while it unpacks.
pub const UNPACKED_LIMIT: u64 = 512 << 20;
const HEADER: &str = "cve,epss,percentile";

/// Validated scores.
#[derive(Debug, PartialEq)]
pub struct Scores {
    pub model_version: String,
    pub score_date: Timestamp,
    pub rows: Vec<Row>,
}

#[derive(Debug, PartialEq)]
pub struct Row {
    pub cve_id: String,
    /// The `epss` value as published, so the stored numeric is exactly the source's.
    pub value: String,
}

impl Scores {
    /// The snapshot version: the date of `score_date`.
    pub fn version(&self) -> String {
        jiff::tz::Offset::UTC
            .to_datetime(self.score_date)
            .date()
            .to_string()
    }
}

/// Gunzips the whole download, every member of it, at most `limit` bytes; a truncated or corrupt one is refused.
pub fn gunzip(bytes: &[u8], limit: u64) -> Result<Vec<u8>, Error> {
    let mut unpacked = Vec::new();
    MultiGzDecoder::new(bytes)
        .take(limit + 1)
        .read_to_end(&mut unpacked)
        .map_err(|error| Error::Invalid(format!("it does not gunzip: {error}")))?;
    if unpacked.len() as u64 > limit {
        return Err(Error::Invalid(format!(
            "it unpacks to more than {limit} bytes"
        )));
    }
    Ok(unpacked)
}

/// The scores, when line 1 is `#model_version:<v>,score_date:<time>`, line 2 the exact header and
/// each row a unique CVE ID with an `epss` and a `percentile` in [0, 1].
pub fn parse(csv: &[u8]) -> Result<Scores, Error> {
    let refuse = |reason: String| Error::Invalid(reason);
    let text = std::str::from_utf8(csv).map_err(|_| refuse("it is not UTF-8".to_owned()))?;
    let mut lines = text.strip_suffix('\n').unwrap_or(text).split('\n');
    let mut line = || {
        lines
            .next()
            .map(|line| line.strip_suffix('\r').unwrap_or(line))
    };
    let comment = line().unwrap_or_default();
    let (model_version, score_date) = comment
        .strip_prefix("#model_version:")
        .and_then(|rest| rest.split_once(",score_date:"))
        .filter(|(model, _)| !model.trim().is_empty())
        .ok_or_else(|| {
            refuse(format!(
                "its first line {} is not the model comment",
                quoted(comment)
            ))
        })?;
    let score_date: Timestamp = score_date.parse().map_err(|_| {
        refuse(format!(
            "its score_date {} is not a time",
            quoted(score_date)
        ))
    })?;
    let header = line().unwrap_or_default();
    if header != HEADER {
        return Err(refuse(format!(
            "its header {} is not {HEADER:?}",
            quoted(header)
        )));
    }
    let mut seen = HashSet::new();
    let mut rows = Vec::new();
    for (index, row) in std::iter::from_fn(line).enumerate() {
        // Line numbers count from 1, after the comment and the header.
        let number = index + 3;
        let fields: Vec<&str> = row.split(',').collect();
        let [cve_id, value, percentile] = fields.as_slice() else {
            return Err(refuse(format!("line {number} has not three values")));
        };
        if !is_cve_id(cve_id) {
            return Err(refuse(format!(
                "line {number}: {} is not a CVE ID",
                quoted(cve_id)
            )));
        }
        if !probability(value) || !probability(percentile) {
            return Err(refuse(format!(
                "line {number}: {cve_id} has a value outside [0, 1]"
            )));
        }
        if !seen.insert(*cve_id) {
            return Err(refuse(format!("{cve_id} is scored twice")));
        }
        rows.push(Row {
            cve_id: (*cve_id).to_owned(),
            value: (*value).to_owned(),
        });
    }
    if rows.is_empty() {
        return Err(refuse("it has no scores".to_owned()));
    }
    Ok(Scores {
        model_version: model_version.trim().to_owned(),
        score_date,
        rows,
    })
}

/// A number from 0 to 1 in the notations Postgres `numeric` reads exactly; the feed writes small
/// percentiles in exponent form (`4e-05`).
fn probability(value: &str) -> bool {
    let notation = value
        .bytes()
        .next()
        .is_some_and(|byte| byte.is_ascii_digit() || byte == b'.')
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || b".eE+-".contains(&byte));
    notation
        && value
            .parse::<f64>()
            .is_ok_and(|number| (0.0..=1.0).contains(&number))
}

#[cfg(test)]
mod tests;

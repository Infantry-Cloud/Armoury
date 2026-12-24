//! Ranking capability (FR13, ARCH29): the issue order and its explanation in words a person can read.

pub mod order;

use armoury_httpapi::models::{
    FindingOrder, FindingSource, OrderInput, OrderInputName, OrderInputSource, SeverityGroup,
};
use jiff::Timestamp;

/// One input of the order as it was read. Without a `value` the source has none for the issue;
/// without a `version` too, no snapshot of the source is loaded.
#[derive(Clone, Debug, Default)]
pub struct Input {
    pub value: Option<String>,
    /// The ID that the value is for, in its source.
    pub record: Option<String>,
    pub version: Option<String>,
    pub retrieved_at: Option<Timestamp>,
}

/// An issue's place in the order and the inputs that gave it.
#[derive(Clone, Debug)]
pub struct Placed {
    pub group: SeverityGroup,
    pub position: i64,
    pub group_size: i64,
    pub severity: Input,
    /// What found the place that gave the severity.
    pub severity_from: FindingSource,
    /// Its value is the KEV `dateAdded`.
    pub exploited: Input,
    pub epss: Input,
}

/// NOTE: Epic 7 gives a licence issue its own inputs; until then no issue is in Licences.
pub fn explain(placed: Placed) -> FindingOrder {
    let words = format!(
        "{} of {} in {}. {}",
        placed.position,
        placed.group_size,
        group_words(placed.group),
        rule(placed.group)
    );
    let severity_words = severity_words(&placed);
    let severity_source = match placed.severity_from {
        FindingSource::GrypeDb => OrderInputSource::GrypeDb,
        FindingSource::Osv => OrderInputSource::Osv,
    };
    let exploited_words = exploited_words(&placed.exploited);
    let epss_words = epss_words(&placed.epss);
    let inputs = vec![
        input(
            OrderInputName::Severity,
            severity_source,
            placed.severity,
            severity_words,
        ),
        input(
            OrderInputName::Exploited,
            OrderInputSource::Kev,
            placed.exploited,
            exploited_words,
        ),
        input(
            OrderInputName::Epss,
            OrderInputSource::Epss,
            placed.epss,
            epss_words,
        ),
    ];
    FindingOrder::new(
        placed.group,
        placed.position,
        placed.group_size,
        inputs,
        words,
    )
}

fn input(name: OrderInputName, source: OrderInputSource, read: Input, words: String) -> OrderInput {
    let mut input = OrderInput::new(name, source, words);
    input.value = read.value;
    input.record = read.record;
    input.version = read.version;
    input.retrieved_at = read.retrieved_at;
    input
}

/// The group words of the UI (EXPERIENCE Severity groups).
fn group_words(group: SeverityGroup) -> &'static str {
    match group {
        SeverityGroup::Licence => "Licences",
        SeverityGroup::Critical => "Critical",
        SeverityGroup::High => "High",
        SeverityGroup::Medium => "Medium",
        SeverityGroup::Low => "Low",
        SeverityGroup::Negligible => "Negligible",
        SeverityGroup::Unrated => "Not rated yet",
    }
}

fn rule(group: SeverityGroup) -> &'static str {
    match group {
        SeverityGroup::Licence => {
            "Licence violations come first, then warnings. Among equals, the finding in the most places \
             comes first, then the first ID."
        }
        _ => {
            "Actively exploited findings come first, then the highest EPSS value; findings without an EPSS \
             value come last. Among equals, the finding in the most places comes first, then the first ID."
        }
    }
}

fn severity_words(placed: &Placed) -> String {
    match (&placed.severity.value, &placed.severity.record) {
        (Some(_), Some(record)) => format!("{}, from {record}", group_words(placed.group)),
        (Some(_), None) => group_words(placed.group).to_owned(),
        (None, _) => match placed.severity_from {
            FindingSource::GrypeDb => "No severity in the vulnerability data".to_owned(),
            FindingSource::Osv => "No severity in the open source advisory".to_owned(),
        },
    }
}

fn exploited_words(kev: &Input) -> String {
    match (&kev.value, &kev.version) {
        (Some(added), _) => format!("Actively exploited: in the KEV catalogue since {added}"),
        (None, Some(_)) => "Not in the KEV catalogue".to_owned(),
        (None, None) => "No KEV data is loaded".to_owned(),
    }
}

fn epss_words(epss: &Input) -> String {
    match (&epss.value, &epss.record, &epss.version) {
        (Some(value), Some(record), _) => format!("EPSS {value} for {record}"),
        (Some(value), None, _) => format!("EPSS {value}"),
        (None, _, Some(_)) => "No EPSS value for this finding".to_owned(),
        (None, _, None) => "No EPSS data is loaded".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(value: Option<&str>, record: Option<&str>, version: Option<&str>) -> Input {
        Input {
            value: value.map(str::to_owned),
            record: record.map(str::to_owned),
            version: version.map(str::to_owned),
            retrieved_at: None,
        }
    }

    fn placed(group: SeverityGroup, severity: Input, exploited: Input, epss: Input) -> Placed {
        Placed {
            group,
            position: 3,
            group_size: 26,
            severity,
            severity_from: FindingSource::GrypeDb,
            exploited,
            epss,
        }
    }

    fn words(order: &FindingOrder) -> Vec<&str> {
        let inputs = order.inputs.iter().map(|input| input.words.as_str());
        inputs.chain([order.words.as_str()]).collect()
    }

    #[test]
    fn each_input_and_the_place_read_as_words() {
        let order = explain(placed(
            SeverityGroup::High,
            read(Some("high"), Some("GHSA-hrxh-6v49-42gf"), Some("v6.1.10")),
            read(
                Some("2026-12-01"),
                Some("CVE-2026-0042"),
                Some("2026.12.11"),
            ),
            read(Some("0.5"), Some("CVE-2026-0042"), Some("2026-12-11")),
        ));
        assert_eq!(
            words(&order),
            [
                "High, from GHSA-hrxh-6v49-42gf",
                "Actively exploited: in the KEV catalogue since 2026-12-01",
                "EPSS 0.5 for CVE-2026-0042",
                "3 of 26 in High. Actively exploited findings come first, then the highest EPSS \
                 value; findings without an EPSS value come last. Among equals, the finding in the most \
                 places comes first, then the first ID.",
            ]
        );
    }

    #[test]
    fn a_missing_input_says_whether_its_data_is_loaded() {
        let nothing = || read(None, None, None);
        let without = |version| read(None, None, Some(version));
        let mut unrated = placed(
            SeverityGroup::Unrated,
            without("v6.1.10"),
            without("2026.12.11"),
            without("2026-12-11"),
        );
        assert_eq!(
            words(&explain(unrated.clone()))[..3],
            [
                "No severity in the vulnerability data",
                "Not in the KEV catalogue",
                "No EPSS value for this finding",
            ]
        );
        unrated.severity_from = FindingSource::Osv;
        unrated.exploited = nothing();
        unrated.epss = nothing();
        let order = explain(unrated);
        assert_eq!(
            words(&order)[..3],
            [
                "No severity in the open source advisory",
                "No KEV data is loaded",
                "No EPSS data is loaded",
            ]
        );
        assert!(
            order.words.starts_with("3 of 26 in Not rated yet. "),
            "{order:?}"
        );
    }

    #[test]
    fn licences_follow_their_own_rule() {
        let nothing = || read(None, None, None);
        let order = explain(placed(
            SeverityGroup::Licence,
            nothing(),
            nothing(),
            nothing(),
        ));
        assert_eq!(
            order.words,
            "3 of 26 in Licences. Licence violations come first, then warnings. Among equals, the \
             finding in the most places comes first, then the first ID."
        );
    }
}

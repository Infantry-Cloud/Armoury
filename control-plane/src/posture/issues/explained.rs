//! What the order explanation reads from one issue: each input with its record, snapshot and time.

use armoury_httpapi::models::{FindingOrder, FindingSource, SeverityGroup};

use super::{
    group,
    store::{One, Snapshot},
};
use crate::{
    posture::{Error, optional_time, time},
    ranking::{self, Input, Placed},
};

pub fn order(one: &One) -> Result<FindingOrder, Error> {
    let row = &one.row;
    let group = group(row.rank)?;
    let severity_from = row
        .severity_by
        .parse::<FindingSource>()
        .map_err(Error::Source)?;
    let (version, retrieved) = match severity_from {
        FindingSource::GrypeDb => (&row.db_version, row.retrieved_us),
        FindingSource::Osv if row.severity_source.is_some() => {
            (&row.severity_osv_version, row.severity_osv_retrieved_us)
        }
        // Without a severity there is no record of it: the snapshot of the advisory that was read.
        FindingSource::Osv => (&row.osv_version, row.osv_retrieved_us),
    };
    let rated = !matches!(group, SeverityGroup::Licence | SeverityGroup::Unrated);
    let severity = Input {
        value: rated.then(|| group.to_string()),
        record: row.severity_source.clone(),
        version: version.clone(),
        retrieved_at: optional_time(retrieved)?,
    };
    Ok(ranking::explain(Placed {
        group,
        position: one.position,
        group_size: one.group_size,
        severity,
        severity_from,
        exploited: input(&row.kev_added, &row.kev_id, one.kev.as_ref())?,
        epss: input(&row.epss_text, &row.epss_id, one.epss.as_ref())?,
    }))
}

fn input(
    value: &Option<String>,
    record: &Option<String>,
    snapshot: Option<&Snapshot>,
) -> Result<Input, Error> {
    Ok(Input {
        value: value.clone(),
        record: record.clone(),
        version: snapshot.map(|snapshot| snapshot.version.clone()),
        retrieved_at: snapshot
            .map(|snapshot| time(snapshot.retrieved_us))
            .transpose()?,
    })
}

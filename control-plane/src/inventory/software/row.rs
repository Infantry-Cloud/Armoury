//! One list row in contract words: its state as posture decides it, its step from the open jobs,
//! its source host, its issue count and where it runs.

use armoury_httpapi::models::{self, ArtifactState, ArtifactStep};
use uuid::Uuid;

use super::{
    deployment::deployment,
    store::{Job, Row, SBOM_JOB, SCAN_JOB},
};
use crate::{inventory::Error, posture::gap_state};

pub fn jobs_of(jobs: &[Job], id: Uuid) -> Vec<&Job> {
    let id = id.to_string();
    jobs.iter().filter(|job| job.artifact_id == id).collect()
}

/// The step of the open jobs: a running SBOM, a running scan, else one that waits its turn. A
/// checked artifact's retry (a failed recheck) waits too; else a retry shows as the failure.
pub fn step(jobs: &[&Job], checked: bool) -> Option<ArtifactStep> {
    let waiting: &[&str] = if checked {
        &["available", "pending", "scheduled", "retryable"]
    } else {
        &["available", "pending", "scheduled"]
    };
    let any = |kind: Option<&str>, states: &[&str]| {
        jobs.iter().any(|job| {
            kind.is_none_or(|kind| job.kind == kind) && states.contains(&job.state.as_str())
        })
    };
    if any(Some(SBOM_JOB), &["running"]) {
        Some(ArtifactStep::ReadingPackages)
    } else if any(Some(SCAN_JOB), &["running"]) {
        Some(ArtifactStep::CheckingIssues)
    } else if any(None, waiting) {
        Some(ArtifactStep::Waiting)
    } else {
        None
    }
}

/// The state as posture decides it: with a current DB, a `no_database` scan only waits its snooze.
pub fn state(row: &Row, db_present: bool) -> Result<ArtifactState, Error> {
    gap_state(&row.state, db_present)
        .parse()
        .map_err(|value| Error::UnknownValue {
            field: "state",
            value,
        })
}

pub fn host(url: &str) -> String {
    reqwest::Url::parse(url)
        .ok()
        .and_then(|url| {
            let host = url.host_str()?.to_owned();
            Some(match url.port() {
                Some(port) => format!("{host}:{port}"),
                None => host,
            })
        })
        .unwrap_or_else(|| url.to_owned())
}

pub fn item(
    row: Row,
    jobs: &[&Job],
    db_present: bool,
    reported: bool,
) -> Result<models::Artifact, Error> {
    let state = state(&row, db_present)?;
    let deployment = deployment(&row, reported)?;
    let kind = row.kind.parse().map_err(|value| Error::UnknownValue {
        field: "kind",
        value,
    })?;
    let artifact_type = row
        .artifact_type
        .parse()
        .map_err(|value| Error::UnknownValue {
            field: "artifact_type",
            value,
        })?;
    let source = models::ArtifactSource::new(kind, row.connection_id, host(&row.url));
    let mut item = models::Artifact::new(row.id, row.name, artifact_type, source, state);
    item.version = Some(row.version);
    item.step = step(jobs, state == ArtifactState::Checked);
    item.issues = (state == ArtifactState::Checked).then_some(row.issues);
    item.package_count = row.package_count.map(i64::from);
    item.deployment = deployment;
    Ok(item)
}

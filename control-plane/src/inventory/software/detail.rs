//! The detail answer of one artifact: the list fields, its fingerprint and packages, its failure
//! with the retry, its own issue trend, its provenance (sources, coverage, freshness, caveats) and
//! where it runs.

use std::time::Duration;

use armoury_httpapi::models::{self, ArtifactState};

use super::{
    at,
    deployment::Location,
    posture_error,
    row::{item, state},
    store::{Detail, Job, SBOM_JOB, SCAN_JOB},
};
use crate::{
    feeds,
    inventory::Error,
    posture::{freshness, time, trend},
};

/// What the answer needs besides the rows: the current DB and the freshness settings.
pub struct Facts<'a> {
    pub current_db: Option<&'a str>,
    /// The vulnerability data's stale threshold.
    pub db_stale_after: Duration,
    /// The last DB update failed: the vulnerability data is stale, with its reason.
    pub db_failure: Option<feeds::UpdateFailure>,
    pub reenumerate: Duration,
    /// Any cluster agent has reported, so the answer says where it runs.
    pub reported: bool,
    pub end_of_life: EndOfLife,
    /// The Signed result (Story 4.10, D2).
    pub signature: models::ArtifactSignature,
}

/// The end-of-life counts, source and freshness entry (Story 4.9).
pub struct EndOfLife {
    pub counts: Option<super::end_of_life::Counts>,
    pub source: Option<models::ProvenanceSource>,
    pub freshness: models::FreshnessFeed,
}

pub fn answer(
    found: Detail,
    jobs: &[&Job],
    trend: &[trend::Point],
    locations: Option<Vec<Location>>,
    facts: &Facts<'_>,
) -> Result<models::ArtifactDetail, Error> {
    let db_present = facts.current_db.is_some();
    let state = state(&found.row, db_present)?;
    let now = time(found.now_us).map_err(posture_error)?;
    let package_count = found.row.package_count.map(i64::from);
    let mut packages = models::ArtifactPackageCounts::new(package_count.unwrap_or(0));
    if let (Some(count), Some(direct)) = (package_count, found.direct_count) {
        packages.direct = Some(i64::from(direct));
        packages.indirect = Some(count - i64::from(direct));
    }
    let end_of_life = &facts.end_of_life;
    if let Some(counts) = end_of_life.counts {
        packages.past_end_of_life = Some(counts.past);
        packages.no_end_of_life_data = Some(counts.unknown);
    }
    let freshness = vec![
        freshness::vulnerability_db(
            facts.current_db.and_then(feeds::built),
            now,
            facts.db_stale_after,
            facts.db_failure.as_ref(),
        ),
        freshness::sbom_index(at(found.last_success_us)?, now, facts.reenumerate),
        end_of_life.freshness.clone(),
    ];
    let mut sources = sources(&found, state, facts.current_db)?;
    sources.extend(end_of_life.source.clone());
    let mut caveats = found.caveats.clone().unwrap_or_default();
    if end_of_life.counts.is_some() {
        caveats.extend(end_of_life.freshness.caveat.clone());
    }
    let provenance = models::Provenance::new(sources, coverage(&found, state), freshness, caveats);
    let points = trend
        .iter()
        .map(|point| Ok(models::TrendPoint::new(time(point.at_us)?, point.open)))
        .collect::<Result<_, crate::posture::Error>>()?;
    let failure = failure(&found, state, jobs)?;
    let built_at = at(found.built_us)?;
    let last_checked_at = at(found
        .evaluated_us
        .filter(|_| state == ArtifactState::Checked))?;
    let listed = item(found.row, jobs, db_present, facts.reported)?;
    let locations = locations
        .map(|rows| rows.into_iter().map(Location::shown).collect())
        .transpose()?;
    let mut detail = models::ArtifactDetail::new(
        listed.id,
        listed.name,
        listed.r_type,
        listed.source,
        listed.state,
        found.digest,
        found.tags,
        packages,
        points,
        provenance,
        facts.signature.clone(),
    );
    detail.version = listed.version;
    detail.step = listed.step;
    detail.issues = listed.issues;
    detail.package_count = listed.package_count;
    detail.built_at = built_at;
    detail.last_checked_at = last_checked_at;
    detail.failure = failure;
    detail.locations = locations.filter(|_| listed.deployment.is_some());
    detail.deployment = listed.deployment;
    Ok(detail)
}

/// The failed stage's reason and when it first showed; its retryable job gives the attempt and
/// the next run. A checked artifact whose recheck fails keeps its done rows, so River's job tells.
fn failure(
    found: &Detail,
    state: ArtifactState,
    jobs: &[&Job],
) -> Result<Option<models::ArtifactFailure>, Error> {
    if state == ArtifactState::Checked {
        return failed_recheck(jobs);
    }
    if state != ArtifactState::Failed {
        return Ok(None);
    }
    let sbom_failed = found.sbom_status.as_deref() == Some("sbom_failed");
    let (stage, kind, reason, failed_us) = if sbom_failed {
        ("sbom", SBOM_JOB, &found.sbom_reason, found.sbom_failed_us)
    } else {
        ("scan", SCAN_JOB, &found.scan_reason, found.scan_failed_us)
    };
    let (Some(reason), Some(failed)) = (reason, at(failed_us)?) else {
        return Ok(None);
    };
    let mut failure = models::ArtifactFailure::new(stage.to_owned(), reason.clone(), failed);
    if let Some(job) = jobs
        .iter()
        .find(|job| job.kind == kind && job.state == "retryable")
    {
        failure.attempt = Some(job.attempt);
        failure.next_attempt_at = at(Some(job.scheduled_us))?;
    }
    Ok(Some(failure))
}

/// The retryable SBOM job (else the scan job) with River's last error and when it was recorded.
fn failed_recheck(jobs: &[&Job]) -> Result<Option<models::ArtifactFailure>, Error> {
    let retrying = |kind: &str| {
        jobs.iter()
            .find(|job| job.kind == kind && job.state == "retryable")
    };
    let Some((stage, job)) = retrying(SBOM_JOB)
        .map(|job| ("sbom", job))
        .or_else(|| retrying(SCAN_JOB).map(|job| ("scan", job)))
    else {
        return Ok(None);
    };
    let errored = job.errored_at.as_deref().and_then(|at| at.parse().ok());
    let (Some(reason), Some(errored)) = (&job.last_error, errored) else {
        return Ok(None);
    };
    let mut failure = models::ArtifactFailure::new(stage.to_owned(), reason.clone(), errored);
    failure.attempt = Some(job.attempt);
    failure.next_attempt_at = at(Some(job.scheduled_us))?;
    Ok(Some(failure))
}

/// This artifact's tool and DB versions; a count of 1 when it is checked with them.
fn sources(
    found: &Detail,
    state: ArtifactState,
    current_db: Option<&str>,
) -> Result<Vec<models::ProvenanceSource>, Error> {
    let checked = i64::from(state == ArtifactState::Checked);
    let scanned = found.scan_status.as_deref() == Some("done");
    let mut sources = Vec::new();
    let mut add = |name: &str, version: Option<&String>, at_us: Option<i64>| {
        let Some(version) = version else {
            return Ok::<_, Error>(None);
        };
        let mut source = models::ProvenanceSource::new(name.to_owned(), version.clone(), checked);
        source.at = at(at_us)?;
        sources.push(source);
        Ok(Some(()))
    };
    if found.sbom_status.as_deref() == Some("done") {
        add("syft", found.syft_version.as_ref(), found.generated_us)?;
    }
    if scanned {
        add("grype", found.grype_version.as_ref(), found.evaluated_us)?;
        add("grype_db", found.db_version.as_ref(), found.db_activated_us)?;
    }
    for source in &mut sources {
        if source.name == "grype_db" {
            source.current = Some(current_db == Some(source.version.as_str()));
        }
    }
    Ok(sources)
}

/// The coverage of this one artifact: in scope, and its one state.
fn coverage(found: &Detail, state: ArtifactState) -> models::Coverage {
    let is = |wanted: ArtifactState| i64::from(state == wanted);
    models::Coverage::new(
        1,
        i64::from(found.sbom_status.as_deref() == Some("done")),
        is(ArtifactState::Checked),
        is(ArtifactState::Failed),
        is(ArtifactState::Unsupported),
        is(ArtifactState::NoDatabase),
        is(ArtifactState::Waiting),
    )
}

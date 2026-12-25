//! The import's one step: every newer component validated and the Grype DB staged first, then one
//! transaction with each component's online activation, the import row and `feed.bundle.imported`,
//! then the Grype folder renamed into place, as `Feeds::update` does.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::Arc,
};

use jiff::{Timestamp, Unit};
use reqwest::Url;
use serde_json::json;
use tokio::sync::mpsc;

use super::{
    Component, Imported, Outcome, Refusal,
    cve_list::{self, CveDocument},
    plan::{Change, Changes, components},
};
use crate::{
    enrichment::{
        self, Feed, end_of_life, epss, kev, osv,
        records::QUEUED,
        store::{self, Entries, Snapshot},
        update::blocking,
    },
    evidence::{self, Person},
    feeds::{
        self, Feeds, STAGING,
        bundle::{manifest, verify::Verified},
        listing::Candidate,
        update::{prune, record},
    },
    tools::RunFolder,
};

/// A component's source, file and retrieval as its snapshot row records them.
pub(super) struct Source {
    pub url: String,
    pub checksum: String,
    pub retrieved_at: Timestamp,
}

/// The Grype DB imported into a staging cache in the feeds folder, not yet in place.
struct Staged {
    staging: RunFolder,
    cache: PathBuf,
    candidate: Candidate,
    retrieved_at: Timestamp,
}

/// Every newer component, validated; None for an equal one, which is not written.
pub(super) struct Prepared {
    grype: Option<Staged>,
    kev: Option<(kev::Catalogue, Source)>,
    epss: Option<(epss::Scores, Source)>,
    cve: Vec<CveDocument>,
    osv: Option<(osv::Zip, PathBuf, String, Source)>,
    end_of_life: Option<(end_of_life::Dataset, Source)>,
}

/// Validates each newer component (schema, version) and stages the Grype DB; nothing is written.
pub(super) async fn prepare(
    feeds: &Feeds,
    manifest: &manifest::Manifest,
    changes: &Changes,
    extracted: &Path,
) -> Result<Prepared, Refusal> {
    let [grype_db, kev, epss, cve_list, osv, end_of_life] = components(manifest)?;
    let newer = |index: usize| changes.each[index] == Change::Newer;
    let path = |component: &manifest::Component, index: usize| {
        component
            .files
            .get(index)
            .map(|file| extracted.join(&file.path))
            .ok_or_else(|| rejected(&component.name, "it has no file"))
    };
    let grype = match newer(0) {
        true => Some(stage_grype(feeds, grype_db, &path(grype_db, 0)?).await?),
        false => None,
    };
    let kev = match newer(1) {
        true => {
            let bytes = read(&path(kev, 0)?)?;
            let catalogue = blocking(move || kev::parse(&bytes)).await;
            let catalogue = catalogue.map_err(|error| rejected("kev", error))?;
            same_version(kev, &catalogue.version)?;
            Some((catalogue, source(kev, 0)?))
        }
        false => None,
    };
    let epss = match newer(2) {
        true => {
            let bytes = read(&path(epss, 0)?)?;
            let scores =
                blocking(move || epss::parse(&epss::gunzip(&bytes, epss::UNPACKED_LIMIT)?)).await;
            let scores = scores.map_err(|error| rejected("epss", error))?;
            same_version(epss, &scores.version())?;
            Some((scores, source(epss, 0)?))
        }
        false => None,
    };
    let cve = match newer(3) {
        true => cve_list::documents(cve_list, extracted).await?,
        false => Vec::new(),
    };
    let osv = match newer(4) {
        true => {
            let mode = osv.mode.clone().unwrap_or_default();
            let zip = osv::Zip {
                digests: changes.osv.digests.clone(),
                newest: changes.osv.newest,
                read: changes.osv.read,
            };
            Some((zip, path(osv, 0)?, mode, source(osv, 0)?))
        }
        false => None,
    };
    let end_of_life = match newer(5) {
        true => {
            let bytes = read(&path(end_of_life, 0)?)?;
            let dataset = blocking(move || end_of_life::parse(&bytes)).await;
            let dataset = dataset.map_err(|error| rejected("end_of_life", error))?;
            same_version(end_of_life, &dataset.version)?;
            Some((dataset, source(end_of_life, 0)?))
        }
        false => None,
    };
    Ok(Prepared {
        grype,
        kev,
        epss,
        cve,
        osv,
        end_of_life,
    })
}

/// Activates `prepared` in one transaction with the import row and its entry, then puts the Grype
/// DB in place; a failure before the commit writes nothing and removes the staging.
pub(super) async fn activate(
    feeds: &Feeds,
    verified: &Verified,
    prepared: Prepared,
    person: &Person,
) -> Result<Imported, Refusal> {
    let manifest = &verified.manifest;
    let mut outcomes = [Outcome::Unchanged; 6];
    let mut transaction = feeds.pool.begin().await.map_err(sql)?;
    // The bulk writes run before the first ledger append, whose chain lock holds until the commit.
    let mut deferred = evidence::Deferred::default();
    if let Some((catalogue, source)) = &prepared.kev {
        let snapshot = document(
            Feed::Kev,
            source,
            &catalogue.version,
            catalogue.published,
            None,
        );
        let entries = Entries::Kev(&catalogue.entries);
        let activated = store::activate(&mut transaction, &snapshot, &entries, Some(&mut deferred));
        outcomes[1] = written(activated.await)?;
    }
    if let Some((scores, source)) = &prepared.epss {
        let version = scores.version();
        let model = Some(scores.model_version.as_str());
        let snapshot = document(Feed::Epss, source, &version, scores.score_date, model);
        let entries = Entries::Epss(&scores.rows);
        let activated = store::activate(&mut transaction, &snapshot, &entries, Some(&mut deferred));
        outcomes[2] = written(activated.await)?;
    }
    for document in prepared.cve {
        if cve_list::apply(&mut transaction, document, &mut deferred).await? {
            outcomes[3] = Outcome::Activated;
        }
    }
    if let Some((zip, file, mode, source)) = &prepared.osv
        && let Some(newest) = zip.newest
    {
        let wanted: Arc<HashSet<String>> = Arc::new(zip.digests.keys().cloned().collect());
        let (sender, receiver) = mpsc::channel(QUEUED);
        let archive = file.clone();
        let producer = tokio::task::spawn_blocking(move || osv::stream(&archive, &wanted, &sender));
        let snapshot = osv::Snapshot {
            url: &source.url,
            mode,
            digests: &zip.digests,
            newest,
            retrieved_at: source.retrieved_at,
        };
        let activated =
            osv::activate(&mut transaction, &snapshot, receiver, Some(&mut deferred)).await;
        let _ = producer.await;
        outcomes[4] = written(activated)?;
    }
    if let Some((dataset, source)) = &prepared.end_of_life {
        let snapshot = document(
            Feed::EndOfLife,
            source,
            &dataset.version,
            dataset.published,
            None,
        );
        let entries = Entries::EndOfLife(&dataset.rows);
        let activated = store::activate(&mut transaction, &snapshot, &entries, Some(&mut deferred));
        outcomes[5] = written(activated.await)?;
    }
    deferred.append_all(&mut transaction).await.map_err(sql)?;
    if let Some(staged) = &prepared.grype {
        record(&mut transaction, &staged.candidate, staged.retrieved_at)
            .await
            .map_err(grype_refusal)?;
        outcomes[0] = Outcome::Activated;
    }
    let components: Vec<Component> = manifest
        .components
        .iter()
        .zip(outcomes)
        .map(|(component, outcome)| Component {
            name: component.name.clone(),
            version: component.version.clone(),
            outcome,
        })
        .collect();
    let answer = Imported {
        manifest_digest: verified.digest.clone(),
        created_at: manifest.created_at.clone(),
        components,
    };
    record_import(&mut transaction, verified, &answer, person).await?;
    transaction.commit().await.map_err(sql)?;
    if let Some(staged) = prepared.grype {
        let version = &staged.candidate.version;
        // NOTE: a crash before this rename leaves the version recorded without its folder; the
        // same bundle then imports again (Design Notes), as after a Pod restart (DW-86).
        std::fs::rename(&staged.cache, feeds.root.join(version)).map_err(|error| {
            Refusal::Failed(format!("grype_db: putting {version} in place: {error}"))
        })?;
        drop(staged.staging);
        prune(&feeds.root);
    }
    tracing::info!(
        manifest_digest = answer.manifest_digest,
        actor = person.actor,
        "feed bundle imported"
    );
    Ok(answer)
}

/// The import row and `feed.bundle.imported`, in the import's transaction.
async fn record_import(
    transaction: &mut sqlx::PgConnection,
    verified: &Verified,
    answer: &Imported,
    person: &Person,
) -> Result<(), Refusal> {
    let manifest = &verified.manifest;
    let components = json!(answer.components);
    sqlx::query(
        "INSERT INTO feeds.bundle_imports \
         (manifest_digest, created_at, created_by, imported_by, components) \
         VALUES ($1, $2::timestamptz, $3, $4, $5::jsonb)",
    )
    .bind(&verified.digest)
    .bind(&manifest.created_at)
    .bind(&manifest.created_by)
    .bind(&person.actor)
    .bind(components.to_string())
    .execute(&mut *transaction)
    .await
    .map_err(sql)?;
    let fact = evidence::Fact {
        entry_type: "feed.bundle.imported",
        subject: format!("feed_bundle:{}", verified.digest),
        payload: json!({
            "manifest_digest": verified.digest,
            "created_at": manifest.created_at,
            "created_by": manifest.created_by,
            "scope": manifest.scope,
            "components": components,
            "user_name": person.name,
        }),
        payload_digest: None,
        tool_versions: json!({}),
        actor: &person.actor,
    };
    evidence::append(transaction, &fact).await.map_err(sql)?;
    Ok(())
}

/// `grype db import` of the bundle's archive into a staging cache, then its status must be the DB
/// that the manifest names.
async fn stage_grype(
    feeds: &Feeds,
    component: &manifest::Component,
    archive: &Path,
) -> Result<Staged, Refusal> {
    let (schema_version, built) = component
        .version
        .split_once('_')
        .ok_or_else(|| rejected("grype_db", "its version is not <schema>_<built>"))?;
    let file = component
        .files
        .first()
        .ok_or_else(|| rejected("grype_db", "it has no file"))?;
    let candidate = Candidate {
        version: component.version.clone(),
        schema_version: schema_version.to_owned(),
        built: built.to_owned(),
        archive: Url::parse(&component.source)
            .map_err(|error| rejected("grype_db", format!("its source: {error}")))?,
        checksum: file.checksum.clone(),
    };
    let io = |error: std::io::Error| Refusal::Failed(format!("grype_db: the staging: {error}"));
    let staging = RunFolder::create(&feeds.root, STAGING)
        .map_err(|error| Refusal::Failed(format!("grype_db: the staging: {error}")))?;
    let (cache, home) = (staging.path().join("db"), staging.path().join("home"));
    for folder in [&cache, &home] {
        std::fs::create_dir(folder).map_err(io)?;
    }
    feeds
        .import(archive, &cache, &home, &candidate)
        .await
        .map_err(grype_refusal)?;
    Ok(Staged {
        staging,
        cache,
        candidate,
        retrieved_at: retrieved(component)?,
    })
}

fn document<'a>(
    feed: Feed,
    source: &'a Source,
    version: &'a str,
    published: Timestamp,
    model_version: Option<&'a str>,
) -> Snapshot<'a> {
    Snapshot {
        feed,
        url: &source.url,
        version,
        published,
        retrieved_at: source.retrieved_at,
        checksum: &source.checksum,
        model_version,
    }
}

/// The source, file `index`'s checksum and the retrieval time of `component`.
pub(super) fn source(component: &manifest::Component, index: usize) -> Result<Source, Refusal> {
    let file = component
        .files
        .get(index)
        .ok_or_else(|| rejected(&component.name, "it has no file"))?;
    Ok(Source {
        url: component.source.clone(),
        checksum: file.checksum.clone(),
        retrieved_at: retrieved(component)?,
    })
}

/// The component's `retrieved_at`, to the microsecond that the column keeps.
pub(super) fn retrieved(component: &manifest::Component) -> Result<Timestamp, Refusal> {
    let at: Timestamp = component
        .retrieved_at
        .parse()
        .map_err(|_| rejected(&component.name, "its retrieved_at is not a time"))?;
    Ok(at.round(Unit::Microsecond).unwrap_or(at))
}

/// The document's own version must be the one that the manifest names.
pub(super) fn same_version(component: &manifest::Component, version: &str) -> Result<(), Refusal> {
    if version == component.version {
        return Ok(());
    }
    Err(rejected(
        &component.name,
        format!(
            "its document is version {version}, not the manifest's {}",
            component.version
        ),
    ))
}

pub(super) fn read(path: &Path) -> Result<Vec<u8>, Refusal> {
    std::fs::read(path).map_err(|error| Refusal::Failed(format!("{}: {error}", path.display())))
}

fn written<T>(activated: Result<Option<T>, enrichment::Error>) -> Result<Outcome, Refusal> {
    Ok(match written_some(activated)? {
        true => Outcome::Activated,
        false => Outcome::Unchanged,
    })
}

pub(super) fn written_some<T>(
    activated: Result<Option<T>, enrichment::Error>,
) -> Result<bool, Refusal> {
    match activated {
        Ok(found) => Ok(found.is_some()),
        Err(enrichment::Error::Sql(error)) => Err(sql(error)),
        Err(error) => Err(Refusal::Rejected(error.to_string())),
    }
}

/// Grype refusing the archive or reporting another DB is the bundle's fault; the rest is not.
fn grype_refusal(error: feeds::Error) -> Refusal {
    match error {
        feeds::Error::Status(_) | feeds::Error::Download(_) => {
            Refusal::Rejected(format!("grype_db: {error}"))
        }
        feeds::Error::Tool(crate::tools::Error::Exit { code: Some(_), .. }) => {
            Refusal::Rejected(format!("grype_db: {error}"))
        }
        other => Refusal::Failed(format!("grype_db: {other}")),
    }
}

pub(super) fn rejected(name: &str, reason: impl std::fmt::Display) -> Refusal {
    Refusal::Rejected(format!("{name}: {reason}"))
}

pub(super) fn sql(error: sqlx::Error) -> Refusal {
    Refusal::Failed(format!("the database: {error}"))
}

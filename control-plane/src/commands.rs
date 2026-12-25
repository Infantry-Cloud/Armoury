//! The operator commands that wire the same capabilities as the server: `armoury bundle`, `armoury
//! ledger`, and the settings and the signing key that `main.rs` loads the same way.

use crate::{blob, enrichment, evidence, feeds, instance, postgres, signing, tools};

/// Why a command stopped. NOTE: `main.rs` prints an error and its sources, so no text repeats its source.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Refused(String),
    #[error("database settings")]
    Database(#[source] postgres::Error),
    #[error("object store settings")]
    StoreSettings(#[source] blob::Error),
    #[error("object store client")]
    Store(#[source] blob::Error),
    #[error("the signing key: {} is not set", signing::KEY_DIR_SETTING)]
    NoKeyDir,
    #[error("the signing key ({})", signing::KEY_DIR_SETTING)]
    Key(#[source] signing::Error),
    #[error(transparent)]
    Signing(#[from] signing::Error),
    #[error(transparent)]
    Bundle(#[from] feeds::bundle::Error),
    #[error(transparent)]
    Ledger(#[from] evidence::Error),
    #[error(transparent)]
    Instance(#[from] instance::Error),
}

pub fn database() -> Result<postgres::Config, Error> {
    postgres::Config::from_env().map_err(Error::Database)
}

pub fn store() -> Result<blob::Store, Error> {
    blob::Store::new(blob::Config::from_env().map_err(Error::StoreSettings)?).map_err(Error::Store)
}

/// The offline feed bundle commands: `scope` reads the database, `create` and `verify` never do.
pub async fn bundle(args: &[String]) -> Result<(), Error> {
    use feeds::bundle::{self, Command};
    let cosign = || tools::program_from_env("cosign", "ARMOURY_TEST_COSIGN");
    match bundle::parse(args)? {
        Command::Scope { out } => {
            let osv = enrichment::osv_settings_from_env().map_err(Error::Refused)?;
            bundle::export(&database()?.lazy_pool(1), &osv, out.as_deref()).await?;
        }
        Command::Create(request) => {
            let sources = bundle::Sources {
                grype: feeds::Source::from_env().map_err(Error::Refused)?,
                // `create` follows the scope's OSV mode, not this instance's.
                enrichment: enrichment::Source::from_env(enrichment::OsvSettings::default())
                    .map_err(Error::Refused)?,
            };
            let air_gapped = instance::air_gapped_from_env()?;
            let password = std::env::var("COSIGN_PASSWORD").ok();
            let report = bundle::create(&request, air_gapped, password, &sources, cosign());
            print!("{}", report.await?);
        }
        Command::Verify { key, bundle: path } => {
            let cosign = signing::Cosign {
                program: cosign(),
                scratch: std::env::temp_dir(),
            };
            bundle::verify(&cosign, &key, &path).await?;
            println!("{} verifies", path.display());
        }
    }
    Ok(())
}

/// `armoury ledger checkpoint` (one checkpoint job run now) and `armoury ledger record-restore
/// --reason <text>` (after a database restore), run in the control-plane Pod.
pub async fn ledger(args: &[String]) -> Result<(), Error> {
    let reason = match args {
        [command] if command == "checkpoint" => None,
        [command, flag, reason] if command == "record-restore" && flag == "--reason" => {
            Some(reason)
        }
        _ => {
            return Err(Error::Refused(
                "use `armoury ledger checkpoint` or `armoury ledger record-restore --reason <text>`"
                    .to_owned(),
            ));
        }
    };
    let (key, seal) = signing(store()?).await?;
    let checkpoints = evidence::checkpoint::Checkpoints::new(
        database()?.lazy_pool(1),
        seal,
        key,
        evidence::checkpoint::LastFailure::default(),
    );
    let outcome = match reason {
        None => checkpoints.run().await?,
        Some(reason) => checkpoints.record_restore(reason).await?,
    };
    println!("{outcome:?}");
    Ok(())
}

/// The signing key of the mounted Secret and what checkpoint verification trusts.
pub async fn signing(
    store: blob::Store,
) -> Result<(signing::SigningKey, evidence::checkpoint::Seal), Error> {
    let cosign = signing::Cosign {
        program: tools::program_from_env("cosign", "ARMOURY_TEST_COSIGN"),
        scratch: std::env::temp_dir(),
    };
    let previous = signing::previous_from_env()?;
    let dir = std::env::var_os(signing::KEY_DIR_SETTING)
        .filter(|dir| !dir.is_empty())
        .ok_or(Error::NoKeyDir)?;
    let key = signing::SigningKey::load(&cosign, std::path::Path::new(&dir))
        .await
        .map_err(Error::Key)?;
    tracing::info!(signing_key = ?key, previous_keys = previous.len(), "signing key loaded");
    let trust = signing::Trust::new(key.public(), previous);
    Ok((
        key,
        evidence::checkpoint::Seal {
            cosign,
            trust,
            store,
        },
    ))
}

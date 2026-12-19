//! `armoury bundle create`: every source downloaded and validated into a staging folder beside the
//! output, the manifest written and signed with cosign, then one tar file renamed into place.

use std::{
    io::{BufWriter, Read},
    path::{Path, PathBuf},
};

use jiff::tz::Offset;
use sha2::{Digest, Sha256};
use tokio::signal::unix::{SignalKind, signal};

use super::{
    Error,
    manifest::{FORMAT, FORMAT_VERSION, MANIFEST, Manifest, SIGNATURE, ScopeUsed, now, written},
    run_folder,
    scope::{SCOPE_LIMIT, Scope},
    sources::{self, Sources, Stage},
};
use crate::signing::Cosign;

const STAGING: &str = ".armoury-bundle-";
const PROBE: &str = "signing-probe";

/// What `armoury bundle create` was given.
#[derive(Debug, PartialEq, Eq)]
pub struct Create {
    /// A key file from `cosign generate-key-pair` (KMS keys are Story 10.2).
    pub key: String,
    pub scope: Option<PathBuf>,
    pub out: Option<PathBuf>,
}

/// Creates the bundle and gives the report for the operator: the bundle, its size, each component
/// and the command that verifies it. Nothing is left behind on any failure, Ctrl-C or SIGTERM.
pub async fn create(
    request: &Create,
    air_gapped: bool,
    password: Option<String>,
    sources: &Sources,
    cosign: PathBuf,
) -> Result<String, Error> {
    // Dropping the build on a signal drops its staging folder and `.partial` guards.
    tokio::select! {
        built = build(request, air_gapped, password, sources, cosign) => built,
        () = interrupted() => Err(Error::Interrupted),
    }
}

async fn build(
    request: &Create,
    air_gapped: bool,
    password: Option<String>,
    sources: &Sources,
    cosign: PathBuf,
) -> Result<String, Error> {
    if air_gapped {
        return Err(Error::AirGapped);
    }
    let password = password.ok_or(Error::NoPassword)?;
    let scope = request.scope.as_deref().map(read_scope).transpose()?;
    let created_at = now();
    let out = request.out.clone().unwrap_or_else(|| {
        let stamp = Offset::UTC
            .to_datetime(created_at)
            .strftime("%Y%m%dT%H%M%SZ");
        PathBuf::from(format!("armoury-feed-bundle-{stamp}.tar"))
    });
    let at_out = |reason: String| Error::Entry(out.display().to_string(), reason);
    if out.exists() {
        return Err(at_out("it exists already".to_owned()));
    }
    let folder = match out.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    let staging = run_folder(folder, STAGING)
        .map_err(|reason| at_out(format!("the staging folder: {reason}")))?;
    let signer = Cosign {
        program: cosign,
        scratch: staging.path().to_path_buf(),
    };
    // A missing key, a wrong password or no cosign fails here, before the downloads.
    let probe = staging.path().join(PROBE);
    std::fs::write(&probe, PROBE).map_err(|error| at_out(error.to_string()))?;
    signer
        .sign_blob(
            &request.key,
            &password,
            &probe,
            &probe.with_extension("sigstore.json"),
        )
        .await
        .map_err(Error::Sign)?;
    let stage = Stage {
        root: staging.path(),
    };
    let today = Offset::UTC.to_datetime(created_at).date();
    let enrichment = &sources.enrichment;
    let (scope, scope_used) = scope.unzip();
    let base = scope.as_ref().and_then(Scope::base);
    let components = tokio::try_join!(
        sources::grype_db(&sources.grype, &stage),
        sources::kev(enrichment, &stage),
        sources::epss(enrichment, &stage),
        sources::cve_list(enrichment, base, today, &stage),
        sources::osv(enrichment, scope.as_ref(), created_at, &stage),
        sources::end_of_life(enrichment, &stage),
    )?;
    let manifest = Manifest {
        format: FORMAT.to_owned(),
        format_version: FORMAT_VERSION,
        created_at: created_at.to_string(),
        created_by: format!("armoury {}", env!("CARGO_PKG_VERSION")),
        scope: scope_used,
        components: vec![
            components.0,
            components.1,
            components.2,
            components.3,
            components.4,
            components.5,
        ],
    };
    manifest
        .check()
        .map_err(|reason| Error::Entry(MANIFEST.to_owned(), reason))?;
    let bytes = written(&manifest).map_err(|error| at_out(error.to_string()))?;
    let (manifest_file, signature) = (
        staging.path().join(MANIFEST),
        staging.path().join(SIGNATURE),
    );
    std::fs::write(&manifest_file, bytes).map_err(|error| at_out(error.to_string()))?;
    signer
        .sign_blob(&request.key, &password, &manifest_file, &signature)
        .await
        .map_err(Error::Sign)?;
    let paths: Vec<String> = manifest.files().map(|file| file.path.clone()).collect();
    let (root, mtime) = (staging.path().to_path_buf(), created_at.as_second());
    let size = publish(&out, move |into| write_tar(into, &root, &paths, mtime))
        .await
        .map_err(at_out)?;
    drop(staging);
    Ok(report(&manifest, &out, size, &request.key))
}

/// The scope manifest at `path`, strictly read, and what the bundle manifest records of it.
pub(super) fn read_scope(path: &Path) -> Result<(Scope, ScopeUsed), Error> {
    let refuse = |reason: String| Error::Scope(path.display().to_string(), reason);
    let file = std::fs::File::open(path).map_err(|error| refuse(error.to_string()))?;
    let mut bytes = Vec::new();
    file.take(SCOPE_LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| refuse(error.to_string()))?;
    if bytes.len() as u64 > SCOPE_LIMIT {
        return Err(refuse(format!("it is larger than {SCOPE_LIMIT} bytes")));
    }
    let scope = Scope::parse(&bytes).map_err(refuse)?;
    let used = ScopeUsed {
        checksum: format!("sha256:{}", hex::encode(Sha256::digest(&bytes))),
        osv_mode: scope.osv_mode.clone(),
        cve_list_base: scope.cve_list_base.clone(),
    };
    Ok((scope, used))
}

/// Writes the bundle to `<out>.partial` with `write`, then renames it to `out`; gives its size, or
/// the reason. A failed write, or a dropped future on a signal, leaves neither file.
pub(super) async fn publish<W>(out: &Path, write: W) -> Result<u64, String>
where
    W: FnOnce(&Path) -> std::io::Result<u64> + Send + 'static,
{
    let mut partial = Partial {
        path: PathBuf::from(format!("{}.partial", out.display())),
        kept: false,
    };
    let into = partial.path.clone();
    let size = tokio::task::spawn_blocking(move || write(&into))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| format!("writing the bundle failed: {error}"))?;
    std::fs::rename(&partial.path, out).map_err(|error| error.to_string())?;
    partial.kept = true;
    Ok(size)
}

/// The `.partial` file, removed on drop unless it became the bundle.
struct Partial {
    path: PathBuf,
    kept: bool,
}

impl Drop for Partial {
    fn drop(&mut self) {
        if !self.kept {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// An uncompressed POSIX tar of the manifest, its signature and `paths`, in that order; gives its size.
pub(super) fn write_tar(
    into: &Path,
    root: &Path,
    paths: &[String],
    mtime: i64,
) -> std::io::Result<u64> {
    let mut builder = tar::Builder::new(BufWriter::new(std::fs::File::create(into)?));
    for path in [MANIFEST, SIGNATURE]
        .into_iter()
        .chain(paths.iter().map(String::as_str))
    {
        let file = std::fs::File::open(root.join(path))?;
        builder.append(&header(path, file.metadata()?.len(), mtime)?, file)?;
    }
    let file = builder
        .into_inner()?
        .into_inner()
        .map_err(|error| error.into_error())?;
    file.sync_all()?;
    Ok(file.metadata()?.len())
}

/// The one ustar header of a bundle entry; `verify` requires each header to be byte for byte this.
pub(super) fn header(path: &str, size: u64, mtime: i64) -> std::io::Result<tar::Header> {
    let mut header = tar::Header::new_ustar();
    header.set_path(path)?;
    header.set_size(size);
    header.set_mode(0o644);
    header.set_mtime(u64::try_from(mtime).unwrap_or_default());
    header.set_entry_type(tar::EntryType::Regular);
    header.set_cksum();
    Ok(header)
}

fn report(manifest: &Manifest, out: &Path, size: u64, key: &str) -> String {
    let mut lines = vec![format!("Created {} ({size} bytes)", out.display())];
    for component in &manifest.components {
        lines.push(format!("  {:<11} {}", component.name, component.version));
    }
    let public = key
        .strip_suffix(".key")
        .map_or_else(|| "<public key>".to_owned(), |stem| format!("{stem}.pub"));
    lines.push(String::new());
    lines.push("Verify it offline with:".to_owned());
    lines.push(format!(
        "armoury bundle verify --key {public} {}",
        out.display()
    ));
    lines.join("\n") + "\n"
}

/// Resolves on Ctrl-C or SIGTERM.
/// NOTE: no SIGHUP handler: it would replace the ignore that `nohup` sets and end a long run.
async fn interrupted() {
    let terminate = async {
        match signal(SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        () = terminate => {}
    }
}

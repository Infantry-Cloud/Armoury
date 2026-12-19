//! Story 4.5 helpers: the pinned cosign and operator key pairs, runs of `armoury bundle` with stdout
//! and stderr apart, and a created fleet bundle; `sources` has the stubs, `archive` the tar entries,
//! `import` and `effects` the Story 4.6 import, `resign` a bundle signed again after a change.

pub mod archive;
pub mod effects;
pub mod import;
pub mod resign;
pub mod sources;

use std::{
    fs::File,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use super::{Settings, TestResult, log_path, nanos, read_and_remove, sbom::real_binary, secret};
use sources::{Sources, scope, scope_file};

/// How long one run may take before it is killed as hung; not an assertion.
const RUN_LIMIT: Duration = Duration::from_secs(180);
/// How the one-line reason of a failed run starts on stderr.
const REASON: &str = "armoury bundle: ";

/// A folder of one test, removed at the end; its path has no link, so a printed path equals it.
pub struct Workspace {
    pub path: PathBuf,
}

impl Workspace {
    pub fn create(label: &str) -> TestResult<Self> {
        let path = std::env::temp_dir().join(format!("armoury-bundle-{label}-{}", nanos()));
        std::fs::create_dir_all(&path)?;
        Ok(Self {
            path: path.canonicalize()?,
        })
    }

    /// A new, empty folder `name` in it.
    pub fn folder(&self, name: &str) -> TestResult<PathBuf> {
        let folder = self.path.join(name);
        std::fs::create_dir_all(&folder)?;
        Ok(folder)
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// The names in `folder`, sorted.
pub fn listed(folder: &Path) -> TestResult<Vec<String>> {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        names.push(entry?.file_name().to_string_lossy().into_owned());
    }
    names.sort();
    Ok(names)
}

/// The pinned cosign that `mise.toml` installs (the real file, not a shim).
pub fn cosign() -> TestResult<PathBuf> {
    real_binary("cosign")
}

/// An operator key pair from `cosign generate-key-pair`; the password is made at run time.
pub struct KeyPair {
    pub private: PathBuf,
    pub public: PathBuf,
    pub password: String,
}

impl KeyPair {
    /// `<name>.key` and `<name>.pub` in `folder`, the key encrypted with `password`.
    pub fn generate(folder: &Path, name: &str, password: &str) -> TestResult<Self> {
        let output = Command::new(cosign()?)
            .env_clear()
            .env("HOME", folder)
            .env("COSIGN_PASSWORD", password)
            .current_dir(folder)
            .args(["generate-key-pair", "--output-key-prefix", name])
            .stdin(Stdio::null())
            .output()?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("cosign generate-key-pair: {stderr}").into());
        }
        Ok(Self {
            private: folder.join(format!("{name}.key")),
            public: folder.join(format!("{name}.pub")),
            password: password.to_owned(),
        })
    }
}

/// The whole environment of a run that only verifies: where `cosign` is, and nothing else.
pub fn cosign_only(cosign: &Path) -> [(String, String); 1] {
    [(
        "ARMOURY_TEST_COSIGN".to_owned(),
        cosign.display().to_string(),
    )]
}

/// `env` with `name` set to `value`, or removed.
pub fn with(env: &[(String, String)], name: &str, value: Option<&str>) -> Vec<(String, String)> {
    let mut env: Vec<_> = env.iter().filter(|(key, _)| key != name).cloned().collect();
    if let Some(value) = value {
        env.push((name.to_owned(), value.to_owned()));
    }
    env
}

/// A finished `armoury bundle` run.
#[derive(Debug)]
pub struct Run {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl Run {
    /// True when the run refused by itself: exit 1, not a panic (101) and not a signal.
    pub fn refused(&self) -> bool {
        self.code == Some(1)
    }

    /// The reason lines on stderr, without their `armoury bundle: ` start; the log lines are not among them.
    pub fn reasons(&self) -> Vec<&str> {
        self.stderr
            .lines()
            .filter_map(|line| line.strip_prefix(REASON))
            .collect()
    }

    /// True when stderr has exactly one reason line and it holds every part.
    pub fn reason_holds(&self, parts: &[&str]) -> bool {
        matches!(self.reasons().as_slice(), [reason] if parts.iter().all(|part| reason.contains(part)))
    }
}

/// `armoury bundle <args>` in `folder`, with `env` as its whole environment.
pub fn bundle(folder: &Path, args: &[&str], env: &[(String, String)]) -> TestResult<Run> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_armoury"));
    command.env_clear();
    finish(command, folder, args, env)
}

/// `armoury bundle <args>` in `folder` with the database settings of a control plane, and `env`.
pub fn bundle_with_database(
    settings: &Settings,
    folder: &Path,
    args: &[&str],
    env: &[(String, String)],
) -> TestResult<Run> {
    finish(settings.command(), folder, args, env)
}

fn finish(
    mut command: Command,
    folder: &Path,
    args: &[&str],
    env: &[(String, String)],
) -> TestResult<Run> {
    let (out, err) = (log_path("bundle-out"), log_path("bundle-err"));
    let mut child = command
        .arg("bundle")
        .args(args)
        .envs(env.iter().map(|(name, value)| (name, value)))
        .current_dir(folder)
        .stdin(Stdio::null())
        .stdout(File::create(&out)?)
        .stderr(File::create(&err)?)
        .spawn()?;
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if started.elapsed() > RUN_LIMIT {
            child.kill()?;
            child.wait()?;
            let (stdout, stderr) = (read_and_remove(&out), read_and_remove(&err));
            return Err(format!(
                "`armoury bundle {args:?}` did not exit within {RUN_LIMIT:?}:\n{stdout}\n{stderr}"
            )
            .into());
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    Ok(Run {
        code: status.code(),
        stdout: read_and_remove(&out),
        stderr: read_and_remove(&err),
    })
}

/// What an operator has on a connected machine: every source, a key pair and an empty output folder.
pub struct Operator {
    pub work: Workspace,
    pub sources: Sources,
    pub keys: KeyPair,
    /// Where each bundle goes; it holds nothing else.
    pub out: PathBuf,
}

impl Operator {
    pub fn ready(label: &str) -> TestResult<Self> {
        let work = Workspace::create(label)?;
        let keys = KeyPair::generate(&work.folder("keys")?, "operator", &secret())?;
        Ok(Self {
            sources: Sources::published()?,
            keys,
            out: work.folder("out")?,
            work,
        })
    }

    /// The whole environment of `create`: the stub URLs, the cosign path and the key password.
    pub fn env(&self) -> TestResult<Vec<(String, String)>> {
        self.sources.env(&self.keys)
    }

    /// `armoury bundle create --key <key> [--scope <scope>] --out <out>/fleet.tar`; gives that path.
    pub fn create(
        &self,
        scope: Option<&Path>,
        env: &[(String, String)],
    ) -> TestResult<(PathBuf, Run)> {
        let bundle = self.out.join("fleet.tar");
        let (key, out) = (
            self.keys.private.display().to_string(),
            bundle.display().to_string(),
        );
        let scope = scope.map(|scope| scope.display().to_string());
        let mut args = vec!["create", "--key", &key];
        if let Some(scope) = &scope {
            args.extend(["--scope", scope]);
        }
        args.extend(["--out", &out]);
        Ok((bundle, self::bundle(&self.work.path, &args, env)?))
    }

    /// Asserts that `run` refused (exit 1) and left no bundle, `.partial` file or staging folder.
    pub fn assert_nothing_left(&self, run: &Run, what: &str) -> TestResult {
        assert!(run.refused(), "{what}: {:?}\n{}", run.code, run.stderr);
        let left = listed(&self.out)?;
        assert!(left.is_empty(), "{what}: the output folder holds {left:?}");
        Ok(())
    }

    /// `armoury bundle verify --key <public> <bundle>`: its environment is the cosign path only.
    pub fn verify(&self, public: &Path, bundle: &Path) -> TestResult<Run> {
        let (public, bundle) = (public.display().to_string(), bundle.display().to_string());
        self::bundle(
            &self.work.path,
            &["verify", "--key", &public, &bundle],
            &cosign_only(&cosign()?),
        )
    }
}

/// A created fleet bundle, from a scope whose CVE List base is two days old.
pub struct Fleet {
    pub operator: Operator,
    pub scope_checksum: String,
    pub bundle: PathBuf,
    pub run: Run,
}

impl Fleet {
    pub fn create(label: &str) -> TestResult<Self> {
        let operator = Operator::ready(label)?;
        let env = operator.env()?;
        Self::create_with(operator, &env)
    }

    /// The bundle of `operator` with `env`; an error when `create` does not exit with 0.
    pub fn create_with(operator: Operator, env: &[(String, String)]) -> TestResult<Self> {
        let scope = scope(operator.sources.day(2)?);
        let (scope, scope_checksum) = scope_file(&operator.work.path, "scope.json", &scope)?;
        let (bundle, run) = operator.create(Some(&scope), env)?;
        if run.code != Some(0) {
            return Err(format!("bundle create: {:?}\n{}", run.code, run.stderr).into());
        }
        Ok(Self {
            operator,
            scope_checksum,
            bundle,
            run,
        })
    }

    /// Verifies `bundle` with the operator's public key.
    pub fn verify(&self, bundle: &Path) -> TestResult<Run> {
        self.operator.verify(&self.operator.keys.public, bundle)
    }
}

//! Runs the built `armoury` binary as a black box for the acceptance tests of Stories 1.2 to 3.2.
//!
//! The tests set only the `ARMOURY_*` variables below, so these names are the binary's configuration.
// NOTE: each test binary uses a different part of this module.
#![allow(dead_code)]

pub mod agent_identity;
pub mod agent_messages;
pub mod agent_operator;
pub mod agent_poll;
pub mod agent_port;
pub mod agent_raw;
pub mod agent_stream;
pub mod auth;
pub mod bundle;
pub mod checkpoints;
pub mod clusters;
pub mod connections;
pub mod database;
pub mod deployment;
pub mod end_of_life;
pub mod enrichment_stub;
pub mod evidence;
pub mod evidence_search;
pub mod exit;
pub mod feed_archives;
pub mod feed_stub;
pub mod feeds;
pub mod file_feed;
pub mod findings;
pub mod form;
pub mod grype_listing;
pub mod http;
pub mod idp;
pub mod onboarding;
pub mod osv;
pub mod posture;
pub mod provider_stub;
pub mod records_stub;
pub mod records_zip;
pub mod reeval;
pub mod registry_image;
pub mod registry_push;
pub mod registry_stub;
pub mod running;
pub mod s3_stub;
pub mod sbom;
pub mod scan;
pub mod signatures;
pub mod software;
pub mod tls_capture;

use std::{
    error::Error,
    fs::File,
    hash::{BuildHasher, Hasher, RandomState},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub use exit::Finished;
use exit::{read_and_remove, run_to_exit};
pub use http::Response;

pub type TestResult<T = ()> = Result<T, Box<dyn Error + Send + Sync>>;

/// A listing URL on port 1, which refuses every connection.
pub const NO_GRYPE_DB_LISTING: &str = "http://127.0.0.1:1/databases/v6/latest.json";
pub const S3_ACCESS_KEY_ID: &str = "armourytestkey";
pub const BUCKET: &str = "armoury";
/// The bootstrap admin username (Helm default `global.auth.bootstrapAdmin.username`).
pub const ADMIN: &str = "admin";
/// A credential made at run time, so no password is a literal in the source (CodeQL).
pub fn secret() -> String {
    let part = || RandomState::new().build_hasher().finish();
    format!("{:016x}{:016x}", part(), part())
}

/// Everything `armoury` reads from its environment.
#[derive(Clone, Debug)]
pub struct Settings {
    pub db_host: String,
    pub db_port: u16,
    pub db_name: String,
    pub db_user: String,
    pub db_password: String,
    pub db_app_user: String,
    pub s3_endpoint: String,
    pub s3_secret_access_key: String,
    pub air_gapped: bool,
    pub admin_username: String,
    pub admin_password: String,
    /// `ARMOURY_MASTER_KEY` of `serve` (64 characters, as the chart generates).
    pub master_key: String,
    /// Changes to the `serve` environment, applied last: `None` removes the variable.
    pub serve_env: Vec<(&'static str, Option<String>)>,
}

impl Settings {
    /// Settings whose database port accepts no connection; for tests that need no database.
    pub fn without_database(s3_endpoint: &str) -> TestResult<Self> {
        Ok(Self {
            db_host: Ipv4Addr::LOCALHOST.to_string(),
            db_port: closed_port()?,
            db_name: "armoury".to_owned(),
            db_user: "armoury_app".to_owned(),
            db_password: secret(),
            db_app_user: "armoury_app".to_owned(),
            s3_endpoint: s3_endpoint.to_owned(),
            s3_secret_access_key: secret(),
            air_gapped: false,
            admin_username: ADMIN.to_owned(),
            admin_password: secret(),
            master_key: format!("{}{}", secret(), secret()),
            serve_env: Vec::new(),
        })
    }

    /// The binary with these settings only; nothing leaks in from the caller's environment.
    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_armoury"));
        command
            .env_clear()
            .env("ARMOURY_DB_HOST", &self.db_host)
            .env("ARMOURY_DB_PORT", self.db_port.to_string())
            .env("ARMOURY_DB_NAME", &self.db_name)
            .env("ARMOURY_DB_USER", &self.db_user)
            .env("ARMOURY_DB_PASSWORD", &self.db_password)
            .env("ARMOURY_DB_SSLMODE", "disable")
            .env("ARMOURY_S3_ENDPOINT", &self.s3_endpoint)
            .env("ARMOURY_S3_BUCKET", BUCKET)
            .env("ARMOURY_S3_REGION", "us-east-1")
            .env("ARMOURY_S3_PATH_STYLE", "true")
            .env("ARMOURY_S3_ACCESS_KEY_ID", S3_ACCESS_KEY_ID)
            .env("ARMOURY_S3_SECRET_ACCESS_KEY", &self.s3_secret_access_key)
            .env("ARMOURY_AIR_GAPPED", self.air_gapped.to_string());
        command
    }

    /// A running control plane without a database, with `env` on top of the Helm defaults.
    pub fn serve_without_database(
        s3_endpoint: &str,
        env: Vec<(&'static str, Option<String>)>,
    ) -> TestResult<Server> {
        let mut settings = Self::without_database(s3_endpoint)?;
        settings.serve_env.extend(env);
        settings.serve()
    }

    /// Runs `armoury migrate` to its exit. `timeout` is `ARMOURY_MIGRATE_TIMEOUT` (for example
    /// `3s`); a run that is still alive after `limit` is killed and reported as an error.
    pub fn migrate(&self, timeout: &str, limit: Duration) -> TestResult<Finished> {
        let mut command = self.command();
        command
            .arg("migrate")
            .env("ARMOURY_DB_APP_USER", &self.db_app_user)
            .env("ARMOURY_MIGRATE_TIMEOUT", timeout);
        run_to_exit(command, "migrate", limit)
    }

    /// `armoury serve` on `addr`, with the bootstrap admin, the feeds folder `feeds` and `serve_env`;
    /// other auth settings take the binary's defaults, which must equal the Helm defaults.
    fn serve_command(&self, addr: SocketAddr, feeds: &std::path::Path) -> Command {
        let mut command = self.command();
        command
            .arg("serve")
            .env("ARMOURY_LISTEN_ADDR", addr.to_string())
            // NOTE: port 0, so parallel servers never share the default agent port; `serve_env` sets a known one.
            .env(agent_port::LISTEN_ADDR, "127.0.0.1:0")
            .env("ARMOURY_FEEDS_DIR", feeds)
            // NOTE: a closed port, so no test reaches the real Grype DB listing; `FakeGrype::env` sets a stub.
            .env("ARMOURY_TEST_GRYPE_DB_LISTING", NO_GRYPE_DB_LISTING)
            // NOTE: closed ports, so no test reaches a real enrichment source; the stubs' `env` set one.
            .envs(enrichment_stub::CLOSED)
            .env("ARMOURY_WEB_ROOT", std::env::temp_dir())
            .env("ARMOURY_BOOTSTRAP_ADMIN_USERNAME", &self.admin_username)
            .env("ARMOURY_BOOTSTRAP_ADMIN_PASSWORD", &self.admin_password)
            .env("ARMOURY_MASTER_KEY", &self.master_key)
            .envs(checkpoints::key::harness_env());
        for (name, value) in &self.serve_env {
            match value {
                Some(value) => command.env(name, value),
                None => command.env_remove(name),
            };
        }
        command
    }

    /// Starts the control plane on a free loopback port (`ARMOURY_LISTEN_ADDR`) and waits until
    /// it accepts connections.
    pub fn serve(&self) -> TestResult<Server> {
        let mut attempts = 1;
        loop {
            match self.start() {
                // NOTE: a released port can go to another bind, its own agent port included (port 0).
                Err(error)
                    if attempts < 3 && error.to_string().contains("Address already in use") =>
                {
                    attempts += 1;
                }
                started => return started,
            }
        }
    }

    fn start(&self) -> TestResult<Server> {
        let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, closed_port()?));
        let log = log_path("serve");
        let output = File::create(&log)?;
        // Its own TMPDIR, so the Syft folder sweep at its start never touches another server's run.
        let temp = std::env::temp_dir().join(format!("armoury-serve-tmp-{}", nanos()));
        std::fs::create_dir_all(&temp)?;
        let feeds = temp.join("feeds");
        let mut command = self.serve_command(addr, &feeds);
        if !self.serve_env.iter().any(|(name, _)| *name == "TMPDIR") {
            command.env("TMPDIR", &temp);
        }
        let child = command
            .stdin(Stdio::null())
            .stdout(output.try_clone()?)
            .stderr(output)
            .spawn()?;
        let mut server = Server {
            child,
            log,
            addr,
            temp,
            feeds,
        };
        let started = Instant::now();
        while TcpStream::connect_timeout(&addr, Duration::from_secs(1)).is_err() {
            let exited = server.child.try_wait()?;
            if exited.is_some() || started.elapsed() > Duration::from_secs(30) {
                return Err(format!(
                    "the control plane does not listen on {addr} (exit: {exited:?}):\n{}",
                    server.log()
                )
                .into());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        // Another process may hold the released port: then the child exits and the connect saw that one.
        std::thread::sleep(Duration::from_millis(100));
        if let Some(exited) = server.child.try_wait()? {
            return Err(format!("the control plane exited ({exited}):\n{}", server.log()).into());
        }
        Ok(server)
    }
}

/// A running control plane; dropping it stops the process.
pub struct Server {
    child: Child,
    log: PathBuf,
    pub addr: SocketAddr,
    /// The server's TMPDIR, where its Syft and Grype runs keep their folders.
    pub temp: PathBuf,
    /// The server's `ARMOURY_FEEDS_DIR` (in `temp`), unless `serve_env` sets another.
    pub feeds: PathBuf,
}

impl Server {
    /// Everything the process wrote to stdout and stderr so far.
    pub fn log(&self) -> String {
        std::fs::read_to_string(&self.log).unwrap_or_default()
    }

    /// Stops the process now, for a change that must happen while no control plane runs.
    pub fn stop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_file(&self.log);
        let _ = std::fs::remove_dir_all(&self.temp);
    }
}

/// Polls `check` until it returns true; false when `limit` passes first.
pub fn becomes_true(
    limit: Duration,
    mut check: impl FnMut() -> TestResult<bool>,
) -> TestResult<bool> {
    let started = Instant::now();
    loop {
        if check()? {
            return Ok(true);
        }
        if started.elapsed() > limit {
            return Ok(false);
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// How long a log line may take to show; start-up lines wait for the first pool connections.
/// NOTE: 5 s was too short on a loaded runner (DW-98); every caller expects the line, so a pass is not slower.
const LOG_LINE_WITHIN: Duration = Duration::from_secs(60);

/// True when one log line holds every part; a line can appear a moment after its response.
pub fn logged_line(server: &Server, parts: &[&str]) -> TestResult<bool> {
    becomes_true(LOG_LINE_WITHIN, || {
        Ok(server
            .log()
            .lines()
            .any(|line| parts.iter().all(|part| line.contains(part))))
    })
}

/// Asserts that the log holds none of the secret values of a flow.
pub fn assert_log_holds_none(server: &Server, secrets: &[&str], what: &str) {
    let log = server.log();
    for (position, secret) in secrets.iter().enumerate() {
        if secret.is_empty() {
            continue;
        }
        // The message names the position and masks the value, so a failure prints no secret.
        assert!(
            !log.contains(secret),
            "{what}: the log holds value {position} of the list:\n{}",
            log.replace(secret, "[masked]")
        );
    }
}

/// A loopback port that accepts no connection: bound once, then released.
pub fn closed_port() -> std::io::Result<u16> {
    Ok(TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?
        .local_addr()?
        .port())
}

fn nanos() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos())
}

/// NOTE: a random part too: the macOS clock ticks in microseconds, so parallel tests got one name.
fn log_path(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "armoury-blackbox-{label}-{}-{}-{:016x}.log",
        std::process::id(),
        nanos(),
        RandomState::new().build_hasher().finish()
    ))
}

//! Story 4.10: a served control plane beside a registry stub, the shared start of the signature
//! tests: a fake Syft and Grype (the SBOM and the scan finish at once) and the real cosign.

use serde_json::Value;
use sqlx::PgPool;

use super::super::{
    Server, TestResult,
    connections::{CONNECTIONS, basic, body},
    database::Store,
    registry_stub::{Auth, RegistryStub},
    sbom::FakeSyft,
    scan::{FakeGrype, fake_syft},
    secret,
};

/// The user of the registry stub.
pub const READER: &str = "reader";

pub struct Fleet {
    /// Before `store`: fields drop in this order, and a live server holds the database.
    pub server: Server,
    pub store: Store,
    pub registry: RegistryStub,
    /// The registry password; made at run time, also for a registry that asks for none.
    pub password: String,
    pub admin: String,
    pub analyst: String,
    pub auditor: String,
    auth: Auth,
    _syft: FakeSyft,
    _grype: FakeGrype,
}

impl Fleet {
    /// A control plane with `env` on top of the test defaults, and a registry that asks for
    /// credentials as `auth` says. The registry is no connection yet.
    pub async fn start(
        superuser: &PgPool,
        label: &str,
        auth: Auth,
        env: Vec<(&'static str, Option<String>)>,
    ) -> TestResult<Self> {
        Self::start_in(superuser, label, auth, env, false).await
    }

    /// As `start`, in air-gapped mode when `air_gapped`.
    pub async fn start_in(
        superuser: &PgPool,
        label: &str,
        auth: Auth,
        env: Vec<(&'static str, Option<String>)>,
        air_gapped: bool,
    ) -> TestResult<Self> {
        let mut store = Store::create(superuser, label).await?;
        let (syft, grype) = (fake_syft()?, FakeGrype::new()?);
        store.settings.air_gapped = air_gapped;
        let syft_path = Some(syft.path.display().to_string());
        store
            .settings
            .serve_env
            .push(("ARMOURY_TEST_SYFT", syft_path));
        store.settings.serve_env.extend(grype.env());
        store.settings.serve_env.extend(env);
        let server = store.settings.serve()?;
        let password = secret();
        let registry = RegistryStub::start(auth, READER, &password)?;
        Ok(Self {
            admin: store.session_for("admin").await?,
            analyst: store.session_for("analyst").await?,
            auditor: store.session_for("auditor").await?,
            store,
            server,
            registry,
            password,
            auth,
            _syft: syft,
            _grype: grype,
        })
    }

    /// What a client of the registry signs in with; None for a registry that asks for nothing.
    pub fn credentials(&self) -> Option<(&str, &str)> {
        (self.auth != Auth::Anonymous).then_some((READER, self.password.as_str()))
    }

    /// Adds the registry as a connection and waits for its first enumeration; gives its ID.
    pub fn connect(&self) -> TestResult<String> {
        let saved = self.connection_body();
        let id = self.server.create_connection(&self.admin, &saved)?;
        self.server.wait_for_status(&self.admin, &id, "ok")?;
        Ok(id)
    }

    /// Saves the connection again, so it enumerates once more, and waits for that run.
    pub fn enumerate_again(&self, id: &str) -> TestResult {
        let path = format!("{CONNECTIONS}/{id}");
        let saved = self.connection_body();
        let response = self.server.json_call(&self.admin, "PUT", &path, &saved)?;
        assert_eq!(response.status, 200, "{}", response.body);
        self.server.wait_for_status(&self.admin, id, "ok")?;
        Ok(())
    }

    fn connection_body(&self) -> Value {
        let url = self.registry.url();
        match self.credentials() {
            Some((user, password)) => body(&url, "basic", "catalog", &[], basic(user, password)),
            None => body(&url, "anonymous", "catalog", &[], Value::Null),
        }
    }

    /// Stops the control plane and starts it again with `env` on top of its settings.
    pub fn restart(&mut self, env: Vec<(&'static str, Option<String>)>) -> TestResult {
        self.server.stop();
        self.store.settings.serve_env.extend(env);
        self.server = self.store.settings.serve()?;
        Ok(())
    }
}

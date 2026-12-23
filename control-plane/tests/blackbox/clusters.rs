//! Story 3.1 helpers: the cluster REST calls, the parts of an enrollment token, a served control
//! plane with its agent port, and an enrolled agent.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{AssertSqlSafe, PgConnection, PgPool, query_scalar};

use super::{
    Response, Server, TestResult,
    agent_identity::{AgentKey, Certificate},
    agent_port::{AgentPort, Trust},
    database::Store,
};

pub const CLUSTERS: &str = "/api/v1/clusters";
const TOKEN_PREFIX: &str = "armoury-enroll-v1";

/// `armoury-enroll-v1.<32 random bytes>.<SHA-256 of the CA public key>`, both parts base64url.
#[derive(Clone, Debug)]
pub struct Token {
    pub text: String,
    /// The random part as the token shows it.
    pub random_text: String,
    pub random: Vec<u8>,
    pub ca_fingerprint: Vec<u8>,
}

impl Token {
    pub fn parse(text: &str) -> TestResult<Self> {
        let parts: Vec<&str> = text.split('.').collect();
        let [TOKEN_PREFIX, random, fingerprint] = parts.as_slice() else {
            return Err(format!(
                "not `{TOKEN_PREFIX}.<random>.<fingerprint>`: {} parts",
                parts.len()
            )
            .into());
        };
        Ok(Self {
            text: text.to_owned(),
            random_text: (*random).to_owned(),
            random: URL_SAFE_NO_PAD.decode(random)?,
            ca_fingerprint: URL_SAFE_NO_PAD.decode(fingerprint)?,
        })
    }

    /// SHA-256 of the 32 random bytes, in hex: the only form that the database may hold.
    pub fn hash(&self) -> String {
        hex::encode(Sha256::digest(&self.random))
    }

    /// A token of the same form and CA that no cluster has.
    pub fn unknown(&self) -> String {
        let fingerprint = URL_SAFE_NO_PAD.encode(&self.ca_fingerprint);
        let random = URL_SAFE_NO_PAD.encode(Sha256::digest(&self.random));
        format!("{TOKEN_PREFIX}.{random}.{fingerprint}")
    }
}

/// The answer that creates a token: a `ClusterEnrollment`.
#[derive(Clone, Debug)]
pub struct Enrollment {
    pub cluster: Value,
    pub id: String,
    pub token: Token,
    pub expires_at: jiff::Timestamp,
}

fn enrollment(response: &Response, what: &str) -> TestResult<Enrollment> {
    if response.status != 201 {
        return Err(format!("{what} answered {}: {}", response.status, response.body).into());
    }
    let body = response.json()?;
    let text = |value: &Value, field: &str| -> TestResult<String> {
        let found = value[field].as_str();
        Ok(found
            .ok_or_else(|| format!("{what}: no {field} in {value}"))?
            .to_owned())
    };
    Ok(Enrollment {
        id: text(&body["cluster"], "id")?,
        token: Token::parse(&text(&body, "token")?)?,
        expires_at: text(&body, "expires_at")?.parse()?,
        cluster: body["cluster"].clone(),
    })
}

impl Server {
    /// `createCluster`: a pending cluster and its first token.
    pub fn create_cluster(&self, cookie: &str, name: &str) -> TestResult<Enrollment> {
        let response = self.json_call(cookie, "POST", CLUSTERS, &json!({ "name": name }))?;
        enrollment(&response, "createCluster")
    }

    /// `createClusterEnrollment`: a new token for an existing cluster.
    pub fn new_token(&self, cookie: &str, id: &str) -> TestResult<Enrollment> {
        let path = format!("{CLUSTERS}/{id}/enrollments");
        enrollment(
            &self.json_call(cookie, "POST", &path, &Value::Null)?,
            "createClusterEnrollment",
        )
    }

    /// `revokeCluster`.
    pub fn revoke_cluster(&self, cookie: &str, id: &str) -> TestResult<Response> {
        self.json_call(
            cookie,
            "POST",
            &format!("{CLUSTERS}/{id}/revocations"),
            &Value::Null,
        )
    }

    /// The cluster `id` as `listClusters` shows it.
    pub fn cluster(&self, cookie: &str, id: &str) -> TestResult<Value> {
        let response = self.json_call(cookie, "GET", CLUSTERS, &Value::Null)?;
        assert_eq!(response.status, 200, "listClusters: {}", response.body);
        let list = response.json()?;
        let items = list["items"].as_array().cloned().unwrap_or_default();
        let found = items.into_iter().find(|item| item["id"] == id);
        found.ok_or_else(|| format!("no cluster {id} in {list}").into())
    }
}

/// A served control plane with its agent listener, and an admin session.
pub struct Plane {
    /// Before `store`: fields drop in this order, and a live server holds the database.
    pub server: Server,
    pub store: Store,
    pub port: AgentPort,
    pub admin: String,
}

impl Plane {
    /// Migrates a database and serves with `env` on top of the defaults.
    pub async fn start(
        superuser: &PgPool,
        label: &str,
        env: &[(&'static str, &str)],
    ) -> TestResult<Self> {
        let mut store = Store::create(superuser, label).await?;
        let port = AgentPort::reserve()?;
        store.settings.serve_env = vec![port.env()];
        for (name, value) in env {
            store
                .settings
                .serve_env
                .push((*name, Some((*value).to_owned())));
        }
        let server = store.settings.serve()?;
        port.wait(&server)?;
        let admin = store.session_for("admin").await?;
        Ok(Self {
            store,
            server,
            port,
            admin,
        })
    }

    /// Stops the server and serves again on the same agent address, after `change` to the settings.
    pub fn restart(mut self, change: impl FnOnce(&mut Store)) -> TestResult<Self> {
        drop(self.server);
        change(&mut self.store);
        self.server = self.store.settings.serve()?;
        self.port.wait(&self.server)?;
        Ok(self)
    }

    /// Creates the cluster `name` and enrols an agent with its own new key.
    pub async fn enrolled(&self, name: &str) -> TestResult<Agent> {
        let created = self.server.create_cluster(&self.admin, name)?;
        self.enrol(&created).await
    }

    /// Enrols an agent with the token of `enrollment` and a new key.
    pub async fn enrol(&self, enrollment: &Enrollment) -> TestResult<Agent> {
        let trust = self.port.trust(&enrollment.token.ca_fingerprint).await?;
        let key = AgentKey::generate()?;
        let answer = self
            .port
            .enrol(&trust, &enrollment.token.text, &key.csr()?)
            .await?;
        let identity = answer
            .identity()
            .map_err(|error| format!("{error}\n{}", self.server.log()))?;
        Ok(Agent {
            id: enrollment.id.clone(),
            trust,
            key,
            certificate: Certificate::read(&identity.certificate_der)?,
            certificate_der: identity.certificate_der,
        })
    }
}

/// An enrolled agent: its cluster, what it trusts, its key and its current certificate.
pub struct Agent {
    pub id: String,
    pub trust: Trust,
    pub key: AgentKey,
    pub certificate_der: Vec<u8>,
    pub certificate: Certificate,
}

impl Agent {
    /// What a TLS client presents.
    pub fn identity(&self) -> Option<(&[u8], &AgentKey)> {
        Some((&self.certificate_der, &self.key))
    }
}

/// The entry types of the cluster `id` in the ledger, oldest first.
pub async fn ledger_types(sql: &mut PgConnection, id: &str) -> TestResult<Vec<String>> {
    let statement =
        "SELECT entry_type FROM evidence.ledger WHERE subject = 'cluster:' || $1 ORDER BY seq";
    Ok(query_scalar(statement).bind(id).fetch_all(sql).await?)
}

/// The tables of the `agentgw` schema that hold `value` in the text form of a row.
pub async fn tables_holding(sql: &mut PgConnection, value: &str) -> TestResult<Vec<String>> {
    let tables: Vec<String> = query_scalar(
        "SELECT format('%I.%I', n.nspname, c.relname) FROM pg_class c \
         JOIN pg_namespace n ON n.oid = c.relnamespace \
         WHERE n.nspname = 'agentgw' AND c.relkind IN ('r', 'p') ORDER BY 1",
    )
    .fetch_all(&mut *sql)
    .await?;
    // The search can fail only when it reads the token table.
    assert!(
        tables
            .iter()
            .any(|table| table == "agentgw.enrollment_tokens"),
        "the search reads agentgw.enrollment_tokens: {tables:?}"
    );
    let mut holding = Vec::new();
    for table in tables {
        // The name is `format('%I.%I')` text. `strpos`, not LIKE: base64url text holds `_`.
        let statement =
            format!("SELECT count(*) FROM {table} AS stored WHERE strpos(stored::text, $1) > 0");
        let rows: i64 = query_scalar(AssertSqlSafe(statement))
            .bind(value)
            .fetch_one(&mut *sql)
            .await?;
        if rows > 0 {
            holding.push(table);
        }
    }
    Ok(holding)
}

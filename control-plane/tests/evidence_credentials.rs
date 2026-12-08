//! Story 2.1 AC 6 for each credential type (`test-db` step, served binary, the feed stubs, the
//! provider stub and a stub registry): no feed password, AWS secret key, Google key or exchanged
//! token reaches the ledger or history. The `basic` registry is in `evidence_coverage.rs`.

use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, query, query_scalar};

use crate::blackbox::{
    Server, TestResult, assert_log_holds_none,
    connections::{CONNECTIONS, basic, body},
    database::Store,
    evidence::{Entry, LEDGER, append},
    evidence_search::{CONNECTIONS_HISTORY, evidence_holding},
    feed_archives::{crate_file, go_zip, jar, wheel},
    feed_stub::FeedStub,
    feeds::{feed, served},
    file_feed::{FileFeed, MavenFile},
    provider_stub::{ProviderStub, service_account_key},
    registry_stub::{Auth, RegistryStub, digest},
    scan::{FakeGrype, fake_syft},
    secret,
};

/// Creates the connection, saves it again unchanged, edits it to `rotated` and deletes it; the
/// connection is enumerated after each save.
fn lived_and_deleted(server: &Server, admin: &str, first: &Value, rotated: &Value) -> TestResult {
    let id = server.create_connection(admin, first)?;
    server.wait_for_status(admin, &id, "ok")?;
    let path = format!("{CONNECTIONS}/{id}");
    for saved in [first, rotated] {
        let response = server.json_call(admin, "PUT", &path, saved)?;
        assert_eq!(response.status, 200, "{}", response.body);
        server.wait_for_status(admin, &id, "ok")?;
    }
    let response = server.json_call(admin, "DELETE", &path, &Value::Null)?;
    assert_eq!(response.status, 204, "{}", response.body);
    Ok(())
}

/// Asserts that no value of `secrets` is in the ledger or in a history table, that the ledger has
/// the entries of `connections` such lives, and that the search finds a planted secret.
async fn assert_evidence_holds_none(
    store: &Store,
    connections: i64,
    secrets: &[&str],
) -> TestResult {
    let mut sql = store.sql().await?;
    for (position, secret) in secrets.iter().enumerate() {
        // The message names the position, so a failure prints no secret.
        assert_eq!(
            evidence_holding(&mut sql, secret).await?,
            Vec::<String>::new(),
            "value {position} of the list is in the ledger or in history"
        );
    }
    for (entry_type, expected) in [
        ("connection.created", connections),
        ("connection.updated", 2 * connections),
        ("connection.deleted", connections),
        ("artifact.discovered", connections),
    ] {
        let entries: i64 =
            query_scalar("SELECT count(*) FROM evidence.ledger WHERE entry_type = $1")
                .bind(entry_type)
                .fetch_one(&mut sql)
                .await?;
        assert_eq!(entries, expected, "{entry_type}");
    }
    let history: i64 = query_scalar("SELECT count(*) FROM inventory.connections_history")
        .fetch_one(&mut sql)
        .await?;
    assert!(history >= connections, "each life left history: {history}");
    planted_secret_is_found(store, &mut sql).await
}

/// Control: the search finds a secret that a history row and a ledger entry do hold.
async fn planted_secret_is_found(store: &Store, sql: &mut PgConnection) -> TestResult {
    let planted = secret();
    let mut app = store.database.application().await?;
    query(
        "INSERT INTO inventory.connections (id, url, auth_type, discovery_mode, created_by) \
         VALUES ('00000000-0000-7000-8000-000000000002', $1, 'anonymous', 'catalog', 'test')",
    )
    .bind(format!("https://user:{planted}@registry.example"))
    .execute(&mut app)
    .await?;
    query("UPDATE inventory.connections SET url = 'https://clean.example' WHERE id = '00000000-0000-7000-8000-000000000002'")
        .execute(&mut app)
        .await?;
    let entry = Entry::fact("connection:2", json!({ "secret": planted }));
    append(&mut app, &entry).await?;
    assert_eq!(
        evidence_holding(sql, &planted).await?,
        [LEDGER, CONNECTIONS_HISTORY]
    );
    Ok(())
}

/// The feeds of every kind behind `reader` and `password`, each with one version of one package.
struct Feeds {
    indexed: FeedStub,
    files: FileFeed,
}

impl Feeds {
    fn published(password: &str) -> TestResult<Self> {
        let indexed = FeedStub::start(Some(("reader", password)))?;
        indexed.publish_npm("left-pad", "1.3.0")?;
        indexed.publish_pypi("six", wheel("six", "1.16.0")?);
        let files = FileFeed::start(Some(("reader", password)))?;
        let app = MavenFile::Jar(jar("org.example", "app", "1.0")?);
        files.publish_maven("org.example", "app", "1.0", app);
        files.publish_cargo("time", "0.1.43", crate_file("time", "0.1.43", None)?);
        let module = go_zip("example.com/App", "v1.0.0", &[])?;
        files.publish_go("example.com/App", "v1.0.0", module);
        Ok(Self { indexed, files })
    }

    /// The connection body of the feed `kind` with its one package `entry`.
    fn body(&self, kind: &str, entry: &str, password: &str) -> Value {
        let url = match kind {
            "npm" => self.indexed.npm_url(),
            "pypi" => self.indexed.pypi_url(),
            "maven" => self.files.maven_url(),
            "cargo" => self.files.cargo_url(),
            _ => self.files.go_url(),
        };
        feed(kind, &url, &[entry], basic("reader", password))
    }
}

#[sqlx::test(migrations = false)]
async fn no_feed_password_reaches_ledger_or_history(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "feedsecrets").await?;
    let (grype, syft) = (FakeGrype::new()?, fake_syft()?);
    let server = served(&mut store, &syft.path, &grype, Vec::new())?;
    let admin = store.session_for("admin").await?;
    let (first, rotated) = (secret(), secret());
    // NOTE: a feed stub keeps one password, so the edit moves the feed to a second stub that has
    // the rotated one.
    let (before, after) = (Feeds::published(&first)?, Feeds::published(&rotated)?);
    let kinds = [
        ("npm", "left-pad"),
        ("pypi", "six"),
        ("maven", "org.example:app"),
        ("cargo", "time"),
        ("go", "example.com/App"),
    ];
    for (kind, entry) in kinds {
        let saved = before.body(kind, entry, &first);
        let changed = after.body(kind, entry, &rotated);
        lived_and_deleted(&server, &admin, &saved, &changed)
            .map_err(|error| format!("{kind}: {error}"))?;
    }
    // Also the form a feed may echo: the base64 of a Basic header.
    let header = |password: &str| STANDARD.encode(format!("reader:{password}"));
    let secrets = [&first, &rotated, &header(&first), &header(&rotated)];
    assert_evidence_holds_none(&store, 5, &secrets.map(String::as_str)).await?;
    assert_log_holds_none(&server, &[&first, &rotated], "feed connections");
    Ok(())
}

/// One provider connection: its URL names the provider, and the registry behind it takes the
/// exchanged secret as the password of `registry_user`.
struct ProviderCase<'a> {
    label: &'a str,
    auth_type: &'a str,
    url: &'a str,
    registry_user: &'a str,
    /// The name the provider lists, and the same repository as the registry names it.
    listed: &'a str,
    repository: &'a str,
    /// The provider calls that a save and its enumeration make.
    calls: [&'a str; 2],
    /// The credentials at the create and after the edit, and every secret value in them.
    credentials: [Value; 2],
    secrets: Vec<String>,
}

async fn no_provider_secret_reaches_ledger_or_history(
    superuser: PgPool,
    case: ProviderCase<'_>,
) -> TestResult {
    let mut store = Store::create(&superuser, case.label).await?;
    // The ECR registry password, or the Google access token.
    let exchanged = secret();
    let provider = ProviderStub::start(&exchanged, &[case.listed])?;
    let registry = RegistryStub::start(Auth::Basic, case.registry_user, &exchanged)?;
    registry.repository(case.repository, &[("1", digest('a'))]);
    store.settings.serve_env = provider.env(&registry.url());
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;

    let [first, rotated] = &case.credentials;
    let saved = |credentials: &Value| {
        body(
            case.url,
            case.auth_type,
            "provider",
            &[],
            credentials.clone(),
        )
    };
    lived_and_deleted(&server, &admin, &saved(first), &saved(rotated))?;

    let calls = provider.calls();
    for call in case.calls {
        assert!(calls.iter().any(|made| made == call), "{call} in {calls:?}");
    }
    let pulled = format!("GET /v2/{}/tags/list", case.repository);
    let requests = registry.requests();
    assert!(
        requests.iter().any(|request| request.starts_with(&pulled)),
        "the registry was read with the exchanged secret: {requests:?}"
    );
    let mut secrets: Vec<&str> = case.secrets.iter().map(String::as_str).collect();
    let (ecr_token, header) = (
        provider.ecr_token(),
        STANDARD.encode(format!("{}:{exchanged}", case.registry_user)),
    );
    secrets.extend([exchanged.as_str(), &ecr_token, &header]);
    assert_evidence_holds_none(&store, 1, &secrets).await?;
    assert_log_holds_none(&server, &secrets, case.label);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn no_aws_secret_or_ecr_token_reaches_ledger_or_history(superuser: PgPool) -> TestResult {
    let (first, rotated) = (secret(), secret());
    let keys = |secret: &str| json!({ "access_key_id": "AKIAREADER", "secret_access_key": secret });
    let case = ProviderCase {
        label: "awssecrets",
        auth_type: "aws",
        url: "https://123456789012.dkr.ecr.eu-west-1.amazonaws.com",
        registry_user: "AWS",
        listed: "team/app",
        repository: "team/app",
        calls: ["ecr GetAuthorizationToken", "ecr DescribeRepositories"],
        credentials: [keys(&first), keys(&rotated)],
        secrets: vec![first, rotated],
    };
    no_provider_secret_reaches_ledger_or_history(superuser, case).await
}

#[sqlx::test(migrations = false)]
async fn no_google_key_or_access_token_reaches_ledger_or_history(superuser: PgPool) -> TestResult {
    // A key file is searched for by its key ID and by a part of its private key.
    let (first_id, rotated_id) = (secret(), secret());
    let (first, first_part) = service_account_key(&first_id)?;
    let (rotated, rotated_part) = service_account_key(&rotated_id)?;
    let case = ProviderCase {
        label: "googlesecrets",
        auth_type: "google",
        url: "https://europe-docker.pkg.dev/acme/images",
        registry_user: "oauth2accesstoken",
        listed: "app",
        repository: "acme/images/app",
        calls: ["google token", "google packages"],
        credentials: [
            json!({ "service_account_key": first }),
            json!({ "service_account_key": rotated }),
        ],
        secrets: vec![first_id, rotated_id, first_part, rotated_part],
    };
    no_provider_secret_reaches_ledger_or_history(superuser, case).await
}

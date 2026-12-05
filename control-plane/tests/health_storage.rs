//! Story 2.1 storage health tests (`test-db` step; AC 3, AC 10): `GET /api/v1/health` reports the
//! ledger, history and database size, the headroom against a budget, and its warnings.

mod blackbox;

use blackbox::{
    Server, Settings, TestResult, closed_port,
    database::Store,
    evidence::{
        Entry, FIXTURE_HISTORY, LEDGER, append, clear_of_month_change, drop_months, fixture_table,
    },
    s3_stub::S3Stub,
};
use std::{
    net::{Ipv4Addr, TcpListener},
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use sqlx::{PgPool, query, query_as, query_scalar};

const HEALTH: &str = "/api/v1/health";
const NO_BUDGET: &str = "no budget set — headroom unknown";
const NOT_READABLE: &str = "volume size not readable";
const DATABASE_SIZE: &str = "SELECT pg_database_size(current_database())";
/// The size of the ledger and of every history table (the fixture and inventory ones), as partition sums.
const EVIDENCE_SIZES: &str = "SELECT \
     (SELECT sum(pg_total_relation_size(inhrelid))::bigint FROM pg_inherits WHERE inhparent = 'evidence.ledger'::regclass), \
     (SELECT sum(pg_total_relation_size(i.inhrelid))::bigint FROM pg_inherits i \
        JOIN pg_class c ON c.oid = i.inhparent WHERE c.relname LIKE '%\\_history')";

/// The health report, read with a session cookie.
fn health(server: &Server, cookie: &str) -> TestResult<Value> {
    let response = server.with_session("GET", HEALTH, cookie)?;
    assert_eq!(response.status, 200, "{}", response.body);
    response.json()
}

/// The `code` of every warning; each warning also has a message.
fn warning_codes(report: &Value) -> TestResult<Vec<String>> {
    let warnings = report["warnings"]
        .as_array()
        .ok_or_else(|| format!("`warnings` is a list: {report}"))?;
    warnings
        .iter()
        .map(|warning| {
            let text = |field: &str| warning[field].as_str().filter(|text| !text.is_empty());
            text("code")
                .zip(text("message"))
                .map(|(code, _)| code.to_owned())
                .ok_or_else(|| format!("a warning has a code and a message: {report}").into())
        })
        .collect()
}

/// A kubeconfig whose API server is `127.0.0.1:<port>`.
fn kubeconfig_for(port: u16) -> String {
    format!(
        "apiVersion: v1\nkind: Config\ncurrent-context: closed\n\
         clusters:\n- name: closed\n  cluster:\n    server: http://127.0.0.1:{port}\n\
         contexts:\n- name: closed\n  context:\n    cluster: closed\n    user: nobody\n    namespace: armoury\n\
         users:\n- name: nobody\n  user: {{}}\n"
    )
}

/// Asserts a report without headroom: sizes, `note`, and neither a capacity nor a warning.
async fn assert_sizes_only(store: &Store, report: &Value, note: &str) -> TestResult {
    assert_eq!(report["status"], "ok", "{report}");
    assert_eq!(report["warnings"], json!([]), "{report}");
    let storage = &report["storage"];
    assert_eq!(storage["note"], note, "{report}");
    assert!(storage["capacity_bytes"].is_null(), "{report}");
    assert!(storage["used_percent"].is_null(), "{report}");

    let bytes = |field: &str| {
        storage[field]
            .as_i64()
            .ok_or_else(|| format!("storage.{field} is a number of bytes: {report}"))
    };
    let (ledger, history, database) = (
        bytes("ledger_bytes")?,
        bytes("history_bytes")?,
        bytes("database_bytes")?,
    );
    let mut sql = store.sql().await?;
    let evidence: (i64, i64) = query_as(EVIDENCE_SIZES).fetch_one(&mut sql).await?;
    let measured: i64 = query_scalar(DATABASE_SIZE).fetch_one(&mut sql).await?;
    assert!(ledger > 0, "the ledger has entries: {report}");
    assert!(history > 0, "the history table has versions: {report}");
    assert_eq!(
        (ledger, history),
        evidence,
        "each size is the sum of that table's partitions: {report}"
    );
    assert!(ledger + history <= database, "{report}");
    assert!(
        (measured / 2..=measured * 2).contains(&database),
        "database_bytes is pg_database_size (measured {measured}): {report}"
    );
    Ok(())
}

/// A store with ledger entries and history versions, so that both sizes are above zero.
async fn store_with_evidence(superuser: &PgPool, label: &str) -> TestResult<Store> {
    let store = Store::create(superuser, label).await?;
    fixture_table(&store.database).await?;
    let mut app = store.database.application().await?;
    for number in 0..3 {
        append(&mut app, &Entry::fact("health", json!({"n": number}))).await?;
    }
    query("INSERT INTO fixture.connection (id, name, endpoint) VALUES (1, 'registry', 'https://one.example')")
        .execute(&mut app)
        .await?;
    query("UPDATE fixture.connection SET endpoint = 'https://two.example'")
        .execute(&mut app)
        .await?;
    Ok(store)
}

#[sqlx::test(migrations = false)]
async fn external_without_budget_reports_sizes_only(superuser: PgPool) -> TestResult {
    // The Helm default for an external database: no budget and no volume claim.
    let store = store_with_evidence(&superuser, "nobudget").await?;
    let server = store.settings.serve()?;
    server.get(HEALTH)?.assert_unauthenticated("no session")?;
    // The auditor is the lowest role: every role may read the storage health.
    let auditor = store.session_for("auditor").await?;

    let report = health(&server, &auditor)?;
    assert_sizes_only(&store, &report, NO_BUDGET).await?;

    // The Kubernetes probes stay as they are: public, and without sizes.
    let probe = server.get("/api/v1/healthz")?;
    assert_eq!(probe.status, 200, "{}", probe.body);
    assert_eq!(probe.json()?, json!({"status": "ok"}));
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn external_budget_warns_at_the_threshold(superuser: PgPool) -> TestResult {
    let mut store = store_with_evidence(&superuser, "budget").await?;
    let auditor = store.session_for("auditor").await?;
    let size: i64 = query_scalar(DATABASE_SIZE)
        .fetch_one(&mut store.sql().await?)
        .await?;
    // A budget in KiB of which the database uses `percent` percent.
    let kibibytes = |percent: i64| size / 1024 * 100 / percent;
    let (quarter, most) = (kibibytes(25), kibibytes(90));

    // (case, ARMOURY_DB_BUDGET, its bytes, ARMOURY_DB_HEADROOM_WARN_PERCENT, a warning is due)
    let cases = [
        (
            "a quarter used",
            format!("{quarter}Ki"),
            quarter * 1024,
            None,
            false,
        ),
        (
            "nine tenths used",
            format!("{most}Ki"),
            most * 1024,
            None,
            true,
        ),
        (
            "a budget in bytes",
            (size * 4).to_string(),
            size * 4,
            None,
            false,
        ),
        ("a budget in GiB", "64Gi".to_owned(), 64 << 30, None, false),
        (
            "a quarter used, warning at 20 %",
            format!("{quarter}Ki"),
            quarter * 1024,
            Some("20"),
            true,
        ),
        // NOTE: the size is read once, so the margin leaves room for a database that grows.
        (
            "nine tenths used, warning at 99.5 %",
            format!("{most}Ki"),
            most * 1024,
            Some("99.5"),
            false,
        ),
    ];
    for (what, budget, capacity, threshold, warns) in cases {
        store.settings.serve_env = vec![
            ("ARMOURY_DB_BUDGET", Some(budget)),
            (
                "ARMOURY_DB_HEADROOM_WARN_PERCENT",
                threshold.map(str::to_owned),
            ),
        ];
        let server = store.settings.serve()?;
        let report = health(&server, &auditor)?;
        let storage = &report["storage"];

        assert_eq!(storage["capacity_bytes"], capacity, "{what}: {report}");
        assert!(storage["note"].is_null(), "{what}: {report}");
        let numbers = storage["used_percent"]
            .as_f64()
            .zip(storage["database_bytes"].as_f64());
        let (used, database) =
            numbers.ok_or_else(|| format!("{what}: used_percent and database_bytes: {report}"))?;
        let expected = database * 100.0 / capacity as f64;
        assert!(
            (used - expected).abs() <= 1.0,
            "{what}: used_percent is database_bytes of capacity_bytes ({expected:.1}): {report}"
        );
        let codes = warning_codes(&report)?;
        let expected_codes: &[&str] = if warns { &["headroom"] } else { &[] };
        assert_eq!(codes, expected_codes, "{what}: {report}");
        assert_eq!(
            report["status"],
            if warns { "warning" } else { "ok" },
            "{what}: {report}"
        );
    }
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn unreadable_volume_reports_sizes_only(superuser: PgPool) -> TestResult {
    let mut store = store_with_evidence(&superuser, "novolume").await?;
    let auditor = store.session_for("auditor").await?;
    // The kernel accepts connections to this listener, but nothing answers (a dropping egress policy).
    let silent = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    // Bundled mode names the claim; the Kubernetes API is absent, refuses or never answers (air gap).
    // (case, the API server port in the kubeconfig, the shortest wait that shows a request to it)
    for (what, port, waits) in [
        ("no Kubernetes client", None, Duration::ZERO),
        ("a closed port", Some(closed_port()?), Duration::ZERO),
        (
            "a server that never answers",
            Some(silent.local_addr()?.port()),
            Duration::from_secs(2),
        ),
    ] {
        let kubeconfig = std::env::temp_dir().join(format!(
            "armoury-health-kubeconfig-{}-{}-{}.yaml",
            std::process::id(),
            store.database.name,
            port.unwrap_or_default()
        ));
        if let Some(port) = port {
            std::fs::write(&kubeconfig, kubeconfig_for(port))?;
        }
        store.settings.serve_env = vec![
            (
                "ARMOURY_DB_VOLUME_CLAIM",
                Some("data-armoury-postgres-age-0".to_owned()),
            ),
            (
                "KUBECONFIG",
                Some(kubeconfig.to_string_lossy().into_owned()),
            ),
        ];
        let server = store.settings.serve()?;

        let started = Instant::now();
        let report = health(&server, &auditor);
        let elapsed = started.elapsed();
        let _ = std::fs::remove_file(&kubeconfig);
        // The product waits 3 s; the rest of the 20 s is headroom for a loaded runner.
        assert!(
            (waits..Duration::from_secs(20)).contains(&elapsed),
            "{what}: the report asks the Kubernetes API, if any, and stops waiting: {elapsed:?}"
        );
        assert_sizes_only(&store, &report?, NOT_READABLE).await?;
        assert_eq!(
            server.log().contains("no Kubernetes client"),
            port.is_none(),
            "{what}: the start-up warning names a missing client"
        );
    }
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn warns_when_less_than_one_month_of_partitions_remains(superuser: PgPool) -> TestResult {
    clear_of_month_change(&superuser).await?;
    let store = store_with_evidence(&superuser, "partitions").await?;
    let server = store.settings.serve()?;
    let auditor = store.session_for("auditor").await?;
    let mut sql = store.sql().await?;
    let none = Vec::<String>::new();

    assert_eq!(warning_codes(&health(&server, &auditor)?)?, none);
    // The current month and the next one remain: more than one month.
    let dropped = drop_months(&mut sql, LEDGER, 2).await?;
    assert!(dropped.len() >= 2, "dropped {dropped:?}");
    assert_eq!(warning_codes(&health(&server, &auditor)?)?, none);

    // Only the current month remains: less than one month.
    let dropped = drop_months(&mut sql, LEDGER, 1).await?;
    assert_eq!(dropped.len(), 1, "dropped {dropped:?}");
    let report = health(&server, &auditor)?;
    assert_eq!(warning_codes(&report)?, ["partitions"], "{report}");
    assert_eq!(report["status"], "warning", "{report}");

    // The maintenance step makes the partitions again, and the warning ends.
    query("SELECT evidence.ensure_partitions(3)")
        .execute(&mut store.database.owner().await?)
        .await?;
    let report = health(&server, &auditor)?;
    assert_eq!(warning_codes(&report)?, none, "{report}");
    assert_eq!(report["status"], "ok", "{report}");

    // A history table counts too, and the warning names the table that runs short.
    drop_months(&mut sql, FIXTURE_HISTORY, 1).await?;
    let report = health(&server, &auditor)?;
    assert_eq!(warning_codes(&report)?, ["partitions"], "{report}");
    let message = report["warnings"][0]["message"].as_str();
    assert!(
        message.is_some_and(|text| text.contains(FIXTURE_HISTORY) && !text.contains(LEDGER)),
        "{report}"
    );
    Ok(())
}

#[test]
fn an_invalid_storage_setting_stops_the_start() -> TestResult {
    let object_store = S3Stub::start(true)?;
    // A typing error must not turn the headroom warning off without a message.
    for (name, value) in [
        ("ARMOURY_DB_BUDGET", "64GB"),
        ("ARMOURY_DB_HEADROOM_WARN_PERCENT", "0"),
        ("ARMOURY_DB_HEADROOM_WARN_PERCENT", "150"),
    ] {
        let mut settings = Settings::without_database(&object_store.endpoint())?;
        settings.serve_env.push((name, Some(value.to_owned())));
        let run = settings.serve_to_exit(Duration::from_secs(20))?;
        assert_ne!(run.code, Some(0), "{name}={value}:\n{}", run.output);
        assert!(
            run.output.contains(name),
            "{name}={value}: the message names the setting:\n{}",
            run.output
        );
    }
    Ok(())
}

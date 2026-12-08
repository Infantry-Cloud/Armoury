//! Story 2.11 write tests (`test-db` step, served binary): Check again runs Syft on a `done` SBOM,
//! the scan follows, a waiting scan is due now and the ledger names who asked; a failed recheck
//! shows its failure; Try again makes a failing connection's enumeration due now. Both need analyst.

mod blackbox;

use std::time::Duration;

use base64::{Engine, engine::general_purpose::STANDARD};
use blackbox::{
    TestResult, closed_port,
    database::Store,
    findings::{get, served},
    posture::connection,
    sbom::FakeSyft,
    scan::{FakeGrype, completed_becomes, scan_becomes, served_with_sbom},
};
use serde_json::json;
use sqlx::{PgConnection, query, query_as, query_scalar};

const FAILING: &str = "00000000-0000-7000-8000-0000000000fa";

/// A fake Syft that counts its runs in `calls`: the first prints an SBOM built at `BUILT` with no
/// packages, later ones one built at `REBUILT` where `lib` is a dependency of `app`.
fn counting_syft() -> TestResult<FakeSyft> {
    let sbom = |built: &str, artifacts: serde_json::Value, relationships: serde_json::Value| {
        let config = STANDARD.encode(json!({ "created": built }).to_string());
        json!({
            "descriptor": { "name": "syft", "version": "1.57.2" },
            "source": { "type": "image", "metadata": { "config": config } },
            "artifacts": artifacts,
            "artifactRelationships": relationships,
        })
    };
    let first = sbom(BUILT, json!([]), json!([]));
    let packages = json!([
        { "id": "app", "name": "app", "version": "1.0.0", "type": "npm" },
        { "id": "lib", "name": "lib", "version": "2.0.0", "type": "npm" }
    ]);
    let depends = json!([{ "parent": "lib", "child": "app", "type": "dependency-of" }]);
    let again = sbom(REBUILT, packages, depends);
    let syft = FakeSyft::new("")?;
    let calls = syft.path.with_file_name("calls");
    syft.replace(&format!(
        "echo run >> '{calls}'\nif [ \"$(wc -l < '{calls}')\" -gt 1 ]; then echo '{again}'; \
         else echo '{first}'; fi",
        calls = calls.display()
    ))?;
    Ok(syft)
}

const BUILT: &str = "2026-11-30T08:15:00Z";
const REBUILT: &str = "2026-12-07T10:00:00Z";

fn runs(syft: &FakeSyft) -> usize {
    std::fs::read_to_string(syft.path.with_file_name("calls"))
        .map(|text| text.lines().count())
        .unwrap_or(0)
}

async fn count(sql: &mut PgConnection, entry_type: &str) -> TestResult<i64> {
    Ok(
        query_scalar("SELECT count(*) FROM evidence.ledger WHERE entry_type = $1")
            .bind(entry_type)
            .fetch_one(sql)
            .await?,
    )
}

#[sqlx::test(migrations = false)]
async fn check_again_requeues_and_records_who(superuser: sqlx::PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "check_again").await?;
    let (grype, syft) = (FakeGrype::new()?, counting_syft()?);
    let (server, _registry, artifact) =
        served_with_sbom(&mut store, &grype, &syft, Vec::new()).await?;
    let mut sql = store.sql().await?;
    assert!(
        scan_becomes(&mut sql, &artifact, "done").await?,
        "{}",
        server.log()
    );
    assert_eq!(runs(&syft), 1);
    let auditor = store.session_for("auditor").await?;
    let before = get(&server, &format!("/api/v1/artifacts/{artifact}"), &auditor)?;
    assert_eq!(before["built_at"], BUILT);
    let checks = format!("/api/v1/artifacts/{artifact}/checks");
    let refused = server.with_session("POST", &checks, &auditor)?;
    assert_eq!(refused.status, 403, "{}", refused.body);
    let analyst = store.session_for("analyst").await?;
    let unknown = "/api/v1/artifacts/00000000-0000-7000-8000-999999999999/checks";
    assert_eq!(server.with_session("POST", unknown, &analyst)?.status, 404);

    // A scan that waits its backoff (on a queue the server does not work) is due now after the check.
    query(
        "INSERT INTO river.river_job (args, kind, max_attempts, queue, state, attempt, \
         attempted_at, scheduled_at) VALUES (jsonb_build_object('artifact_id', $1::text), \
         'scan.artifact', 32767, 'test', 'retryable', 2, now(), now() + interval '1 hour')",
    )
    .bind(&artifact)
    .execute(&mut sql)
    .await?;
    let accepted = server.with_session("POST", &checks, &analyst)?;
    assert_eq!(accepted.status, 202, "{}", accepted.body);
    let (state, due): (String, bool) = query_as(
        "SELECT state::text, scheduled_at <= now() FROM river.river_job WHERE queue = 'test'",
    )
    .fetch_one(&mut sql)
    .await?;
    assert_eq!((state.as_str(), due), ("available", true));

    assert!(completed_becomes(&mut sql, 2).await?, "{}", server.log());
    assert_eq!(runs(&syft), 2, "Syft ran again on the done SBOM");
    assert_eq!(count(&mut sql, "sbom.generated").await?, 2);
    let (actor, payload): (String, String) = query_as(
        "SELECT actor, payload::text FROM evidence.ledger \
         WHERE entry_type = 'artifact.check_requested' AND subject = 'artifact:' || $1",
    )
    .bind(&artifact)
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(actor, "user:test#analyst");
    let payload: serde_json::Value = serde_json::from_str(&payload)?;
    assert_eq!(payload["user_name"], "analyst-user");

    let detail = get(&server, &format!("/api/v1/artifacts/{artifact}"), &auditor)?;
    assert_eq!(
        detail["built_at"], REBUILT,
        "the recheck refreshes the build time"
    );
    assert_eq!(
        detail["packages"],
        json!({ "count": 2, "direct": 1, "indirect": 1 })
    );
    let trail = get(
        &server,
        &format!("/api/v1/artifacts/{artifact}/audit-trail"),
        &auditor,
    )?;
    let actors: Vec<&str> = trail["items"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|item| item["actor"].as_str().unwrap_or_default())
        .collect();
    assert!(actors.contains(&"analyst-user"), "{actors:?}");
    Ok(())
}

/// Polls until the artifact's SBOM job has failed `wanted` attempts and waits to retry.
async fn sbom_retries(sql: &mut PgConnection, artifact: &str, wanted: i16) -> TestResult<bool> {
    let started = std::time::Instant::now();
    while started.elapsed() < Duration::from_secs(60) {
        let retrying: bool = query_scalar(
            "SELECT EXISTS (SELECT 1 FROM river.river_job WHERE kind = 'inventory.sbom' \
             AND args->>'artifact_id' = $1 AND state = 'retryable' AND attempt >= $2)",
        )
        .bind(artifact)
        .bind(wanted)
        .fetch_one(&mut *sql)
        .await?;
        if retrying {
            return Ok(true);
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    Ok(false)
}

#[sqlx::test(migrations = false)]
async fn a_failed_recheck_shows_its_failure_and_waits(superuser: sqlx::PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "failed_recheck").await?;
    let (grype, syft) = (FakeGrype::new()?, counting_syft()?);
    let (server, _registry, artifact) =
        served_with_sbom(&mut store, &grype, &syft, Vec::new()).await?;
    let mut sql = store.sql().await?;
    assert!(
        scan_becomes(&mut sql, &artifact, "done").await?,
        "{}",
        server.log()
    );
    syft.replace("echo 'registry said no' >&2\nexit 3")?;
    let analyst = store.session_for("analyst").await?;
    let checks = format!("/api/v1/artifacts/{artifact}/checks");
    assert_eq!(server.with_session("POST", &checks, &analyst)?.status, 202);
    // The failure waits a 1 min backoff, long enough to read it.
    assert!(
        sbom_retries(&mut sql, &artifact, 1).await?,
        "{}",
        server.log()
    );

    let auditor = store.session_for("auditor").await?;
    let detail = get(&server, &format!("/api/v1/artifacts/{artifact}"), &auditor)?;
    assert_eq!(detail["state"], "checked", "the done rows stay");
    let failure = &detail["failure"];
    assert_eq!(failure["stage"], "sbom", "{detail}");
    let reason = failure["reason"].as_str().unwrap_or_default();
    assert!(reason.contains("registry said no"), "{reason}");
    assert_eq!(failure["attempt"], 1);
    assert!(failure["at"].is_string() && failure["next_attempt_at"].is_string());
    assert_eq!(detail["step"], "waiting");
    let list = get(&server, "/api/v1/artifacts", &auditor)?;
    assert_eq!(list["items"][0]["step"], "waiting", "{list}");
    Ok(())
}

/// The attempts of the connection's enumeration job once it waits to retry, if it does.
async fn attempts(sql: &mut PgConnection) -> TestResult<Option<i16>> {
    Ok(query_scalar(
        "SELECT max(attempt) FROM river.river_job WHERE kind = 'inventory.enumerate' \
         AND args->>'connection_id' = $1 AND state = 'retryable'",
    )
    .bind(FAILING)
    .fetch_one(sql)
    .await?)
}

/// Polls until the job has failed `wanted` attempts and waits to retry; false after `within`.
async fn attempts_reach(sql: &mut PgConnection, wanted: i16, within: Duration) -> TestResult<bool> {
    let started = std::time::Instant::now();
    while started.elapsed() < within {
        if attempts(&mut *sql)
            .await?
            .is_some_and(|attempt| attempt >= wanted)
        {
            return Ok(true);
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    Ok(false)
}

#[sqlx::test(migrations = false)]
async fn try_again_makes_the_enumeration_due(superuser: sqlx::PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "try_again").await?;
    let mut sql = store.sql().await?;
    let url = format!("http://127.0.0.1:{}", closed_port()?);
    let failing = "status = 'failing', last_error_code = 'unreachable', \
                   last_error_message = 'refused', last_error_at = now()";
    connection(&mut sql, FAILING, &url, failing).await?;
    let retries = format!("/api/v1/connections/{FAILING}/retries");
    assert_eq!(server.with_session("POST", &retries, &auditor)?.status, 403);
    let analyst = store.session_for("analyst").await?;
    let unknown = "/api/v1/connections/00000000-0000-7000-8000-999999999999/retries";
    assert_eq!(server.with_session("POST", unknown, &analyst)?.status, 404);

    assert_eq!(server.with_session("POST", &retries, &analyst)?.status, 202);
    let first = attempts_reach(&mut sql, 1, Duration::from_secs(60)).await?;
    assert!(first, "{}", server.log());
    // The failed attempt waits a 1 min backoff; Try again makes it due at once.
    assert_eq!(server.with_session("POST", &retries, &analyst)?.status, 202);
    let second = attempts_reach(&mut sql, 2, Duration::from_secs(30)).await?;
    assert!(second, "{}", server.log());
    Ok(())
}

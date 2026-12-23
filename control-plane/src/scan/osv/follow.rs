//! The OSV follower: a tokio task that, after each OSV snapshot activation (online or by bundle), after
//! a mode change and after an upgrade with other rules, evaluates every artifact in scope and records
//! the pass in `scan.osv_runs` and `scan.osv_fleet_evaluated` (NFR5: activation to `finished_at` within
//! the hour).

use std::time::Duration;

use jiff::Timestamp;
use serde_json::json;
use sqlx::{AssertSqlSafe, PgPool};
use uuid::Uuid;

use super::{Evaluated, evaluate, wait_for_scans};
use crate::{
    enrichment::{OsvMode, records::IN_SCOPE},
    evidence,
    inventory::backoff,
    scan::{ACTOR, Error},
};

/// How often the loop looks for a snapshot, mode or rules without a finished pass, as `reeval` does.
const TICK: Duration = Duration::from_secs(30);

/// The version of the evaluation rules (`scan.osv_runs.rules`): add one when a release changes which
/// findings the stored records give, so an upgrade evaluates the fleet again on the same snapshot.
const RULES: i32 = 2;

/// A finished pass, as its ledger entry records it.
#[derive(sqlx::FromRow)]
struct Finished {
    started_us: i64,
    finished_us: i64,
}

/// The loop; a failed pass is started again after a growing backoff.
pub async fn follow(pool: PgPool, mode: OsvMode) {
    let mut failures = 0;
    loop {
        let wait = match pass(&pool, mode).await {
            Ok(()) => {
                failures = 0;
                TICK
            }
            Err(error) => {
                failures += 1;
                let wait = backoff(failures).max(TICK);
                tracing::warn!(%error, retry_in = ?wait, "the OSV evaluation pass failed");
                wait
            }
        };
        tokio::time::sleep(wait).await;
    }
}

/// One pass for the newest OSV snapshot, `mode` and `RULES`, unless the newest finished pass is for all;
/// so `fleet`, then `ids`, then `fleet` again on one snapshot runs three passes.
/// ponytail: each pass reads every artifact in scope; the upgrade path selects them by the
/// snapshot's changed records.
async fn pass(pool: &PgPool, mode: OsvMode) -> Result<(), Error> {
    let newest: Option<(i64, String)> = sqlx::query_as(
        "SELECT id, version FROM enrichment.snapshots WHERE source = 'osv' ORDER BY id DESC LIMIT 1",
    )
    .fetch_optional(pool)
    .await?;
    let Some((snapshot_id, version)) = newest else {
        return Ok(());
    };
    let finished: bool = sqlx::query_scalar(
        "SELECT coalesce((SELECT snapshot_id = $1 AND mode = $2 AND rules = $3 FROM scan.osv_runs \
         WHERE finished_at IS NOT NULL ORDER BY id DESC LIMIT 1), false)",
    )
    .bind(snapshot_id)
    .bind(mode.name())
    .bind(RULES)
    .fetch_one(pool)
    .await?;
    if finished {
        return Ok(());
    }
    // A pass that failed or stopped resumes in its own row, so `started_at` stays its first start.
    let run: i64 = sqlx::query_scalar(
        "WITH open AS (SELECT id FROM scan.osv_runs WHERE snapshot_id = $1 AND mode = $2 \
         AND rules = $3 AND finished_at IS NULL AND id > coalesce((SELECT max(id) FROM scan.osv_runs \
         WHERE finished_at IS NOT NULL), 0) ORDER BY id DESC LIMIT 1), \
         started AS (INSERT INTO scan.osv_runs (snapshot_id, mode, rules, started_at) \
         SELECT $1, $2, $3, now() WHERE NOT EXISTS (SELECT 1 FROM open) RETURNING id) \
         SELECT id FROM open UNION ALL SELECT id FROM started",
    )
    .bind(snapshot_id)
    .bind(mode.name())
    .bind(RULES)
    .fetch_one(pool)
    .await?;
    // A scan that read the records before this snapshot is in the list below once it has committed.
    wait_for_scans(pool).await?;
    // In `ids` mode only the artifacts that still hold OSV findings change.
    let artifacts: Vec<Uuid> = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT sc.artifact_id FROM scan.scans sc JOIN inventory.artifacts a ON a.id = sc.artifact_id \
         WHERE sc.status = 'done' AND {IN_SCOPE} AND ($1 <> 'ids' OR EXISTS (SELECT 1 \
         FROM scan.findings f WHERE f.artifact_id = sc.artifact_id AND f.source = 'osv')) ORDER BY 1"
    )))
    .bind(mode.name())
    .fetch_all(pool)
    .await?;
    let mut total = Evaluated::default();
    for artifact_id in &artifacts {
        let mut transaction = pool.begin().await?;
        let evaluated = evaluate(&mut transaction, *artifact_id, mode).await?;
        transaction.commit().await?;
        total.added += evaluated.added;
        total.removed += evaluated.removed;
        total.not_evaluated += evaluated.not_evaluated;
    }
    let count = |value: usize| i32::try_from(value).unwrap_or(i32::MAX);
    let mut transaction = pool.begin().await?;
    let times: Finished = sqlx::query_as(
        "UPDATE scan.osv_runs SET finished_at = now(), artifacts = $2, added = $3, removed = $4, \
         not_evaluated = $5 WHERE id = $1 RETURNING \
         floor(extract(epoch FROM started_at) * 1000000)::bigint AS started_us, \
         floor(extract(epoch FROM finished_at) * 1000000)::bigint AS finished_us",
    )
    .bind(run)
    .bind(count(artifacts.len()))
    .bind(count(total.added))
    .bind(count(total.removed))
    .bind(count(total.not_evaluated))
    .fetch_one(&mut *transaction)
    .await?;
    let time = |micros: i64| {
        Timestamp::from_microsecond(micros)
            .map(|at| at.to_string())
            .unwrap_or_default()
    };
    let fact = evidence::Fact {
        entry_type: "scan.osv_fleet_evaluated",
        subject: format!("enrichment_snapshot:{snapshot_id}"),
        payload: json!({
            "summary": format!("fleet evaluated against OSV {version}"),
            "snapshot_id": snapshot_id,
            "version": version,
            "mode": mode.name(),
            "rules": RULES,
            "artifacts": artifacts.len(),
            "added": total.added,
            "removed": total.removed,
            "not_evaluated": total.not_evaluated,
            "started_at": time(times.started_us),
            "finished_at": time(times.finished_us),
        }),
        payload_digest: None,
        tool_versions: json!({ "osv": version }),
        actor: ACTOR,
    };
    evidence::append(&mut transaction, &fact).await?;
    transaction.commit().await?;
    tracing::info!(
        snapshot_id,
        version,
        mode = mode.name(),
        rules = RULES,
        artifacts = artifacts.len(),
        added = total.added,
        removed = total.removed,
        not_evaluated = total.not_evaluated,
        "fleet evaluated against OSV"
    );
    Ok(())
}

---
title: 'Story 2.5: Continuous onboarding within one hour'
type: 'feature'
created: '2026-12-06'
status: 'ready-for-dev'
route: 'dispatch'
risk: 'normal'
review_loop_iteration: 0
story_key: '2-5-continuous-onboarding-within-one-hour'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-2-context.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** A connection is enumerated once, at save or edit (Story 2.2). A digest pushed later is never found, a deleted digest stays in the inventory as if present, and nothing reports how much pipeline work waits.

**Approach:** A River periodic job re-enumerates every connection at a Helm-set interval (default 15 min); the existing SBOM and scan jobs then run without a trigger. Enumeration marks digests that are gone as no longer present. A SQL function reports the backlog per stage and a completion estimate for posture (2.9) and metrics (8.x).

## Boundaries & Constraints

**Always:**
- Periodic job `inventory.reenumerate` (queue `inventory`, unique while not finalised) inserts one `Enumerate` per connection in one transaction; the existing per-connection uniqueness skips a connection whose job waits, runs or retries, so its backoff stays. `ARMOURY_REENUMERATE_INTERVAL` (`30s`, `15m`, `1h`; default `15m`; zero or unreadable refuses the start) is the chart value `control-plane.enumeration.interval` (`15m`). The job runs once when a River leader starts (`run_on_start`), then every interval, so a restart never delays discovery past one interval.
- `inventory.artifacts.removed_at` (and its history column) marks "no longer present". An enumeration marks an artifact removed when (a) its repository answers with images and the digest is not among them, or (b) a run reaches its last page without failure (`After::Done`) and the run did not see the artifact's repository with images. A run that fails or reports missing listed repositories marks nothing by (b). Each removal appends `artifact.removed` (payload: id, connection_id, repository, digest) in the same transaction; history keeps the earlier version; SBOM, scan, findings and ledger rows stay.
- A removed digest that is found again gets `removed_at` NULL and a new `artifact.discovered` entry; it gets an SBOM job only when it has no `done` SBOM (unchanged rule).
- A run is identified by a UUID stored with its cursor (`enumeration_progress.run`); a stored cursor without a run restarts from the first page. `inventory.repository_visits` (not evidence) records the repositories with images that each run saw.
- An SBOM job for a removed artifact completes without Syft and without a failure row.
- `scan.backlog()` (SQL, `STABLE`, EXECUTE for the application login only) returns one row per stage `enumeration`, `sbom`, `scan` (River kinds `inventory.enumerate`, `inventory.sbom`, `scan.artifact`): `queued` (available, pending, scheduled), `running`, `failed` (retryable), `completed_recently` (completed in the last 15 min), `estimate` (interval) and `pipeline_estimate` (interval, same on every row).
- `images_found` on a connection counts present artifacts only; its `api/openapi.yaml` description says so.

**Never:**
- No posture, metrics or UI endpoint (Stories 2.9, 8.x); no API to trigger an enumeration; no per-connection interval.
- No delete of an artifact, SBOM, finding, ledger or history row; no history version only because a run saw an artifact again.
- No view over `river.river_job` (a view blocks River's own column migrations); no `unwrap`/`expect` outside tests; no edit of generated code.

**Decisions (unattended, 2026-12-06):**
- The backlog is a database function, not an HTTP endpoint: its consumers (posture 2.9, metrics 8.x) are server code, and a function has no caller-less Rust code.
- Estimate (`ponytail:` naive, checked against ±25 % by Story 2.13): a stage's rate is `completed_recently` divided by the time from the earliest `attempted_at` of those jobs (at most 15 min) to now. `sbom` estimate = (queued + running) / rate; `scan` estimate = (scan queued + running + sbom queued + running) / rate, since each SBOM leads to a scan; 0 with no remaining work; NULL with remaining work and no completion. `enumeration` has no estimate (the work it finds is unknown). `pipeline_estimate` = the larger of the `sbom` and `scan` estimates, NULL when either is NULL. Failed jobs are not remaining work.
- A repository that leaves the scope (dropped from the catalog, or from an edited repository list) marks its artifacts removed: the inventory shows what the connection reaches now.
- Risk `normal`: no authentication, authorisation, identity, signing or tamper-evidence mechanism changes; `flow.json` does not list 2.5.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| New digest pushed | connection `ok`, tick due | artifact, `artifact.discovered`, SBOM `done`, scan `done`, findings | N/A |
| Digest untagged | repo still has other images | `removed_at` set, `artifact.removed` | N/A |
| Repository deleted | gone from catalog | its artifacts removed at the run's end | run fails: nothing marked |
| Digest returns | removed artifact listed again | `removed_at` NULL, `artifact.discovered` | N/A |
| Job still running at tick | enumerate `running` or `retryable` | no second job; backoff kept; one `artifact.discovered` and one SBOM per artifact | N/A |
| SBOM job, artifact removed | job retries a 404 | job completes, Syft not run | N/A |
| Backlog idle | no open jobs | zeros, estimates 0 | N/A |

</frozen-after-approval>

## Code Map

- `control-plane/src/inventory/enumerate.rs::{Enumerator::run, Enumerate, backoff}` -- load the run with the cursor; on `After::Done` the sweep (b) runs in the last repository's transaction.
- `control-plane/src/inventory/enumerate/record.rs::{repository, record_image, cursor, advance}` -- the writes: visit upsert and removal (a) in the transaction with images; `record_image` clears `removed_at` (one statement, a CTE reads the old value); progress rows carry `run`. The removal statements and their ledger entries go to a new `enumerate/removal.rs` (record.rs is 247 lines).
- `control-plane/src/inventory/store/mod.rs:134,184` -- connection create and edit enqueue `Enumerate` (unchanged); edit deletes progress, so the next attempt starts a new run.
- `control-plane/src/inventory/store/row.rs:16` -- `images_found` count.
- `control-plane/src/inventory/sbom/{mod.rs::Generator::generate, store.rs::artifact}` -- the removed check.
- `control-plane/src/main.rs` -- worker and `periodic_job(PeriodicJob::new(IntervalSchedule::new(interval)?, || Reenumerate {}))` on the River builder (riverqueue 0.5.0 `periodic` module; first run after one interval). Keep it about 311 lines: env reading lives in `inventory`.
- `control-plane/src/postgres/migrate.rs::{grant, parse_timeout}` -- grants for `repository_visits` and `scan.backlog()`; reuse `parse_timeout` for the interval.
- `control-plane/migrations/0013_onboarding.sql` -- new, forward-only. `0007` copies history by column name, so a column added to a table and its `_history` works.
- `control-plane/tests/blackbox/{registry_stub.rs,scan.rs::served_with_sbom}` -- stub gains `untag` and `remove_repository`; `served_with_sbom` takes extra env (interval `2s`).
- `control-plane/tests/{connections.rs:82,enumeration.rs:34-45}` -- count every `river.river_job` row; with `run_on_start` they count jobs other than `inventory.reenumerate` (same intent: no job from a refused save).
- `charts/armoury/charts/control-plane/{values.yaml,templates/deployment.yaml}`, `charts/armoury/README.md`, `mise-tasks/check/chart-sbom.test.mjs`.

## Tasks & Acceptance

**Execution:**
- [ ] `control-plane/migrations/0013_onboarding.sql`, `postgres/migrate.rs` -- `removed_at` on artifacts and history; `enumeration_progress.run uuid`; `inventory.repository_visits (connection_id FK cascade, repository, run, PK)` marked not evidence; `scan.backlog()` with PUBLIC EXECUTE revoked; grants -- AC 2, 3
- [ ] new `control-plane/src/inventory/reenumerate.rs` (+ tests) -- `Reenumerate` job, worker, `interval_from_env` -- AC 1
- [ ] `inventory/enumerate.rs`, `enumerate/record.rs`, new `enumerate/removal.rs` -- run id, visits, removal (a) and (b), return of a digest, ledger entries -- AC 3
- [ ] `inventory/sbom/{mod.rs,store.rs}`, `inventory/store/row.rs`, `api/openapi.yaml` + `mise run gen:api` -- removed artifact ends its SBOM job; `images_found` present only -- AC 3
- [ ] `control-plane/src/main.rs`, `inventory/mod.rs` -- wiring -- AC 1
- [ ] `charts/armoury/` -- value, env, README line; chart test -- AC 1
- [ ] tests (AC-to-test), `AGENTS.md` layout line for `inventory/`

**Deferred work this story owns or touches:** none owned. Touches DW-59 (`tests/blackbox/registry_stub.rs`; its request parser stays: extend the Detail), DW-87 (signature digests fail their SBOM for ever, so they count in `failed`: extend), DW-90 (the periodic enqueuer adds pool load at start: extend if seen), DW-82 (`accepted`; `Reenumerate` keeps River's default attempts, so no change).

**Acceptance Criteria:**
- Given a connected registry, when a new image digest is pushed, then re-enumeration every 15 min (Helm value, PROC2) discovers it within 15 min, and it is SBOM'd and scanned within one hour of discovery, with no manual trigger (FR9), and an integration test against a test registry asserts the full discovery → findings path.
- Given the job pipeline, when queried, then the backlog (queued, running, failed counts per stage) and a completion estimate are available for posture and later metrics.
- Given a digest removed from the registry, when re-enumeration runs, then the artifact is marked no-longer-present with a timestamp; its history and evidence remain.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|----|----|----|----|
| 1 | `tests/onboarding.rs::a_pushed_image_is_found_sbomd_and_scanned_without_a_trigger` (interval `2s`, stub registry, fake Syft and Grype: discovered, SBOM `done`, scan `done`, findings; after several ticks one `artifact.discovered` and one `sbom.generated` per artifact); `inventory/reenumerate/tests.rs::{the_interval_defaults_to_15_min_and_refuses_zero, the_job_is_unique_on_the_inventory_queue}`; `chart-sbom.test.mjs` interval test; dev: `inventory.reenumerate` completes each interval | served + unit + chart + manual | |
| 2 | `tests/backlog.rs::the_backlog_counts_jobs_per_stage_and_estimates_completion` (River rows by SQL; app login); `tests/backlog.rs::an_idle_pipeline_has_zero_backlog` | DB | |
| 3 | `tests/onboarding.rs::{a_removed_digest_is_marked_and_keeps_its_history_and_evidence, a_deleted_repository_is_marked_at_the_end_of_the_run, a_returned_digest_is_present_again}`; `tests/onboarding.rs::the_sbom_job_of_a_removed_artifact_ends_without_syft` | served + DB | |

## Implementation Notes

## Spec Change Log

- 2026-12-06 -- Unattended: kept all goals at the step-1 scope check (one user goal; the three ACs in `epics.md` set the scope). The epic context was compiled again: `architecture.md` changed after it (Story 2.4 N1 to N10).
- 2026-12-06 -- Unattended: the intent gaps (backlog as a SQL function, the estimate rule, scope changes mark artifacts removed, `images_found` counts present artifacts, a ledger entry per removal and return, a run at leader start) took the recommended option; recorded under Decisions and Always. Spec about 3,100 tokens, inside the 4,000 target.
- 2026-12-06 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal`, so no ATDD stage.
- 2026-12-06 -- Linear: tasks T1-T7 published as INF-227 to INF-233 under INF-35 (Todo, Epic 2 milestone); INF-35 moved to In Progress; `plan --check` exit 0 before and after.

## Review Triage Log

## Design Notes

Removal (a) is one statement per repository with images, in the transaction that already writes it: `UPDATE inventory.artifacts SET removed_at = now() WHERE connection_id = $1 AND repository = $2 AND removed_at IS NULL AND digest <> ALL($3) RETURNING id, digest`. An answered repository without images takes the one-round-trip path unchanged; (b) covers it at the run's end. Each run still updates `last_success_at`, so a connection gets one history version per run (96 a day at 15 min); artifacts get none unless tags or presence change.

## Verification

**Commands:**
- `mise run check` -- exit 0
- `mise run check:test-db`, `mise run check:chart` -- exit 0

**Manual checks:**
- Dev (`mise run dev`, then `mise run dev:migrate` for 0013): `readyz` 200 at schema 13; an `inventory.reenumerate` job completes about every 15 min and each connection gets a new completed `inventory.enumerate`; `SELECT * FROM scan.backlog()` as the app login answers.

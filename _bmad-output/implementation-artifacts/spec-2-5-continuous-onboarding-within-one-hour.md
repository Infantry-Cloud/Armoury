---
title: 'Story 2.5: Continuous onboarding within one hour'
type: 'feature'
created: '2026-12-06'
status: 'done'
baseline_commit: '1e71ae0c6ebd8eb548698c55f643c7f5ef6ab18e'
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
- [x] `control-plane/migrations/0013_onboarding.sql`, `postgres/migrate.rs` -- `removed_at` on artifacts and history; `enumeration_progress.run uuid`; `inventory.repository_visits (connection_id FK cascade, repository, run, PK)` marked not evidence; `scan.backlog()` with PUBLIC EXECUTE revoked; grants -- AC 2, 3
- [x] new `control-plane/src/inventory/reenumerate.rs` (+ tests) -- `Reenumerate` job, worker, `interval_from_env` -- AC 1
- [x] `inventory/enumerate.rs`, `enumerate/record.rs`, new `enumerate/removal.rs` -- run id, visits, removal (a) and (b), return of a digest, ledger entries -- AC 3
- [x] `inventory/sbom/{mod.rs,store.rs}`, `inventory/store/row.rs`, `api/openapi.yaml` + `mise run gen:api` -- removed artifact ends its SBOM job; `images_found` present only -- AC 3
- [x] `control-plane/src/main.rs`, `inventory/mod.rs` -- wiring -- AC 1
- [x] `charts/armoury/` -- value, env, README line; chart test -- AC 1
- [x] tests (AC-to-test), `AGENTS.md` layout line for `inventory/`

**Deferred work this story owns or touches:** none owned. Touches DW-59 (`tests/blackbox/registry_stub.rs`; its request parser stays: extend the Detail), DW-87 (signature digests fail their SBOM for ever, so they count in `failed`: extend), DW-90 (the periodic enqueuer adds pool load at start: extend if seen), DW-82 (`accepted`; `Reenumerate` has one attempt, the next tick is its retry, so no change).

**Acceptance Criteria:**
- Given a connected registry, when a new image digest is pushed, then re-enumeration every 15 min (Helm value, PROC2) discovers it within 15 min, and it is SBOM'd and scanned within one hour of discovery, with no manual trigger (FR9), and an integration test against a test registry asserts the full discovery → findings path.
- Given the job pipeline, when queried, then the backlog (queued, running, failed counts per stage) and a completion estimate are available for posture and later metrics.
- Given a digest removed from the registry, when re-enumeration runs, then the artifact is marked no-longer-present with a timestamp; its history and evidence remain.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|----|----|----|----|
| 1 | `tests/onboarding.rs::a_pushed_image_is_found_sbomd_and_scanned_without_a_trigger` (interval `10s`, stub registry, fake Syft and Grype: discovered, SBOM `done`, scan `done`, findings; after several ticks one `artifact.discovered` and one `sbom.generated` per artifact); `inventory/reenumerate/tests.rs::{the_interval_defaults_to_15_min_and_refuses_zero, the_job_is_unique_on_the_inventory_queue}`; `tests/onboarding_runs.rs::{a_tick_keeps_a_waiting_jobs_backoff, the_leaders_start_runs_a_reenumeration, a_zero_interval_refuses_to_start}`; `chart-sbom.test.mjs` interval test; dev: `inventory.reenumerate` completes each interval | served + unit + chart + manual | pass: every named test passed in the final `check:test-db` (103/104; the one failure is DW-90, and it passed 19/19 in a re-run); `check:test-rust` and chart tests pass; dev: `inventory.reenumerate` completed at 15:12:31, 15:27:31 and 15:42:31, and the 15:42:31 run's `inventory.enumerate` completed 21 s later |
| 2 | `tests/backlog.rs::the_backlog_counts_jobs_per_stage_and_estimates_completion` (River rows by SQL; app login); `tests/backlog.rs::an_idle_pipeline_has_zero_backlog`; `tests/backlog.rs::a_short_window_rates_from_the_earliest_recent_attempt` | DB | pass (`check:test-db`) |
| 3 | `tests/onboarding.rs::{a_removed_digest_is_marked_and_keeps_its_history_and_evidence, a_deleted_repository_is_marked_at_the_end_of_the_run, a_returned_digest_is_present_again}`; `tests/onboarding.rs::the_sbom_job_of_a_removed_artifact_ends_without_syft`; `tests/onboarding_runs.rs::{visits_of_an_earlier_attempt_count_at_the_runs_end, a_cursor_without_a_run_restarts_from_the_first_page, a_run_that_ends_missing_marks_nothing}` | served + DB | pass (`check:test-db`) |

## Implementation Notes

- A run's ID is generated when no progress row (or one without `run`) exists and is stored with every cursor write; visits are upserted only for repositories with images, and `forget` drops a connection's visits when a run ends (`Done` after the sweep, `Missing` without it).
- `record_image` reads the old `removed_at` in a CTE, so a returned digest gets `removed_at` NULL and a new `artifact.discovered` in the one upsert; an unchanged present artifact still writes nothing.
- `scan.backlog()` is `LANGUAGE sql` with a string body (no dependency on `river.river_job`), `STABLE`, `SET search_path`; the rate window is capped at 15 min.
- `ARMOURY_REENUMERATE_INTERVAL` unset takes 15 min; an empty value is unreadable and refuses the start (the chart always sets it).

## Spec Change Log

- 2026-12-06 -- Unattended: kept all goals at the step-1 scope check (one user goal; the three ACs in `epics.md` set the scope). The epic context was compiled again: `architecture.md` changed after it (Story 2.4 N1 to N10).
- 2026-12-06 -- Unattended: the intent gaps (backlog as a SQL function, the estimate rule, scope changes mark artifacts removed, `images_found` counts present artifacts, a ledger entry per removal and return, a run at leader start) took the recommended option; recorded under Decisions and Always. Spec about 3,100 tokens, inside the 4,000 target.
- 2026-12-06 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal`, so no ATDD stage.
- 2026-12-06 -- Linear: tasks T1-T7 published as INF-227 to INF-233 under INF-35 (Todo, Epic 2 milestone); INF-35 moved to In Progress; `plan --check` exit 0 before and after.
- 2026-12-06 -- Build: tasks T1-T7 implemented. `tests/connections.rs` and `tests/enumeration.rs` count River jobs other than `inventory.reenumerate`, which the leader inserts at start (spec Code Map). `mise run check` exit 0; `check:test-db` 97/97 on the second full run. The first full run, made while `mise run dev:migrate` deployed, failed 3 start-up tests with 401/500 (pool timeouts, DW-90); the baseline commit failed the same way on the same subset, so DW-90 was extended, not fixed.
- 2026-12-06 -- Dev: after `mise run dev:migrate`, `readyz` 200 at schema 13; `SELECT * FROM scan.backlog()` as `armoury_app` answers (sbom `failed` 68: DW-87); `inventory.reenumerate` completes every 15 min. A stale `running` enumeration left by a dev-container restart blocked re-enumeration of its connection until River rescued it (job timeout + 1 h), as the uniqueness rule intends.
- 2026-12-06 -- Review fix P1: `Reenumerate` has `max_attempts = 1` (the next tick is the retry); River rescues a stuck `running` job after 26 min (`main.rs` `RESCUE_AFTER`, above the 25 min SBOM job timeout); `tests/onboarding.rs` pins 1 attempt.
- 2026-12-06 -- Review fix P2: `ARMOURY_REENUMERATE_INTERVAL` without an `s`, `m` or `h` unit (for example `15`) refuses the start; the unit test lists `15`.
- 2026-12-06 -- Review fix P3: README, OpenAPI `images_found` (`gen:api` run), SBOM and removal comments say "no longer listed by the registry (no tag points at it)"; `artifact.removed` carries `artifact_type`.
- 2026-12-06 -- Review fix P4: new `tests/onboarding_runs.rs` (visits across attempts, a cursor without a run, a `Missing` run, a tick keeps a backoff, the start tick, a zero interval); `tests/backlog.rs` 5 min window case; the uniqueness unit test checks `Pending`. `check:test-db` 101/104: two new tests set the fault before the save's connection test, which reads a catalog page (fixed); `an_edit_during_an_attempt_restarts_it_with_the_new_settings` got a create 500 (DW-90 start-up flake). A filtered re-run of `onboarding_runs` and `enumeration_failures` passed 11/11.
- 2026-12-06 -- Review fix P5: `tests/keyring_rotation.rs` makes only the newest `inventory.enumerate` job of the connection available.
- 2026-12-06 -- Unattended: the review patches were applied by a fresh worker (the subagent tool has no resume action). Groups P1 to P5 patched (Review Triage Log); B4, A1 (rest) and E14 deferred as DW-92, DW-93 and DW-94; 15 findings rejected. E14 took the recommended option: keep the spec rule (a run that ends `Missing` marks nothing), so a permission change never writes false `artifact.removed` evidence; Daniel can reopen it through DW-94.
- 2026-12-06 -- Verification after the review patches: `mise run check` exit 0 (lob warnings only; `main.rs` 318 lines, `tests/blackbox/registry_stub.rs` 405 lines); `mise run check:chart` exit 0. `mise run check:test-db` 103/104: every Story 2.5 test passed; `connections.rs::stored_credentials_go_only_to_their_registry` got a create 500 from the DW-90 start-up pool timeouts (16 servers started together); a run of `connections`, `onboarding`, `onboarding_runs`, `backlog` and `keyring_rotation` then passed 19/19. DW-90 extended. Not run: `check:codeql`, `mise run e2e` (close stage).
- 2026-12-06 -- Dev environment after the review patches (`cargo watch` restarted the dev Pod's binary on the patched sources at 16:20; `readyz` 200 at schema 13): enumeration job 683, left `running` at 15:59:33 by a binary restart, was rescued by River at 16:25:48 (26 min, P1) and completed at 16:27:12 on its retry; ticks at 16:17:56 and 16:20:17 had skipped the connection while it was stuck. `SELECT * FROM scan.backlog()` as `armoury_app`: enumeration 0/0/0 with 1 recent completion, sbom `failed` 68 (DW-87), estimates 0. The dev registry (`ghcr.io/stefanprodan/podinfo`) gained or lost no tag, so no `artifact.removed` was written there (143 present); removal is shown by the served tests.
- 2026-12-06 -- Status `done` (Build complete); sprint status `review`. Linear: INF-35 and its tasks INF-227 to INF-233 moved to In Review, each with an activity note (story comment `9d55c679`, marker `in-review:pvwvpylt`); `plan --check` exit 0 before and after. The close stage runs next.
- 2026-12-06 -- Close stage on `c18a50b6ff32` (change `pvwvpylt`): `mise run check` exit 0. `mise run dev` redeployed the patch (`/api/v1/readyz` 200 at schema 13, log line `re-enumeration configured`, interval 900s); `scan.backlog()` answered (sbom `failed` 68, DW-87) and `inventory.reenumerate` job 906 completed at start, with its `inventory.enumerate` 907. `mise run e2e` 43/43.
- 2026-12-06 -- Push: `jj push --bookmark develop` (fast checks 72/72) moved `develop` from `2837faaef5df` to `c18a50b6ff32`.
- 2026-12-06 -- CI run 47677948698 on `c18a50b6ff32` is red: `fast`, `codeql` and `e2e` succeeded; `cluster` failed at `test-db` (102/104): `onboarding::a_returned_digest_is_present_again` (list 401) and `onboarding::a_pushed_image_is_found_sbomd_and_scanned_without_a_trigger` (no artifact of the pushed digest within 60 s). Story not done.
- 2026-12-06 -- Diagnosis (local `check:test-db` with every served log kept): 3, 0 and 2 failures in three runs, each a 500 or 401 from "pool timed out while waiting for an open connection" or a timing window. Acquire waits of 2.0 to 3.0 s are common through the test database's port-forward, and the 3 s acquire timeout turns the longer ones into failures (auth fails closed: 401). The 2 s test servers ran their ticks back to back (measured gaps 4 to 12 s) and starved their own pool; `cluster` had been green on `develop` before this story.
- 2026-12-06 -- Fix (change `wtwswxmk`, not pushed): the served tests re-enumerate every 10 s (`tests/blackbox/onboarding.rs::every_ten_seconds`); assertions and the 60 s limits are unchanged. The AC 1 test row now reads "interval `10s`". `mise run check:fast` exit 0. `check:test-db` 103/104: `onboarding_runs::a_tick_keeps_a_waiting_jobs_backoff` got a create 500 from a pool timeout 7.4 s after its server started (DW-90, start-up window). Unattended: stopped the close stage, because the rest is the DW-90 pool sizing in `postgres/mod.rs`, a production change outside this story's scope; no second push on a suite known to be flaky. Sprint status stays `review`; Linear stays In Review.
- 2026-12-06 -- Unattended: the loop resumed the close stage and took the recommended option, "fix DW-90 in this stage" (DW-90's owner is the next change to `postgres/mod.rs`). Change `wtwswxmk`: the application pool has one connection per job worker plus 8 shared (`postgres::pool_size`, was 5), the acquire timeout is 10 s (was 3 s), and `readyz` bounds its database check at 3 s itself (`health::DATABASE_TIMEOUT`), so the probe timing is unchanged. The test Pod allows `max_connections=400` with a 2Gi memory limit; the chart README states the connection count for an external database.
- 2026-12-06 -- Verification of change `wtwswxmk`: five full `check:test-db` runs after the pool change; their 421 served-test logs hold no "pool timed out" and no "too many clients". Run 1 failed `backlog::a_short_window_rates_from_the_earliest_recent_attempt` (estimate 455.5 s: the query came 3.7 s after the insert) and run 2 `sbom_failures::a_failing_syft_marks_sbom_failed_and_retries` (wait 127.2 s, the attempt's duration included). Both tests now measure correctly, with the same ranges: the backlog test allows 1.5 s per measured second of delay, and `sbom_job_waits` reads `scheduled_at - now()` when the job is first seen waiting. Run 3 passed 104/104; run 4 failed `roles::every_route_admits_its_role_and_above_and_refuses_every_other_caller` on a TCP reset in the test client (DW-52, extended; the server log shows no fault); run 5 passed 104/104. `mise run check` exit 0. Dev: the Pod's synced sources hold the fix, the binary was built at 19:17:21 and the process started at 19:52; `/api/v1/readyz` 200 at schema 13; `mise run e2e` 43/43.
- 2026-12-06 -- Push: `jj push --bookmark develop` (fast checks passed) moved `develop` from `c18a50b6ff32` to `4fb56f4209f0` (change `wtwswxmk`).
- 2026-12-06 -- CI run 47700674848 on `4fb56f4209f0`: `fast`, `cluster`, `codeql`, `e2e` and `ci-gate` succeeded.
- 2026-12-06 -- Closed (closure record `luqmtvzo`): `sprint-status.yaml` `done`; Linear INF-35 and INF-227 to INF-233 Done with activity notes (story comment `1875d6ea`, marker `done:4fb56f42`); `plan --check` exit 0. DW-90 resolved, DW-94 re-owned to Story 2.12, DW-52 extended.

### Closure (2026-12-06)

Closed under `_bmad/custom/story-lifecycle.md` step 6, in the unattended loop (implementation `pvwvpylt`, close fix `wtwswxmk`, closure record `luqmtvzo`).

- Review: Build review layers (iteration 1: groups P1 to P5 patched, B4, A1 (rest) and E14 deferred as DW-92, DW-93 and DW-94, 15 findings rejected). Risk `normal`, so no Code Review or TEA test review stage. The close fix `wtwswxmk` (pool sizing and two timing tests) was verified by the gate, five `check:test-db` runs, the dev environment and CI; no required finding is open.
- Local gate on the final patch `4fb56f4209f0`: `mise run check` exit 0; `check:test-db` 104/104 in runs 3 and 5 (Change Log has all five runs).
- Dev environment: `/api/v1/readyz` 200 at schema 13; the Pod's synced sources hold the fix and the dev binary was built after the last product edit. `mise run e2e` 43/43 passed.
- Push: `jj push --bookmark develop` moved `develop` from `2837faaef5df` to `c18a50b6ff32`, then to `4fb56f4209f0`.
- CI: run 47677948698 (`c18a50b6ff32`) was red on `cluster` (pool timeouts, DW-90). Run 47700674848 on `develop` commit `4fb56f4209f0`: `fast`, `cluster`, `codeql`, `e2e` and `ci-gate` succeeded. https://github.com/Infantry-Cloud/Armoury/actions/runs/47700674848
- Deferred work: no open entry has Story 2.5 as owner. DW-94 (low) moved to Story 2.12; DW-90 resolved by this story. Open from this story with other owners: DW-92 (medium, Story 2.9), DW-93 (low, `main.rs` and Story 2.12), DW-94 (low, Story 2.12). Extended by this story: DW-52, DW-59, DW-87; DW-82 stays `accepted`.

## Review Triage Log

Review iteration 1 (2026-12-06, model `anthropic/claude-fable-5-2`, diff `/tmp/story-2-5-review.patch` without `_bmad-output` and generated code, 61 kB). Layers: blind (B), edge case (E), verification gap (V), acceptance (A). Groups: P1 retries and stuck jobs; P2 interval parsing; P3 "removed" wording and payload; P4 untested rules; P5 a flaky existing test.

| # | Finding | Verdict | Evidence | Route |
|---|---|---|---|---|
| B1 | An untagged digest is marked removed although it can still be pulled by digest | low | True: presence comes from tag listing (`registry/mod.rs:116`), as discovery in Story 2.2. The inventory holds tagged digests, so the rule stands, but README, OpenAPI and code comments say "gone from the registry" | patch P3 (wording) |
| B2, E6 | One transient 404 or a short listing writes a permanent `artifact.removed` | low | Real only on a registry fault that answers 404 or 200 with a short list; the next run writes `artifact.discovered` again. A two-miss rule adds a column and branches | reject |
| B3, E7 | A mass removal holds the ledger lock for the whole transaction | low | Each `evidence.append` is short; thousands of removals take seconds, far below the 14 min deadline. Batching adds commits and state | reject |
| B4 | A deleted connection's artifacts never get `removed_at` | medium | Pre-existing: `ON DELETE SET NULL` keeps them (Story 2.2, `evidence_coverage.rs:208`); no run reaches them. Whether posture counts them is a Story 2.9 question | defer (DW-92) |
| B5, E8 | A failing `Reenumerate` retries with `attempt^4` backoff and its `retryable` row skips later ticks | medium | True: River default 25 attempts, unique over `retryable` (`reenumerate.rs:22-28`) | patch P1 (one attempt) |
| A1 | A job left `running` by a hard kill blocks its connection's re-enumeration for River's 1 h rescue age | medium | Seen on dev (Change Log); `main.rs` keeps `RESCUE_AFTER_DEFAULT` | patch P1 (rescue after 26 min, above the longest job timeout of 25 min); the rest deferred (DW-93) |
| B6, E9 | A bare number (`15`) is read as seconds; no bound | medium | True: `parse_timeout` takes a bare number as seconds (`migrate.rs:90`), and the docs promise `30s`, `15m`, `1h` | patch P2 (refuse a value without unit) |
| B7 | Each tick is a full crawl with no jitter or warning | low | Enhancement; the README row states the interval | reject |
| B8 | One connection history version per run | low | Real and stated in Design Notes (96 small rows a day per connection); moving `last_success_at` to an operational table is not a direct fix | reject |
| B9 | `scan.backlog()` copies the job kinds as strings; `pipeline_estimate` ignores enumeration | low | A renamed kind also breaks the tests that use the literals; enumeration has no estimate by the spec decision | reject |
| B10 | `artifact.removed` has no `artifact_type`; a return looks like a first discovery | low | `artifact_type` is a direct addition; a return is told apart by the `artifact.removed` before it | patch P3 (payload) |
| B11, V1 | Visits from an earlier attempt of the same run are untested (a new run ID per attempt passes) | medium | Gap filed with a mutation | patch P4 |
| V2 | A stored cursor without `run` restarting from page 1 is untested | medium | Gap filed with a mutation | patch P4 |
| V3, A2 | "A run ending `Missing` marks nothing" is untested | medium | Gap filed with a mutation | patch P4 |
| E14, A2 | A listed repository that answers 404 never gets its artifacts marked | low | True by the spec rule: the run ends `Missing`, the connection shows `not_found` naming it, and nothing is removed (UX: an unreachable source removes nothing); GHCR answers 401 for a name it lacks | reject; Unattended decision, DW-94 |
| V4, A5 | "A tick keeps a waiting job's backoff" is not asserted | medium | Gap filed | patch P4 |
| V5, A3 | The estimate window below 15 min is untested | medium | Gap filed with a mutation | patch P4 |
| V6, A4 | `run_on_start` is untested | medium | Gap filed with a mutation | patch P4 |
| V7, A6 | "Zero refuses the start" is tested below `main` only | low | Gap filed; a served copy of `zero_sbom_workers_refuse_to_start` is direct | patch P4 |
| A8 | The uniqueness unit test omits `Pending` | low | Direct addition | patch P4 |
| A9 | The AC 1 test asserts canned findings | low | By design: fake Syft and Grype, as in Story 2.4; the chain per artifact is what AC 1 adds | reject |
| E1 | A completed run that sees no repository marks every artifact removed | false | That is the spec decision: the inventory shows what the connection reaches now | reject |
| E2 | A page that shrinks before a resumed `skip` hides a live repository | low | Needs a repository deletion while a run is paused mid-page; the next run restores it. The fix changes the cursor format | reject |
| E3 | An old Pod in a rolling upgrade advances a cursor without visits | low | River runs a job on one Pod at a time and the old Pod writes `run` NULL, which restarts the run | reject |
| E4 | An unreadable cursor with a run keeps that run's visits | low | Only repositories seen in this run count; the effect ends with the run | reject |
| E5 | A connection edit marks still-present digests removed | false | Spec decision (scope change) | reject |
| E10 | A null Helm interval renders `<nil>` | low | The binary refuses the start with the variable named; a null value is an explicit mistake | reject |
| E11 | Retryable-only work gives estimate 0 | false | Spec decision: failed jobs are not remaining work; `failed` shows them | reject |
| E12 | The deleted-repository test can fail on page 1 | low | Folded into the V1 test, which asserts the failing page | patch P4 |
| E13 | `keyring_rotation.rs` sets every job of the connection `available`; the start run can add a second row and break the unique index | medium | True since `run_on_start`: the UPDATE matches all rows by `connection_id` (`keyring_rotation.rs:112-118`) | patch P5 |
| A7 | The Code Map still says "first run after one interval" | low | Fix edits this spec | reject |

## Design Notes

Removal (a) is one statement per repository with images, in the transaction that already writes it: `UPDATE inventory.artifacts SET removed_at = now() WHERE connection_id = $1 AND repository = $2 AND removed_at IS NULL AND digest <> ALL($3) RETURNING id, digest`. An answered repository without images takes the one-round-trip path unchanged; (b) covers it at the run's end. Each run still updates `last_success_at`, so a connection gets one history version per run (96 a day at 15 min); artifacts get none unless tags or presence change.

## Verification

**Commands:**
- `mise run check` -- exit 0
- `mise run check:test-db`, `mise run check:chart` -- exit 0

**Manual checks:**
- Dev (`mise run dev`, then `mise run dev:migrate` for 0013): `readyz` 200 at schema 13; an `inventory.reenumerate` job completes about every 15 min and each connection gets a new completed `inventory.enumerate`; `SELECT * FROM scan.backlog()` as the app login answers.

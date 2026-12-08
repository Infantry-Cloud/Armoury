---
title: 'Story 2.13: Prove the scale anchor — initial-evaluation load test'
type: 'feature'
created: '2026-12-08'
status: 'done'
baseline_commit: 'c607188cc010ca616d1bed8c06761d105aaa4cb8'
route: 'dispatch'
risk: 'normal'
review_loop_iteration: 0
story_key: '2-13-prove-the-scale-anchor-initial-evaluation-load-test'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-2-context.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** NFR1's 24-hour initial evaluation and the read latency at the NFR3 scale anchor are claims. Nothing measures them, and DW-109 already shows ~1.5 s findings reads on a small dev DB.

**Approach:** A mise task `perf:scale-anchor` deploys the chart with default values into a fresh Okteto namespace beside a seeded fleet registry. An in-cluster driver Pod connects the fleet, probes the three read endpoints, and measures throughput, projection and the estimate. The task adds per-run Syft and Grype costs from the control-plane logs, appends one row to a committed record and fails on any miss.

## Boundaries & Constraints

**Always:**
- Decisions (unattended, recommended options):
  - (D1) Fleet = 300 repositories × 10 tags (3,000 images; the UX example "of 3,000 artifacts") plus the 30 base repositories. Each repository uses one of 30 public bases (pinned by digest, linux/amd64, no Docker Hub), and each tag appends one small unique layer. So every image has a distinct digest and its base's real packages. `ARMOURY_SCALE_REPOSITORIES`/`_TAGS` change the size; a row below 300 × 10 is `smoke`, never `pass`.
  - (D2) The run continues to completion, because the estimate check needs the actual completion. It stops at a throughput miss at the window end or 24 h after connect.
  - (D3) Default chart values (PROC2): the gate measures a default install.
  - (D4) Probe cadence = Home's 10 s poll. Each round: posture, findings `limit=50` pages 1 and 2, artifacts `limit=25` pages 1 and 2, in sequence, measured in-cluster (no tunnel). The p95 covers connect to stop.
  - (D5) Tool costs: `tools::run` measures spawn and run time, and the SBOM and scan success log lines carry them. Grype DB open = the median Grype run on SBOMs with ≤ 5 packages (the distroless/static base) minus spawn. Syft has no DB.
  - (D6) The story measures and does not tune. A miss becomes a severity-high `deferred-work.md` entry (blocking), and the record states the R11 evaluation.
- Gates: projected completion ≤ 18 h, from ≥ 1 h of throughput after a 10-min warm-up. Each endpoint p95 ≤ 500 ms. At 10 % checked, `checking.estimate_seconds` is within ±25 % of the actual remaining time.
- Definitions: projected = window end + remaining ÷ window rate (checked artifacts per hour, from `provenance.coverage`); done = `checking.active` false with the full fleet enumerated.
- D3 context rules, the `armoury-perf-*` namespace (created `--use=false`, deleted on every exit), stdin closed, as `perf:minute-29`.

**Never:** part of `mise run check`, `ci:*` or `mise run e2e`; a miss recorded as a pass; a change to chart defaults, queries or worker counts to make the run pass; secrets in the record or in Pod args.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Pass | full fleet, every gate met | row `pass`, exit 0 | namespace deleted |
| Miss | any gate missed | row `miss: <gates>` with every measured number; R11 line; exit 1 | namespace deleted |
| Throughput miss | projection > 18 h at the window end | stops early; estimate "not measured"; row `miss` | namespace deleted |
| Step fails | seed, deploy, driver or log stream fails | row `fail at <step>`, exit 1 | namespace deleted |
| Interrupt | Ctrl-C or SIGTERM | no row; exit 130 or 143 | namespace deleted |
| Smoke | fleet below 300 × 10 | row `smoke`/`smoke miss`, never `pass` | as above |

</frozen-after-approval>

## Code Map

- `mise-tasks/perf/minute-29` -- model and shared shape: namespace, `okteto build` in prepare, `okteto deploy --no-build --wait`, cleanup trap, `revision()`, row append.
- `mise-tasks/perf/minute-29.test.mjs` -- model for task tests with PATH shims; `cluster-context.test.mjs` L119 `CASES` gets `perf:scale-anchor` (record to `/dev/null`).
- `perf/minute-29/seed-registry.yaml` -- model for the fleet registry Pod (distribution + `crane:debug` seed, readiness file); `check:pins` checks its `image:` digests.
- `control-plane/src/tools/mod.rs` `run` L50-84, `Output` L32 -- add `spawn` and `elapsed` durations; tests in `tools/tests.rs`.
- `control-plane/src/inventory/sbom/mod.rs` L174 ("SBOM generated", has `packages`) and `control-plane/src/scan/mod.rs` L142 ("SBOM scanned") -- add `spawn_ms`, `run_ms`. `main.rs` L146 logs `sbom_workers`; `scan::WORKERS` = 2.
- API: `POST /api/v1/sessions` `{username,password}` → cookie `armoury_session`; `POST /api/v1/connections` `{"url":"http://fleet-registry:5000","auth_type":"anonymous","discovery_mode":"catalog"}`; `GET /api/v1/posture` (`checking.{active,estimate_seconds}`, `provenance.coverage.{checked,waiting,failed,unsupported,…}`); `GET /api/v1/findings?limit=50&cursor=`; `GET /api/v1/artifacts?limit=25&cursor=`; `GET /api/v1/evidence/verification` (timed once at the end, DW-76). Reads are not rate-limited; sign in once.
- Bootstrap credential: the control-plane env `ARMOURY_BOOTSTRAP_ADMIN_USERNAME` (ConfigMap) and `_PASSWORD` (Secret, `_storage.tpl` L95); the driver Pod takes both by `configMapKeyRef`/`secretKeyRef` (names from `helm template`).
- Node image: the `node:26.13.1-bookworm-slim` digest of `control-plane/Dockerfile`, from `public.ecr.aws/docker/library`.
- New: `perf/scale-anchor/{fleet-registry.yaml,driver.yaml,driver.mjs,measure.mjs,record.md}`, `mise-tasks/perf/scale-anchor`, `mise-tasks/perf/scale-anchor.test.mjs`.
- Do not change: chart values, `okteto.yaml`, the endpoints' queries, worker counts.

## Tasks & Acceptance

**Execution:**
- [x] T1 `control-plane/src/tools/mod.rs`, `tools/tests.rs`, `sbom/mod.rs`, `scan/mod.rs` -- spawn and run durations on `Output`, logged on both success lines; one test that `elapsed` covers the run -- AC 1
- [x] T2 `perf/scale-anchor/fleet-registry.yaml` -- registry, seed (30 pinned bases, parallel `crane append` per tag, sizes from env), Service `fleet-registry` -- AC 1, 4
- [x] T3 `perf/scale-anchor/measure.mjs` -- pure: percentiles, window rate and projection, estimate error, tool costs from log lines, R11 line, verdict and row -- AC 1-3
- [x] T4 `perf/scale-anchor/driver.mjs`, `driver.yaml` -- sign in, connect, 10 s rounds, phases, stop rules, verification timing, one final `RESULT {json}` line -- AC 1, 2
- [x] T5 `mise-tasks/perf/scale-anchor` -- prepare, deploy, driver ConfigMap and Pod, log stream with restart, wait (cap 25 h), restarts and OOM count, row, exit status, cleanup -- AC 1-4
- [x] T6 `mise-tasks/perf/scale-anchor.test.mjs`, `cluster-context.test.mjs` -- `measure.mjs` units and the matrix rows with shims -- AC 1-4
- [x] T7 `perf/scale-anchor/record.md`, `AGENTS.md` -- the rules and the table; layout line
- [x] T8 Run a smoke fleet, then the full run; commit the rows; raise each miss in `deferred-work.md` -- AC 1-3

**Deferred work this story owns or touches:** DW-76 (ledger verification: timed once at the end), DW-84 (enumeration: time to full fleet recorded), DW-86 (memory: restarts and OOM recorded), DW-104 (not exercised: the fleet has no non-image artifacts), DW-109 (the three p95s). The close stage settles or moves each.

**Acceptance Criteria:**
- Given a seeded fleet at the scale anchor (hundreds of repositories, thousands of images), when initial evaluation runs, then throughput is measured for at least 1 hour after a 10-minute warm-up, and the projected completion is 18 hours or less (a 25 % margin to the 24-hour bound), and per-SBOM Syft and Grype subprocess costs (spawn, DB open, run) are recorded (NFR1, NFR3, ARCH28 R11).
- Given that load, when posture, findings-table pages and artifact list endpoints are called, then the posture, findings page (50 rows) and artifact list endpoints each have p95 ≤ 500 ms while the initial evaluation runs, and when 10 % of the backlog is done, the Checking band's estimate is within ±25 % of the actual completion time.
- Given the results, when the story completes, then they are written to the committed performance record; any miss is a blocking finding with the R11 fallback (long-lived Go matcher sidecar) evaluated rather than silently accepted.
- Given the load test, when it is invoked, then it runs as its own mise task outside `mise run check`, with fixtures reusable by the Epic 4 (R2) and Epic 6 (R1) load tests.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|----|----|----|----|
| 1 | `scale-anchor.test.mjs` (projection, window, tool costs); `control-plane/src/tools/tests.rs` (elapsed); full run (T8) | unit + manual run | unit pass (`elapsed_covers_the_run_and_spawn_is_part_of_it`, `scale-anchor measure …`, `scale-anchor advance …`); smoke run 2026-12-08T09:30Z `smoke`; full run 2026-12-08T11:10Z **miss: throughput** (88/h, projected 34.6 h; Syft 6.1 s, Grype 79.0 s with 67.2 s fixed per run) → DW-111 |
| 2 | `scale-anchor.test.mjs` (p95, estimate error at 10 %); full run (T8) | unit + manual run | unit pass; smoke run: p95 118 / 132 / 62 ms, estimate +20 %; full run: p95 280 / 242 / 172 ms with 0 errors but only 93 checked when it stopped (DW-109 stays open); estimate **not measured** (stopped at the window end, D2) → DW-111 |
| 3 | `scale-anchor.test.mjs` (miss row, R11 line, exit 1); the committed rows; DW entries for misses | task unit + review | task unit pass (miss, throughput miss, tool-costs miss, smoke miss rows, `fail at build`, exit 1, R11 in the row); full row committed with its R11 line; DW-111 (high, blocking) raised |
| 4 | review: `mise run perf:scale-anchor` exists, no `perf` step in `check/_default`, sizes by env, fixture files apart from the task | review | met: `mise-tasks/perf/scale-anchor`, no `perf` in `check/*` or `ci/*`, `ARMOURY_SCALE_REPOSITORIES`/`_TAGS`, fixtures in `perf/scale-anchor/` |

## Implementation Notes

- T8 split: the implementer does the smoke run only (small fleet, test-only timing overrides) and leaves the full run unchecked. The full run lasts hours, so the Build session runs it afterwards in the background.

## Spec Change Log

- 2026-12-08 -- Unattended: kept all goals at the step-1 scope check (one goal: the measured scale-anchor gate). The Epic 2 context was valid (newer than every planning artifact).
- 2026-12-08 -- Unattended: six intent gaps took the recommended option, recorded as D1-D6 in Boundaries: fleet size (300 × 10 from 30 real bases), a run to completion, default chart values, an in-cluster probe at Home's 10 s cadence, tool costs from new log fields, and measure-and-raise without tuning.
- 2026-12-08 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal` (no authentication, authorisation, cryptography or tamper-evidence change; `flow.json` does not list 2.13), so no ATDD stage. The advisor answered HTTP 429, so the plan went on without it.
- 2026-12-08 -- Linear: publishing tasks T1-T8 failed: `save_issue` answered HTTP 400 "exceeded the free issue limit for this workspace", so nothing was created. The manifest holds them as `pending` (`task:story:2:2.13:t1`..`t8`) for Reconcile. INF-43 moved to In Progress.
- 2026-12-08 -- Build: T1-T7 done. `coverage` has no `checked` field, so the driver counts `provenance.coverage.scanned` (the Checked gauge). `tools::millis` logs the durations as numbers (tracing writes a `u128` as a string). The driver signs in again on a 401, since the session's 24 h lifetime equals the run's cap. A failed `okteto build` is `fail at build`. 16 of the 30 bases were resolved on 2026-12-08 (`crane digest`); the other 14 are already pinned in the repository.
- 2026-12-08 -- Build: T8 smoke run (20 × 3, warm-up 60 s, window 300 s): `smoke`, exit 0, namespace deleted. Reads p95 posture 118 ms, findings 132 ms, artifacts 62 ms; estimate at 10 % +20 %. Grype run p50 65.2 s with DB open 61.2 s (default values), so the scan stage is about 109/h against 608/h for Syft: the full 3,030-image run is likely to stop at the window end as a throughput miss (about 28 h projected), and its R11 line says the sidecar would lift it to the SBOM bound. The full run and its DW entries remain (T8 unchecked).
- 2026-12-08 -- Review 1 patch (rows 1, 3, 4, 6, 7, 9, 10, 12, 13, 15-22): errored reads count as samples and as an `<endpoint> errors` miss, a run done after 18 h and missing tool costs are misses, the scan worker count comes from the log, the per-reading phase logic moved into a tested pure `advance` in `measure.mjs`, and the row, record and comment fixes landed with their tests.
- 2026-12-08 -- Review 1: `anthropic/claude-fable-5-2` answered HTTP 429 on both tries, so the four layers ran on the session model (review-model rule). 22 findings: 16 patched, 5 rejected as low, 1 false; none deferred.
- 2026-12-08 -- Build checks after the review patches: `mise run check:test-tasks` 81/81; `mise run check` exit 0 (`test-rust` includes the tools test; api in sync).
- 2026-12-08 -- Dev environment: `localhost:8080/readyz` 200; the dev pod's `main.rs`, `tools/mod.rs`, `scan/mod.rs` and `sbom/mod.rs` equal the local files (md5). Check again on artifact `01a25033-b827-…` (POST `/checks` 202) ran the SBOM and the scan through the patched `tools::run`; `last_checked_at` moved to 09:55:38Z. The new log fields were read from the full run's control-plane log (745 Syft and 95 Grype runs parsed).
- 2026-12-08 -- Build: T8 full run (3,030 images, default values): `miss: throughput, estimate`, exit 1, namespace deleted. Window 10 min–1.2 h: 88/h, projected 34.6 h; stopped at the window end (D2), so the estimate was not measured. p95 posture 280 ms, findings 242 ms, artifacts 172 ms (2,067 reads, 0 errors, 93 checked). Grype 79.0 s p50 with 67.2 s fixed cost per run; the control plane at its 2-CPU limit; 0 restarts, 0 OOM. Raised DW-111 (high, blocking, owner Daniel) with the R11 evaluation (sidecar: about 461/h, about 6.6 h). Progress added to DW-76, DW-84, DW-86, DW-104 and DW-109.
- 2026-12-08 -- Unattended: the throughput miss is recorded and raised, not tuned (D6). The story's ACs are met as measure-and-raise: the record holds the miss and DW-111 blocks it.
- 2026-12-08 -- Build done: spec `done`, sprint status `review`. Linear: INF-43 moved to In Review with its activity note (marker cycle `snkyynsr`); the T1-T8 task issues and their notes stay `pending` (free issue limit); `plan --check` exit 0. Not pushed: the loop's close stage pushes `develop` and closes the story.
- 2026-12-08 -- Close stage: the dev loop was running (`/readyz` 200). In the dev pod, `main.rs`, `tools/mod.rs`, `tools/tests.rs`, `scan/mod.rs` and `inventory/sbom/mod.rs` equal the local files (md5). The binary `target/debug/armoury` was built at 09:44:23Z, after the last Rust change (09:43:59Z), and runs since 10:47:46Z. The story changes no web files, so the deployment serves the final patch.
- 2026-12-08 -- Close checks on `snkyynsr` (`04b2cb38`): `mise run check` exit 0 (only the earlier lob R7 warnings; api in sync); `mise run e2e` 53/53 (8.6 min).
- 2026-12-08 -- Push: `jj push --bookmark develop` (fast checks, test-tasks 81/81) moved `develop` from `27f4fb4302dc` to `04b2cb38832d`.
- 2026-12-08 -- CI run 48049777039 on `04b2cb38832d`, attempt 1: `fast`, `cluster`, `codeql`, `e2e` and `ci-gate` succeeded. https://github.com/Infantry-Cloud/Armoury/actions/runs/48049777039
- 2026-12-08 -- Closed (closure record `mqxyqqns`): `sprint-status.yaml` `done`; Linear INF-43 Done with its activity note (marker `done:04b2cb38`); the T1-T8 task issues stay `pending` (free issue limit); `plan --check` exit 0. DW-76, DW-84, DW-86, DW-104 and DW-109 move to new owners (Closure). Not pushed: the closure record goes out with the next push.
- 2026-12-08 -- Unattended: the story closes with the throughput miss open as DW-111 (high, blocking, owner Daniel), because the ACs ask for a miss to be recorded and raised, not fixed (AC 3, D6). Each other deferred entry that the story owned moved to the owner that can settle it, because the stopped run could not (Closure).
- 2026-12-08 -- Unattended: epic end trace (`bmad-testarch-trace`, Create mode, the first option): the gate decision for Epic 2 is FAIL by the deterministic rules (P0 16 of 23 FULL, P1 20 of 28, all 44 of 64; DW-111 and DW-100 open), so no commands for `main` and the tag are shown. New findings are DW-112, DW-113 and DW-114. Report: `_bmad-output/test-artifacts/traceability/epic-2-trace.md`.

### Closure (2026-12-08)

Closed under `_bmad/custom/story-lifecycle.md` step 6 (plan `ptxrtltr`, implementation `snkyynsr`, closure record `mqxyqqns`).

- Review: Build review layers (four layers on the session model after `anthropic/claude-fable-5-2` answered HTTP 429; 22 findings: 16 patched, 6 rejected, none deferred). Risk `normal`, so no Code Review or TEA test review stage. No required finding is open.
- Local gate on the final patch (`04b2cb38832d`): `mise run check` exit 0; `check:test-tasks` 81/81; `mise run e2e` 53/53 on the dev deployment; the smoke and full `perf:scale-anchor` runs are in `perf/scale-anchor/record.md`.
- Push: `develop` moved from `27f4fb4302dc` to `04b2cb38832d`.
- CI: run 48049777039 (`04b2cb38832d`) green on attempt 1, `ci-gate` with CodeQL. https://github.com/Infantry-Cloud/Armoury/actions/runs/48049777039
- Measured result: `miss: throughput, estimate`. DW-111 (high, blocking) stays open with owner Daniel: decide the fix through Correct Course before `main` moves at the Epic 2 end, then run `mise run perf:scale-anchor` again to completion.
- Deferred work: none resolved, because the stopped run settles none of the five. DW-76 (low) and DW-109 (medium) move to Story 4.8, the next scale-anchor run on a fully evaluated fleet. DW-86 (low) moves to Story 4.1 (the Grype DB download and its storage); its memory part is settled. DW-84 (medium) moves to `control-plane/src/inventory/registry/`; its scale-anchor part is settled. DW-104 (low) moves to `control-plane/src/inventory/sbom/`.

## Review Triage Log

Review 1 (2026-12-08): four layers on the session model, because `anthropic/claude-fable-5-2` answered HTTP 429 on both tries. B = Blind Hunter, E = Edge Case Hunter, V = Verification Gap, A = Acceptance Auditor.

| # | Finding (layers) | Verdict | Evidence | Route |
|----|----|----|----|----|
| 1 | Stray empty `perf/scale-anchor/.!61228!record.md` (B, E, V, A) | low | `jj st` shows it added, 0 bytes | patch: delete |
| 2 | A failed seed waits the full 90-min `kubectl wait` (B, E) | low | `restartPolicy: Never` keeps the registry running and the Pod not Ready; a seed failure is rare and loud | reject (unlikely; fix adds a poll branch) |
| 3 | Errored and timed-out reads are left out of the p95, so a miss can read as a pass (B, E, A) | medium | `note()` adds no sample on an error; `misses()` ignores `errors` | patch: an errored read adds its time as a sample, and errors > 0 is an `<endpoint> errors` miss |
| 4 | `SCAN_WORKERS = 2` is a hand copy of `scan::WORKERS` (B, V, A) | low | the R11 line goes wrong without notice if the Rust value changes | patch: log `scan_workers` on "scanning configured", read it in `toolCosts` |
| 5 | The Revision column names the parent of the measured change (B) | low | as Story 2.12 row 4: `record.md` says so; the task may not call jj | reject (documented) |
| 6 | `fail at build`, the lookup exit and the 25 h exit are untested (B, V) | medium | V deleted `current=build` and the tests still passed | patch: a `build` failure case; lookup and deadline exits rejected (rare, loud) |
| 7 | One failed `trackHealth` ends the run under `set -e` (B, E) | medium | `f(){ false && :; }; f` exits under `set -e`; `poll_health` ends in such a list | patch: `|| true` |
| 8 | Status `in-review` before the full run (B, A) | false | the full run (T8) runs before Build presents; the status is the workflow's step 4 | reject |
| 9 | The `spawn <= elapsed` assertion cannot fail (B, V) | low | both come from one `Instant`, `spawn` first | patch: assert `spawn` < 300 ms |
| 10 | "spawn" and "DB open" say more than they measure (B) | low | `spawn` is the fork/exec only (0 ms); DB open includes Go start-up and a minimal match | patch: `record.md` wording |
| 11 | Progress counts only `scanned`, so failed artifacts stay remaining (B) | low | the spec defines checked as the Checked gauge; the smoke run had 0 failed | reject (as specified; negligible) |
| 12 | `fleet-registry.yaml` has no final newline (B) | low | diff shows `\ No newline at end of file` | patch |
| 13 | A run done after 18 h passes when the projection was ≤ 18 h (E) | medium | `misses()` reads only `projected_h` | patch: `done_s` over 18 h is a throughput miss |
| 14 | A driver Pod stuck Pending waits 25 h (E, A) | low | the loop ends only on Succeeded, Failed or no phase; the smoke run pulled the image | reject (unlikely; fix adds a branch) |
| 15 | A null estimate error shows "+0 %" (E) | low | `null >= 0` is true, so the row shows `+0 %` beside a `miss: estimate` verdict | patch: `not measured` when the error is null |
| 16 | `seconds()` can print "1m 60s" (E) | low | `Math.round(119.7 % 60)` is 60 | patch: round first |
| 17 | The window can end seconds short of 1 h (E, A) | low | the end is `warmup_s + window_s`, the start is the first reading after `warmup_s` | patch: end at `windowStart.at_s + window_s` |
| 18 | The 10 % estimate can be taken later than 10 % (A) | low | it waits for a reading with `estimate_seconds` | patch: take the first reading at 10 %; a missing estimate is a miss |
| 19 | The task test does not check the Tool costs and health cells (V) | medium | V replaced the log with `[]` and skipped `poll_health`; tests passed | patch: assert the cost text, `restarts 0, OOM 0`, and a real R11 line |
| 20 | A run with no tool runs logged still passes (V, A) | medium | `toolCosts` skips lines without `spawn_ms`; nothing checks the count | patch: no Syft or Grype run, or no DB-open sample, is a `tool costs` miss |
| 21 | The driver's phase and stop logic has no test (A) | medium | nothing imports `driver.mjs`; AC-to-test row 1 says "window" | patch: a pure per-reading step in `measure.mjs`, unit-tested |
| 22 | Several opening comments exceed two lines (A) | low | AGENTS.md comment rule | patch: trim |

## Verification

**Commands:**
- `mise run check:test-tasks` -- expected: all pass, including `scale-anchor.test.mjs`
- `mise run check` -- expected: exit 0
- `ARMOURY_SCALE_REPOSITORIES=20 ARMOURY_SCALE_TAGS=3 ARMOURY_SCALE_WARMUP_S=60 ARMOURY_SCALE_WINDOW_S=300 mise run perf:scale-anchor` (test-only timing overrides; the row is `smoke`) -- expected: a `smoke` row, namespace gone
- `mise run perf:scale-anchor` -- expected: one full row; a miss gets a `deferred-work.md` entry

---
title: 'Story 2.13: Prove the scale anchor — initial-evaluation load test'
type: 'feature'
created: '2026-12-08'
status: 'ready-for-dev'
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
- New: `perf/scale-anchor/{fleet.yaml,driver.yaml,driver.mjs,measure.mjs,record.md}`, `mise-tasks/perf/scale-anchor`, `mise-tasks/perf/scale-anchor.test.mjs`.
- Do not change: chart values, `okteto.yaml`, the endpoints' queries, worker counts.

## Tasks & Acceptance

**Execution:**
- [ ] T1 `control-plane/src/tools/mod.rs`, `tools/tests.rs`, `sbom/mod.rs`, `scan/mod.rs` -- spawn and run durations on `Output`, logged on both success lines; one test that `elapsed` covers the run -- AC 1
- [ ] T2 `perf/scale-anchor/fleet.yaml` -- registry, seed (30 pinned bases, parallel `crane append` per tag, sizes from env), Service `fleet-registry` -- AC 1, 4
- [ ] T3 `perf/scale-anchor/measure.mjs` -- pure: percentiles, window rate and projection, estimate error, tool costs from log lines, R11 line, verdict and row -- AC 1-3
- [ ] T4 `perf/scale-anchor/driver.mjs`, `driver.yaml` -- sign in, connect, 10 s rounds, phases, stop rules, verification timing, one final `RESULT {json}` line -- AC 1, 2
- [ ] T5 `mise-tasks/perf/scale-anchor` -- prepare, deploy, driver ConfigMap and Pod, log stream with restart, wait (cap 25 h), restarts and OOM count, row, exit status, cleanup -- AC 1-4
- [ ] T6 `mise-tasks/perf/scale-anchor.test.mjs`, `cluster-context.test.mjs` -- `measure.mjs` units and the matrix rows with shims -- AC 1-4
- [ ] T7 `perf/scale-anchor/record.md`, `AGENTS.md` -- the rules and the table; layout line
- [ ] T8 Run a smoke fleet, then the full run; commit the rows; raise each miss in `deferred-work.md` -- AC 1-3

**Deferred work this story owns or touches:** DW-76 (ledger verification: timed once at the end), DW-84 (enumeration: time to full fleet recorded), DW-86 (memory: restarts and OOM recorded), DW-104 (not exercised: the fleet has no non-image artifacts), DW-109 (the three p95s). The close stage settles or moves each.

**Acceptance Criteria:**
- Given a seeded fleet at the scale anchor (hundreds of repositories, thousands of images), when initial evaluation runs, then throughput is measured for at least 1 hour after a 10-minute warm-up, and the projected completion is 18 hours or less (a 25 % margin to the 24-hour bound), and per-SBOM Syft and Grype subprocess costs (spawn, DB open, run) are recorded (NFR1, NFR3, ARCH28 R11).
- Given that load, when posture, findings-table pages and artifact list endpoints are called, then the posture, findings page (50 rows) and artifact list endpoints each have p95 ≤ 500 ms while the initial evaluation runs, and when 10 % of the backlog is done, the Checking band's estimate is within ±25 % of the actual completion time.
- Given the results, when the story completes, then they are written to the committed performance record; any miss is a blocking finding with the R11 fallback (long-lived Go matcher sidecar) evaluated rather than silently accepted.
- Given the load test, when it is invoked, then it runs as its own mise task outside `mise run check`, with fixtures reusable by the Epic 4 (R2) and Epic 6 (R1) load tests.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|----|----|----|----|
| 1 | `scale-anchor.test.mjs` (projection, window, tool costs); `control-plane/src/tools/tests.rs` (elapsed); full run (T8) | unit + manual run | |
| 2 | `scale-anchor.test.mjs` (p95, estimate error at 10 %); full run (T8) | unit + manual run | |
| 3 | `scale-anchor.test.mjs` (miss row, R11 line, exit 1); the committed rows; DW entries for misses | task unit + review | |
| 4 | review: `mise run perf:scale-anchor` exists, no `perf` step in `check/_default`, sizes by env, fixture files apart from the task | review | |

## Implementation Notes

## Spec Change Log

- 2026-12-08 -- Unattended: kept all goals at the step-1 scope check (one goal: the measured scale-anchor gate). The Epic 2 context was valid (newer than every planning artifact).
- 2026-12-08 -- Unattended: six intent gaps took the recommended option, recorded as D1-D6 in Boundaries: fleet size (300 × 10 from 30 real bases), a run to completion, default chart values, an in-cluster probe at Home's 10 s cadence, tool costs from new log fields, and measure-and-raise without tuning.
- 2026-12-08 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal` (no authentication, authorisation, cryptography or tamper-evidence change; `flow.json` does not list 2.13), so no ATDD stage. The advisor answered HTTP 429, so the plan went on without it.
- 2026-12-08 -- Linear: publishing tasks T1-T8 failed: `save_issue` answered HTTP 400 "exceeded the free issue limit for this workspace", so nothing was created. The manifest holds them as `pending` (`task:story:2:2.13:t1`..`t8`) for Reconcile. INF-43 moved to In Progress.

## Review Triage Log

## Verification

**Commands:**
- `mise run check:test-tasks` -- expected: all pass, including `scale-anchor.test.mjs`
- `mise run check` -- expected: exit 0
- `ARMOURY_SCALE_REPOSITORIES=20 ARMOURY_SCALE_TAGS=3 ARMOURY_SCALE_WARMUP_S=60 ARMOURY_SCALE_WINDOW_S=300 mise run perf:scale-anchor` (test-only timing overrides; the row is `smoke`) -- expected: a `smoke` row, namespace gone
- `mise run perf:scale-anchor` -- expected: one full row; a miss gets a `deferred-work.md` entry

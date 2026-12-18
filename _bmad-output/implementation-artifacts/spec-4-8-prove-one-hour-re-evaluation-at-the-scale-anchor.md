---
title: 'Story 4.8: Prove one-hour re-evaluation at the scale anchor'
type: 'feature'
created: '2026-12-18'
status: 'ready-for-dev'
route: 'dispatch'
risk: 'normal'
review_loop_iteration: 0
story_key: '4-8-prove-one-hour-re-evaluation-at-the-scale-anchor'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-4-context.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** NFR5 (re-evaluation within one hour of a feed update, online or by bundle) is a claim. Nothing measures the `grype db diff` delta, the enrichment re-join or a bundle import at the scale anchor, and ARCH6 still waits for the delta-or-full choice.

**Approach:** A mise task `perf:reeval` reuses the Story 2.13 fleet (300 × 10 + 30 bases) in a fresh `armoury-perf-*` namespace. An in-namespace feed gate gives the control plane two real Grype DBs a week apart. An in-cluster driver evaluates the fleet on the old DB, activates the new one, and times each stage. The task reads the stage times from the control-plane log, appends one row to a committed record and fails on a miss.

## Boundaries & Constraints

**Always:**
- Decisions (unattended, recommended options):
  - (D1) DBs: A = Grype DB built 2026-12-09, B = 2026-12-16 (a 7-day delta, both schema v6.1.10, the size of an air-gapped weekly bundle), C = 2026-12-17 for the full re-check. Archives from `grype.anchore.io`, pinned by path and SHA-256 (from the dev deployment's `feeds.grype_databases`). A missing archive fails the run.
  - (D2) Feed gate: an in-namespace Node server lists A, B or C and proxies the archives and the four enrichment sources. The control plane reads it through the existing `ARMOURY_TEST_*` URLs, with `ARMOURY_FEEDS_UPDATE_INTERVAL=1m` and `ARMOURY_ENRICHMENT_UPDATE_INTERVAL=2m`, set by `kubectl set env` in the perf namespace before connect. Otherwise default chart values. No new code path or chart value.
  - (D3) One instance can re-evaluate A → B only once, so one invocation measures one path: `ARMOURY_REEVAL_SOURCE=online` (default; ACs 1, 2) or `bundle` (AC 3; air-gapped, its own namespace and fleet). Each appends one row; the story runs both, concurrently allowed.
  - (D4) Each bound starts at the feed update: online at B's `Grype DB activated` log line, bundle at the upload start of bundle B (the import counts). Done = `fleet evaluated against the Grype DB` for B. From log timestamps: diff (`computing the Grype DB delta` → `re-evaluation started`), subset (`selected` of the done scans), re-match (`re-evaluation started` → done).
  - (D5) Full re-check (online, last): the gate lists C and the task deletes the control-plane Pod. Its emptyDir then holds only C, so `reeval` runs `full`, as after any Pod restart. Timed from C's activation until done or 60 min, with a projection from `SBOM scanned` lines when not done. Choose full only when done ≤ 45 min; record the choice in `architecture.md`.
  - (D6) Enrichment-only update (online): the gate answers 503 for KEV, EPSS, CVE List and OSV until the fleet is on B, then opens each. Joins are at read time, so the re-join time per feed = the first proxied request after the open → the first posture read with that feed's `as_of`. A first load (CVE List baseline, OSV records of every finding alias) is the worst case. The gate closes each feed after its activation.
  - (D7) Bundle path: `ARMOURY_AIR_GAPPED=true` with extra egress to `fleet-registry`. A cosign key pair from the pinned workstation cosign; its public key is trusted by env and its private key sits in a Secret. Bundles come from `armoury bundle create` in a Pod of the built image, with `--scope` from `armoury bundle scope`: bundle A before connect, bundle B after the fleet is on A.
  - (D8) Measure, do not tune (as Story 2.13 D6). Also recorded, without a gate: the initial evaluation time on A (DW-111), read p95s on the evaluated fleet (DW-109), one ledger verification (DW-76), restarts and OOM kills (DW-86), and database growth from `/api/v1/health` (DW-146).
- Gates: delta (D4), each enrichment feed (D6) and bundle (D4) ≤ 1 h. A fleet below 300 × 10 is `smoke`, never `pass`.
- D3 context rules, namespace created `--use=false` and deleted on every exit, stdin closed: as `perf:scale-anchor`.

**Never:** part of `mise run check`, `ci:*` or `mise run e2e`; a miss recorded as a pass; a change to `reeval`, `scan`, chart defaults or worker counts to make a run pass; secrets in the record or in Pod args.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Pass | full fleet, every gate met | row `pass` with the stage times and the choice, exit 0 | namespace deleted |
| Miss | any gate above 1 h, or a stage not measured | row `miss: <gates>` with every number and the R11 line, exit 1 | namespace deleted |
| Full re-check slower | not done 60 min after C | row keeps `pass`/`miss` from the gates; full `not done (N of M, projected X)`; choice `delta` | — |
| Step fails | seed, build, deploy, bundle, logs or driver fails | row `fail at <step>`, exit 1 | namespace deleted |
| Interrupt | Ctrl-C or SIGTERM | no row; exit 130 or 143 | namespace deleted |
| Smoke | fleet below 300 × 10 | `smoke` / `smoke miss: …` | as above |

</frozen-after-approval>

## Code Map

- `mise-tasks/perf/scale-anchor` -- model: namespace, `okteto build` then `deploy --no-build --wait`, `stream`, `poll_health`, `revision`, cleanup trap, row. Third use of the namespace lifecycle: move the shared functions into one sourced file under `perf/` for both tasks, without a behaviour change (its test must stay green).
- `perf/scale-anchor/{fleet-registry.yaml,driver.yaml,measure.mjs}` -- reuse unchanged: the fleet; the driver Pod (it runs `driver.mjs` from ConfigMap `scale-driver`, settings by `envFrom`); `noteRead`, `summarise`, `toolCosts`, `r11Line`, `trackHealth`, `seconds`, `row`, `fleetText`.
- `perf/scale-anchor/driver.mjs` -- model for sign-in, connect and timed reads.
- `control-plane/src/reeval/mod.rs` -- log lines of D4; `full` when `feeds.latest_two()` has no previous folder. `store.rs` `SELECT` (selection rule).
- `control-plane/src/feeds/listing.rs` -- `ARMOURY_TEST_GRYPE_DB_LISTING`, listing fields `status, schemaVersion, built, path, checksum`; the archive path is relative to the listing URL. `feeds/schedule.rs` logs `Grype DB activated`.
- `control-plane/src/enrichment/schedule.rs` -- `ARMOURY_TEST_{KEV,EPSS,CVE_LIST,OSV_API,OSV_ALL}_URL` (defaults in `enrichment/mod.rs` L31-39); failures retry at `min(backoff, interval)`.
- `control-plane/src/feeds/bundle/` -- `armoury bundle scope|create --key --scope --out` (`create` uses the same listing variable and refuses air-gapped); import `POST /api/v1/feed-bundles` (admin, `application/octet-stream`); log `feed bundle imported`. Trust: env `ARMOURY_BUNDLE_TRUSTED_PUBLIC_KEYS` (newline-joined PEMs).
- API: `GET /api/v1/posture` -- `checking.{active,reevaluating}`, `provenance.freshness[].{feed,as_of}` (`vulnerability_db` `as_of` = the current DB's build time); `GET /api/v1/health` (database size).
- `okteto.yaml` -- `--var ARMOURY_AIR_GAPPED`, `--var ARMOURY_EXTRA_EGRESS` (as `ci:e2e`). Do not change it.
- Final image is distroless: run `armoury` and `cosign` directly, no shell.
- New: `perf/reeval/{databases.json,feed-gate.mjs,feed-gate.yaml,bundle-maker.yaml,driver.mjs,measure.mjs,record.md}`, `mise-tasks/perf/reeval`, `mise-tasks/perf/reeval.test.mjs`.

## Tasks & Acceptance

**Execution:**
- [ ] T1 `perf/reeval/databases.json`, `feed-gate.mjs`, `feed-gate.yaml` -- pinned A/B/C; listing per selected DB, archive proxy for the pinned paths only, enrichment proxies with open/close, admin routes and first-request times -- AC 1, 2
- [ ] T2 `perf/reeval/bundle-maker.yaml` -- init container `armoury bundle create` (key Secret, scope ConfigMap, gate listing), then a static server for the tar -- AC 3
- [ ] T3 `perf/reeval/measure.mjs` -- pure: stage times from log lines, gates, full-re-check projection and choice, verdict, row cells, R11 line -- AC 1-4
- [ ] T4 `perf/reeval/driver.mjs` -- sign in, (bundle A), connect, wait for the initial evaluation, phases of D4-D6, `NEED restart` / `NEED bundle-b` lines, reads every 10 s, verification, one `RESULT {json}` -- AC 1-3
- [ ] T5 `mise-tasks/perf/reeval` and the shared namespace file -- seed, build, deploy, env, bundles, driver, act on `NEED` lines, log stream, row, exit, cleanup -- AC 1-5
- [ ] T6 `mise-tasks/perf/reeval.test.mjs`, `cluster-context.test.mjs` -- `measure.mjs` units and the matrix rows with shims -- AC 1-5
- [ ] T7 `perf/reeval/record.md`, `AGENTS.md` layout line -- rules and table
- [ ] T8 Smoke runs of both paths, then both full runs; commit the rows; record the ARCH6 choice in `_bmad-output/planning-artifacts/architecture.md` (Feed delta paragraph); raise each miss in `deferred-work.md` -- AC 1-4

**Open deferred work this story owns or touches:** DW-76, DW-86, DW-109, DW-146 (measured by the full online run), DW-111 (owner Daniel: the initial evaluation time on A, progress only), DW-158 (bundle `create`, `verify` and a trusted-key import run in the final image), DW-145 (the diff time is measured; the fallback code is outside the ACs), DW-144 (C ≠ B, so not settled), DW-148 (outside the ACs). The close stage settles or moves each.

**Acceptance Criteria:**
- Given the Story 2.13 scale-anchor fixtures and two realistic database versions (including a large feed delta), when the new version activates, then fleet-wide re-evaluation completes within one hour, with the delta-computation stage (`grype db diff`), subset size and re-match time each measured separately (NFR5, ARCH28 R2), and a full re-check of every stored SBOM is measured on the same fixtures, and both results are recorded; choose the full re-check only if it completes in 45 minutes or less (a 25 % margin to the one-hour bound), otherwise keep `grype db diff`; record the choice in `architecture.md` (ARCH6).
- Given an enrichment-only update (KEV, EPSS, OSV or CNA re-join), when it activates, then the re-join completes within the same one-hour bound.
- Given an offline bundle import of the same delta, when it activates, then it meets the same bound.
- Given the results, when the story completes, then they are appended to the committed performance record; a miss is a blocking finding with the R11 fallback evaluated rather than accepted.
- Given the load test, when it is invoked, then it runs as its own mise task outside `mise run check`.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|----|-----------------------------|-------|--------|
| 1 | `mise-tasks/perf/reeval.test.mjs` (stage times, full projection, choice); full online run (T8); `architecture.md` line | unit + manual run | |
| 2 | `reeval.test.mjs` (per-feed re-join); full online run (T8) | unit + manual run | |
| 3 | `reeval.test.mjs` (bundle bound from upload start); full bundle run (T8) | unit + manual run | |
| 4 | `reeval.test.mjs` (miss row, R11 line, exit 1); committed rows; DW entries for misses | task unit + review | |
| 5 | review: `mise run perf:reeval` exists, no `perf` step in `check/*` or `ci/*` | review | |

## Implementation Notes

## Spec Change Log

- 2026-12-18 -- Unattended: kept one goal at the step-1 scope check (the measured NFR5 re-evaluation gate). The Epic 4 context was valid (no planning artifact newer).
- 2026-12-18 -- Unattended: eight intent gaps took the recommended option, recorded as D1-D8 in Boundaries: three pinned real DBs (a 7-day delta), an in-namespace feed gate through the existing `ARMOURY_TEST_*` URLs, one path per invocation, bounds from the feed update, the full re-check after a Pod restart, the enrichment gate, the air-gapped bundle path, and measure-and-raise.
- 2026-12-18 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal` (no authentication, authorisation, signing or tamper-evidence change; `flow.json` does not list 4.8), so no ATDD stage. Spec about 3,000 tokens, inside the 4,000 target. Advisor (initial) saw only a failed `curl` to `localhost:8080` (the dev port-forward was down); its rule "no new ingestion path or test-only back door" holds: the plan uses only the existing `ARMOURY_TEST_*` variables in a perf namespace.
- 2026-12-18 -- Linear: drift gate `plan --check` reports only `no-baseline` for stories 4.12 and 4.13. INF-57 moved to In Progress (confirmed). Creating task T1 failed with the free issue limit (HTTP 400, request `a6bdb8e8ad694482`), so T1-T8 are `pending` in the manifest for Reconcile.

## Review Triage Log

## Verification

**Commands:**
- `mise run check:test-tasks` -- expected: all pass, including `reeval.test.mjs` and `scale-anchor.test.mjs`
- `mise run check` -- expected: exit 0
- `ARMOURY_SCALE_REPOSITORIES=10 ARMOURY_SCALE_TAGS=2 mise run perf:reeval` and the same with `ARMOURY_REEVAL_SOURCE=bundle` -- expected: `smoke` rows, namespaces gone
- `mise run perf:reeval` and `ARMOURY_REEVAL_SOURCE=bundle mise run perf:reeval` -- expected: one full row each; a miss gets a `deferred-work.md` entry

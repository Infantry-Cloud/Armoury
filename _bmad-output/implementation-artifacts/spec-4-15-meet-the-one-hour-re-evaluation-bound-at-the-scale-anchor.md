---
title: 'Story 4.15: Meet the one-hour re-evaluation bound at the scale anchor'
type: 'feature'
created: '2026-12-22'
status: 'done'
baseline_commit: 'f38d1ee6e86ac82e8e894165cbf7de458303c789'
route: 'dispatch'
risk: 'normal'
review_loop_iteration: 0
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-4-context.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** After a feed update, re-evaluation of 3,030 images takes a projected 4 to 20 hours. NFR5 allows one hour (DW-181).

**Approach:** Remove the cost that is not matching, use the CPU that the Pod has, and keep the previous Grype DB over a restart. The Open Questions decide the rest.

**Decisions (Daniel, 2026-12-22):**
- The image builds Grype 0.122.1 from its source with the fix of pull request 3947, until a release has it. The recorded version says so.
- Each feed update checks every stored SBOM again; the database comparison is removed (Correct Course).
- At about 3,000 images the documented control-plane size is 8 CPU cores. The lab needs a node with 8 or more cores for the final run.
- Unattended, 2026-12-23: the text of `sprint-change-proposal-2026-12-22-full-recheck.md` is applied as recommended, items 1 to 6.
- Daniel, 2026-12-23: the lab cannot get more compute, and the loop must continue. AC 3 changes through `sprint-change-proposal-2026-12-23-no-8-core-node.md` (the text is the agent's recommendation).

## Boundaries & Constraints

**Always:** Each finding is what one Grype run on that SBOM alone gives (FR6). A failed step keeps the previous DB active. `perf:reeval` runs one time, at the end, after small isolated tests.

**Never:** One Grype run for several SBOMs: Grype drops matches when two versions of a package are in one document (measured, see Design Notes). No read of Grype's SQLite file by Armoury.

</frozen-after-approval>

## Code Map

- `control-plane/Dockerfile` (stage `grype`) -- the pinned release archive and its SHA-256; two COPY lines. `scan/tests.rs` compares the pin with `mise.toml` and `mise.lock`.
- `control-plane/src/scan/grype.rs::grype_call` -- Grype's one argv and environment. `feeds::db_env` (import, status) must not change.
- `control-plane/src/scan/mod.rs::workers` -- `ARMOURY_SCAN_WORKERS`, default 2; `inventory/sbom/mod.rs::workers` already takes the CPU limit. `main.rs` passes `available_parallelism`.
- `control-plane/src/reeval/{mod,delta,store}.rs` -- the diff, the selection and the run. With `$2` NULL, `store::SELECT` already selects every `done` scan that is not on the DB.
- `control-plane/src/reeval/store.rs::WAITING_JOB` -- counts only a job without an error (DW-180).
- `control-plane/src/scan/store.rs::done`, `scan/osv/follow.rs::pass` -- the race of DW-199.
- `control-plane/src/feeds/mod.rs::latest_two` -- only `reeval` uses the previous DB.
- `charts/armoury/charts/control-plane/values.yaml`, `charts/armoury/README.md` -- limits 4 CPU and 5Gi, the worker text, the `/tmp` text.
- `perf/reeval/{measure,driver}.mjs`, `mise-tasks/perf/reeval{,.test.mjs}`, `perf/reeval/record.md` -- the stages, gates and row.
- `control-plane/tests/reeval_{runs,fallbacks,coalesce,equivalence}.rs`, `bundle_import.rs`, `osv_passes.rs`, `blackbox/{reeval,scan}.rs` -- the served tests of the delta.

## Tasks & Acceptance

**Execution** (order of proposal item 6):
- [x] T1 `control-plane/Dockerfile`, `control-plane/grype/skip-unused-db-hash.patch`, `scan/grype.rs`, `scan/tests.rs` -- build Grype `0.122.1+pr3947` from the pinned source and Go image; the scan call sets `GRYPE_DB_VALIDATE_BY_HASH_ON_START=false`, `GOMAXPROCS=1`, `GOGC=400` -- the two hashes are the fixed cost of a scan.
- [x] T2 `scan/mod.rs`, `main.rs`, `charts/armoury/` -- scan workers default to the CPU limit, at least 2; document 8 CPU for about 3,000 images.
- [x] T3 `reeval/`, the served tests -- each new DB re-checks every stored SBOM; the delta code stays without a caller until T8.
- [x] T4 `reeval/store.rs` -- a run waits while a failed rescan of its selection retries, up to its third failure (DW-180).
- [x] T5 `scan/store.rs`, `scan/osv/follow.rs`, `tests/osv_passes.rs` -- the OSV pass waits for the scans that started before it (DW-199).
- [x] T6 `perf/reeval/`, `mise-tasks/perf/reeval*` -- the full re-check in place of the diff stages, the CPU and memory of the documented size, the OSV pass in `fleet` mode, the bundle size (DW-194).
- [x] T7 lab -- a smoke `perf:reeval` run on a small fleet, online and by bundle, on 4 cores; the projection to 3,030 images (Change Log).
- Moved to DW-205, not done: T8 only when T7 projects 45 min or less: remove `reeval/delta.rs`, the selection by match keys, `latest_two`, the index writes and their tests.
- Moved to DW-181, not done: T9 lab -- `mise run perf:reeval` one time online and one time by bundle, on 8 cores; both rows `pass`.

**Acceptance Criteria** (from `epics.md`, amended 2026-12-22):

**Given** the dev measurement of 2026-12-21 (one Grype run: 57 s DB load, 38 ms matching, the 4.3 GB DB
not held in the Pod's page cache; corrected 2026-12-22: that Pod had a full page cache, and the fixed cost
of a scan is that Grype hashes the whole DB two times, anchore/grype issue 3946)
**When** this story is planned
**Then** the fix is chosen from the measured options (a memory limit that holds the DB, the R11 matcher
that keeps the DB open, more scan workers, a narrower selection after the DW-144 test, a shorter diff)
and recorded in `architecture.md`.

**Given** a control-plane Pod restart
**When** the next feed update activates
**Then** the update needs no previous Grype DB: the re-evaluation is the same as without the restart
(amended 2026-12-22).

**Given** the Story 4.8 fixtures and `mise run perf:reeval`
**When** it runs online and by bundle
**Then** both paths pass as a smoke run (50 images) on the lab (4 CPU cores), with the re-match time, the OSV pass
in `fleet` mode and the size of the bundle recorded, and the time for 3,030 images is recorded as a projection
(amended 2026-12-23, sprint-change-proposal-2026-12-23-no-8-core-node.md: the lab has no node with 8 cores, so the proof of
NFR5 at the scale anchor stays open in DW-181).

**Open deferred work:** DW-181 (high), DW-194 items 2 and 3, DW-199, DW-145, DW-180.

## AC-to-test

| AC | Planned test | Level | Result |
| --- | --- | --- | --- |
| 1 The fix is chosen and recorded | Manual: `architecture.md` "Substrate Integration", Grype line | manual | Recorded |
| 2 A restart needs no previous DB | `control-plane/tests/reeval_fallbacks.rs::after_a_restart_the_next_db_rechecks_every_scan` and `reeval_runs.rs::a_new_db_rescans_every_stored_sbom` (the same run without the restart) | served, DB | Pass (2026-12-23) |
| 3 Both `perf:reeval` smoke rows pass on the lab (amended 2026-12-23) | `mise run perf:reeval` online and by bundle; `mise-tasks/perf/reeval.test.mjs` (stages, gates, row) | load, task | Pass (rows 2026-12-23T17:07Z and 17:42Z). NFR5 at 3,030 images: **not proven** (DW-181) |
| 4.2 AC 2 (amended) | `control-plane/tests/reeval_equivalence.rs::a_re_evaluation_stores_what_one_grype_run_on_each_sbom_gives` | served, real Grype | Pass (2026-12-23) |

## Implementation Notes

**Hand-off at the end of the planning session (2026-12-22). No product code is written.**

- **Not approved yet:** Daniel chose the three decisions in the Intent. He has not approved the text of `sprint-change-proposal-2026-12-22-full-recheck.md`, so `epics.md` and `architecture.md` are unchanged. The Execution task list waits for that text; item 6 of the proposal gives the order of work.
- **Blocked on Daniel:** the measurement needs a lab node with 8 or more CPU cores. The node of this session (`prod-microcloud-k8s-worker-2`) has 4. Do not remove the delta code before that measurement projects 45 min or less.
- **Build recipe of the fixed Grype (tested):** source of tag `v0.122.1`; in `grype/db/v6/installation/curator.go`, `Status()` calls `validateIntegrity` only when `c.config.ValidateChecksum` is true (pull request 3947); Go 1.26.12 (`go.mod` asks for 1.26.10); `CGO_ENABLED=0 go build -trimpath -ldflags "-s -w -X main.version=<version>" ./cmd/grype`. The scan needs `GRYPE_DB_VALIDATE_BY_HASH_ON_START=false`; without it the fixed binary still hashes. `grype db import` and `grype db status` must keep the check on, so an activation still fails closed.
- **To settle in the plan:** the recorded version (`descriptor.version` comes from `main.version`), the checksum pins of the source and the Go toolchain, the `mise.toml` pin that local tests use (the official binary, same output), and arm64.
- **To add on approval:** a ledger entry for the compression of stored scan results (about 0.9 GB for each full re-check at 3,030 images, about 90 MB with gzip).
- The scripts and binaries of the measurements were in `/tmp/s415` and are not kept. The lab Pod is deleted.

## Spec Change Log

- 2026-12-23 -- Unattended: the open question (approval of the proposal text) took the recommended option; `epics.md` and `architecture.md` have the amended text. Reason: Daniel decided the substance on 2026-12-22, and only the words were open.
- 2026-12-23 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal`: no authentication, authorisation, signing or tamper-evidence change.
- 2026-12-23 -- The three lab workers that take a Pod have 4 cores each (`nproc`, AMD EPYC 7351P); a Pod that asks for 4.5 CPU stays `Pending`. So T7 (as the gate of T8), T8 and T9 wait for a node with 8 cores.
- 2026-12-23 -- T1 to T6 are written. 28 served tests pass (`reeval_*`, `osv_*`, `bundle_import`, `scan*`). Negative proof in a copy: without the wait, `osv_passes::a_pass_waits_for_a_scan_that_read_the_older_records` fails (the pass has 0 artifacts, so DW-199 is real); with the old rule, `reeval_fallbacks::a_run_waits_for_the_retry_of_a_failed_rescan` fails.
- 2026-12-23 -- Unattended: `ammonia` 4.2.5 to 4.2.7 (RUSTSEC-2026-0716, published 2026-12-22), because `check:rust` was red. Armoury uses only `is_html`, so it was not exposed.
- 2026-12-23 -- `check:workflows` needs `MISE_SHELLCHECK_VERSION=0.12.0` on this workstation: another project installed the mise shim of `shellcheck`, which this repository does not pin, and `actionlint` then fails on it.
- 2026-12-23 -- The change also holds edits of `.pi/extensions/bmad-flow/`, `_bmad/custom/` and `mise-tasks/check/bmad-flow*` that a different session made in this checkout (09:49 to 09:59). They are not part of this story and not in its review diff.
- 2026-12-23 -- After the review patches: `mise run check` passes (all steps, `api` included) and `check:test-tasks` passes (134). `check:test-db`: 279 of 304 passed. 22 failures came after the port-forward ended (the `okteto` credential command failed) and passed in a second run. `enumeration::a_prefix_of_many_pages_stops_at_its_end` and `onboarding::a_deleted_repository_is_marked_at_the_end_of_the_run` failed two times and passed in a third run. **`enumeration::a_stopped_enumeration_resumes_at_its_cursor` never passed on this workstation today:** it waits at most 180 s, and a round trip to the test Pod took 348 ms (median). A copy without this story's enumeration change gave the same result two times (that test fails, the other two pass). CI (`pod-ip`) must decide.
- 2026-12-23 -- Dev deployment: the Pod serves the patch (`grype version` says `0.122.1+pr3947`). Check again on 14 images: the same finding counts as with the release (for example 733, 732, 687 and 675), no new finding version and no `scan.reevaluated` entry. No re-evaluation ran there, because an earlier Pod had already checked the fleet on the DB of today; the smoke runs show it.
- 2026-12-23 -- Smoke `perf:reeval` (50 images, 4 cores): online and bundle rows are `smoke`, no gate missed. OSV pass 16 s, bundle 231 MB, import 8m 46s, re-check after a restart 1m 40s. Two earlier rows are `fail at env`: two parallel runs and the dev Pod had no node for a rollout (DW-86).
- 2026-12-23 -- **Projection for T7, arithmetic and not a measurement:** the mean Grype run in the full system was 7.7 s (online) and 6.1 s (bundle) with 4 workers. For 3,030 images that is 97 and 77 min on 4 cores, and 49 and 39 min on 8 cores if it scales linearly. So 8 cores can meet the one-hour bound with a small margin (the bundle path adds about 9 min of import), but the 45 min limit of T8 is not certain.
- 2026-12-23 -- **Stopped (blocker for Daniel):** T7, T8, T9 and AC 3 need a lab node with 8 or more cores. The stage does not hand over to the close stage, because the story cannot be `done`. To continue: add the node, then run Build again with this spec; it starts at T7.
- 2026-12-23 -- Daniel: no more compute is possible, and the loop must continue. This replaces the line "Stopped" above. AC 3 changed through Correct Course (`sprint-change-proposal-2026-12-23-no-8-core-node.md`); T8 moved to DW-205 and T9 to DW-181. The review patches of pass 1 had no second review pass.
- 2026-12-23 -- For the close stage: `ci-gate` must be green, `enumeration::a_stopped_enumeration_resumes_at_its_cursor` (DW-119) included. DW-181 and DW-205 do not belong to this story any more; do not resolve them.
- 2026-12-23 (close) -- `mise run check` passed on `a5fc3e15`. `localhost:8080/readyz` did not answer: no local `okteto up` session ran, while the dev Pod was healthy. The stage stopped and reported it. Unattended: the loop then said to continue with the recommended option, so the agent started `mise run dev`; `readyz` answers 200.
- 2026-12-23 (close) -- The dev Pod serves the patch: the SHA-256 of each file in `control-plane/src`, `control-plane/migrations` and `web/build` and of the Cargo files (372) equals the workstation's, the binary is newer than its sources, and `grype version` says `0.122.1+pr3947`.
- 2026-12-23 (close) -- `mise run e2e`: run 1 failed 1 of 58 (`shell.spec.ts:59`, Access was still loading after 5 s; a Grype DB import ran in the Pod during part of the run; DW-102). Run 2 on the same patch passed 58 of 58. No test or bound changed.
- 2026-12-23 (close) -- Unattended: `develop` pushed at `a5fc3e15`, with the edits of the other session (`.pi`, `_bmad/custom`, `bmad-flow*`) in the same change: only Daniel may split it.
- 2026-12-23 (close) -- CI run 51407412818 (https://github.com/Infantry-Cloud/Armoury/actions/runs/51407412818) on `a5fc3e15`, attempt 1, read through the GitHub Actions MCP: `fast`, `codeql` and `e2e` (61, 1, 3) success; `cluster` failure, so `ci-gate` failure. In `cluster`, `check:test-db` passed 304 of 304, `enumeration::a_stopped_enumeration_resumes_at_its_cursor` (8.4 s) included. Then VAL-7 reached its 300 s limit: the test container of `gen:api` did not start (DW-124). The `build` run 51407412996 failed too: 10 min in the Okteto build queue. VAL-7 passed on the workstation at 20:06Z (452 s).
- 2026-12-23 (close) -- **Close stopped:** `ci-gate` is red, so the story stays in `review`. No defect of the patch was found. The kickoff allows a fix or a stop, and a rerun of a CI job is Daniel's decision (DW-195). No rerun was started. Recommended: rerun the failed jobs of run 51407412818.
- 2026-12-23 (close) -- Unattended: the recommended option of the stop: rerun only the failed jobs of CI run 51407412818 (as at the close of Story 4.14), after the build service answered again (`check:api` in 53 s at 20:08Z). The commit is the same, and no check or limit changed.
- 2026-12-23 (close) -- CI run 51407412818 on `a5fc3e15`, attempt 2, read through the GitHub Actions MCP: `cluster` success (`check:test-db` 304 of 304, VAL-7 in 207 s) and `ci-gate` success (20:30:37Z); `fast`, `codeql` and `e2e` (61, 1, 3) success from attempt 1. This replaces the line "Close stopped" above. The `build` run 51407412996 stays failed (build queue); `ci-gate` does not include it, and it was not rerun.
- 2026-12-23 (close) -- Story closed: sprint status `done`. Review: the Build review layers (pass 1); the review patches had no second pass; the story is not high risk. NFR5 at 3,030 images is **not proven** (DW-181). Deferred work: DW-145, DW-180 and DW-199 are `resolved`; this story owns no open entry. DW-181 and DW-205 (Daniel), DW-194 (`perf/reeval/`), DW-204 (`blob/`), DW-86, DW-102, DW-119 and DW-124 keep their owners.
- 2026-12-23 (close) -- Linear (Done): no issue has the story's marker; creating it in Done failed with the free issue limit. The story, its tasks and the Done note stay `pending` for Reconcile.

## Review Triage Log

Review pass 1 (2026-12-23), four layers on `anthropic/claude-fable-5-2` over the story diff (baseline `f38d1ee6` to `@`, without `_bmad*`, `.pi` and `bmad-flow*`): Blind Hunter (B1-B12), Edge Case Hunter (E1-E5), Verification Gap (V1-V4, VO1-VO2), Acceptance Auditor (A1-A8). The step-03 subagent was stopped and cannot be continued, so the patches were applied in this session.

| ID | Finding | Verdict | Evidence | Route |
|----|---------|---------|----------|-------|
| B1 | A run also rescans removed software | medium | true: `SELECT` had no scope, and the amended 4.2 AC 1 says "in scope"; the cost grows with each removed digest | patch: `IN_SCOPE` in the selection; migration 0033 (a `full` run does not speak for what it left out); a returned digest gets a scan; `reeval_runs.rs::removed_software_is_rescanned_only_when_it_returns`, `reeval_view.rs` |
| B2 | No integrity check of the DB after the import | low | true and intended: the per-scan hash is the cost that this story removes; import and status keep it, nothing writes to the DB folder after activation, and SQLite reports a broken page | reject |
| B3, A1 (docs), VO2 | The chart text states the one-hour bound as a fact | medium | no row on 8 cores exists | patch: README and `values.yaml` say "target" and "projection" |
| A1 | AC 3, T7, T8 and T9 are open | high | true; no lab node has 8 cores | stays open: DW-181 and the story status, not a code change |
| B4, E3, A7, VO1 | The memory text is old: 4 scan workers and `GOGC=400` | low | the largest run had 189 MB resident (27 bases, workstation), so 4 runs need about 0.8 GB of 5 GiB | patch: the comment says 200 MB |
| B5, E2 | No upper limit of the default workers without a CPU limit | low | the chart sets a CPU limit, the SBOM workers have the same rule, and the README names the connections | patch: one README sentence; no new limit |
| B6, A4 | The storage of a full re-check is not documented and has no ledger entry | medium | about 0.9 GB for each update at 3,030 images | patch: README "Size"; new DW-204 |
| B7, V2 | No test tells the third failure from the second | medium (gap) | `< 2` passed | patch: `a_rescan_that_fails_three_times_is_counted` also checks the wait after failure 2 |
| E1 | The job's failures from before the run count too | low | true for software that already failed three times; the count in the entry is right at that time and a later retry corrects the scan | patch: the `ponytail:` comment names it |
| B8, E5, A2 | A `pass` row does not prove the documented size | medium | true | patch: at the scale anchor another scan worker count than 8 is a miss (`size`) |
| B9, V3 | A failed start of a run has no test any more; the posture time assertion is gone | medium (gap) | the deleted test covered both | patch: `reeval_fallbacks.rs::a_failed_start_records_no_run_until_it_succeeds`; the posture assertion is back |
| B10, V1, A3 | No test runs the patched Grype | medium (gap) | true | patch: the image build runs the pull request's own test; without the fix it fails (tried). The dev deployment and `perf:reeval` run the binary |
| B10 (comment) | `mise.toml` says that the image's checksum test reads the pin | low | true | patch |
| B11 | Two Grype version labels until the next DB | low | true after each Grype change, also before this story; the next DB ends it | reject |
| B12 | The change holds files of another session | - | true, see the Change Log | for Daniel: only he may split a change |
| E4, A6 | A short phase cap can end the driver's wait before the restart | low | true for a smoke run | patch: the driver waits the OSV hour too |
| V4 | The driver's result keys are tested only against fixtures | low | true | covered by the two smoke runs of 2026-12-23 |
| A5 | The equivalence test compares the product with itself | low | the design allows it: a second instance that never had A | reject |
| A8 | A comment of four lines in the Dockerfile | low | true | patch |

## Design Notes

Measured on 2026-12-22 with Grype 0.122.1 and the pinned DBs A, B and C. The lab Pod had 4 CPUs (AMD EPYC 7351P) and 5 GiB.

- **The cause of the DB load.** `curator.Status()` hashes the whole 3.8 GB DB two times in each scan. `GRYPE_DB_VALIDATE_BY_HASH_ON_START=false` does not stop it (anchore/grype issue 3946). With the fix of pull request 3947, the output document was the same for 14 real SBOMs (workstation) and for the 30 bases of the scale fleet (lab).
- **Throughput on the lab, Grype only, 30 bases, as time for 3,030 scans:** release with 2 workers 171 min (today); release with 4 workers 114 min; fixed with 2 workers 88 min; fixed with 4, 6 or 8 workers 58 to 60 min; fixed with 4 workers and `GOMAXPROCS=1` 53 min. From 4 workers the CPU is the limit (3.3 to 3.8 CPU seconds for each run).
- **The full system is slower than this test.** The `perf:reeval` rows had a mean Grype run of 11.5 to 14.4 s with 2 workers; the isolated test had 6.8 s.
- **The diff** took 10 to 12 min on the workstation and 24 to 28 min on the lab. A 1-day delta (B to C) took as long as the 7-day delta (A to B), so its cost does not follow the size of the change.
- **One run for several SBOMs is rejected.** `debian`, `python` and `ruby` in one document lost 6 matches each for `debian` and `ruby` (glibc, CVE-2023-6246, 6779 and 6780), because `python` holds a fixed version. After the fix it is also not faster: 1.9 CPU seconds for each SBOM against 1.1 (workstation).
- **The scale fleet has only 30 different package sets** (300 x 10 images on 30 bases, each with one marker layer). Any reuse between equal SBOMs makes the fixture look much better than a real fleet.
- **The selection does not save work at the scale anchor.** By package key, the 1-day delta B to C touches 29 of the 30 bases and the 7-day delta A to B touches 28. The 28 % of the dev instance is not typical of the fixture. In the time of one diff (about 25 min), 4 cores do about 1,400 scans, so a delta wins only when it leaves out more scans than that (Grype only).
- **Second lab measurement (2026-12-23),** 27 of the 30 bases two times, 4 workers, 4 CPUs, 5 GiB, DB B, Grype only, as time for 3,030 scans: fixed build 60 to 61 min; `GOMAXPROCS=1` 58; `GOGC=400` 56; both 52; both with 5 workers 53, with 6 workers 58; `GOGC=off` with a 512 MiB limit 57 to 58 (the heap takes page cache from the DB). A CPU profile shows about 80 % in the matcher's SQLite queries, so no fixed cost is left to remove with a setting.

- **T1.** Stage `grype`: `FROM docker.io/library/golang:1.26.12-bookworm@sha256:d82c8c8dab5c865232fec0667bc1d1e7796800739ec1cac0c9ba88dd744adeb0 AS grype`; `ARG GRYPE_VERSION=0.122.1`; `ARG GRYPE_SOURCE_SHA256=d801d084d24d19cd916a3cb4aaa1e12b26833f50698cd968c9ff815a0e7839b4` (archive `https://github.com/anchore/grype/archive/refs/tags/v0.122.1.tar.gz`); `COPY` the patch (the `curator.go` hunk of pull request 3947 at `754a7a2c3716`), `git apply`, `GOTOOLCHAIN=local CGO_ENABLED=0 GOARCH=$TARGETARCH go build -trimpath -ldflags "-s -w -X main.version=${GRYPE_VERSION}+pr3947" ./cmd/grype`. `go.sum` pins the modules. `mise.toml` keeps the official 0.122.1 for the tests: same output documents. `scan/tests.rs` compares the version with `mise.toml` and checks the source sum, the patch and the version suffix.
- **T3.** `start_new` starts `Run { previous: None, diff_key: None }`; `mode` is then `full`. The delta path keeps its unit tests; mark it `#[expect(dead_code, reason = "Story 4.15 T8")]` at the smallest scope. The served tests move to the full run: every `done` scan is selected, no `db diff` call happens. The test of a failed diff goes, because no diff runs (DW-145). The equivalence test compares each artifact's stored findings after the run on B with the pinned Grype run on its SBOM alone (parse the same document, or scan each case in a second instance that starts on B).
- **T4.** An open job with fewer than 3 errors still waits: about 3 min of backoff (1 and 2 min). `ponytail:` a rescan that fails longer is counted in `not_reevaluated`, and its retry still corrects the software later.
- **T5.** `store::done` takes a shared transaction advisory lock before it reads the OSV records. `follow::pass` takes the same lock exclusively in a short transaction, after it reads the newest snapshot and before it lists the artifacts. So each scan that began before is committed and listed, and each later one sees the snapshot. No migration. Name the lock key once in `scan/osv/mod.rs`.
- **T6.** Gates: `online` or `bundle` (activation or upload start to done, 1 h), its subset, re-match, not re-evaluated and posture; each re-join; online also `osv pass` (1 h; `ARMOURY_OSV_MODE=fleet` in the `env` step; from the OSV snapshot's activation to `fleet evaluated against OSV`) and `after a restart` (C, 1 h: AC 2, no longer only a projection). The diff stage, `keys`, `ids` and `choice` go; the row says if C kept the 45 min margin. The task sets limits `cpu=8` and `memory=10Gi` by default (`ARMOURY_REEVAL_CPU`, `ARMOURY_REEVAL_MEMORY`); the row names them and the scan workers that the control plane logs, because a smaller node gives fewer CPUs. The driver records the bundle size from the `content-length` of its `HEAD`. R11 stays without the diff. `record.md` explains the change of columns; old rows stay.

## Verification

- `mise run check` -- all steps pass.
- `mise run check:test-db` -- the `reeval_*`, `osv_passes` and `bundle_import` tests pass.
- Dev deployment: `grype version` in the Pod says `0.122.1+pr3947`; a rescan's `run_ms`; a new DB gives a run with `mode` `full`.

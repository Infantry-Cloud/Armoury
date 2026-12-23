---
title: 'Story 4.15: Meet the one-hour re-evaluation bound at the scale anchor'
type: 'feature'
created: '2026-12-22'
status: 'ready-for-dev'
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
- [ ] T1 `control-plane/Dockerfile`, `control-plane/grype/skip-unused-db-hash.patch`, `scan/grype.rs`, `scan/tests.rs` -- build Grype `0.122.1+pr3947` from the pinned source and Go image; the scan call sets `GRYPE_DB_VALIDATE_BY_HASH_ON_START=false`, `GOMAXPROCS=1`, `GOGC=400` -- the two hashes are the fixed cost of a scan.
- [ ] T2 `scan/mod.rs`, `main.rs`, `charts/armoury/` -- scan workers default to the CPU limit, at least 2; document 8 CPU for about 3,000 images.
- [ ] T3 `reeval/`, the served tests -- each new DB re-checks every stored SBOM; the delta code stays without a caller until T8.
- [ ] T4 `reeval/store.rs` -- a run waits while a failed rescan of its selection retries, up to its third failure (DW-180).
- [ ] T5 `scan/store.rs`, `scan/osv/follow.rs`, `tests/osv_passes.rs` -- the OSV pass waits for the scans that started before it (DW-199).
- [ ] T6 `perf/reeval/`, `mise-tasks/perf/reeval*` -- the full re-check in place of the diff stages, the CPU and memory of the documented size, the OSV pass in `fleet` mode, the bundle size (DW-194).
- [ ] T7 lab -- a smoke `perf:reeval` run on a small fleet; the projection to 3,030 images on a node with 8 cores.
- [ ] T8 only when T7 projects 45 min or less: remove `reeval/delta.rs`, the selection by match keys, `latest_two`, the index writes and their tests.
- [ ] T9 lab -- `mise run perf:reeval` one time online and one time by bundle, on 8 cores; both rows `pass`.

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
**Then** both rows are `pass` on the documented size for the scale anchor (8 CPU cores), with the re-match
time, the OSV pass in `fleet` mode and the size of the bundle recorded (NFR5; amended 2026-12-22).

**Open deferred work:** DW-181 (high), DW-194 items 2 and 3, DW-199, DW-145, DW-180.

## AC-to-test

| AC | Planned test | Level | Result |
| --- | --- | --- | --- |
| 1 The fix is chosen and recorded | Manual: `architecture.md` "Substrate Integration", Grype line | manual | |
| 2 A restart needs no previous DB | `control-plane/tests/reeval_fallbacks.rs::after_a_restart_the_next_db_rechecks_every_scan` and `reeval_runs.rs::a_new_db_rescans_every_stored_sbom` (the same run without the restart) | served, DB | |
| 3 Both `perf:reeval` rows pass on 8 cores | `mise run perf:reeval` online and by bundle; `mise-tasks/perf/reeval.test.mjs` (stages, gates, row) | load, task | |
| 4.2 AC 2 (amended) | `control-plane/tests/reeval_equivalence.rs::a_re_evaluation_stores_what_one_grype_run_on_each_sbom_gives` | served, real Grype | |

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

## Review Triage Log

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

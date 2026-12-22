---
title: 'Story 4.15: Meet the one-hour re-evaluation bound at the scale anchor'
type: 'feature'
created: '2026-12-22'
status: 'draft'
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

## Boundaries & Constraints

**Always:** Each finding is what one Grype run on that SBOM alone gives (FR6). A failed step keeps the previous DB active. `perf:reeval` runs one time, at the end, after small isolated tests.

**Never:** One Grype run for several SBOMs: Grype drops matches when two versions of a package are in one document (measured, see Design Notes). No read of Grype's SQLite file by Armoury.

</frozen-after-approval>

## Open Questions

1. The words of the changed acceptance criteria: `sprint-change-proposal-2026-12-22-full-recheck.md` waits for approval.

## Code Map

- `control-plane/Dockerfile` (stage `grype`) -- the pinned release archive and its SHA-256; two COPY lines.
- `control-plane/src/scan/grype.rs::grype_call` -- Grype's one argv and environment.
- `control-plane/src/scan/mod.rs::workers` -- `ARMOURY_SCAN_WORKERS`, default 2.
- `control-plane/src/reeval/{mod,delta,store}.rs` -- the diff, the selection and the run; a failed diff never falls back (DW-145).
- `control-plane/src/feeds/` -- the DB folders in an emptyDir, `latest_two()`.
- `charts/armoury/charts/control-plane/{values.yaml,templates/deployment.yaml}` -- limits 4 CPU and 5Gi, the `feeds` emptyDir.
- `perf/reeval/`, `mise-tasks/perf/reeval` -- the driver, the pinned DBs A, B and C, the record.
- `control-plane/tests/reeval_equivalence.rs` -- delta equals full on the real Grype.

## Tasks & Acceptance

**Execution:** written after the Open Questions are answered.

**Acceptance Criteria** (from `epics.md`):

**Given** the dev measurement of 2026-12-21 (one Grype run: 57 s DB load, 38 ms matching, the 4.3 GB DB
not held in the Pod's page cache)
**When** this story is planned
**Then** the fix is chosen from the measured options (a memory limit that holds the DB, the R11 matcher
that keeps the DB open, more scan workers, a narrower selection after the DW-144 test, a shorter diff)
and recorded in `architecture.md`.

**Given** a control-plane Pod restart
**When** the next feed update activates
**Then** the previous Grype DB is still present, so the update is a delta, not a full re-check.

**Given** the Story 4.8 fixtures and `mise run perf:reeval`
**When** it runs online and by bundle
**Then** both rows are `pass`, and a 1-day delta is also recorded; only then is a separate bound for the
weekly air-gapped bundle considered, through its own Correct Course (NFR5).

**Open deferred work:** DW-181 (high), DW-194 items 2 and 3, DW-199, DW-145, DW-180.

## Implementation Notes

**Hand-off at the end of the planning session (2026-12-22). No product code is written.**

- **Not approved yet:** Daniel chose the three decisions in the Intent. He has not approved the text of `sprint-change-proposal-2026-12-22-full-recheck.md`, so `epics.md` and `architecture.md` are unchanged. The Execution task list waits for that text; item 6 of the proposal gives the order of work.
- **Blocked on Daniel:** the measurement needs a lab node with 8 or more CPU cores. The node of this session (`prod-microcloud-k8s-worker-2`) has 4. Do not remove the delta code before that measurement projects 45 min or less.
- **Build recipe of the fixed Grype (tested):** source of tag `v0.122.1`; in `grype/db/v6/installation/curator.go`, `Status()` calls `validateIntegrity` only when `c.config.ValidateChecksum` is true (pull request 3947); Go 1.26.12 (`go.mod` asks for 1.26.10); `CGO_ENABLED=0 go build -trimpath -ldflags "-s -w -X main.version=<version>" ./cmd/grype`. The scan needs `GRYPE_DB_VALIDATE_BY_HASH_ON_START=false`; without it the fixed binary still hashes. `grype db import` and `grype db status` must keep the check on, so an activation still fails closed.
- **To settle in the plan:** the recorded version (`descriptor.version` comes from `main.version`), the checksum pins of the source and the Go toolchain, the `mise.toml` pin that local tests use (the official binary, same output), and arm64.
- **To add on approval:** a ledger entry for the compression of stored scan results (about 0.9 GB for each full re-check at 3,030 images, about 90 MB with gzip).
- The scripts and binaries of the measurements were in `/tmp/s415` and are not kept. The lab Pod is deleted.

## Spec Change Log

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

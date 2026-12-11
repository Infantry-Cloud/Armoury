---
title: 'Story 4.2: Feed-delta re-evaluation of stored SBOMs'
type: 'feature'
created: '2026-12-11'
status: 'ready-for-dev'
route: 'dispatch'
risk: 'normal'
review_loop_iteration: 0
story_key: '4-2-feed-delta-re-evaluation-of-stored-sboms'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-4-context.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** A newly activated Grype DB (Story 4.1) changes nothing for software that is already checked: its findings stay at the DB version of its last scan until the image changes.

**Approach:** A `reeval` loop follows the current DB. For each new version it runs `grype db diff -o json <previous> <current>` through `tools`, maps the changed packages and vulnerability IDs to stored SBOMs through the package index, enqueues `scan`'s ordinary job for that subset only, and when the subset is done appends one "fleet evaluated against Grype DB vX" entry. Reads take the evaluation of unaffected software from that run.

## Acceptance Criteria (from epics.md, Story 4.2)

**Given** a newly activated database version
**When** re-evaluation runs
**Then** `reeval` computes the delta from the previous version with `grype db diff -o json <previous-db> <current-db>` through `tools` (packages with changed matches; added, changed and withdrawn vulnerability records), selects only the stored SBOMs containing those packages through the package index, and re-matches that subset with `scan`'s Grype matcher (FR7, ARCH6)
**And** Armoury never reads the Grype SQLite schema itself.
**And** no image is pulled and no SBOM is regenerated.

**Given** a fixture fleet and two database versions
**When** delta re-evaluation and a full rescan are both run
**Then** they produce identical findings (equivalence test — the delta selects work, it never changes results, FR6).

**Given** re-evaluated findings
**When** they are stored
**Then** each records its new evaluation time and database version; new findings are added, findings no longer matched are marked resolved-by-feed with the version that resolved them, and every change is appended to the evidence ledger (FR8, NFR11)
**And** unaffected findings get no new history version (ARCH32 rule 1); one run entry records "fleet evaluated against Grype DB vX", and their provenance reads that run entry, so no finding shows a stale "last evaluated" time.

**Given** a re-evaluation still running when the next database version activates
**When** the new version lands
**Then** work is coalesced to the newest version and the backlog is surfaced (Checking band and pipeline state), never hidden (R2, NFR8).

**Given** Software detail, Exposure answers and the posture `provenance`
**When** they render after a re-evaluation
**Then** they show the evaluation inline — "Last checked", "How we know: Syft v… · Grype DB vX · checked N min ago" and, on Exposure, "Answered N min ago" — and no rescan is needed (UX-DR15, UX-DR23).

## Boundaries & Constraints

**Always:**
- Selection may over-select, never under-select. Keys on both sides go through one normaliser (lowercase; each run of `-`, `_`, `.` becomes `-`). An SBOM is selected when its match keys meet a diff package key (package `name`, or the CPE product for `ecosystem: cpe`), when one of its findings' `aliases` meets a vulnerability ID of the diff (the package and record sections), or when its effective version is neither the previous nor the current DB.
- Match keys of an SBOM: each package's name, purl name, purl `namespace/name` and `namespace:name` (Go module paths, Maven `group:artifact`, npm scopes, URL-decoded), the purl `upstream` source (an rpm `.src.rpm` name loses its version and release), and the product of each CPE in the stored `syft-json`.
- Effective evaluation of a done scan, after run R (latest run with a selection for reads that pick the newest run; latest finished run for provenance): its own `db_version` and `evaluated_at` when its DB is not older than R's, or when R selected it; otherwise R's version (and, for provenance, R's finish time).
- No previous DB folder (a Pod restart, the first run): mode `full`, which selects every done scan whose effective version is not current. This is the only whole-fleet rerun.
- A run that starts while an older one waits supersedes it; the older run's unscanned selection falls into the new run through the effective-version rule, and its unaffected software advances.
- The re-match is the ordinary `scan.artifact` job; a finding the new DB drops is deleted as before and also gets a `scan.resolved_findings` row with the resolving version; one `scan.reevaluated` ledger entry per artifact lists the added, changed and resolved keys when anything changed.
- Exposure has no answers before Story 6.3; this story gives Exposure the effective evaluation to read, and Story 6.3 shows "Answered N min ago" (DW entry).

**Never:**
- No read of the Grype SQLite file; no `grype db update`; no SBOM regeneration or image pull.
- No history write for unaffected scans or findings: the run entry and the read rule carry them.
- No River job for the diff: it took 17.6 min in dev, and River rescues a job running past 26 min.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|---|---|---|---|
| Delta run | v1 → v2; diff names a package of A, an alias of B | A and B rescanned; C reads v2 at the run's finish | N/A |
| No previous folder | only v2 on disk | `full`: every done scan not on v2 | N/A |
| Coalesce | run v2 waiting; v3 activates | v2 `superseded`; v3 run selects delta(v2→v3) plus v2's unscanned | N/A |
| Diff fails | Grype exits non-zero, bad JSON | no run row; retried next tick; posture unchanged | logged with reason |
| Rescan fails | scan job errors | run finishes with it counted as not re-evaluated; it keeps its old version | scan failure as today |
| Unindexed SBOM | indexed before 4.2 | selected until the start backfill indexes it | backfill retries |

</frozen-after-approval>

## Code Map

- `control-plane/src/feeds/{mod.rs,update.rs}` -- `Feeds::current`, `built`, the `<version>/6/vulnerability.db` layout, `KEEP = 2`, `db_env`. Add `previous()`. Story 4.1 is done: keep its behaviour.
- `control-plane/src/scan/{mod.rs,store.rs,grype.rs}` -- the scan job (`Scan { artifact_id }`, unique while open) and `store::done`, which upserts only changed findings and deletes dropped ones; extend `done` with `RETURNING` for the change lists.
- `control-plane/src/inventory/sbom/{syft.rs,store.rs}` -- `parse` (add CPEs to `Listed`, compute keys) and `store::done` (write the keys row in its transaction).
- `control-plane/src/posture/store.rs` `SCOPE`, `versions()`; `posture/issues/store.rs:143`; `inventory/software/store.rs:145` -- the readers of `sc.db_version`, `sc.evaluated_at`: switch to the effective view.
- `control-plane/src/posture/mod.rs:140` -- `Checking`: active while software waits or a run waits.
- `control-plane/migrations/0013_onboarding.sql` (`scan.backlog()`), `postgres/migrate.rs:220` (grants).
- `api/openapi.yaml:1672` `Checking`; `web/src/lib/messages/home.ts:46`, `web/src/routes/(app)/+page.svelte:96`, `web/src/lib/software/software.ts:219` `howWeKnow`.
- `control-plane/tests/blackbox/scan.rs` `FakeGrype` (add `db diff`), `tests/scan_feeds.rs`, `tests/feed_updates.rs` -- served DB test patterns.
- Real diff (dev, 10 Dec → 11 Dec DBs): 17.6 min, 21 MB JSON, Grype about 100 MB resident; 8,930 packages (apk 4,139, deb 3,701, rpm 522, cpe 421, …), 3,494 / 5,255 / 2,416 records added / modified / removed. Names: Java `group:artifact`, npm `@scope/name`, Go module path, OS source names.

## Tasks & Acceptance

**Execution:**
- [ ] T1: `control-plane/migrations/0024_reeval.sql` -- `inventory.sbom_match_keys (artifact_id PK → sboms ON DELETE CASCADE, keys text[])` with a GIN index; schema `reeval`: `runs (version PK, previous_version, mode delta|full, selected, started_at, finished_at, outcome evaluated|superseded, not_reevaluated, diff_key)`, `selected (version, artifact_id)`; `scan.resolved_findings`; view `scan.evaluations` (provenance rule); grants in `migrate.rs`.
- [ ] T2: `control-plane/src/inventory/sbom/keys.rs` (new) -- `match_key` normaliser, package keys; `syft.rs` and `store.rs` write the row; `inventory::index_missing_keys` (start backfill from stored SBOMs).
- [ ] T3: `control-plane/src/reeval/{mod.rs,delta.rs,store.rs}` (new) -- `Reeval::follow` (tokio loop, 30 s tick): start a run for a current version without one (diff or full, selection, `selected` rows, scan jobs, diff output to the blob store); supersede older waiting runs; finish a run when none of its selection is still waiting (an open scan job without an error) and append `reeval.fleet_evaluated`.
- [ ] T4: `control-plane/src/scan/store.rs` -- on a re-evaluation (same SBOM digest, other DB), `resolved_findings` rows and one `scan.reevaluated` entry.
- [ ] T5: `control-plane/src/feeds/mod.rs` -- `previous()`; `control-plane/src/main.rs` -- spawn the backfill and `follow`.
- [ ] T6: posture, issues and software stores -- read `scan.evaluations`; `Checking.reevaluating` (count of the waiting run's selection not yet done); `api/openapi.yaml` + `mise run gen:api`.
- [ ] T7: web -- Checking band words for a re-check; `howWeKnow` adds "· checked <age>" from the Grype source time; tests.
- [ ] T8: tests in the AC-to-test table; `FakeGrype` answers `db diff` with a set JSON and logs its argv.

**Acceptance Criteria:** see above and the I/O matrix.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|---|---|---|---|
| 1 Delta through `tools`, index selection, scan re-match, no pull or SBOM | `control-plane/tests/reeval_runs.rs::a_new_db_rescans_only_the_software_its_delta_names`; `control-plane/src/reeval/delta/tests.rs::the_diff_gives_package_keys_and_record_ids`; `control-plane/src/inventory/sbom/keys.rs::keys_cover_the_names_grype_matches_on` | DB (served), unit | |
| 2 Equivalence with a full rescan | `control-plane/src/reeval/tests.rs::delta_and_full_rescan_give_the_same_findings` (fixture fleet, two model DBs, real selection); manual: dev fleet, real 10 Dec → 11 Dec diff, against a full rescan | unit, manual | |
| 3 Stored: time, version, resolved-by-feed, ledger, no history, run entry, provenance | `reeval_runs.rs::a_dropped_finding_is_resolved_by_the_new_version`; `reeval_runs.rs::unaffected_software_reads_the_run_without_a_history_version` | DB | |
| 4 Coalesce and surfaced backlog | `reeval_runs.rs::a_newer_db_supersedes_a_waiting_run`; `control-plane/src/posture/tests.rs::a_waiting_run_keeps_checking_active` | DB, unit | |
| 5 Inline evaluation (Software detail, posture; Exposure is Story 6.3) | `web/src/routes/(app)/software/software-detail.test.ts` (How we know with "checked"); `web/src/routes/(app)/home.test.ts` (re-check band); `reeval_runs.rs::unaffected_software_reads_the_run_without_a_history_version` (detail and posture sources) | unit, DB | |

## Deferred work in scope

- DW-96, DW-100, DW-104 (owners: the next change to `scan/` or `inventory/sbom/`): this story touches those folders for other reasons; none is in its ACs, so they stay open with their owners.
- New at plan: the Exposure "Answered N min ago" part of AC 5 goes to Story 6.3, which builds the answers (DW-143).

## Design Notes

- Selection is conservative by design: the equivalence holds as long as no Grype match key is missing from the SBOM's keys. ponytail: the keys follow Grype 0.122.1's matchers (name, purl, upstream source, CPE); a matcher on another key would under-select until a full run. The dev check against a full rescan is the real-data guard.
- Disk: the diff writes SQLite temp files (about 2.4 GB in dev) into its run folder under `/tmp` (20Gi scratch emptyDir).

## Verification

**Commands:**
- `mise run check:test-db` -- expected: the reeval, scan and feeds DB tests pass.
- `mise run check` -- expected: green.

**Manual checks:**
- `mise run dev` (after `dev:migrate`): a run from the 10 Dec to the 11 Dec DB selects a subset, appends `reeval.fleet_evaluated`, and its findings equal those of a full rescan of the same fleet.

## Spec Change Log

## Change Log

- Unattended: plan approved (CHECKPOINT 1, standing approval; risk `normal`: no authentication, authorisation, signing or tamper evidence). Spec about 2,600 tokens, inside the 4,000 target.
- Unattended: the Exposure "Answered N min ago" part of AC 5 goes to Story 6.3 (DW-143), because Exposure has no answers before it; this story provides the effective evaluation that it reads.
- Plan: Linear INF-51 moved to In Progress; the eight task issues stay `pending` in the manifest (save_issue: workspace free issue limit, request a685b80c28f9654c), as Story 4.1's did.
- Plan evidence: a real `grype db diff -o json` between the dev DBs of 10 and 11 Dec took 1,055 s and wrote 21 MB (Code Map).

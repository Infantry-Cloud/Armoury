---
title: 'Story 4.2: Feed-delta re-evaluation of stored SBOMs'
type: 'feature'
created: '2026-12-11'
status: 'done'
baseline_commit: '587bb2c3ff8a474acc47c9361a8c814490fa93ce'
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
- [x] T1: `control-plane/migrations/0024_reeval.sql` -- `inventory.sbom_match_keys (artifact_id PK → sboms ON DELETE CASCADE, keys text[])` with a GIN index; schema `reeval`: `runs (version PK, previous_version, mode delta|full, selected, started_at, finished_at, outcome evaluated|superseded, not_reevaluated, diff_key)`, `selected (version, artifact_id)`; `scan.resolved_findings`; view `scan.evaluations` (provenance rule); grants in `migrate.rs`.
- [x] T2: `control-plane/src/inventory/sbom/keys.rs` (new) -- `match_key` normaliser, package keys; `syft.rs` and `store.rs` write the row; `inventory::index_missing_keys` (start backfill from stored SBOMs).
- [x] T3: `control-plane/src/reeval/{mod.rs,delta.rs,store.rs}` (new) -- `Reeval::follow` (tokio loop, 30 s tick): start a run for a current version without one (diff or full, selection, `selected` rows, scan jobs, diff output to the blob store); supersede older waiting runs; finish a run when none of its selection is still waiting (an open scan job without an error) and append `reeval.fleet_evaluated`.
- [x] T4: `control-plane/src/scan/store.rs` -- on a re-evaluation (same SBOM digest, other DB), `resolved_findings` rows and one `scan.reevaluated` entry.
- [x] T5: `control-plane/src/feeds/mod.rs` -- `previous()`; `control-plane/src/main.rs` -- spawn the backfill and `follow`.
- [x] T6: posture, issues and software stores -- read `scan.evaluations`; `Checking.reevaluating` (count of the waiting run's selection not yet done); `api/openapi.yaml` + `mise run gen:api`.
- [x] T7: web -- Checking band words for a re-check; `howWeKnow` adds "· checked <age>" from the Grype source time; tests.
- [x] T8: tests in the AC-to-test table; `FakeGrype` answers `db diff` with a set JSON and logs its argv.

**Acceptance Criteria:** see above and the I/O matrix.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|---|---|---|---|
| 1 Delta through `tools`, index selection, scan re-match, no pull or SBOM | `control-plane/tests/reeval_runs.rs::a_new_db_rescans_only_the_software_its_delta_names`; `control-plane/src/reeval/delta/tests.rs::the_diff_gives_package_keys_and_record_ids`; `control-plane/src/inventory/sbom/keys.rs::keys_cover_the_names_grype_matches_on` | DB (served), unit | pass (`check:test-db`, unit) |
| 2 Equivalence with a full rescan | `control-plane/src/reeval/tests/mod.rs::delta_and_full_rescan_give_the_same_findings` (fixture fleet with hand-stated Grype names, two model DBs, real match keys and diff reading; the SQL selection is covered by the DB tests of AC 1, 3, 4); `control-plane/src/reeval/delta/tests.rs::a_real_diff_gives_every_ecosystem_its_keys`; manual: real delta against a full rescan (DW-144) | unit, manual | unit pass; manual check open (DW-144) |
| 3 Stored: time, version, resolved-by-feed, ledger, no history, run entry, provenance | `control-plane/tests/reeval_runs.rs::a_dropped_finding_is_resolved_by_the_new_version` (added, changed, resolved); `reeval_runs.rs::a_new_db_rescans_only_the_software_its_delta_names` (new time, no change entry); `reeval_runs.rs::unaffected_software_reads_the_run_without_a_history_version` | DB | pass (`check:test-db`) |
| 4 Coalesce and surfaced backlog | `control-plane/tests/reeval_coalesce.rs::a_newer_db_supersedes_a_waiting_run`; `control-plane/src/posture/tests.rs::a_waiting_run_keeps_checking_active` | DB, unit | pass (`check:test-db`, unit) |
| 5 Inline evaluation (Software detail, posture; Exposure is Story 6.3) | `web/src/routes/(app)/software/software-detail.test.ts::Story 4.2: after a re-evaluation, how we know…`; `web/src/routes/(app)/home.test.ts::a re-evaluation keeps the band up with its own words, never hidden`; `control-plane/tests/reeval_view.rs::each_scan_reads_its_own_or_the_runs_evaluation`; `reeval_runs.rs::unaffected_software_reads_the_run_without_a_history_version` (detail and posture sources) | unit, DB | pass (vitest, `check:test-db`); Exposure: DW-143 |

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

## Review Triage Log

Review pass 1 (2026-12-11), four layers on `anthropic/claude-fable-5-2`, diff 139 kB (`587bb2c3..@`). The implementation subagent's run had ended, so the patches were applied in this session.

| # | Layer | Finding | Verdict | Evidence / route |
|---|---|---|---|---|
| 1 | blind, edge | A diff that keeps failing reruns every 30 s, never falls back, and is not shown | medium | `reeval/mod.rs` had no backoff. Patch: growing backoff between failed starts. Fallback to `full` and surfacing: defer DW-145 (Story 4.7). |
| 2 | blind, edge, auditor | A start (diff) runs before finishing; a start error skips `finish_ready`, and a run ready during the 17-min diff is superseded without its entry | medium | `tick` did `start(..)?` then `finish_ready`. Patch: finish every tick, and once more after the diff, before the new run supersedes. |
| 3 | blind, edge, gap | The diff parser reads any document with a `schema` field; renamed fields give an empty delta that selects nothing; no real fixture | medium | Every field but `schema` defaulted; tests used hand-written JSON. Patch: require the `db-diff/json/0.` schema, refuse a nameless package, golden fixture trimmed from the real 10 → 11 Dec diff. |
| 4 | blind, auditor | The equivalence oracle reuses production helpers (`match_key`, `cpe_product`, the rpm source rule) | medium | `reeval/tests.rs` `matched_as`, `pep503`. Patch: each fixture package states by hand the names Grype 0.122.1 matches it on; real data stays DW-144. |
| 5 | blind, auditor | Java names from SBOM metadata are not keys | medium | Verified in Grype v0.122.1 `grype/db/v6/name/java.go` (`PomGroupID:PomArtifactID`, `PomGroupID:ManifestName`) and `pkg/package.go`. While checking, `name/resolver.go` also matches Root.io packages with and without their prefix. Patch: Java metadata keys and Root.io-stripped keys on both sides; equivalence fixtures for both. |
| 6 | blind, edge, auditor | A key over 2,000 bytes is dropped on the SBOM side only | low | `keys.rs` `add`. Patch: `match_key` cuts at 2,000 bytes on both sides. |
| 7 | blind | Selection breadth and storage growth unmeasured | maybe-false (medium) | Needs the scale-anchor fleet. Defer DW-146 (Story 4.8). |
| 8 | blind | Re-check jobs at default priority delay first scans of new software | medium | `insert_many` with default opts; 403 jobs in the dev `full` run. Patch: priority 2 (River runs 1 first). |
| 9 | blind | A run finishes early when a rescan's first attempt errored but its retry later succeeds | low | `WAITING_JOB` per T3 ("without an error"); the artifact then reads its own newer scan. Rejected: low, the fix adds retry rules. |
| 10 | blind, edge | `reevaluating` counts removed and connection-less software | low | `REEVALUATING` had no scope join. Patch: same scope as posture. |
| 11 | edge, auditor | Rescans that a newer DB overtook count as not done (band and `not_reevaluated`) | low | `IS DISTINCT FROM r.version`. Patch: `reeval::NOT_OLDER` (built not older than the run's DB) in both. |
| 12 | blind | The band's bar shows 100 % during a re-check, with no run total | low | Needs a new API field. Rejected: low, adds public surface; the band words name the re-check. |
| 13 | blind, edge, gap | `scan.reevaluated` shows as its raw type in the Software audit trail | low | `ENTRY_WORDS` lacked it. Patch: "Issues changed with new vulnerability data" and a detail test. |
| 14 | blind | `scan.resolved_findings` has no reader; the fleet entry lacks the Grype version | low | AC 3 asks for the mark and the ledger entries, which exist. Rejected: low. |
| 15 | gap, auditor, blind | `added`/`changed` lists, no entry for an unchanged rescan, and a newer `evaluated_at` are untested | medium | Only `[]` was asserted. Patch: the dropped-finding test also raises a severity and adds a record; the delta test asserts B's new time, no findings version, no change entry. |
| 16 | gap, blind | `parse` reaching CPE products (and Java names) is untested | medium | Patch: `syft/tests.rs::parse_indexes_cpe_products_and_java_names_and_tolerates_odd_shapes`. |
| 17 | blind | No test that the app login cannot update or delete `resolved_findings`/`selected` | low | Grants are SELECT, INSERT only. Rejected: low. |
| 18 | blind | The fixed 30 s tick slows the served tests | low | Rejected: test speed only. |
| 19 | blind, edge | The backfill re-reads an unreadable SBOM every 60 s forever | low | `backfill.rs` retried all failures. Patch: a parse failure is logged once and left unindexed (always selected). |
| 20 | blind | Third copy of the Grype environment list | low | `delta.rs`. Patch: reuse `feeds::db_env`. |
| 21 | blind, edge | `current` and `previous` come from two folder reads | low | An activation between them diffs a DB against itself. Patch: `Feeds::latest_two`, one listing. |
| 22 | blind, auditor | Files over the 300-line warning | low | Warn level. Patch where natural: `reeval/tests/{mod,fleet}.rs`, `keys/tests.rs`, `tests/reeval_coalesce.rs`. Rejected for `syft.rs` (307), `tests/reeval_runs.rs` (324) and `tests/blackbox/scan.rs` (364, 311 before). |
| 23 | blind | Comments over two lines | low | Patch: `reeval/store.rs` SELECT doc, `scan::store::done` doc, the `FakeGrype` doc. Migration 0024's comment stays: it is applied in dev, and sqlx refuses a changed checksum. |
| 24 | blind | `AGENTS.md` migrations line lacks `reeval` | low | Defer DW-147 (agent-context file). |
| 25 | blind | Sprint status `in-progress` while the spec is `in-review` | false | Step 5 sets the sprint status at the end of Build. |
| 26 | edge | `cpes: null` or an unknown CPE shape fails the whole SBOM parse | medium | `Vec<Cpe>` untagged enum. Patch: lenient readers (`keys::cpe_texts`, `keys::java_names`); test with `null`. |
| 27 | gap | Issues' `retrieved_at` after a run is untested | medium | Patch: the unaffected test asserts C's finding reads V2's activation time. |
| 28 | gap | The view's "scanned after the run started" and "selected" branches are untested | medium | Patch: `tests/reeval_view.rs::each_scan_reads_its_own_or_the_runs_evaluation` (rows by SQL, four branches). |
| 29 | gap | The Software page's re-check band words are untested | low | Patch: `software.test.ts` case. |
| 30 | auditor | The diff phase is not surfaced in Checking | low | Follows T3/T6. Folded into DW-145. |
| 31 | auditor | AC 5 posture time not asserted; table rows lack web test names | low | Patch: the posture `grype` source time; table names filled. |

## Change Log

- Unattended: plan approved (CHECKPOINT 1, standing approval; risk `normal`: no authentication, authorisation, signing or tamper evidence). Spec about 2,600 tokens, inside the 4,000 target.
- Unattended: the Exposure "Answered N min ago" part of AC 5 goes to Story 6.3 (DW-143), because Exposure has no answers before it; this story provides the effective evaluation that it reads.
- Plan: Linear INF-51 moved to In Progress; the eight task issues stay `pending` in the manifest (save_issue: workspace free issue limit, request a685b80c28f9654c), as Story 4.1's did.
- Plan evidence: a real `grype db diff -o json` between the dev DBs of 10 and 11 Dec took 1,055 s and wrote 21 MB (Code Map).
- Build: a scan that finishes after a newer DB activated stores its result and snoozes 1 s, so it runs again on the newest DB: a re-evaluation run cannot enqueue a scan job that is already running (unique while open), and without this its rescan would stay on the older DB (coalescing, AC 4).
- Build: `scan.evaluations` and the run selection also keep a scan's own version when it was scanned after the run started, so a scan racing an activation never reads a version it was not checked against.
- Build: `Checking.reevaluating` (OpenAPI) counts the waiting run's selection not yet on its DB; `active` is also true while a run waits. The Checking band reads "Checking N pieces of software again against new vulnerability data…" when nothing else waits.
- Build: `mise run check:test-db` 206/206 passed (the 4 new `reeval_runs` tests included); `mise run check` passed (run with `MISE_SHELLCHECK_VERSION=0.12.0`: the host's global shellcheck shim has no version set, unrelated to this story).
- Dev (`mise run dev:migrate`, 11 Dec): migration 24 applied; the start backfill indexed 403 of 403 stored SBOMs; the Pod restart left no previous DB folder, so a `full` run for v6.1.10_2026-12-11T06:24:32Z selected the 403 done scans not on it and re-matched them, writing `scan.reevaluated` entries. The manual delta-against-full check on the real 10 → 11 Dec DBs was not run: the restart removed the 10 Dec folder (open for the close stage or Story 4.8).
- Build (matrix audit): four matrix rows had no test; added `tests/reeval_fallbacks.rs` (3 tests) and a `fail-diff` knob on `FakeGrype`. `mise run check:test-db` 209/209 passed, the 7 re-evaluation tests included.
- Unattended: the real-data delta-against-full check moves to DW-144 (owner: the close stage when the dev Pod holds two consecutive DBs, else Story 4.8); the model equivalence test covers AC 2 meanwhile.
- Unattended: review pass 1 (four layers on `anthropic/claude-fable-5-2`, 31 findings): 21 patched, 3 deferred (DW-145 to DW-147), 6 rejected, 1 false (Review Triage Log). No `intent_gap` or `bad_spec`: each fix stays inside the frozen intent ("over-select, never under-select"; the matrix's retry). The implementation subagent's run had ended, so the patches were applied in this session.
- Review patch, beyond the reviewers: verifying finding 5 in Grype v0.122.1's source showed that `grype/db/v6/name/resolver.go` also matches Root.io packages with and without their prefix; `keys::match_keys` adds the prefix-stripped key on both sides.
- Build: my `cargo fmt --all` also formatted the generated server crate; `mise run gen:api` regenerated it before the review diff (only the `Checking.reevaluating` change remains in `generated/`).
- Gate after the patches: `mise run check:test-db` 210/210 (the run before failed three onboarding timing tests under load, which pass here: DW-98); `check:fast` passed (Rust 323, task and web tests).
- Dev (`mise run dev`, binary rebuilt 18:06:41 UTC from the patched sources, same SHA-256 as local for `reeval/mod.rs`, `sbom/keys.rs`, `messages/software.ts`; readyz 200): `GET /api/v1/posture` reads all 403 scans on `v6.1.10_2026-12-11T06:24:32Z`, Grype time 17:18 (the full run); artifact `01a2449a-…` detail shows that DB and its audit trail lists `scan.reevaluated` (16 added, 2 changed since the 5 Dec DB); the served web build holds "Issues changed with new vulnerability data"; no re-evaluation warning since the restart. A delta run in dev waits for the next Anchore DB (DW-144).
- Gate: `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` passed (all steps, `api`: generated code matches) on the patched tree.
- 2026-12-11 -- Close stage (unattended run, BMAD loop stage `close`) on `lmmqtkus` (`6c85ec3c`). `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` exit 0 (Rust 323/323, Vitest 563/563, chart and `api`: generated code matches; nothing skipped). Dev: `/readyz` 200; the 40 changed source files under `control-plane/src`, `control-plane/migrations`, `web/src` and `api/` in the dev container have the same SHA-256 as the local files; the dev binary was built at 18:06:41 UTC and no control-plane file is newer than its process; `web/build/index.html` was rebuilt at 18:50 UTC. `mise run e2e` 55 of 55 (10.0 min). `develop` pushed to `6c85ec3c` (forward from `bafadd4f`; the push gate's task tests 110/110).
- Unattended: DW-144 (real-data delta-against-full check) moves to Story 4.8: the dev Pod still holds one DB folder (`v6.1.10_2026-12-11T06:24:32Z`), so no delta run exists yet. DW-147 resolved in the closure change (`AGENTS.md` `migrations/` row names `reeval`). DW-143, DW-145 and DW-146 keep their owners (Stories 6.3, 4.7, 4.8).
- 2026-12-11 -- CI run 48854753002, attempt 1, on `6c85ec3c` (https://github.com/Infantry-Cloud/Armoury/actions/runs/48854753002/attempts/1): `fast`, `codeql` and `e2e` succeeded; `cluster` passed `check:test-db` 210 of 210, then failed at VAL-7 (`mise-tasks/gen/api.cluster.test.mjs:107`, the first `gen:api` run reached its 300 s limit while the `e2e` job used the lab; DW-124). The workstation passed VAL-7 on the same tree (`mise run check:test-tasks-cluster` exit 0, 338.0 s).
- Unattended: rerun all jobs of run 48854753002 (`gh run rerun`, not `--failed`), the option that the Story 3.1 and 3.4 closes took for DW-124, so that `ci-gate` reads one complete attempt. No check changed. New DW-148 (low): `reeval_fallbacks::a_failed_diff_records_no_run_until_it_succeeds` took 252 s of its 300 s limit in both attempts, because it waits the real backoff.
- 2026-12-11 -- CI: run 48854753002 (https://github.com/Infantry-Cloud/Armoury/actions/runs/48854753002/attempts/2) on `6c85ec3c`, attempt 2, read through the GitHub Actions MCP: `fast` (Vitest 43 files, tasks 110/110), `cluster` (`check:test-db` 210/210; VAL-7 passed in 243.7 s), `codeql` (no results), `e2e` (58/58, durability 1/1, air gap 1/1), `ci-gate` success at 20:03:07 UTC. Story closed: sprint status `done`, Linear INF-51 Done with its activity note. Deferred: DW-147 resolved, DW-144 moved to Story 4.8, DW-143 (Story 6.3), DW-145 (Story 4.7), DW-146 and DW-148 (Story 4.8) open with owners.

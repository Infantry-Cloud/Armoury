---
title: 'Story 4.13: OSV findings for vulnerabilities that Grype misses'
type: 'feature'
created: '2026-12-20'
status: 'done'
route: 'dispatch'
risk: 'normal'
baseline_commit: '2d1e3a4138beda16421936d9873c534dcc5126c4'
review_loop_iteration: 0
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** OSV records only enrich Grype findings today (`posture/issues/store.rs` joins them on aliases). A record that `fleet` or `full` mode stores for a fleet package that Grype does not match is never shown, so a gap in the Grype DB hides a known vulnerability.

**Approach:** Follow the `architecture.md` amendment "OSV findings → Decided 2026-12-20": a `source` column on `scan.findings`, a local OSV range evaluation for npm, PyPI, Go and crates.io packages, run in the Grype scan transaction and by a follower loop after each OSV snapshot, with ledger entries, `sources` on the issues API and plain words on Settings → Sources.

## Acceptance Criteria (from epics.md, Story 4.13)

1. **Given** the design question (how a finding records its source, how OSV `affected[]` ranges are evaluated per ecosystem, how an OSV finding ranks and is re-evaluated) **When** this story is planned **Then** the decision is recorded in `architecture.md` and approved by the user before implementation.
2. **Given** `fleet` or `full` mode (connected, or by bundle) and an OSV record whose affected ranges hold the version of a package in a stored SBOM **When** no Grype finding of that artifact and package has an alias of the record **Then** Armoury records a finding with the source OSV (the vulnerability ID and its aliases, the package, the record's severity), and Issues and Software show it with that source (FR11, FR12) **And** in `ids` mode no OSV finding is made, and Settings → Sources says so in plain words.
3. **Given** a later Grype match for the same vulnerability and package, or a withdrawn OSV record **When** the artifact is evaluated again **Then** the finding is one finding (no duplicate), and a withdrawn record removes its OSV finding.
4. **Given** a new OSV snapshot **When** it activates **Then** the OSV findings are evaluated again within the same one-hour bound as a feed delta (FR7, NFR4), and the evaluation is appended to the evidence ledger.

## Boundaries & Constraints

**Always:** The amendment is the design: source values `grype_db`/`osv`; the instance's `ARMOURY_OSV_MODE` decides (never a bundle's mode); only artifacts in scope with a `done` Grype scan; dedupe on the same artifact and package (purl, else name, version and type) with any alias among the record's keys; key ID = first CVE among sorted keys, else first key; `package_id` = purl; severity CVSS v4 > v3 > v2 > `Ubuntu` word > `unrated`; a version or bound that does not parse is not evaluated and counted. "Issues" in AC 2 is `GET /api/v1/findings` and its Home views (the Issues list itself is Epic 5). The evaluation reads only the database: no network call.

**Never:** No change to the Grype call, the OSV fetch, the bundle format or the OSV modes. No evaluation of `GIT` ranges, `versions` lists or other ecosystems (deferred). No ranking change (Epic 5). `scan.completed.finding_count` and `scan.resolved_findings` stay Grype-only. No edit of generated code by hand; no edit of `AGENTS.md` (DW-173).

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| OSV-only | `fleet`; npm `lib@1.0.0`; record `GHSA-x` (alias `CVE-1`), SEMVER introduced 0, fixed 1.0.1, CVSS 3.1 9.8; no Grype finding | finding `CVE-1`, source `osv`, aliases `[CVE-1, GHSA-x]`, `critical`, fix `fixed` `[1.0.1]`; issue `sources: ["osv"]` | N/A |
| Grype covers | same, Grype finding on `lib@1.0.0` with alias `GHSA-x` | no OSV finding | N/A |
| Later Grype match | OSV finding exists; a rescan adds a Grype finding with alias `CVE-1` | OSV row removed in the scan transaction; one issue, `sources: ["grype_db"]`; `scan.osv_evaluated` `removed` | N/A |
| Withdrawn | the record gets `withdrawn` in a new snapshot | next pass removes the finding | N/A |
| `ids` mode | records as above | no OSV finding; existing ones removed; feeds `osv_mode: ids` | N/A |
| Out of v1 | Maven, `GIT` range, version `latest` | no finding; `not_evaluated` counted | never guessed |

</frozen-after-approval>

## Code Map

- `control-plane/migrations/0031_osv_findings.sql` (new) -- `scan.findings.source` + same column on `scan.findings_history` (history copies by name, see 0025:46, 0027); IMMUTABLE `enrichment.osv_package_keys(jsonb) RETURNS text[]` (`<ecosystem>:` + name lower-cased, `[-_.]+` → `-`, a coarse prefilter) and its GIN expression index; `scan.osv_runs` (id, snapshot_id FK `enrichment.snapshots`, mode, started_at, finished_at, counts), with history or a "not evidence" comment (`tests/evidence_coverage.rs`).
- `control-plane/src/postgres/migrate.rs:181-260` `grant()` -- grants for `scan.osv_runs`; the function needs EXECUTE only if not public.
- `Cargo.toml` + `control-plane/Cargo.toml` -- `semver = "=1.0.28"` (already locked), `pep440_rs = "=0.7.3"` (Apache-2.0 OR BSD-2-Clause), `cvss = "=3.0.0"` (Apache-2.0 OR MIT; v2, v3, v4 scores). All pass `deny.toml`.
- `control-plane/src/scan/store.rs:95-137` -- the DELETE and upsert get `AND source = 'grype_db'`; `done()` calls the OSV evaluation in its transaction before commit. 260 lines: keep growth small.
- `control-plane/src/scan/mod.rs:79-92` `Scanner` -- gains the `OsvMode`; `main.rs:352` passes `osv.mode` (parsed at `main.rs:327` in both modes). `main.rs` is 487 lines (limit 500).
- `control-plane/src/scan/osv/` (new; each file under 300 lines) -- `mod.rs` (evaluate one artifact in a transaction: lock `scan.scans` row, read packages, candidate records, Grype aliases, current OSV rows; write the diff; `scan.osv_evaluated` when changed), `ecosystem.rs` (purl → ecosystem, name, version; semver and PEP 440 order), `ranges.rs` (OSV event rules, severity, fix, key ID and merge), `follow.rs` (tick loop, `scan.osv_runs`, `scan.osv_fleet_evaluated`), `tests.rs`.
- Reuse: `enrichment::OsvMode` (`enrichment/mod.rs:92-112`); `enrichment/records.rs:23` `IN_SCOPE`; purl decoding with `percent_encoding` as in `enrichment/osv/exclude.rs`; the ledger append as in `scan/store.rs` `reevaluated()`; the loop shape of `reeval/mod.rs:67` `follow`; newest snapshot: `enrichment.snapshots` `source = 'osv'`.
- `api/openapi.yaml` -- `FindingGroup` (2545) gains required `sources: FindingSource[]` (enum `grype_db`, `osv`); `FeedList` (2151) gains required `osv_mode` (enum `ids`, `fleet`, `full`). Then `mise run gen:api`.
- `control-plane/src/posture/issues/store.rs:15-41,163-211` + `issues/mod.rs:103-135` -- `array_agg(DISTINCT source ORDER BY source)` per group; map to `sources`. 247 lines.
- `control-plane/src/posture/sources.rs:48-84` `Posture::feeds` -- `osv_mode` from the instance setting (pass it in from `main.rs` through the API state).
- `web/src/lib/messages/{issues.ts,sources.ts}` -- "Found by" words reuse `SOURCE_WORDS`/`SOURCE_TERMS` (`osv`: "Open source advisory · OSV"); the OSV feed notes: `ids` "Asks OSV only about vulnerabilities that Grype found, so OSV adds no findings of its own." and `fleet`/`full` "Also finds vulnerabilities that Grype misses in npm, PyPI, Go and crates.io packages."
- `web/src/routes/(app)/software/IssueRows.svelte`, `web/src/lib/design/TechnicalDetails.svelte`, `web/src/routes/(app)/settings/sources/FeedStatus.svelte` -- the OSV line on an issue row (`text-3`), a "Found by" entry per source in the technical details, the note on the `osv` feed row.
- Tests to reuse: `tests/blackbox/{scan.rs (FakeGrype), reeval.rs, records_stub.rs (osv_record, publish_osv), findings.rs, software.rs}`, `tests/enrichment_records.rs::served`; declare new files in `tests/database.rs`.

## Tasks & Acceptance

**Execution:**
- [x] T1 `migrations/0031_osv_findings.sql`, `src/postgres/migrate.rs`, `Cargo.toml` files -- the column, function, index, runs table, grants and the three pinned crates -- AC 2, 4.
- [x] T2 `src/scan/osv/{ecosystem.rs,ranges.rs,tests.rs}` -- purl mapping, version order, event rules, severity, fix, key ID and merge; unit tests for every I/O row that needs no database -- AC 2.
- [x] T3 `src/scan/osv/mod.rs`, `src/scan/{store.rs,mod.rs}`, `src/main.rs` -- the per-artifact evaluation in the Grype scan transaction; Grype writes scoped to `grype_db`; `scan.osv_evaluated` -- AC 2, 3.
- [x] T4 `src/scan/osv/follow.rs`, `src/main.rs` -- the follower: newest OSV snapshot or a mode change without a finished run → a pass over in-scope artifacts, `scan.osv_runs`, `scan.osv_fleet_evaluated` -- AC 3, 4.
- [x] T5 `api/openapi.yaml`, `mise run gen:api`, `src/posture/issues/{store.rs,mod.rs}`, `src/posture/sources.rs` -- `sources` and `osv_mode` -- AC 2.
- [x] T6 web messages, `IssueRows.svelte`, `TechnicalDetails.svelte`, `FeedStatus.svelte` and their Vitest files -- AC 2.
- [x] T7 `control-plane/tests/osv_findings.rs` (new, `tests/database.rs`) -- served-binary tests for AC 2-4 -- AC 2, 3, 4.
- [x] T8 `charts/armoury/README.md` (OSV section) -- one paragraph: OSV findings in `fleet`/`full`, the four ecosystems -- AC 2.

**Deferred work this story owns or touches:**
- DW-191 (new at Build): other ecosystems, `GIT` ranges and `versions` lists are not evaluated (owner: Epic 4 trace decision, then a backlog story).
- DW-181, DW-111 (Daniel, scale-anchor bounds): the OSV pass adds one more measured run; its scale-anchor measurement is not in this story's gate.
- DW-109 (Daniel): the issue read changes (one aggregate more); no new per-request cost class.
- DW-169 (`check:test-db` deadline): the new served tests add time.
- DW-93 (`main.rs`): unchanged.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|----|-----------------------------|-------|--------|
| 1 | `architecture.md` "OSV findings → Decided 2026-12-20"; the Change Log line `Unattended: plan approved` | manual read | read: amendment present |
| 2 | `tests/osv_findings.rs::fleet_mode_makes_a_finding_for_a_record_grype_misses` (row, aliases, severity, `GET /api/v1/findings?artifact_id` `sources: ["osv"]`); `tests/osv_findings.rs::ids_mode_makes_no_osv_finding_and_the_feeds_say_so`; `tests/osv_modes.rs::pypi_go_and_crates_packages_meet_their_records` (PyPI, Go, crates.io through the SQL prefilter; OSV CVSS dated by the OSV snapshot); `tests/osv_modes.rs::a_mode_that_returns_on_the_same_snapshot_gets_a_pass` (`osv_mode: fleet`); `enrichment/osv/ranges/tests.rs::{a_range_holds_a_version_by_the_osv_event_rules, each_ecosystem_maps_its_purl_and_orders_its_versions, a_git_range_and_an_unparsed_version_or_bound_are_not_evaluated}`; `scan/osv/tests.rs::{severity_comes_from_cvss_v4_then_v3_then_v2_then_ubuntu, records_that_alias_each_other_give_one_finding_with_the_cve_key, out_of_v1_ranges_and_unparsed_versions_are_not_evaluated}`; `web/src/routes/(app)/software/IssueRows.test.ts`, `web/src/lib/design/TechnicalDetails.test.ts`, `web/src/routes/(app)/settings/sources/sources.test.ts` (Story 4.13 cases) | served binary + test DB, unit, component | pass |
| 3 | `tests/osv_findings.rs::a_grype_alias_of_the_record_keeps_one_finding` (FakeGrype rescan adds the alias: the OSV row goes in the scan transaction, a record Grype never matches stays, `scan.osv_evaluated` `mode: fleet`); `tests/osv_passes.rs::a_withdrawn_record_removes_its_finding`; `scan/osv/tests.rs::records_that_alias_each_other_give_one_finding_with_the_cve_key` (chained aliases) | served binary + test DB, unit | pass |
| 4 | `tests/osv_passes.rs::a_new_osv_snapshot_is_evaluated_and_recorded` (`scan.osv_fleet_evaluated` after the activation, within the one-hour bound; a removed artifact not counted); dev deployment: the pass logged | served binary + test DB, manual | pass; dev: pass logged (`ids`, 0 artifacts). Scale-anchor duration not measured (DW-181) |

## Design Notes

OSV event rule (per OSV schema): sort events by version (`introduced: "0"` lowest); `introduced` ≤ v → affected; `fixed` ≤ v → not affected; `last_affected` < v → not affected; any `limit` ≤ v → not affected. A range whose bound fails to parse is skipped and counted. Severity map: `cvss::Cvss::score()` on the vector string (prefix `CVSS:4.0/`, `CVSS:3.x/` or v2).

## Verification

**Commands:**
- `mise run check:test-rust`, `mise run check:test-db` -- expected: green with the new tests.
- `mise run check` -- expected: green.

**Manual checks:**
- `mise run dev:migrate`, then on `localhost:8080`: `GET /api/v1/feeds` gives `osv_mode: ids` and Settings → Sources shows the note; the `scan.osv_fleet_evaluated` entry (if a pass ran) with its duration.

## Implementation Notes

- `enrichment/osv/ecosystem.rs` (purl → OSV package, prefilter key, SemVer/PEP 440 order) and `enrichment/osv/ranges.rs` (event rules, a record's verdict on a package): not under `scan/`, because `check/pipeline-ecosystem.test.mjs` (Story 2.6 AC 4) forbids the scan job to name or branch on an ecosystem. `scan/osv/`: `merge.rs` (key ID, merge, fix, Grype dedupe), `severity.rs` (CVSS v4 > v3 > v2 > `Ubuntu` > `unrated`), `mod.rs` (`evaluate` in the caller's transaction), `follow.rs` (30 s tick, `scan.osv_runs`, `scan.osv_fleet_evaluated`).
- `scan/store.rs`: the Grype DELETE and upsert are `drop_absent`/`write`, scoped by source and shared with the OSV diff; the upsert never updates a row of the other source.
- `not_evaluated` counts candidate (package, record) pairs: a record that names a package of a counted ecosystem (Maven, NuGet, RubyGems, Packagist), or of a v1 ecosystem when no range held and at least one was `GIT`, unknown, unparsed or only a `versions` list.
- In `ids` mode a pass reads only the artifacts that still hold OSV findings. `scan.osv_evaluated` also lists `changed` keys (content updates).
- `fix_versions` are the `fixed` bounds above the version of each holding range.
- The served tests are split: `tests/osv_findings.rs` (AC 2, AC 3 rescan) and `tests/osv_passes.rs` (withdrawn, AC 4), to keep each file under 300 lines.
- Web: the Software audit trail names `scan.osv_evaluated` ("Issues changed with open source advisories").

## Spec Change Log

- 2026-12-20 -- Unattended: AC 1. The design was recorded as the `architecture.md` amendment "OSV findings → Decided 2026-12-20" (source column, v1 ecosystems npm, PyPI, Go and crates.io, severity, identity, evaluation and ledger entries), approved under Daniel's standing approval for the unattended loop.
- 2026-12-20 -- Unattended: risk `normal`. The story adds a finding source, not authentication, authorisation, signing or tamper evidence (story-lifecycle.md "High-risk stories"; flow.json does not list 4.13).
- 2026-12-20 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). The spec is about 3,000 tokens, inside the 4,000-token target; no split.
- 2026-12-20 -- Linear: drift gate `plan --check` exit 3 only for `no-baseline` of stories 4.12 and 4.13. Creating the story issue in In Progress failed with the free issue limit (HTTP 400, request `a6d150988b9463d2`). The story and tasks T1-T8 (`task:story:4:4.13:t1`..`t8`) are `pending` in the manifest for Reconcile.

- 2026-12-20 -- Build: the `ids` note reads "…so OSV adds no issues of its own." instead of "findings": the catalogue guard (`catalogue.test.ts`) refuses the retired label "findings" in copy.
- 2026-12-20 -- Build: the ecosystem and range rules live in `enrichment/osv/{ecosystem,ranges}.rs`, not `scan/osv/`, so the Story 2.6 pipeline guard (`check/pipeline-ecosystem.test.mjs`) holds unchanged; `scan/osv/ranges.rs` is `merge.rs`; AC-to-test paths updated.
- 2026-12-20 -- Build: `tests/osv_passes.rs` holds the withdrawn and new-snapshot tests (file length); AC-to-test paths updated.
- 2026-12-20 -- Build verification: `check:rust`, `check:test-rust` (474 passed), `check:web`, `check:lob`, `check:pins`, `check:secrets`, `check:chart`, `check:api` green. `check:test-db`: 290 of 293 passed in the full run; `issues::the_findings_list_groups_places_and_counts` needed `sources` in its expected JSON (fixed), and `posture::the_posture_counts_states_gaps_and_sources` (a 30 s timing bound, 31.7 s off) and `sbom_failures::a_later_success_clears_sbom_failed` (pool timeouts) failed under load; all three and every OSV, issues and enrichment-issue test passed on a rerun (11 of 11). `check:workflows` and the workflows case of `check:test-tasks` fail on this workstation only: the global `shellcheck` mise shim has no version (no workflow changed).
- 2026-12-20 -- Build, dev deployment (`mise run dev`, migration 0031 applied by its deploy): `GET /api/v1/feeds` gives `osv_mode: ids`; `GET /api/v1/findings` gives `sources: ["grype_db"]`; the follower logged "fleet evaluated against OSV" (snapshot 74, mode `ids`, 0 artifacts). `mise run e2e`: 53 passed, 2 failed under load (`palette` summary within 5 s, `policy` sign-in hook); both passed on a rerun (22 of 22).

- 2026-12-20 -- Build review pass 1 (Review Triage Log): patched B1/E2/V1/A1 (newest finished pass decides), B2/E7/A5 (records grouped by meeting keys), B3/E5 (an open pass resumes in its row), E1 (OSV evaluation before the scan's ledger entries), B6 (OpenAPI descriptions, `gen:api`), B7/V4 (no Grype date on an OSV CVSS), B13, B14, E6 (several `limit` events), E11 (README), A6 (`sources` of the filtered artifact), V2, V3, V5, A4 (tests). Test helpers moved to `tests/blackbox/osv.rs` (third use: `osv_findings`, `osv_passes`, `osv_modes`). Deferred: B11 to DW-191. Rejected: the rest, with evidence in the log.
- 2026-12-20 -- Build verification after the patches: `cargo test --bin armoury -- osv` 18 passed; the 33 OSV, issues, enrichment-issue, re-evaluation, scan and Software database tests on a test Pod: 32 passed and `osv_modes::a_mode_that_returns_on_the_same_snapshot_gets_a_pass` failed on its own race (count before the pass entry), fixed to wait for the entry, then both `osv_modes` tests passed. Mutation: the old `EXISTS` check in `follow.rs` fails `a_mode_that_returns_on_the_same_snapshot_gets_a_pass` (then restored). Web Vitest 195/195 in the changed areas. `MISE_SHELLCHECK_VERSION=0.12.0 mise run check`: `check: all steps passed` (`api` included); the plain run stops at `check:workflows` on the host shellcheck shim only (DW-136).
- 2026-12-20 -- Dev deployment (`mise run dev`, Okteto, `localhost:8080`): the control-plane process restarted at 23:22:56Z after the last synced change (`follow.rs`), so it serves the final patch; `GET /api/v1/feeds` gives `osv_mode: ids`; `GET /api/v1/findings` items carry `sources: ["grype_db"]`; the served web bundle holds the Settings → Sources note for `ids`. `fleet` mode was not run on the dev deployment (served tests only).

- 2026-12-20 -- Linear (Build end): creating the story issue in In Review failed with the free issue limit (HTTP 400, request `a6d26b14fb4db230`). The story, tasks T1-T8 and the In Review activity note stay `pending` for Reconcile. Build ends: spec `done`, sprint status `review`; the loop runs the close stage next (no push).

- 2026-12-20 -- Close, gate on the final patch (`rznpklpm` `75e2c962`): `MISE_SHELLCHECK_VERSION=0.12.0 mise run check`: `check: all steps passed` (`api` included). The plain run stops at `check:workflows` on the host shellcheck shim only (DW-136).
- 2026-12-20 -- Close, dev deployment: the 49 changed source files in the control-plane Pod have the same SHA-256 as the local files; the `armoury` binary was built at 23:23:12Z, after the last source change; the served `web/build` equals the local build (83 files); `localhost:8080/readyz` 200. `mise run e2e`: 58 passed (11.2 min).
- 2026-12-20 -- Unattended: the local `develop` bookmark pointed at `55dc47e2`, a divergent copy of the pushed `aa7be30e` (change `zzptqnxw`, the Story 4.10 VCS incident). A move to the story tip was sideways, and `jj abandon` is Daniel's. Decision: the forward-only path, an empty merge `ltzzsplu` `abe58016` of `75e2c962` and `55dc47e2` made with `jj new`. Its two `_bmad-output` conflicts (deferred-work.md, the Story 4.10 spec) were resolved to the story-tip text, so its tree equals `75e2c962` (`jj diff --from rznpklpm --to ltzzsplu`: no change). `develop` moved forward from `55dc47e2` to `abe58016`.
- 2026-12-20 -- Close, push: `MISE_SHELLCHECK_VERSION=0.12.0 jj push --bookmark develop`: the fast checks passed (test-rust 474/474, web 627/627, task tests), `develop` moved forward on origin from `aa7be30e` to `abe58016`. CI run 50696758793 (https://github.com/Infantry-Cloud/Armoury/actions/runs/50696758793).
- 2026-12-21 -- CI run 50696758793 on `abe58016`, read through the GitHub Actions MCP: `fast` success; `codeql` success; `e2e` success (61 passed, durability 1, air-gap 3); `cluster` success (`check:test-db` 295/295 in 4,137 s, 261 slow; `ci:cluster: all steps passed`); `ci-gate` success (01:08:37Z).
- 2026-12-21 -- Story closed (change `kxtsprqx` `docs(story-4.13): close OSV findings for vulnerabilities that Grype misses`): sprint status `done`. Review: the Build review layers (pass 1, Review Triage Log); the story is not high risk. Deferred work: no open entry has this story as its owner. DW-191 keeps its owner (the Epic 4 trace decision, then a backlog story); DW-181 and DW-111 stay with Daniel; DW-136 (host shellcheck shim) keeps its owner; DW-169 has a progress line with this CI measure.
- 2026-12-21 -- Linear (close, Done): `list_issues` found no Story 4.13 issue. Creating it in Done failed with the free issue limit (HTTP 400, request `a6d3087afd2abea1`). The manifest has the story and tasks T1-T8 `done` locally and `pending` remotely; the Done activity note (marker `story:4:4.13:done:abe58016`) stays `pending` for Reconcile.

## Review Triage Log

Review pass 1 (2026-12-20), four layers on `anthropic/claude-fable-5-2` over `/tmp/story-4-13-review-1.patch` (baseline `2d1e3a41` to `@`): Blind Hunter (B1-B14), Edge Case Hunter (E1-E11), Verification Gap (V1-V5, VO1-VO4), Acceptance Auditor (A1-A8). The step-03 subagent could not be resumed, so the patches were applied in this session.

| ID | Finding | Verdict | Evidence | Route |
|----|---------|---------|----------|-------|
| B1, E2, V1, A1 | `fleet` → `ids` → `fleet` on one snapshot never gets a pass | medium | `follow.rs` skipped on any finished run of (snapshot, mode); the `ids` pass had removed the findings | patch: compare with the newest finished pass only; `tests/osv_modes.rs::a_mode_that_returns_on_the_same_snapshot_gets_a_pass` |
| B2, E7, A5 | Records that alias each other through a third key give two findings | medium | `merge.rs` keyed groups by each record's own key ID; `[CVE-1, GHSA-x]` and `[GHSA-x, PYSEC-1]` made `CVE-1` and `GHSA-x` | patch: group holding records whose keys meet (also transitively), key ID over the union; unit case added |
| B3, E5, VO2 | A failed pass leaves an unfinished run row and restarts with a new `started_at` | low | each retry inserted a new `scan.osv_runs` row | patch: resume the open row of (snapshot, mode) newer than the last finished pass. The "one failing artifact blocks the pass" part: low, no failure source shown (stored records are written by the same parser); rejected |
| E1, B4 | The OSV evaluation ran after `scan.completed`, holding the ledger chain lock | medium | `evidence::append` takes `pg_advisory_xact_lock` until the commit (`evidence/mod.rs:70`) | patch: evaluate before the scan's own appends. B4's O(packages × candidates): low, candidates are prefiltered per artifact; rejected |
| B5 | `ids` mode writes a pass row and ledger entry per OSV snapshot | false | intended: AC 4 asks for each evaluation in the ledger; the entry shows that `ids` made nothing | reject |
| B6 | OpenAPI descriptions say Grype only for `CvssDetail` and `FindingFix` | low | `source: osv` and OSV fix states were undocumented | patch: descriptions; `gen:api` |
| B7, E10, V4, VO3 | OSV CVSS dated by the Grype DB when no OSV record joins | low | `details.rs` fell back to `retrieved` | patch: an OSV entry without a joined OSV record is left out; API assertion in `osv_modes.rs::pypi_go_and_crates_packages_meet_their_records`. One date per issue for entries from several OSV records: low, rejected |
| B8, V3 | No test keeps an OSV finding through a Grype scan in `fleet` mode | medium (gap) | `a_grype_alias_of_the_record_keeps_one_finding` passed with the Scanner in `ids` mode | patch: a second record Grype never matches stays; the scan's `scan.osv_evaluated` has `mode: fleet` |
| B9, A4 | The SQL prefilter and the Rust key meet only for npm and Maven names | low (gap) | no served test for PyPI, Go or crates.io names | patch: `osv_modes.rs::pypi_go_and_crates_packages_meet_their_records` (`Zope.Interface`, `github.com/Foo/Bar`, `serde_json`) |
| B10 | `fix_versions` sort as text | low | same as Grype's stored strings; the fix adds a version-typed sort | reject |
| B11 | `MAL-` and `database_specific`-only records are `unrated` | low | the amendment's rule | defer: added to DW-191 |
| B12 | `findings_artifact_source` index looks redundant | low | the fix is a new migration (0031 is applied on dev) | reject |
| B13 | `OSV_MODE_NOTES` copies the contract's mode union | low | AGENTS.md: no copied shapes | patch: `Record<components['schemas']['OsvMode'], string>` |
| B14 | A 60 s wall-clock bound in a served test | low | flaky under load (Change Log) | patch: order assertions and the NFR4 one-hour bound |
| E3 | An artifact back in scope keeps stale OSV findings until a pass | low | same staleness as its Grype rows; the next pass corrects it | reject |
| E4 | A newer snapshot during a pass names the old snapshot | low | the next tick starts the newer pass | reject |
| E6 | Several `limit` events: below any one holds the version | low | OSV schema: affected when before at least one limit | patch: rule and unit case |
| E8 | A partial CVSS v3 vector scores 0.0 | low | malformed vectors only; a guard adds a branch | reject |
| E9 | A CVSS v4 vector with threat metrics gives a BT score | low | OSV records carry base vectors | reject |
| E11 | README says distributions are counted as `not_evaluated` | low | `ecosystem::package` returns None for deb, rpm, apk | patch: README text |
| V2 | `osv_mode` asserted only at its default | low (gap) | a hard-coded `ids` passed every test | patch: `feeds.osv_mode == fleet` in the mode test |
| V5, A3 | The in-scope and `done` guard has no negative test | low (gap) | every fixture was in scope | patch: removed artifact 2 with the same package in `osv_passes.rs`; no row, `artifacts: 1` |
| VO1, A2 | "By bundle" has no served test | low | the follower reads `enrichment.snapshots`, which a bundle import writes as the online path does; a bundle test is more than a direct fix | reject |
| VO4 | The upsert's `source = $3` guard is untested | false | Grype package IDs are Syft IDs, OSV's are purls; no collision is reachable | reject |
| A6 | A Software row can say OSV for an artifact where Grype found it | low | `sources` aggregated over every place | patch: `FILTER (WHERE $10 IS NULL OR f.artifact_id = $10)` |
| A7 | AC-to-test web rows have no `path::name` | low | the fix edits this spec | reject (the table is refreshed at Build end) |
| A8 | AC 1 approval is the loop's standing approval | false | story-lifecycle.md "Unattended loop" | reject |

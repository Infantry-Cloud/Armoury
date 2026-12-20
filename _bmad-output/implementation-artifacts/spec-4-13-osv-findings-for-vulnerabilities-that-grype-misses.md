---
title: 'Story 4.13: OSV findings for vulnerabilities that Grype misses'
type: 'feature'
created: '2026-12-20'
status: 'ready-for-dev'
route: 'dispatch'
risk: 'normal'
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
- [ ] T1 `migrations/0031_osv_findings.sql`, `src/postgres/migrate.rs`, `Cargo.toml` files -- the column, function, index, runs table, grants and the three pinned crates -- AC 2, 4.
- [ ] T2 `src/scan/osv/{ecosystem.rs,ranges.rs,tests.rs}` -- purl mapping, version order, event rules, severity, fix, key ID and merge; unit tests for every I/O row that needs no database -- AC 2.
- [ ] T3 `src/scan/osv/mod.rs`, `src/scan/{store.rs,mod.rs}`, `src/main.rs` -- the per-artifact evaluation in the Grype scan transaction; Grype writes scoped to `grype_db`; `scan.osv_evaluated` -- AC 2, 3.
- [ ] T4 `src/scan/osv/follow.rs`, `src/main.rs` -- the follower: newest OSV snapshot or a mode change without a finished run → a pass over in-scope artifacts, `scan.osv_runs`, `scan.osv_fleet_evaluated` -- AC 3, 4.
- [ ] T5 `api/openapi.yaml`, `mise run gen:api`, `src/posture/issues/{store.rs,mod.rs}`, `src/posture/sources.rs` -- `sources` and `osv_mode` -- AC 2.
- [ ] T6 web messages, `IssueRows.svelte`, `TechnicalDetails.svelte`, `FeedStatus.svelte` and their Vitest files -- AC 2.
- [ ] T7 `control-plane/tests/osv_findings.rs` (new, `tests/database.rs`) -- served-binary tests for AC 2-4 -- AC 2, 3, 4.
- [ ] T8 `charts/armoury/README.md` (OSV section) -- one paragraph: OSV findings in `fleet`/`full`, the four ecosystems -- AC 2.

**Deferred work this story owns or touches:**
- New at Build: other ecosystems, `GIT` ranges and `versions` lists are not evaluated (owner: Epic 4 trace decision, then a backlog story).
- DW-181, DW-111 (Daniel, scale-anchor bounds): the OSV pass adds one more measured run; its scale-anchor measurement is not in this story's gate.
- DW-109 (Daniel): the issue read changes (one aggregate more); no new per-request cost class.
- DW-169 (`check:test-db` deadline): the new served tests add time.
- DW-93 (`main.rs`): unchanged.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|----|-----------------------------|-------|--------|
| 1 | `architecture.md` "OSV findings → Decided 2026-12-20"; the Change Log line `Unattended: plan approved` | manual read | |
| 2 | `tests/osv_findings.rs::fleet_mode_makes_a_finding_for_a_record_grype_misses` (row, aliases, severity, `GET /api/v1/findings?artifact_id` `sources: ["osv"]`); `::ids_mode_makes_no_osv_finding_and_the_feeds_say_so`; `scan/osv/tests.rs::{a_range_holds_a_version_by_the_osv_event_rules, each_ecosystem_maps_its_purl_and_orders_its_versions, severity_comes_from_cvss_v4_then_v3_then_v2_then_ubuntu, records_that_alias_each_other_give_one_finding_with_the_cve_key, out_of_v1_ranges_and_unparsed_versions_are_not_evaluated}`; `IssueRows`/`TechnicalDetails`/`FeedStatus` Vitest cases | served binary + test DB, unit, component | |
| 3 | `tests/osv_findings.rs::a_grype_alias_of_the_record_keeps_one_finding` (FakeGrype rescan adds the alias; OSV row removed; `scan.osv_evaluated`); `::a_withdrawn_record_removes_its_finding` | served binary + test DB | |
| 4 | `tests/osv_findings.rs::a_new_osv_snapshot_is_evaluated_and_recorded` (`scan.osv_fleet_evaluated` with `started_at`/`finished_at` after the activation; pass within one tick); dev deployment: the pass duration from the ledger entry | served binary + test DB, manual | |

## Design Notes

OSV event rule (per OSV schema): sort events by version (`introduced: "0"` lowest); `introduced` ≤ v → affected; `fixed` ≤ v → not affected; `last_affected` < v → not affected; any `limit` ≤ v → not affected. A range whose bound fails to parse is skipped and counted. Severity map: `cvss::Cvss::score()` on the vector string (prefix `CVSS:4.0/`, `CVSS:3.x/` or v2).

## Verification

**Commands:**
- `mise run check:test-rust`, `mise run check:test-db` -- expected: green with the new tests.
- `mise run check` -- expected: green.

**Manual checks:**
- `mise run dev:migrate`, then on `localhost:8080`: `GET /api/v1/feeds` gives `osv_mode: ids` and Settings → Sources shows the note; the `scan.osv_fleet_evaluated` entry (if a pass ran) with its duration.

## Implementation Notes

## Spec Change Log

- 2026-12-20 -- Unattended: AC 1. The design was recorded as the `architecture.md` amendment "OSV findings → Decided 2026-12-20" (source column, v1 ecosystems npm, PyPI, Go and crates.io, severity, identity, evaluation and ledger entries), approved under Daniel's standing approval for the unattended loop.
- 2026-12-20 -- Unattended: risk `normal`. The story adds a finding source, not authentication, authorisation, signing or tamper evidence (story-lifecycle.md "High-risk stories"; flow.json does not list 4.13).
- 2026-12-20 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). The spec is about 3,000 tokens, inside the 4,000-token target; no split.
- 2026-12-20 -- Linear: drift gate `plan --check` exit 3 only for `no-baseline` of stories 4.12 and 4.13. Creating the story issue in In Progress failed with the free issue limit (HTTP 400, request `a6d150988b9463d2`). The story and tasks T1-T8 (`task:story:4:4.13:t1`..`t8`) are `pending` in the manifest for Reconcile.

## Review Triage Log

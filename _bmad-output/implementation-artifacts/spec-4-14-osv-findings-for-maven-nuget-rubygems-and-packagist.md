---
title: 'Story 4.14: OSV findings for Maven, NuGet, RubyGems and Packagist'
type: 'feature'
created: '2026-12-22'
status: 'done'
route: 'dispatch'
risk: 'normal'
baseline_commit: 'c2a502511aac057409b41656c4e023fdb5aac4a0'
review_loop_iteration: 0
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Story 4.13 evaluates OSV records only for npm, PyPI, Go and crates.io packages. A known vulnerability in a Java, .NET, Ruby or PHP package that Grype misses stays hidden (`not_evaluated`), and an OSV finding without a CVSS vector is "Not rated yet" even when the record says how bad it is.

**Approach:** Follow the `architecture.md` amendment of 2026-12-22 (OSV findings): one purl mapping and one version order for each of the four ecosystems, the severity word of `database_specific` and `critical` for `MAL-` records, one new pass after an upgrade, and distribution packages recorded as out of scope.

## Acceptance Criteria (from epics.md, Story 4.14)

1. **Given** an OSV record for a Maven, NuGet, RubyGems or Packagist package in a stored SBOM **When** its `SEMVER` or `ECOSYSTEM` range holds the package version by that ecosystem's version order **Then** Armoury records an OSV finding as in Story 4.13, with a test of the version order and the purl mapping of each ecosystem.
2. **Given** a record without a CVSS vector (for example a `MAL-` record) or with its severity only in `database_specific` **When** an OSV finding is made from it **Then** its severity follows a rule recorded in `architecture.md` and approved before implementation.
3. **Given** distribution packages (deb, rpm, apk) **When** this story is planned **Then** whether they are in scope is recorded in `architecture.md` and approved before implementation.

## Boundaries & Constraints

**Always:** The amendment is the design. A version or bound that does not parse is counted, never guessed. The orders match the reference implementations (Maven 3.9 `ComparableVersion`, `NuGetVersion`, `Gem::Version`, Composer's normalised `version_compare`). Severity order: CVSS vector, `Ubuntu` word, `database_specific` word, `MAL-` ID, `unrated`. The scan job names no ecosystem (Story 2.6 AC 4 guard). A hostile version text cannot panic or recurse without a bound.

**Never:** No evaluation of `GIT` ranges, `versions` lists, distribution packages or Go `stdlib` versions. No change to the OSV modes, the queries, the bundle format or the Grype call. No weaker not-newer rule for a bundle whose OSV records are older. No new dependency. No edit of generated code by hand; no edit of `AGENTS.md`.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Maven | `pkg:maven/org.acme/core@2.0-rc1`; `ECOSYSTEM` introduced 0, fixed 2.0 | finding, fix `2.0`; `2.0.Final` is clear | `latest`, `${revision}` counted |
| NuGet | `pkg:nuget/Acme.Lib@1.2.3.4`; record names `acme.lib`, fixed 1.2.3.5 | finding; `1.2.3.5+build` clear | `1.2.3.4.5` counted |
| RubyGems | `pkg:gem/lib@1.0.0.rc1`; fixed 1.0.0 | finding; `1.0` clear | `1.0.0-java` counted |
| Packagist | `pkg:composer/acme/lib@v1.0.0-beta1`; fixed 1.0.0 | finding; `1.0` clear | `dev-main`, `1.x-dev` counted |
| Drupal | `pkg:composer/drupal/webform@5.10.0`; OSV ecosystem `Packagist:https://packages.drupal.org/8` | finding | N/A |
| Severity word | GHSA without `severity`, `database_specific.severity: MODERATE` | `medium`, `severity_source` the record | an unknown word: `unrated` |
| Malicious | `MAL-…` without a score | `critical` | N/A |
| Upgrade | the newest finished pass has the older rules, same snapshot and mode | one new pass | N/A |
| Upgrade, stored GHSA | `severity` is `[]` | the next check reads it again although `modified` is equal | an older bundle record is still refused |

</frozen-after-approval>

## Code Map

- `control-plane/src/enrichment/osv/ecosystem.rs` -- `Ecosystem` (drop `Counted`, add the four), `same_name`, `Package::key` → `keys` (Drupal has two), purl mapping, `Order`/`Version`. 176 lines: the orders move to `enrichment/osv/order.rs` (`Order::of`, `parse`, `Version` with `PartialOrd`) and `order/{maven,nuget,rubygems,packagist}.rs`, with `order/tests.rs`.
- `control-plane/src/enrichment/osv/ranges.rs` -- `verdict` sorts the events with `sort_by`; `ComparableVersion` is not a total order (`1-0-alpha` > `1-foo` > `1` > `1-0-alpha`) and std's sort may panic then, so take the last event at or below the version instead. `holds` compares `named.ecosystem`: ask `Ecosystem` for the names it accepts.
- `control-plane/src/enrichment/osv.rs:70-140` -- `Raw` gains `database_specific`; `parse` appends `{type: "database_specific", score: <word>}` to `severity` when it is a non-empty text. A `database_specific` of another shape must not refuse the record. No new column: `severity` is `[{type, score}]`.
- `control-plane/src/enrichment/records.rs:88` `osv_modified` -- a `GHSA-` row with `severity = '[]'` gives `modified` less 1 µs: `changed` (online) and `goes_forward` (bundle, `feeds/bundle/import/plan.rs:69`) then take the same record once, and never an older one. Every live GHSA record without a vector has the word (checked on the Maven, NuGet, RubyGems and Packagist exports of 2026-12-22), so it converges.
- `control-plane/src/scan/osv/severity.rs` -- the two new rules; `word` gains `moderate`. `scan/osv/mod.rs:128` uses `keys()`; header comment.
- `control-plane/migrations/0032_osv_rules.sql` (new) -- `scan.osv_runs.rules integer NOT NULL DEFAULT 1`; `scan/osv/follow.rs:62-90`: `RULES = 2` in the finished check, the open-run lookup, the insert and the ledger payload.
- `api/openapi.yaml:2178` (`OsvMode` text), `:2472` (`OsvSeverity.type`) then `mise run gen:api`.
- `web/src/lib/messages/sources.ts:56`, `messages/issues.ts` and `design/TechnicalDetails.svelte:128` -- the note names the eight ecosystems; `OSV database_specific` reads `OSV severity`.
- `charts/armoury/README.md:395-405` -- the OSV findings paragraph.
- Tests: `enrichment/osv/ranges/tests.rs`, `scan/osv/tests.rs` (its counted cases change on purpose), `enrichment/osv/tests.rs`, `tests/{osv_modes,osv_passes,enrichment_osv_refetch}.rs`, `web/.../sources.test.ts`, `TechnicalDetails.test.ts`.
- Oracles for the build (not committed): `maven-artifact` 3.9.11, `Gem::Version`, Composer's `VersionParser`, and the `versions` lists of the four OSV exports in `/tmp/osv414`.

## Tasks & Acceptance

**Execution:**
- [x] T1 `enrichment/osv/order.rs`, `order/{maven,nuget,rubygems,packagist}.rs`, `order/tests.rs` -- the four version orders behind `Order` -- AC 1.
- [x] T2 `enrichment/osv/{ecosystem,ranges}.rs` and their tests -- the purl mapping, names, prefilter keys, the event rule without a sort -- AC 1.
- [x] T3 `enrichment/osv.rs`, `enrichment/records.rs`, `scan/osv/severity.rs` and their tests -- the severity word, the `MAL-` rule, the one-time read of stored records -- AC 2.
- [x] T4 `migrations/0032_osv_rules.sql`, `scan/osv/{follow,mod}.rs` -- the rules version of a pass -- AC 1.
- [x] T5 `api/openapi.yaml`, `mise run gen:api`, web messages, `TechnicalDetails.svelte` and tests -- the words -- AC 1, 2.
- [x] T6 `tests/osv_ecosystems.rs` (new, `tests/database.rs`), `tests/{osv_modes,osv_passes,enrichment_osv_refetch}.rs` -- served-binary tests -- AC 1, 2.
- [x] T7 `charts/armoury/README.md` -- the ecosystems, the severity rule, the distribution decision -- AC 1, 2, 3.

**Deferred work this story owns or touches:**
- DW-191 (owner: this story): the four ecosystems, the `MAL-` and `database_specific` rule and the distribution decision close here. `GIT` ranges, `versions` lists (most `MAL-` records have only one) and Go `stdlib` stay not evaluated: a new entry with an owner at the close.
- DW-181, DW-194 (Story 4.15, `perf/reeval/`): more packages meet candidate records; the scale-anchor OSV pass is measured there.
- DW-169 (`check:test-db` deadline): one more served test file.
- DW-193, DW-199, DW-109: not changed.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|----|-----------------------------|-------|--------|
| 1 | `enrichment/osv/order/tests.rs` (one ordered list for each ecosystem, and what does not parse); `enrichment/osv/ranges/tests.rs` (purl mapping, a range of each ecosystem); `tests/osv_ecosystems.rs::maven_nuget_rubygems_and_packagist_packages_meet_their_records`; `tests/osv_modes.rs` (a pass with older rules runs again) | unit, served binary + test DB | pass |
| 2 | `architecture.md` "Severity and rank" (read); `scan/osv/tests.rs` (the severity order); `enrichment/osv/tests.rs` (the stored word); `tests/osv_ecosystems.rs` (severity of the findings); `tests/enrichment_osv_refetch.rs` (a stored GHSA record is read again once); `tests/bundle_import_osv.rs` (the same by bundle, an older record refused) | manual read, unit, served binary + test DB | pass |
| 3 | `architecture.md` "Distribution packages (decided 2026-12-22, Story 4.14)" (read); `scan/osv/tests.rs` (no distribution package is evaluated or counted) | manual read, unit | pass |

## Implementation Notes

- Maven is kept as one flat list with a marker where a sublist opens (a sublist always runs to the end of the text), so parse, compare and drop have no recursion.
- `osv_modified` leaves out withdrawn records: one withdrawn Maven GHSA has neither a vector nor a word, so every check would take it again.
- `Verdict::Holds` gives the fixed bounds in the range's order, because nothing is sorted; the stored `fix_versions` are still sorted (a set in `merge`).
- Oracle comparison (2026-12-22, random and neighbour pairs over every version and bound of the four exports): Maven 689,910 pairs against `ComparableVersion` 3.9.11, RubyGems 113,438 against `Gem::Version` (rubygems master), Packagist 388,942 against Composer's `VersionParser` and PHP 8.3 `version_compare`: no difference in real versions. The rest are the texts that the amendment counts. One difference in a synthetic case: Composer orders `1.0-Stable` (capital S) before `1.0-dev`, so such a version is now counted.
- NuGet against NuGet.Versioning 6.14.3 (`NuGetVersion.Parse`, `VersionRelease`; review pass 1): 102,304 pairs, no difference. All 525,336 (version, range) pairs of the export's `versions` lists hold, and the unit list covers the order.
- `versions` lists against the ranges: Maven 692,571 hold, 44 are clear, 1,835 are counted; RubyGems 90,621, 0, 111; Packagist 760,264, 2,155, 317. The clear ones that were read are differences between OSV's own order and the reference: almost all are prereleases of an `introduced` bound (`4.0.0-beta` with `introduced: 4.0`), the others equal versions with another padding (`0.31.9` with `fixed: 0.31.9.0`).

## Spec Change Log

- 2026-12-22 -- Unattended: AC 2 and AC 3. The severity rule and the distribution decision (out of scope), with the four version orders, are recorded in `architecture.md` "OSV findings" and approved under Daniel's standing approval for the unattended loop.
- 2026-12-22 -- Unattended: risk `normal`. The story adds version orders and a severity rule, not authentication, authorisation, signing or tamper evidence.
- 2026-12-22 -- Planning: `epic-4-context.md` was compiled again, because a planning file was newer. The parent change (Story 4.15 planning, with a proposed Correct Course) is Daniel's open work; this story does not use or change it.
- 2026-12-22 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). The spec is about 2,700 tokens, inside the 4,000-token target; no split.
- 2026-12-22 -- Linear: the drift gate shows only known pending work (4.12 to 4.15 not published, changed bodies). Creating the Story 4.14 issue failed with the free issue limit of the workspace. The story and tasks T1-T7 (`task:story:4:4.14:t1`..`t7`) are `pending` in the manifest for Reconcile.
- 2026-12-22 -- Build: the withdrawn-record exception of `osv_modified` and `tests/bundle_import_osv.rs` were added to the plan (Implementation Notes).
- 2026-12-22 -- Build, checks: `mise run check` green (with `MISE_SHELLCHECK_VERSION=0.12.0`: the workstation's global `shellcheck` shim has no version). The full local `check:test-db` was stopped (DW-169); 74 affected database tests ran on Pods of their own: 73 passed, and `reeval_equivalence::a_delta_and_a_full_rescan_store_the_same_findings` failed beside an e2e run (a connection not ready) and passed alone. `mise run e2e`: 4 timeouts beside those tests, then 58/58 alone.
- 2026-12-22 -- Build, dev deployment after `mise run dev:migrate`: `scan.osv_runs` has a finished pass with rules 2 (mode `ids`), its ledger entry has `rules`, the one stored GHSA record without a severity got its word, `GET /api/v1/feeds` answers. The instance runs `ids`, so no finding of the new ecosystems was seen there.
- 2026-12-22 -- Build review pass 1 (Review Triage Log): patched B1/E1/E2/E6/VO1/A1 (a stored GHSA record is taken again only when the record read has a severity), B2/V1 (tests of a record without a word), B4, B5/A2 (NuGet reference run: no difference), B6, B9, B10 (refetch test), B11/A4 and A3 (`architecture.md`). Deferred: B8 and S1 to DW-200, with the rest of DW-191. Rejected: the others, with evidence in the log.
- 2026-12-22 -- Build verification after the patches: 21 OSV, OSV enrichment and bundle import database tests on a test Pod: 21 passed. `MISE_SHELLCHECK_VERSION=0.12.0 mise run check`: `check: all steps passed` (a first run failed at `api`, because `cargo fmt --all` had formatted the generated crate; `mise run gen:api` restored it). The full `check:test-db` did not run on the workstation (DW-169); CI runs it at the close.
- 2026-12-23 -- Dev deployment (`mise run dev`, final patch: the five changed Rust files have the same SHA-256 in the Pod, and the running binary was built after them): `readyz` 200; pass 8 has `rules` 2; the first OSV check after the upgrade wrote snapshot 94 with the one GHSA record that had no severity (`GHSA-xr7q-jx4m-x55m`, now `database_specific` `LOW`), and no GHSA record without a severity is left. `mise run e2e`: exit 0 on the final patch. The instance stays in `ids` mode, because `fleet` sends its package names to OSV; the findings of the four ecosystems were seen in the served tests only.
- 2026-12-23 -- Linear (Build end): creating the story issue in In Review failed with the free issue limit. The story, tasks T1-T7 and the In Review note stay `pending` for Reconcile. Build ends: spec `done`, sprint status `review`; the loop runs the close stage next (no push).
- 2026-12-23 -- Close, gate on the final patch (`xlnrlyvx` `10b1dc7f`): `MISE_SHELLCHECK_VERSION=0.12.0 mise run check`: `check: all steps passed`. Dev deployment (`mise run dev` was not running and was started): `readyz` 200; 27 changed control-plane files and 83 `web/build` files in the Pod have the local SHA-256; no source file is newer than the running binary. `mise run e2e`: 58 passed (12.0 min).
- 2026-12-23 -- Close, first push: `develop` moved forward from `8ccd04ca` to `10b1dc7f`. CI run 51210762739: `fast`, `cluster`, `codeql` success; `e2e` failure (61 of 61 and durability passed; `airgap.spec.ts:111` lost one connect in its control); `ci-gate` failure. Fixed in `rqpxymzk` `d9d1ab4e` (DW-201): only the control tries again.
- 2026-12-23 -- Close, second push: `mise run check` green, `develop` at `d9d1ab4e`. CI run 51218814174: `fast`, `cluster`, `codeql` success; `e2e` failure (the control plane refused connections for some seconds, DW-202; the air-gap specs passed); `ci-gate` failure. Two local `mise run ci:e2e` runs passed and did not show the fault.
- 2026-12-23 -- Close stopped: `ci-gate` is red, so the story stays in `review`. No cause was found for DW-202, and a rerun of the failed job is Daniel's decision (DW-195). DW-191 stays open until the close.
- 2026-12-23 -- Unattended: the recommended option for DW-202: no rerun of the failed job; `ci:e2e` records the Pod state on a failure (`mise-tasks/ci/e2e`, `cluster-context.test.mjs`), then a third push. The close continues.
- 2026-12-23 -- Close, third push: `develop` at `ff5a5e6e`. CI run 51233095451: `fast`, `cluster` (301/301), `codeql` success; `e2e` failure; `ci-gate` failure. The new record shows the cause of DW-202: the kubelet evicted the control-plane Pod, because the node was low on ephemeral storage and the Pod requested none.
- 2026-12-23 -- Unattended: the settle that DW-86 names: the chart requests `ephemeral-storage: 12Gi` for the control plane, and the dev container in `okteto.yaml` the same. This is outside the ACs of the story; it is the defect that keeps `ci-gate` red.
- 2026-12-23 -- Close, gate on that patch: `mise run check` failed once at DW-139 beside the image build, then `check: all steps passed` alone (`test-rust` 487/487). Dev deployment redeployed: `readyz` 200, the control-plane container requests 12Gi, the source files have the local SHA-256. `mise run e2e`: two runs with one failed spec each (DW-102: `a11y.spec.ts:101`, then `theme.spec.ts:62`), then 58 passed (11.7 min).
- 2026-12-23 -- Close, fourth push: `develop` at `b6ede13e`. CI run 51244267248: `fast`, `codeql`, `e2e` (61, 1 and 3 specs, no eviction) success; `cluster` failure: `check:test-db` 301/301, then VAL-7 timed out (DW-124); `ci-gate` failure. DW-202 is resolved.
- 2026-12-23 -- Unattended: the settle of DW-124: VAL-7 prints the output of a failed run; the 300 s limit does not change. Then a fifth push.
- 2026-12-23 -- Close, fifth push: `develop` at `cd772e6d`. CI run 51254700623: `fast`, `codeql`, `e2e` (61, 1, 3) success; `cluster` failure: the kubelet evicted the test database Pod (DW-203); `ci-gate` failure.
- 2026-12-23 -- Unattended: DW-203 is fixed at its cause: each test drops its database, and the test Pod requests its storage. 21 of 21 selected database tests passed on the workstation; the full `check:test-db` did not run there (DW-169), CI runs it. No product code changed since the green `mise run e2e`.
- 2026-12-23 -- Close, sixth push: `mise run check` green, `develop` at `c0ec9425`. CI run 51270618768: `fast`, `codeql`, `e2e` (61, 1, 3) success; `cluster` failure: `check:test-db` 301/301, then VAL-7 timed out, because the shared build service stood still (DW-124); `ci-gate` failure.
- 2026-12-23 -- Close stopped again: `ci-gate` is red, so the story stays in `review`. No repository defect is left that explains the red job. A rerun is Daniel's decision (DW-195), and a push with documents only would be a rerun by another name. DW-191 stays open until the close.
- 2026-12-23 -- Unattended: the recommended option of the second stop: rerun only the failed jobs of CI run 51270618768 (as at the closes of Stories 3.1, 3.4 and 4.2), after the build service answered again (generator runs of 44 to 61 s).
- 2026-12-23 -- CI run 51270618768 (https://github.com/Infantry-Cloud/Armoury/actions/runs/51270618768) on `c0ec9425`, attempt 2, read through the GitHub Actions MCP: `cluster` success (`check:test-db` 301/301 in 764 s, VAL-7 passed), and `ci-gate` success (08:25:18Z); `fast`, `codeql` and `e2e` (61, 1, 3) success from attempt 1.
- 2026-12-23 -- Story closed: sprint status `done`. Review: the Build review layers (pass 1); the story is not high risk. The product code did not change after that review. The close added the `ephemeral-storage` request (chart default, for Daniel to review), test cleanup and failure output. These had `mise run check` and CI, but no review layer. Deferred work: DW-191, DW-201, DW-202 and DW-203 `resolved`; the rest of DW-191 is DW-200 (Daniel); DW-86, DW-102, DW-124, DW-139 and DW-195 keep their owners.
- 2026-12-23 -- Linear (close, Done): no issue has the story's marker; creating it in Done failed with the free issue limit. The story, tasks T1-T7 and the Done note stay `pending` for Reconcile.

## Review Triage Log

Review pass 1 (2026-12-22), four layers on `anthropic/claude-fable-5-2` over `/tmp/story-4-14-review-1.patch` (baseline `c2a50251` to `@`): Blind Hunter (B1-B12), Edge Case Hunter (E1-E6), Verification Gap (V1, VO1), Acceptance Auditor (A1-A6). The step-03 subagent cannot be continued by the subagent tool, so the patches were applied in this session.

| ID | Finding | Verdict | Evidence | Route |
|----|---------|---------|----------|-------|
| B1, E1, E2, E6, VO1, A1 | A `GHSA-` record without a vector and without a word is taken at every check, and makes the same bundle newer again | low | true of the code (`osv_modified` gave 1 µs less while `severity = '[]'`); the exports of 2026-12-22 hold no live record of this kind (npm included), and two withdrawn ones | patch: `StoredOsv::gains_severity`: the same `modified` is taken only when the record read has a severity; the SQL offset and the withdrawn exception are gone |
| B2, V1 | No test for the withdrawn exception or for a record that never gets a word | medium (gap) | every fixture gained its word | patch: a record without a word in `enrichment_osv_refetch.rs` (asked for at each check, never written) and in `bundle_import_osv.rs` (the last import is 409) |
| B3 | A record stored with a vector gets its word only when OSV changes it | low | the vector decides the severity, so only one line of the technical details is missing until then | reject |
| B4 | Nothing asks for a new `RULES` when a rule changes | low | the rules are in four other files | patch: a `NOTE:` in `ecosystem.rs`, `ranges.rs`, `order.rs` and `severity.rs` |
| B5, A2 | The NuGet order has no reference run, and the test header says that it has | medium | true at the review | patch: run against NuGet.Versioning 6.14.3 (.NET SDK 9 in a Pod): 102,304 pairs, no difference; the module comment names the release |
| B6 | The RubyGems reference release is not named | low | RubyGems 3.0 compares with the zeros kept, 3.1 and later do not (checked in the tags) | patch: the module comments name RubyGems 3.1, composer/semver 3.6 and NuGet.Versioning 6.14; the unit list already has `1.0.a` = `1.a` |
| B7 | `Package::is` allocates a name for each comparison | low | no cost was shown; each candidate record is parsed from JSON first | reject |
| B8 | A version in the record's `versions` list but outside its range is clear | low | as OSV's own range says; AC 1 is about ranges | defer: in the entry that follows DW-191 |
| B9 | No upgrade note | low | the README did not name the new pass or the second import of a bundle | patch: README "Upgrade note (Story 4.14)" |
| B10, A5 | "Nothing more happens" is asserted after a fixed sleep | low | the refetch test could not see a second read at all (the snapshot key hides it) | patch: `enrichment_osv_refetch.rs` waits for three later checks in the stub's request log. `osv_modes.rs`: rejected; the follower's first pass runs at the start, and no signal shows a pass that did not run |
| B11, A4 | `rules`, the upgrade trigger, `1.0-Stable` and the withdrawn exception are not in the amendment | low | true | patch: `architecture.md` |
| B12 | A `MAL-` finding rated critical has no line that says why | low | the block names the `MAL-` record and the issue sentence says "Malicious code in ..." (OSV `summary`) | reject |
| E3 | Packagist numbers above `i64::MAX` compare equal | low | no version in the export has one | reject |
| E4 | `Maven:<url>` records are not candidates | false | the amendment excludes them with its reason, and the Maven export holds none | reject |
| E5 | In a rolling update the older binary can evaluate an artifact after the new pass | low | a window of one Pod start; the next scan or snapshot corrects it | reject |
| A3 | A `database_specific` word `negligible` is accepted, but the amendment does not list it | low | `word` is shared with `Ubuntu` | patch: `architecture.md` lists it; one unit case |
| A6 | The dev instance runs `ids`; the Settings note and the DW-191 follow-up are not recorded | low | true; both belong to the end of Build and to the close | reject (the Change Log records the dev check; the close owns DW-191) |
| S1 (this session) | A RubyGems bound with a `-` (`7.0.0-rc3`) is not evaluated: 7 records of the export | low | the platform rule is about installed versions, but it applies to bounds too | defer: in the entry that follows DW-191 |

## Design Notes

Event rule without a sort: among the events in effect (`introduced` ≤ v, `fixed` ≤ v, `last_affected` < v) take the one with the highest bound (`introduced: "0"` lowest, a tie: the later in the list); v is affected when that event is `introduced`, and below one of the limits when there are any.

Packagist parts: up to four numbers (padded to four), then a stability (`dev` < `alpha` < `beta` < `RC` < none < `patch`) with its numbers, then an optional `dev`.

## Verification

**Commands:**
- `mise run check:test-rust`, `mise run check:test-db`, `mise run check` -- expected: green.
- Oracle comparison over every version in the four OSV exports -- expected: no difference, or each difference explained here.

**Manual checks:**
- `mise run dev:migrate`, then on `localhost:8080`: `GET /api/v1/feeds` answers, the new pass (rules 2) is in the log, Settings → Sources shows its note.

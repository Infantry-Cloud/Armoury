---
title: 'Story 4.14: OSV findings for Maven, NuGet, RubyGems and Packagist'
type: 'feature'
created: '2026-12-22'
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
- [ ] T1 `enrichment/osv/order.rs`, `order/{maven,nuget,rubygems,packagist}.rs`, `order/tests.rs` -- the four version orders behind `Order` -- AC 1.
- [ ] T2 `enrichment/osv/{ecosystem,ranges}.rs` and their tests -- the purl mapping, names, prefilter keys, the event rule without a sort -- AC 1.
- [ ] T3 `enrichment/osv.rs`, `enrichment/records.rs`, `scan/osv/severity.rs` and their tests -- the severity word, the `MAL-` rule, the one-time read of stored records -- AC 2.
- [ ] T4 `migrations/0032_osv_rules.sql`, `scan/osv/{follow,mod}.rs` -- the rules version of a pass -- AC 1.
- [ ] T5 `api/openapi.yaml`, `mise run gen:api`, web messages, `TechnicalDetails.svelte` and tests -- the words -- AC 1, 2.
- [ ] T6 `tests/osv_ecosystems.rs` (new, `tests/database.rs`), `tests/{osv_modes,osv_passes,enrichment_osv_refetch}.rs` -- served-binary tests -- AC 1, 2.
- [ ] T7 `charts/armoury/README.md` -- the ecosystems, the severity rule, the distribution decision -- AC 1, 2, 3.

**Deferred work this story owns or touches:**
- DW-191 (owner: this story): the four ecosystems, the `MAL-` and `database_specific` rule and the distribution decision close here. `GIT` ranges, `versions` lists (most `MAL-` records have only one) and Go `stdlib` stay not evaluated: a new entry with an owner at the close.
- DW-181, DW-194 (Story 4.15, `perf/reeval/`): more packages meet candidate records; the scale-anchor OSV pass is measured there.
- DW-169 (`check:test-db` deadline): one more served test file.
- DW-193, DW-199, DW-109: not changed.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|----|-----------------------------|-------|--------|
| 1 | `enrichment/osv/order/tests.rs` (one ordered list for each ecosystem, and what does not parse); `enrichment/osv/ranges/tests.rs` (purl mapping, a range of each ecosystem); `tests/osv_ecosystems.rs::maven_nuget_rubygems_and_packagist_packages_meet_their_records`; `tests/osv_modes.rs` (a pass with older rules runs again) | unit, served binary + test DB | |
| 2 | `architecture.md` "Severity and rank" (read); `scan/osv/tests.rs` (the severity order); `enrichment/osv/tests.rs` (the stored word); `tests/osv_ecosystems.rs` (severity of the findings); `tests/enrichment_osv_refetch.rs` (a stored GHSA record is read again once) | manual read, unit, served binary + test DB | |
| 3 | `architecture.md` "Distribution packages (decided 2026-12-22, Story 4.14)" (read); `scan/osv/tests.rs` (no distribution package is evaluated or counted) | manual read, unit | |

## Implementation Notes

## Spec Change Log

- 2026-12-22 -- Unattended: AC 2 and AC 3. The severity rule and the distribution decision (out of scope), with the four version orders, are recorded in `architecture.md` "OSV findings" and approved under Daniel's standing approval for the unattended loop.
- 2026-12-22 -- Unattended: risk `normal`. The story adds version orders and a severity rule, not authentication, authorisation, signing or tamper evidence.
- 2026-12-22 -- Planning: `epic-4-context.md` was compiled again, because a planning file was newer. The parent change (Story 4.15 planning, with a proposed Correct Course) is Daniel's open work; this story does not use or change it.
- 2026-12-22 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). The spec is about 2,700 tokens, inside the 4,000-token target; no split.
- 2026-12-22 -- Linear: the drift gate shows only known pending work (4.12 to 4.15 not published, changed bodies). Creating the Story 4.14 issue failed with the free issue limit of the workspace. The story and tasks T1-T7 (`task:story:4:4.14:t1`..`t7`) are `pending` in the manifest for Reconcile.

## Review Triage Log

## Design Notes

Event rule without a sort: among the events in effect (`introduced` ≤ v, `fixed` ≤ v, `last_affected` < v) take the one with the highest bound (`introduced: "0"` lowest, a tie: the later in the list); v is affected when that event is `introduced`, and below one of the limits when there are any.

Packagist parts: up to four numbers (padded to four), then a stability (`dev` < `alpha` < `beta` < `RC` < none < `patch`) with its numbers, then an optional `dev`.

## Verification

**Commands:**
- `mise run check:test-rust`, `mise run check:test-db`, `mise run check` -- expected: green.
- Oracle comparison over every version in the four OSV exports -- expected: no difference, or each difference explained here.

**Manual checks:**
- `mise run dev:migrate`, then on `localhost:8080`: `GET /api/v1/feeds` answers, the new pass (rules 2) is in the log, Settings → Sources shows its note.

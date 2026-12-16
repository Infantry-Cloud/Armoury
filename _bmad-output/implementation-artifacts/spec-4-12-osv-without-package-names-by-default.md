---
title: 'Story 4.12: OSV without package names by default'
type: 'feature'
created: '2026-12-16'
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

**Problem:** The default OSV mode `fleet` (Story 4.4) sends every purl of every stored SBOM to `api.osv.dev`, and `armoury bundle scope` (Story 4.5) writes the same list into `scope.json`. In-house package names, versions and module hosts leave the organisation (DW-164).

**Approach:** Add the OSV mode `ids` as the new default: the online check and the scope export use only the aliases of in-scope findings. `fleet` becomes opt-in and skips each package whose purl starts with a prefix of the new chart list `control-plane.enrichment.osv.exclude`. The bundle manifest, `bundle create` and `bundle verify` accept `ids`.

## Acceptance Criteria (from epics.md, Story 4.12)

1. **Given** connected mode and the chart value `control-plane.enrichment.osv.mode` unset or `ids` (the new default) **When** the OSV check runs **Then** Armoury asks OSV only for the records of the aliases of in-scope findings (`GET /v1/vulns/{id}`) and sends no package name, version or purl to any endpoint **And** the records join findings on any alias as before (ARCH38).
2. **Given** `fleet` mode (opt-in) and the chart value `control-plane.enrichment.osv.exclude` (a list of purl prefixes, for example `pkg:npm/@acme/` or `pkg:golang/git.corp.internal/`) **When** the OSV check runs **Then** no package whose purl starts with a listed prefix is sent; the other packages are queried as before; the log gives the number left out and never their names **And** an entry that is not a purl prefix (`pkg:<type>/...`) is refused at startup with the reason.
3. **Given** `armoury bundle scope` **When** it exports a scope manifest **Then** in `ids` mode `packages[]` is empty and `vulnerability_ids[]` lists the aliases; in `fleet` mode the excluded packages are left out; the file names neither the exclusion list nor an excluded package **And** `bundle create`, `bundle verify` and the manifest accept `osv_mode` and `mode` `ids` (architecture, Offline feed bundles, items 3 to 5).
4. **Given** an instance that ran the old default `fleet` **When** it is upgraded with the chart value unset **Then** it runs `ids` mode, and the chart README states the change and how to opt in to `fleet`.
5. **Given** the OSV stub **When** a check or a bundle runs in `ids` mode, and in `fleet` mode with an exclusion list **Then** a test proves that no request holds a package name in `ids` mode and no request holds an excluded package in `fleet` mode.

## Boundaries & Constraints

**Always:** `ids` is the binary default (setting unset or empty) and the chart default. The `ids` check is the `fleet` check without the package step: uncovered finding aliases, then stored records that join a finding and were not fetched for 7 days, by ID only. A prefix match uses the percent-decoded purl and prefix and ignores ASCII case, so `pkg:npm/@acme/` also excludes `pkg:npm/%40acme/...`; over-exclusion is the safe side. The exclusion is applied to the stored purl before it becomes a query (Alpine queries included). Logs and the scope file give counts only, never a prefix or an excluded package.

**Never:** No migration, API or UI change. No change to the `full` mode or to the issue join. Do not quote an exclusion entry in a log line; only the startup refusal names the bad entry, because the operator wrote it. Story 4.13 work (OSV findings) and the Story 4.6 import stay out.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
| --- | --- | --- | --- |
| Default | `ARMOURY_OSV_MODE` unset, `""` or `ids` | `ids` mode: GETs by alias only, no querybatch; ledger `mode: ids` | N/A |
| Opt-in | `fleet`, exclude `["pkg:npm/@acme/"]`, SBOM purl `pkg:npm/%40acme/billing@2.3.1` | that purl never queried; log `excluded=1` | N/A |
| Bad entry | exclude `["npm/@acme/"]`, `["pkg:/x"]`, `["pkg:npm"]` or not a JSON list | start refused | reason names `ARMOURY_OSV_EXCLUDE` and the entry |
| Scope `ids` | `bundle scope`, mode unset | `osv_mode: ids`, `packages: []`, aliases listed | N/A |
| Scope read | `ids` scope with packages | `bundle create` refuses it | existing scope refusal |
| Bundle `ids` | `create --scope` of an `ids` scope | OSV component `mode: ids`, `ids.zip` of the scope IDs' records; `verify` passes | N/A |

</frozen-after-approval>

## Code Map

- `control-plane/src/enrichment/mod.rs` -- `OsvMode` (add `Ids`, the `#[default]`, name `ids`); `Source` gains `osv: OsvSettings` in place of `osv_mode`.
- `control-plane/src/enrichment/schedule.rs` -- `osv_mode_from_env`, `osv_mode`, `Source::from_env`: becomes `osv_settings_from_env` (mode + `ARMOURY_OSV_EXCLUDE`, a JSON list of strings); unit test `the_osv_mode_is_fleet_unless_full_and_nothing_else` changes to the new default.
- `control-plane/src/enrichment/osv/run.rs` -- `update_osv` dispatch; `fleet` holds the package step (`store::fleet_purls` → `query` → `fleet::listed`) then the alias and stale steps. Run the package step in `Fleet` only, after the exclusion; pass the mode to `write` for the ledger `mode`. File is 305 lines: keep growth small.
- `control-plane/src/enrichment/osv/` -- new `exclude.rs`: `Exclusion` (parse, `excludes(purl)`, `keep(purls) -> (kept, left_out)`), reuse `percent_decode_str`. Unit tests beside it.
- `control-plane/src/enrichment/records.rs` -- `fleet_purls`, `fleet_aliases`, `uncovered_aliases`, `fleet_records`: reuse as is.
- `control-plane/src/feeds/bundle/scope.rs` -- `export(pool, osv_mode, out)`: take the settings; `Ids` → no packages, aliases as `Fleet`; `Fleet` → `Exclusion::keep` before `osv::query`, warn with the count. `Scope::check`: `ids` with packages is refused.
- `control-plane/src/feeds/bundle/manifest.rs` -- `mode()` accepts `ids`; message lists three modes.
- `control-plane/src/feeds/bundle/sources/records.rs` -- `osv()` routes `ids` and `fleet` scopes to `osv_fleet`; querybatch only for `fleet`; component `mode` and file `<mode>.zip` from the scope.
- `control-plane/src/main.rs` -- lines 108-115 and 324-329: the settings function; `bundle create` passes defaults (it reads the scope's mode). 488 lines, limit 500.
- `charts/armoury/charts/control-plane/values.yaml` (`enrichment.osv`), `templates/deployment.yaml` (env `ARMOURY_OSV_MODE`), `charts/armoury/README.md` (lines 359-393) -- default, new list, README text.
- `mise-tasks/check/chart-sbom.test.mjs:82` -- the OSV mode Helm value test.
- Tests: `control-plane/tests/enrichment_records.rs::served` (add `served_with` for env), `tests/enrichment_osv.rs::fleet` (fleet data), `tests/blackbox/records_stub.rs` (add the full request text), `tests/bundle_scope.rs`, `tests/bundle_create_plans.rs::created`, `tests/feed_settings.rs`, `src/feeds/bundle/tests/{scope,manifest}.rs`. New files are declared in `tests/database.rs`.

## Tasks & Acceptance

**Execution:**
- [ ] T1 `control-plane/src/enrichment/{mod.rs,schedule.rs,osv/exclude.rs,osv.rs}` -- add `Ids` (default), `Exclusion`, `OsvSettings` and `osv_settings_from_env`; unit tests for the default, each mode, entry refusals, decoded and case-free matching -- AC 1, 2, 4.
- [ ] T2 `control-plane/src/enrichment/osv/run.rs` -- `ids` skips the package step; `fleet` applies the exclusion and logs the count -- AC 1, 2.
- [ ] T3 `control-plane/src/feeds/bundle/{scope.rs,manifest.rs,sources/records.rs}` + `src/main.rs` -- the scope export, the `ids` rule, the manifest mode and the `ids` OSV component; wire the settings -- AC 2, 3.
- [ ] T4 chart values, deployment, README and `chart-sbom.test.mjs` -- default `ids`, `exclude: []` as `ARMOURY_OSV_EXCLUDE` JSON, the upgrade note and opt-in text -- AC 2, 4.
- [ ] T5 `control-plane/tests/enrichment_osv_privacy.rs` (new) + `enrichment_records.rs`, `records_stub.rs`, `feed_settings.rs` -- served-binary tests for `ids` (mode unset) and `fleet` with exclusion; the startup refusal -- AC 1, 2, 4, 5.
- [ ] T6 `control-plane/tests/bundle_scope_privacy.rs` (new), `bundle_scope.rs`, `bundle_create_plans.rs`, `src/feeds/bundle/tests/{scope,manifest}.rs` -- scope export in `ids` and `fleet` with exclusion, then `create` against the stub; an `ids` bundle verifies; DW-165 fixes -- AC 3, 5.

**Acceptance Criteria:** see the frozen list above.

**Deferred work this story owns or touches:**
- DW-164 (owner, high): this story is its fix.
- DW-165 (owner, low): `bundle_scope.rs` checks `cve_list_base` in `full` mode and an alias of a null-connection artifact.
- DW-157 (Story 4.6): `sources/records.rs` changes; misses stay out.
- DW-163 (`tests/blackbox/`): `enrichment_records.rs` changes; the date guard stays out.
- DW-93 (`main.rs`): `RESCUE_AFTER` stays unchanged.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
| --- | --- | --- | --- |
| 1 | `control-plane/tests/enrichment_osv_privacy.rs::by_default_osv_is_asked_by_vulnerability_id_only` | served binary, test DB | planned |
| 2 | `control-plane/tests/enrichment_osv_privacy.rs::fleet_mode_leaves_out_the_exclusion_list` and `tests/feed_settings.rs::a_zero_update_interval_refuses_to_start`; `enrichment/osv/exclude.rs` unit tests | served binary, unit | planned |
| 3 | `control-plane/tests/bundle_scope_privacy.rs::the_scope_holds_no_excluded_package_and_ids_mode_no_package`; `tests/bundle_create_plans.rs::an_ids_scope_carries_the_records_of_its_ids`; `feeds/bundle/tests/{scope,manifest}.rs` | binary + test DB, unit | planned |
| 4 | `enrichment/schedule.rs` unit test of the default; `mise-tasks/check/chart-sbom.test.mjs::the OSV mode is a Helm value`; README read | unit, chart render | planned |
| 5 | AC 1 to 3 tests: each asserts on every request the stub received (path and body) | served binary, binary | planned |

## Design Notes

`ARMOURY_OSV_EXCLUDE` is a JSON list (`toJson` in the chart), so an entry may hold any character. An entry is `pkg:` + a type (`[a-z][a-z0-9.+-]*`, any case) + `/` + valid percent escapes, with no `?` or `#`. An empty remainder (`pkg:npm/`) is allowed: it excludes a whole type.

## Verification

**Commands:**
- `mise run check:test-rust` and `mise run check:test-db` -- expected: green, the new tests included.
- `mise run check` -- expected: green.

**Manual checks:**
- On the `mise run dev` deployment: the start log shows `osv_mode` `ids`; the OSV snapshot ledger entry has `mode: ids`; `armoury bundle scope` in the Pod gives `packages: []`.

## Implementation Notes

- Linear (CHECKPOINT 1): drift gate `plan --check` exit 3 only for `story:4:4.12` and `story:4:4.13` (no baseline). Creating the story issue failed with the workspace free issue limit (HTTP 400, request a6b180505d260bf8). The story and tasks T1-T6 (`task:story:4:4.12:t1`..`t6`) are `pending` in the manifest; Reconcile publishes them.

## Spec Change Log

- 2026-12-16 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal`: the story changes data egress, not authentication, authorisation, signing or tamper evidence (story-lifecycle.md "High-risk stories"; flow.json does not list 4.12).

## Review Triage Log

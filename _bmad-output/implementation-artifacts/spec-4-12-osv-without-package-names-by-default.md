---
title: 'Story 4.12: OSV without package names by default'
type: 'feature'
created: '2026-12-16'
status: 'done'
route: 'dispatch'
risk: 'normal'
baseline_commit: '6a734ef3ce0dc1ed00e1b14a5c14f27963e578bb'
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
- [x] T1 `control-plane/src/enrichment/{mod.rs,schedule.rs,osv/exclude.rs,osv.rs}` -- add `Ids` (default), `Exclusion`, `OsvSettings` and `osv_settings_from_env`; unit tests for the default, each mode, entry refusals, decoded and case-free matching -- AC 1, 2, 4.
- [x] T2 `control-plane/src/enrichment/osv/run.rs` -- `ids` skips the package step; `fleet` applies the exclusion and logs the count -- AC 1, 2.
- [x] T3 `control-plane/src/feeds/bundle/{scope.rs,manifest.rs,sources/records.rs}` + `src/main.rs` -- the scope export, the `ids` rule, the manifest mode and the `ids` OSV component; wire the settings -- AC 2, 3.
- [x] T4 chart values, deployment, README and `chart-sbom.test.mjs` -- default `ids`, `exclude: []` as `ARMOURY_OSV_EXCLUDE` JSON, the upgrade note and opt-in text -- AC 2, 4.
- [x] T5 `control-plane/tests/enrichment_osv_privacy.rs` (new) + `enrichment_records.rs`, `records_stub.rs`, `feed_settings.rs` -- served-binary tests for `ids` (mode unset) and `fleet` with exclusion; the startup refusal -- AC 1, 2, 4, 5.
- [x] T6 `control-plane/tests/bundle_scope_privacy.rs` (new), `bundle_scope.rs`, `bundle_create_plans.rs`, `src/feeds/bundle/tests/{scope,manifest}.rs` -- scope export in `ids` and `fleet` with exclusion, then `create` against the stub; an `ids` bundle verifies; DW-165 fixes -- AC 3, 5.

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
| 1 | `control-plane/tests/enrichment_osv_privacy.rs::by_default_osv_is_asked_by_vulnerability_id_only` (mode unset; every OSV request is a GET of an in-scope alias; ledger `mode: ids`; the issue join) | served binary, test DB | pass (fails with the package step in `ids` mode) |
| 2 | `control-plane/tests/enrichment_osv_privacy.rs::fleet_mode_leaves_out_the_exclusion_list`; `control-plane/tests/feed_settings.rs::a_bad_setting_refuses_to_start`; `enrichment/osv/exclude.rs::{an_entry_that_is_not_a_purl_prefix_is_refused_by_name, a_prefix_matches_decoded_and_without_ascii_case}`; `enrichment/schedule.rs::the_exclusion_list_is_a_json_list_of_purl_prefixes` | served binary, binary, unit | pass (fails without the exclusion) |
| 3 | `control-plane/tests/bundle_scope_privacy.rs::the_scope_holds_no_excluded_package_and_ids_mode_no_package`; `control-plane/tests/bundle_create_plans.rs::an_ids_scope_carries_the_records_of_its_ids`; `feeds/bundle/tests/scope.rs::a_scope_that_breaks_a_rule_is_refused`; `feeds/bundle/tests/manifest.rs::a_manifest_that_breaks_a_rule_is_refused` | binary + test DB, binary, unit | pass (fails without the scope exclusion) |
| 4 | `enrichment/schedule.rs::the_osv_mode_is_ids_unless_fleet_or_full_and_nothing_else`; `mise-tasks/check/chart-sbom.test.mjs::the OSV mode is a Helm value`; README upgrade note: manual read; dev deployment after `mise run dev:migrate`: start log `osv_mode: ids` | unit, chart render, manual | pass |
| 5 | The AC 1 to 3 tests: each asserts on every request the OSV stub received (`RecordsStub::request_texts`: method, path and body) | served binary, binary | pass |

## Design Notes

`ARMOURY_OSV_EXCLUDE` is a JSON list (`toJson` in the chart), so an entry may hold any character. An entry is `pkg:` + a type (`[a-z][a-z0-9.+-]*`, any case) + `/` + valid percent escapes, with no `?`, `#`, whitespace or control character (review B1). An empty remainder (`pkg:npm/`) is allowed: it excludes a whole type.

## Verification

**Commands:**
- `mise run check:test-rust` and `mise run check:test-db` -- expected: green, the new tests included.
- `mise run check` -- expected: green.

**Manual checks:**
- On the `mise run dev` deployment: the start log shows `osv_mode` `ids`; the OSV snapshot ledger entry has `mode: ids`; `armoury bundle scope` in the Pod gives `packages: []`.

## Implementation Notes

- Linear (CHECKPOINT 1): drift gate `plan --check` exit 3 only for `story:4:4.12` and `story:4:4.13` (no baseline). Creating the story issue failed with the workspace free issue limit (HTTP 400, request a6b180505d260bf8). The story and tasks T1-T6 (`task:story:4:4.12:t1`..`t6`) are `pending` in the manifest; Reconcile publishes them.

- Linear (Build end): creating the story issue in In Review failed with the free issue limit (HTTP 400, request a6b25b658ac6f45c). The story, tasks T1-T6 and the In Review activity note stay `pending` for Reconcile.

- Linear (close, Done): creating the story issue in Done failed again with the free issue limit (HTTP 400, request a6b38654ff2228eb). The manifest has the story and tasks T1-T6 `done` locally, `pending` remotely; the Done activity note (CI run 49975860825, `ci-gate` green on `b3d1cb47`; DW-164 and DW-165 resolved) stays `pending` for Reconcile.

## Spec Change Log

- 2026-12-16 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal`: the story changes data egress, not authentication, authorisation, signing or tamper evidence (story-lifecycle.md "High-risk stories"; flow.json does not list 4.12).

- 2026-12-16 -- Build: implemented T1-T6. `osv_settings_from_env` replaces `osv_mode_from_env`; the start log adds `osv_excluded_prefixes` (a count). An exclusion entry may start `pkg:` in any case (matching ignores ASCII case). In `fleet` mode the scope export warns `excluded` beside the existing `dropped_packages`/`dropped_ids` warning.
- 2026-12-16 -- Build: verification. `check:pins`, `lob`, `secrets`, `rust`, `test-rust` (419/419), `web`, `chart`, `api` green; `check:workflows` green with `MISE_SHELLCHECK_VERSION=0.12.0` (the global shellcheck shim has no version on this machine). Mutation runs: removing the `ids` mode guard, the run exclusion, the scope exclusion and adding TR42 each fail their test. Full `check:test-db`: 214/251 in 3674 s, the last 36 killed by the Pod deadline (DW-169), all 36 pass on a new Pod; `agent_reconnects` p95 fails on the slow lab network also with the old `fleet` default (DW-129). `mise run dev` manual checks not run here.
- 2026-12-17 -- Build review pass 1 (Review Triage Log): patched B1/E1 (an exclusion entry with whitespace or a control character is refused), B2 (`Kept.unused`: the prefixes that matched no package are counted in the log as `unused_prefixes`), B4, B5/A2 (the Alpine exclusion in the served fleet test), B7 (renames `by_api`, `osv_scoped`, `a_bad_setting_refuses_to_start`), B8, B9 (`records.rs` comment), B11 (README upgrade paragraph with `--set-json`). Deferred: DW-173 (AGENTS.md layout), a DW-169 progress line. Rejected: B3, B6, B10, B14, A1, A3. The `fleet` scope export now logs the excluded count at INFO with the check's own message, not as a WARN.
- 2026-12-17 -- Build verification after the patches: the 14 OSV and bundle database tests pass on a test Pod (`enrichment_osv*`, `bundle_scope*`, `enrichment_records`, `enrichment_catch_up`, `enrichment_failures`; 340 s); the 9 changed unit and standalone tests pass; `cargo clippy --all-targets` clean. TR41 mutation (`.filter(|_| osv.mode == OsvMode::Fleet)` on the base) fails `bundle_scope.rs:216`, then reverted.
- 2026-12-17 -- Dev deployment: `mise run dev:migrate` (chart revision 58) recreated the dev Pod with `ARMOURY_OSV_MODE=ids` and `ARMOURY_OSV_EXCLUDE=[]`. Start log: `osv_mode: ids`, `osv_excluded_prefixes: 0`; the OSV check ran without a package step ("0 OSV records fetched, none changed"; no querybatch log). In the Pod: `armoury bundle scope` gives `osv_mode: ids`, `packages: []`; with `fleet` and `["pkg:golang/","pkg:go/x/"]` the log says `excluded: 1155`, `unused_prefixes: 1` and names nothing; `["pkg:npm/@acme/ "]` refuses with the reason. No new OSV snapshot was written, so the ledger `mode: ids` was seen in the tests only.
- 2026-12-17 -- Gate: `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` passed (all steps, `api` included). The plain `check:workflows` fails only on the host shellcheck shim (DW-136, progress line added). Build ends: spec `done`, sprint status `review`; the loop runs the close stage next (no push).
- 2026-12-17 -- Close stage, gate: `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` on `51d8acd5` passed (`check: all steps passed`; `test-rust` 419/419, Vitest 569/569, `api` matches). The dev loop was down at the start; `mise run dev` redeployed (chart revision 59), cargo rebuilt from the synced tree, start log `osv_mode: ids`, `osv_excluded_prefixes: 0`; `readyz` 200.
- 2026-12-17 -- Close stage, `mise run e2e` on `localhost:8080`: run 1 53 passed, 2 failed (`shell.spec.ts:59` Theme group not rendered 5 s after a reload, `theme.spec.ts:62` sign-in not done in 5 s); run 2 48 passed, 1 failed, 6 did not run (`software.spec.ts:176`, page not rendered in 5 s); the failed specs alone: `software.spec.ts:285` axe `color-contrast` 2.67 on a hovered link once. A trace showed each asset at 0.2 s to 3 s through the Okteto port-forward with an idle Pod (DW-102, DW-172). Run 3 on the same patch and deployment: 55/55 in 11.0 min, the run of record. Unattended: run 3 is the run of record; the story changed no web code.
- 2026-12-17 -- `develop` pushed to `51d8acd5` (`pouvlyrr`; forward from `61e62ebf`; push gate task tests 116/116). CI run 49967470464 (https://github.com/Infantry-Cloud/Armoury/actions/runs/49967470464), attempt 1: `fast` and `codeql` success; `cluster` success (`check:test-db` 251/251 in 2,577 s, 159 slow, the three new OSV privacy tests included; VAL-7 passed); `e2e` failure: `a11y.spec.ts:101` found one `[aria-busy="true"]` element after 5 s on a route that the log does not name (51 passed, 6 did not run; `e2e-airgap` 2/2). Same symptom as DW-117 (run 48165010130), which passed on the next push. Unattended: no rerun (reruns are Daniel's); change `nmxqlnzv` makes the a11y sweep name the theme, route and width of a busy page (no assertion changed; `a11y.spec.ts` 9/9 on the dev deployment) and pushes `develop` again (jj-vcs.md "Story close" step 5).
- 2026-12-17 -- Gate on `nmxqlnzv`: `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` passed (`check: all steps passed`). `develop` pushed to `b3d1cb47` (forward from `51d8acd5`; push gate task tests 116/116). CI run 49975860825 (https://github.com/Infantry-Cloud/Armoury/actions/runs/49975860825), attempt 1, read through the GitHub Actions MCP: `fast` success; `codeql` success; `e2e` 58/58 (`a11y.spec.ts:101` 1.9 min) and `e2e-airgap` 2/2; `cluster` `check:test-db` 251/251 in 2,781 s (165 slow), VAL-7 passed, `ci:cluster: all steps passed`; `ci-gate` success at 05:23:58Z. This is the CI run of record.
- 2026-12-17 -- Story closed (change `wskoqrqn` `docs(story-4.12): close OSV without package names by default`): sprint status `done`. Deferred work: DW-164 and DW-165 resolved; DW-102 has a progress line and keeps its owner; DW-173 stays with Daniel (agent-context file). Linear: see Implementation Notes.

## Review Triage Log

Review pass 1 (2026-12-17). The review model `anthropic/claude-fable-5-2` answered HTTP 429 (rate limit) on two launches, so the four layers ran on the session model (team policy). Layers: Blind Hunter (B1-B14), Edge Case Hunter (E1), Verification Gap (no gaps), Acceptance Auditor (A1-A6).

| ID | Finding | Verdict | Evidence | Route |
| --- | --- | --- | --- | --- |
| B1, E1 | A space or control character in an exclusion entry is accepted and never matches | medium | `prefix()` checked the scheme, type, `?`/`#` and escapes only; `"pkg:npm/@acme/ "` parsed and matched no decoded purl, so the package was sent | patch: refuse whitespace and control characters; unit cases added |
| B2 | A prefix that matches no package (`pkg:go/` for `pkg:golang/`) gives no signal | low | `keep` returned only the left-out count; a typo of the type is plausible and leaks silently | patch: `Kept.unused`, logged as `unused_prefixes` (a count) |
| B3 | `Debug` of `Exclusion` could print prefixes in a future log | false | no current log or error formats `Exclusion`, `OsvSettings` or `Source` with `Debug`; the claim is about code that does not exist | reject |
| B4 | `bundle_scope_privacy` `all()` passes on no request; fleet pass does not check the asked packages | low | `ids_requests.iter().all(..)` is true when empty | patch: exact set of the ids GETs; fleet pass asserts the npm and Alpine queries |
| B5, A2 | No test excludes an Alpine purl, which becomes an ecosystem query | low | all exclusion tests used npm and golang prefixes | patch: `pkg:apk/alpine/` in the served fleet test, no `musl`/`alpine` in any request; apk case in the unit test |
| B6 | The scope OSV mode stays a string and builds a file name | low | `format!("{}.zip", scope.osv_mode)` runs only after `Scope::check` accepted `ids`/`fleet`; no unsafe name reaches it; the fix is a refactor | reject |
| B7 | Stale names: `Enrichment::fleet`, `osv_fleet`, `a_zero_update_interval_refuses_to_start` | low | they now also serve `ids` and the OSV settings | patch: `by_api`, `osv_scoped`, `a_bad_setting_refuses_to_start` |
| B8 | Nested match in `scope::export` has an impossible `Full` arm | low | the inner match is inside the `Ids \| Fleet` arm | patch: an `if` on `Fleet` |
| B9, A4 | Stale `records.rs:68` comment; `AGENTS.md` layout says "fleet-scoped or full mirror" | low | `Written.detail` doc listed `("mode", "fleet")` only; the AGENTS.md entry predates `ids` | patch for `records.rs`; defer `AGENTS.md` (agent-context file) as DW-173 |
| B10, A5 | `osv/run.rs` above the 300-line warning | low | 323 lines, now 318; below the 500-line limit; `check:lob` warns only | reject: the fix moves code for a warning |
| B11 | README shows no `--set-json` for the list; the upgrade note is inside a long bullet | low | a plain `--set` string renders as a JSON string and refuses the start | patch: own upgrade paragraph with the `--set-json` example |
| B12, A6 | TR41 mutation, the dev checks and a single green `check:test-db` not run | low | Change Log said so | handled in Build verification (Change Log), not a code patch |
| B13 | Three new database tests add to the DW-169 deadline margin | low | each served test adds 130-330 s | defer: progress line on DW-169 |
| B14 | An exclusion list without `fleet` mode is silently ignored | false | in `ids` and `full` mode no package is sent, so the ignored list causes no leak; the README says the list is `fleet` only | reject |
| A1 | AC 1 join tested only on the record's own ID, not on another alias | false | the join code is unchanged and `enrichment_record_issues.rs::cna_and_osv_join_on_any_alias_and_keep_their_own_labels` still asserts the join on an alias | reject |
| A3 | The AC-to-test table names folders and a README note, not tests | low | the fix edits this spec | reject (spec edit); the table is refreshed with the final test names at Build end |

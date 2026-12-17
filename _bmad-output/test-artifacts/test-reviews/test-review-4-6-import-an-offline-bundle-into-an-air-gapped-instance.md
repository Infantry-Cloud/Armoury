---
workflowType: 'testarch-test-review'
stepsCompleted: ['step-01-load-context', 'step-02-discover-tests', 'step-03-quality-evaluation', 'step-03f-aggregate-scores', 'step-04-generate-report']
lastStep: 'step-04-generate-report'
lastSaved: '2026-12-17'
inputDocuments:
  - '_bmad-output/implementation-artifacts/spec-4-6-import-an-offline-bundle-into-an-air-gapped-instance.md'
  - '_bmad-output/implementation-artifacts/deferred-work.md (DW-158, DW-174, DW-175, DW-176)'
  - 'project-context.md'
  - '_bmad/custom/story-lifecycle.md'
  - '_bmad/custom/jj-vcs.md'
  - '_bmad/custom/linear-workflow.md'
  - '.agents/skills/bmad-testarch-test-review/steps-c/criteria-registry.md'
---

# Test Quality Review: Story 4.6 (Import an offline bundle into an air-gapped instance)

**Quality Score**: 87/100 (B - Good; second run, registry rows only)
**Raw Deduction Score**: 87/100 (0 HIGH, 5 MEDIUM x 2, 3 LOW x 1 = 13)
**Score Cap**: 89/100
**Score Override Rule**: Highest severity MEDIUM caps effective score at 89: min(raw deduction score 87, 89) = 87.
**Recommendation (second run)**: Approve with Comments. Team verdict: `test_review: 'passed'` (no high or medium AC finding is open; see "Second run").
**Review Date**: 2026-12-17 (second run; the first run scored 79/100, C, Request Changes)
**Review Scope**: directory (the story's test and test-support files at `snwzymxq`, commit `42bbee951d93`); story range `a7b127ee` (parent of the plan change `txxvlrnw`) to `snwzymxq`
**Reviewer**: TEA Agent (unattended loop runs, stage `test-review`: first run change `wwmuoxnr`, second run change `ymtnorvx`)

---

Note: This review audits existing tests; it does not generate tests.
Coverage mapping and coverage gates are out of scope here. Use `trace` for coverage decisions.

## Second run (fresh session, change `ymtnorvx`)

**Scope**: the Build fixes for TR1 to TR15 in change `wuyxtrvk` (commit `91d8e9f720b8`; range `b725482f` to `wuyxtrvk`), with the story's other tests as context. **Context Basis**: pr_diff. **Execution Mode**: sequential, no subagent (a small fix diff; mutation runs give the evidence).

**Overall Assessment**: Each of TR1 to TR15 holds. This session repeated the mutations of the first run against the fixed tests, and every mutation that a fix names now fails its target test. Two low gaps stay: S (the `same_version` call sites) and the Sources page wiring of a successful result (W8, W10). No product defect was found. No high or medium finding is open.

### Runs of the second run

All mutations ran in place, one product file at a time, with a backup. Each file was restored, and `jj diff` of the stage was then empty. The control-plane Pod files equal the workstation files again by SHA-256.

- Unit baseline: `cargo test --bin armoury -- feeds::bundle::import posture::freshness` 17/17. Vitest baseline: `import-bundle.test.ts`, `settings/sources`, `src/lib/posture` 24/24.
- Database baseline (own run-unique Pod, deleted by the script): the 9 bundle and posture tests and `posture::the_posture_counts_states_gaps_and_sources` 10/10 in 355 s, on the restored tree.
- Database mutation batch (one run, each mutation aims at a different test; 7 of 9 tests failed, each on its own mutation's assertion):

| ID | Product mutation | Result (test and line) |
| --- | --- | --- |
| R1 | `verify.rs:158` `Manifest::parse` instead of `checked_manifest` | fails `a_tampered_partial_unsigned_or_untrusted_bundle_changes_nothing` (`:76`, "kev: the document is not valid" is not the checksum reason) |
| R3 | `posture/store.rs:166` `max` to `min` | fails `a_newer_bundle_re_evaluates_and_is_in_the_ledger` (`:209`, the first bundle's time) |
| R6 | `api.rs` `octet_stream` `is_some_and` to `is_none_or` | fails `only_an_admin_imports_one_bundle_at_a_time_within_the_cap` (`:231`, 400 where 415) |
| R7 | `verify.rs:110` `keys.any()` deleted | fails `the_trusted_keys_come_from_the_chart_value` (`:32`, the untrusted message) |
| R8 | `plan.rs` `details.unchanged` always empty | fails `a_bundle_not_newer_than_the_active_feeds_is_refused` (`:130`) |
| P4 | ledger payload `components` with every outcome `activated` | fails `after_the_grype_folder_is_gone_...` (`:243`) |
| P12 | `imported_by` bound to `"user:system"` | fails `an_admin_import_activates_every_component_together` (`:123`) |

- Unit mutations, one at a time:

| ID | Product mutation | Result |
| --- | --- | --- |
| T3 | `trust.rs` `.iter().take(1).find(...)` | fails `the_key_is_chosen_by_the_signature_hint` |
| R2a | `plan::any_older` returns `false` | fails `a_bundle_is_refused_when_any_component_is_older_or_none_is_newer` |
| R2b | `refused` without `any_older` | fails the same test |
| R5 | `failure_of`: a not-newer refusal marks stale | fails `a_rejection_or_failure_marks_the_feeds_stale_but_a_not_newer_refusal_does_not` |
| C1, C2 | `cve_list.rs:70, :89` checks disabled | each fails `cve_list_deltas_must_follow_their_base_day_by_day_to_the_manifest_version` |
| F6 | bundle `as_of` dropped while a failure is set | fails `a_bundle_is_stale_before_an_import_after_a_failure_or_7_days` |
| S | `activate.rs:87, :98` both `same_version(...)` calls deleted | green (TR17) |

- Web mutations, one at a time:

| ID | Product mutation | Result |
| --- | --- | --- |
| W1 | `hasBundle` only for a bundle that is not stale | fails `a stale or failed bundle still offers Import bundle to an admin` |
| W5 | Home `canManage(role)` to `role !== 'auditor'` | fails `the air-gapped strip shows the bundle age and Import bundle to an admin only` |
| W2 | `ImportResult` `{#if error}` to `{#if false}` | fails `a refused import shows the API reason as an alert, and no result` |
| W4 | every outcome `words.activated` | fails `the result lists each component ...` |
| W7 | `imported.components.slice(0, 1)` | fails the same test |
| W3 | `sources.ts` `onSettled` to `onSuccess` | fails `any outcome of an import refreshes the posture` |
| W8 | Sources page `imported={undefined}` | green (TR18) |
| W9 | Sources page `error={undefined}` | green in vitest; `airgap.spec.ts` holds it in the CI air-gapped tier (not run here) |
| W10 | Sources page builds its own mutation without `importMutation` (no posture refresh) | green (TR18) |

### Dev environment (second run)

`mise run dev` was started for this stage (it was not running); `/readyz` 200. The Pod's `import/{mod,plan,activate,api}.rs`, `verify.rs`, `posture/store.rs` and `web/build/index.html` equal the workstation's by SHA-256; `armoury` started at 22:24:27 UTC. As the bootstrap admin, `POST /api/v1/feed-bundles`: 4 KiB of random bytes as `application/octet-stream` 400 `bundle_rejected` "this instance trusts no bundle key: ..."; no Content-Type 415; `text/plain` 415; no session 401; a declared 9 GiB 413 `payload_too_large`. The connected posture then marked `vulnerability_db`, `kev`, `epss`, `cve_list` and `osv` stale with that reason and had no `bundle` entry; `/settings/sources` 200. Not run on dev: a trusted-key import (DW-158); `mise run e2e` (close stage).

### AC-to-test check (second run)

Every test that the `## AC-to-test` table names exists under that name (checked by `fn` name), and `tests/database.rs` declares the four database files and `posture`. Rows 1, 3 and 4 now hold what they claim: the import's checksum reason, the key among two trusted keys, the any-older rule, the newest import's age, and the link on a stale bundle and for an analyst.

### Findings of the second run

- **TR17** (low; AC 1 "schema is validated") S is green: the TR7 fix tests `same_version` itself, but not that `activate` calls it for KEV and EPSS. Every bundle that `bundle create` makes has matching versions, so no database test can see it. Smallest fix: a unit test of the KEV and EPSS document check in `activate.rs` with another document version, or accept [`activate.rs:87, :98`].
- **TR18** (low; AC 1 "the result lists each component", the posture refresh) W8 and W10 are green: the Sources page can drop the `imported` prop or build its mutation without `importMutation`, and no test fails. The success path through the page needs a trusted-key import, which DW-158 tracks. Smallest fix: when DW-158 adds a trusted key to an e2e tier, assert the result list on the page; or accept [`settings/sources/+page.svelte:16, :48`].
- P5 (KEV and EPSS outcomes swapped in the payload) stays uncaught, as Build recorded under TR9: no fixture has KEV and EPSS on different outcomes. Low, accepted.
- Registry rows: H2 is resolved (TR14). M3, M2, M4, L1 and L6 stay as in the first run (TR16, optional). The new `airgap.spec.ts` step uses `page.waitForResponse`; M9 does not fire, because `@seontechnologies/playwright-utils` is not installed.

**Verdict (second run)**: Approve with Comments, 87/100 (B). Team verdict `test_review: 'passed'`: no high or medium finding is open.

## First run

## Executive Summary

**Overall Assessment**: The story's tests are real, deterministic in practice and reach their runners. They hold the one-transaction rule, the stale marking, the exact 409 message, the RBAC split and the chart wiring. But this session proved, by mutation runs, that the tests do not hold six rules of the ACs: the import's own checksum check (AC 1), the "any older component" refusal (AC 3), the newest import as the bundle age (AC 4), the key choice among several trusted keys (AC 1), the "Import bundle" action on a stale bundle (AC 4), and the API reason and result list on the Sources page (AC 1). No product defect was found.

**Recommendation**: Request Changes. Team verdict: `test_review: 'changes-requested'` (one high and five medium findings are open).
**Verdict Rule**: Critical = 0 and High > 0 => Request Changes. The team rule gives the same result: high and medium AC findings are open (TR1 to TR6).

**Context Basis**: pr_diff
**Context Waivers Applied**: 0
**Execution Mode**: subagent (four read-only reviewers on the session model `anthropic/claude-opus-5-5`; the review model `anthropic/claude-fable-5-2` answered 429 on all four launches)

Reviewed files: `control-plane/tests/{bundle_import.rs, bundle_import_refusals.rs, bundle_import_trust.rs, posture_bundle.rs}`, the changed part of `tests/posture.rs`, `tests/blackbox/bundle/{import.rs, effects.rs}`, `tests/blackbox/http.rs`, `src/feeds/bundle/import/tests.rs`, `src/posture/freshness.rs` (bundle test), `src/signing/key/tests.rs`, `mise-tasks/check/chart-bundle.test.mjs`, `web/src/routes/(app)/settings/sources/sources.test.ts`, `web/src/routes/(app)/import-bundle.test.ts`, `web/src/lib/posture/posture.test.ts` (bundle test), `web/e2e/airgap.spec.ts` (last test).

### Runs of this session

All runs used a copy of the repository (`/tmp/armoury-mut46`, own target folder, removed) and the session's own database Pod `armoury-test-db-tea46` (deleted by name).

- Baseline: the 9 bundle and posture database tests and `posture::the_posture_counts_states_gaps_and_sources`: 10 of 10 passed (433 s). Unit tests `feeds::bundle`, `posture::freshness`, `signing::`, `httpapi::`: 51 of 51.
- Rust batch (13 mutations at once, all in unrelated code paths): every unit and database test stayed green (51 of 51, 10 of 10). Mutations: R1, R2, R3, R5, R6, R7, R8, S, C1, C2, P4, P5, P12, F6, T3 (see the table below).
- Rust, one at a time: R1 (the tampered test alone) green; R2 (the not-newer and DW-86 tests) green; R3 (all 9 bundle database tests) green.
- Control: K1 (`mark()` without the enrichment loop) fails `a_tampered_partial_unsigned_or_untrusted_bundle_changes_nothing`, so the stale-marking checks can fail.
- Web, one at a time (`vitest run src/routes/(app) src/lib/posture src/lib/design`, 233 tests): W1, W2, W3, W4, W5, W7 green; W6 fails 2 tests (control).

| ID | Product mutation | Result |
| --- | --- | --- |
| R1 | `verify.rs:158` `checked_manifest(&read)` replaced by `Manifest::parse(&read.manifest)` (no per-file size and SHA-256 check, no tar-time check) | green |
| R2 | `plan.rs:59-61` the "any component older" refusal deleted | green |
| R3 | `posture/store.rs:166` `max(created_at)` to `min(created_at)` | green |
| T3 | `trust.rs:44` `.iter().take(1).find(...)` (only the first trusted key) | green |
| S | `activate.rs:87, :98` both `same_version(...)` checks deleted | green |
| C1, C2 | `cve_list.rs:70, :89` the delta file-name check and the final-version check disabled | green |
| R5 | `import/mod.rs:143` a `Refusal::Failed` no longer marks the feeds stale | green |
| R6 | `api.rs:203` `is_some_and` to `is_none_or` (no Content-Type accepted) | green |
| R7 | `verify.rs:110` `keys.any()` deleted | green |
| R8 | `plan.rs:193` `details.unchanged` always empty | green |
| P4 | `activate.rs:256` ledger payload `components` with every outcome `activated` | green |
| P5 | `activate.rs:150, :158` KEV and EPSS outcomes swapped | green |
| P12 | `activate.rs:243` `imported_by` bound to `"user:x"` | green |
| F6 | `freshness.rs:44` the bundle `as_of` dropped while a failure is set | green |
| K1 | `import/mod.rs:180` the enrichment loop of `mark()` deleted (control) | fails |
| W1 | `posture.ts:199` `hasBundle` only for a bundle that is not stale | green |
| W2 | Sources `+page.svelte:54` `{#if upload.isError}` to `{#if false}` | green |
| W3 | Sources `+page.svelte:20` `onSettled` to `onSuccess` | green |
| W4 | Sources `+page.svelte:23` `words.unchanged` to `words.activated` | green |
| W5 | Home `+page.svelte:152` `canManage(role)` to `role !== 'auditor'` | green |
| W6 | Sources `+page.svelte` an Import button outside `{#if admin}` (control) | fails |
| W7 | Sources `+page.svelte:62` `imported.components.slice(0, 1)` | green |

### Dev environment

`mise run dev` (Okteto) was started for this stage; `/readyz` 200. The control-plane Pod holds the workstation's files (equal SHA-256 sums for `import/api.rs`, `import/plan.rs`, `verify.rs`, `posture/store.rs`), and `armoury` started at 20:50:04 UTC, after the last product edit. The deployment is connected (`air_gapped: false`) and trusts no bundle key. As admin, `POST /api/v1/feed-bundles`:

- 4 KiB of random bytes, `application/octet-stream`: 400 `bundle_rejected` "this instance trusts no bundle key: add the operator's public key to control-plane.feeds.bundle.trustedPublicKeys".
- No Content-Type: 415 `unsupported_media_type` (the product is right; no test holds it, TR10).
- `text/plain`: 415. No session: 401. A declared length of 9 GiB: 413 `payload_too_large`.
- The posture then marked `vulnerability_db`, `kev`, `epss`, `cve_list` and `osv` stale with that reason and had no `bundle` entry (connected). `/settings/sources` answered 200.

Not run on dev: an import with a trusted key (DW-158), `mise run e2e` (close stage). `airgap.spec.ts` runs only in the CI air-gapped tier.

## AC-to-test check

Every test that the `## AC-to-test` table names exists under that exact name. `tests/database.rs` declares `bundle_import`, `bundle_import_refusals`, `bundle_import_trust`, `posture_bundle` and `posture`; the unit modules are reached by `cargo nextest`; `check/test-tasks` runs `chart-bundle.test.mjs`; vitest runs the web tests; Playwright runs `airgap.spec.ts` in the CI air-gapped tier. The rows are true in what they name, but rows 1, 3 and 4 claim more than the tests hold (TR1 to TR6).

## Findings

### High

- **TR1** (AC 1 "every component checksum ... is validated") `tests/blackbox/bundle/import.rs:240-257`, `tests/bundle_import_refusals.rs:59-62`. R1 is green: the import can skip `checked_manifest` (each file's size and SHA-256, the tar time). The "a changed byte" case changes the first data byte of the Grype archive. The fake Grype then cannot parse the stub's status JSON, so the bundle is still refused (400), and the three broken cases accept any non-empty reason (`part = ""`). A changed KEV, EPSS, CVE or OSV file would be activated. Fix: change a byte of a non-Grype component (the KEV entry) and assert the reason `<entry path>: its size or SHA-256 is not the manifest's` (`verify.rs:331`); give the cut tar and the unsigned case their own reason fragments.

### Medium

- **TR2** (AC 3, Always "Refuse with 409 when any is older") `plan.rs:59-61`, `bundle_import_refusals.rs:138-156`. R2 is green: the older bundle has every component older or equal, so the later "none newer" check still answers 409. Fix: a bundle with a newer DB and an older KEV (or a pure decision function with a unit test): 409 `bundle_not_newer`, `details.older == ["kev"]`, nothing written.
- **TR3** (AC 4 "the newest import's `created_at`") `posture/store.rs:166`, `bundle_import.rs:152-155`. R3 is green: no test reads the bundle `as_of` after two imports. Fix: in `a_newer_bundle_re_evaluates_and_is_in_the_ledger`, after the second import, assert that the bundle `as_of` equals the newer manifest's `created_at` and differs from the first one's.
- **TR4** (AC 1 "trusted public keys listed in chart values"; Always "the key is the one whose fingerprint equals the signature's hint") `trust.rs:43-48`, `import/tests.rs:16-28`. T3 is green: every test trusts one key. Fix: in `the_key_is_chosen_by_the_signature_hint`, parse two different keys (another P-256 key first) and assert that `by_hint` gives the second key's PEM.
- **TR5** (AC 4, UX-DR30 "offers an Import bundle action to admins") `web/src/lib/posture/posture.ts:198-199`, `web/src/routes/(app)/import-bundle.test.ts`. W1 and W5 are green: the test has only a fresh bundle and no analyst. Fix: an admin with a stale bundle entry (with a reason) still gets the link; an analyst gets no link.
- **TR6** (AC 1 "the reason is shown"; Always "the result lists each component and version, or the API reason") Sources `+page.svelte:54-69`, `sources.test.ts`. W2, W4 and W7 are green: no test renders the error or the result. Fix: move the result and error block into a small component with `imported` and `error` props, and render it in `sources.test.ts` with `IMPORTED` (five lines, `cve_list` "unchanged") and with an `ApiError` (its message in `role="alert"`).

### Low

- **TR7** (AC 1 "schema is validated") S, C1 and C2 are green: no test gives a document whose version differs from the manifest's, a delta file with another name, or deltas that end before the manifest version. Fix: unit tests of `cve_list::documents` and `same_version` with such components [`activate.rs:87, :98`; `cve_list.rs:70, :89`].
- **TR8** (Always "Failure (rejected, or activation failed) ... reports stale") R5 is green: no test makes a `Refusal::Failed`. Fix: a unit test of the outcome-to-mark mapping (extract it from `Importer::import`), or one database case with a fault after verification [`import/mod.rs:139-153`].
- **TR9** (AC 2 ledger payload) P4, P5 and P12 are green: the payload `components` is compared only for an all-`activated` import; no import has KEV and EPSS with different outcomes; `feeds.bundle_imports.imported_by` is never read. Fix: in the DW-86 test, compare the newest `feed.bundle.imported` payload `components` with the mixed answer; read `imported_by` in the first test [`activate.rs:150-158, :243, :256`].
- **TR10** R6 is green: only `text/plain` is tested for 415 (dev shows the product is right). Fix: add a case without a Content-Type header to the rights loop [`api.rs:198-208`; `bundle_import_refusals.rs:216-226`].
- **TR11** R7 and R8 are green: the no-key test asserts only `CHART_VALUE`, which the untrusted message also holds; no test reads `details.unchanged`. Fix: assert "trusts no bundle key" in `bundle_import_trust.rs:32`; assert `details == {"older": [], "unchanged": [all five]}` for the same bundle in `bundle_import_refusals.rs:121-127`.
- **TR12** F6 is green: the bundle `as_of` while a failure is set is not pinned. Fix: `assert_eq!(failed.as_of, ...)` in `freshness.rs::a_bundle_is_stale_before_an_import_after_a_failure_or_7_days`.
- **TR13** W3 is green: the posture refresh after a failed import (Build review patch 10) has no guard. Fix: export the mutation options or a named `onSettled` from `sources.ts` and unit-test that it invalidates `postureKey`; or accept with a reason.
- **TR14** (registry H2) `bundle_import.rs:235`: `newer_db_only()` runs `bundle create` after two imports (up to 600 s each), and `create` reads today's UTC date; the baseline stub has only yesterday's. Across UTC midnight the test fails by reading (a false failure only). Fix: make the bundle right after `imports.first()`, before `serve()`.
- **TR15** Isolation of the scratch checks: `a_tampered_partial_unsigned_or_untrusted_bundle_changes_nothing` compares the whole scratch dir (`:57`, `:82`) without `checkpoints::started`, which the rights test uses; `freshness()` (`effects.rs:45-48`) turns a missing `provenance.freshness` into `[]`, so `posture_bundle.rs:60` passes on a broken answer. Fix: call `checkpoints::started` in `imported_first`; use `.ok_or("no freshness")?`.

### Registry structure rows (counted in the score; low for the team verdict)

- M3 `bundle_import_refusals.rs:200`: one test asserts roles, media type, the cap and the lock.
- M2 `["activated"; 5]` written ten times across the files; `imported_first` (private to `bundle_import_refusals.rs`) repeated in `bundle_import.rs:207-215`.
- M4 `sources.test.ts` (4 tests) and `chart-bundle.test.mjs` (3 tests) have no `describe`.
- L1 `airgap.spec.ts:188` `locator('input[type="file"]')` where `getByLabel('Bundle file')` exists.
- L6 `bundle_import_refusals.rs:116` the `first.tar` name copied from `Imports::create`; `blackbox/bundle/import.rs:109-120` KEV, EPSS and OSV dates that must follow the fixture's without a name.

### Advisory observations (no deduction)

- Cost: every database test activates a 100,000-record CVE baseline (each test 250 s to 375 s here). `posture_bundle` could insert a `feeds.bundle_imports` row instead of a real import; the trust test's control import repeats what 8 tests prove; `bundle_import_refusals.rs:170` makes a bundle only to publish newer sources. Splitting the rights test (M3 above) removes one more import.
- `blackbox/mod.rs:209` and `scan.rs:48` name temporary folders from the clock only (pre-existing; `log_path` already adds a random part). Two servers that start in one microsecond would share a scratch dir.
- `freshness()` reads use the 30 s read wait while the imports get 600 s; DW-174 records the one timeout seen under load.
- The serve helper checks a port clash with a fixed 100 ms wait (pre-existing).

### Rejected

- `sources.test.ts:81`: "the negative Import check cannot see past the Svelte comment". W6 (an Import button for every role) fails this test, so the check can fail.

## Key strengths

- One transaction is held by `xmin` across the five online entries, the import entry and the rows; a split commit fails it.
- The refusal cases compare the whole feed state, the DB folders and the scratch dir before and after, and then prove that a success clears every stale reason (K1 fails it).
- The bad trusted-key start, the exact not-newer message, `details.older` for the Grype DB and the DW-86 restart are each asserted end to end with the real binary and cosign.
- The 7-day bundle boundary, the KEV/EPSS order and the OSV forward rule are pure unit tests.

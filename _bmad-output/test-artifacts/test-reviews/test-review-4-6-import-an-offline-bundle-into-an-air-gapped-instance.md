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

**Quality Score**: 79/100 (C - Acceptable; registry rows only)
**Raw Deduction Score**: 82/100 (1 HIGH x 5, 5 MEDIUM x 2, 3 LOW x 1 = 18)
**Score Cap**: 79/100
**Score Override Rule**: Highest severity HIGH caps effective score at 79: min(raw deduction score 82, 79) = 79.
**Review Date**: 2026-12-17 (first run)
**Review Scope**: directory (the story's test and test-support files at `snwzymxq`, commit `42bbee951d93`); story range `a7b127ee` (parent of the plan change `txxvlrnw`) to `snwzymxq`
**Reviewer**: TEA Agent (unattended loop run, stage `test-review`, change `wwmuoxnr`)

---

Note: This review audits existing tests; it does not generate tests.
Coverage mapping and coverage gates are out of scope here. Use `trace` for coverage decisions.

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

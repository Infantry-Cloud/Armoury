---
workflowType: 'testarch-test-review'
stepsCompleted: ['step-01-load-context', 'step-02-discover-tests', 'step-03-quality-evaluation', 'step-03f-aggregate-scores', 'step-04-generate-report']
lastStep: 'step-04-generate-report'
lastSaved: '2026-12-20'
inputDocuments:
  - _bmad-output/implementation-artifacts/spec-4-10-verify-artifact-signatures-against-trusted-signers.md
  - .agents/skills/bmad-testarch-test-review/steps-c/criteria-registry.md
  - _bmad/custom/story-lifecycle.md
---

# Test Quality Review: Story 4.10 (Verify artifact signatures against trusted signers)

**Reviewed tip**: `zkvslpqw` (`5ba68ba6c45e`, `fix(story-4.10): address code review findings`); the story range is `1428f0c8`..`5ba68ba6`.
**Review change**: `oywotlty` (`docs(story-4.10): record the TEA test review`).
**Date**: 2026-12-20 (unattended run, BMAD loop stage `test-review`, fresh session).
**Execution Mode**: subagent. Four read-only reviewers on `anthropic/claude-fable-5-2` (two for the registry dimensions, two for the AC audit); all four completed. This session ran every test and every mutation itself.
**Context basis**: `pr_diff` (the story spec, its `## AC-to-test` table and the product code of the story range).

## Executive Summary

**Score**: 79/100 (C) by the registry. **Recommendation (registry)**: Request Changes (2 HIGH rows).
**Team verdict**: `test_review: 'changes-requested'`. Three medium AC findings are open (TR1, TR2, TR3).

Every test that the `## AC-to-test` table names exists under its exact name. `tests/database.rs` declares the ten database files, and `tests/standalone.rs` declares `signature_settings`. Each test exercises its AC. The tests are strong: 27 of 36 product mutations fail a test. Nine mutations keep every test green. Three of the nine are real gaps at medium: a remove that drops the wrong signer (TR1), plain HTTP allowed for an HTTPS registry (TR2) and a check that cannot start and records nothing (TR3).

### Key Strengths

- The refusal tests run the real cosign 3.1.6 against a registry stub that takes the real `cosign sign`. Each test also shows the same signature as `verified` under the policy that trusts it, so a test cannot pass on a check that never verifies.
- The keyless case is a real public signature (`podinfo:7.0.0`). The egress test records each proxy request, and its control shows that a call without the trusted root asks for the TUF repository.
- The classifier tests use cosign's own texts. Each entry of `FAULTS` has one text of its own, so no entry hides behind another.
- The web tests read the rendered Signed row and the rendered panel. No web test asserts a constant that the page does not use.
- The polls have bounds (`CHECKS_WITHIN` 120 s, 480 × 250 ms) and print the server log on a timeout.

### Key Weaknesses

- TR1: no test asserts which signers a remove sends for a list of two.
- TR2: no test asserts that an HTTPS registry gets no `--allow-http-registry`.
- TR3: no test runs a check that cannot start (no cosign version, credentials that do not open, a provider token failure).
- Each database test takes 140 to 320 s in a parallel run, which adds to the deadline risk of DW-169.

Coverage boundary: this review does not score coverage. The `trace` stage at the epic end maps each AC to its tests and CI result.

## Runs

| Run | Where | Result |
|---|---|---|
| Baseline: the 19 `signature_*` database tests | own test database Pod `armoury-test-db-tr410-43662`, copy `/tmp/tr410/m` | 19 of 19 passed (524 s) |
| Baseline: 18 unit tests (`signatures`, `referrers`) | copy | 18 of 18 passed |
| Web: `policy.test.ts`, `software-signature.test.ts`, `software-detail.test.ts`, `surfaces.test.ts` | workstation, real tree | 91 of 91 passed |
| Chart: `chart-signatures.test.mjs` | workstation, real tree | 4 of 4 passed |
| e2e: `web/e2e/policy.spec.ts` | `mise run dev`, `localhost:8080` | 2 of 2 passed |
| 36 product mutations | the copy; the web build of the copy on port 8099 for the e2e mutations | 27 fail a test, 9 green |
| Dev deployment | `mise run dev`, `localhost:8080` | see "Dev deployment" |

Not run: the full `mise run check` and `mise run check:test-db` (the Code Review ran them on this tree), `signature_settings` against the mutations (no mutation changes the start refusal), `mise run check:codeql`, the full `mise run e2e` and the air-gap e2e (close stage and `ci:e2e`).

## Mutation runs

Each mutation was applied in the copy, the tests ran, and the file was restored from the real tree. Mutations with different target tests ran together in one build; the failure message of each test names its mutation. "unit" is `armoury::bin/armoury`; "DB" is `armoury::database`.

| ID | Product change | Result |
|---|---|---|
| U1 | `outcome.rs`: `any` claim names the digest (was `all`) | fails `only_a_json_answer_for_this_digest_is_verified` |
| U3 | `outcome.rs`: a fault inside "no matching signatures" is ignored | fails `a_registry_fault_inside_a_verdict_text_is_failed`, `cosign_texts_give_their_outcome` |
| U4 | `outcome.rs`: a fault inside "no signatures found" is ignored | fails `a_registry_fault_inside_a_verdict_text_is_failed` |
| U5 | `outcome.rs`: a cosign that a signal stopped gives a verdict | fails `cosign_texts_give_their_outcome` |
| U7 | `outcome.rs`: `confirmed(Ok(true))` is `NotSigned` | fails `a_verdict_stands_only_with_a_clean_guard_and_the_registrys_own_answer` |
| U8 | `outcome.rs`: `combine` gives `NotSigned` when a signer is `Untrusted` | fails `the_artifact_state_prefers_verified_then_failed_then_untrusted` |
| U10 | `cosign.rs`: `--insecure-ignore-tlog` on a keyless call | fails `only_a_key_signer_skips_the_transparency_log` |
| U13 | `signer.rs`: a duplicate signer is accepted | fails `signers_are_checked_and_named`, `a_signer_list_and_an_identity_have_a_bound` |
| U15 | `mod.rs`: DSSE envelopes are in scope | fails `signature_manifests_and_packages_are_out_of_scope` |
| U16 | `guard.rs`: the trusted root's own hosts are not refused | fails `the_trusted_root_names_its_service_hosts` |
| U17 | `referrers.rs`: a failed read of the referrers tag is "no tag" | fails `a_read_that_fails_is_an_error_and_never_none` |
| D1 | `job.rs`: "no signatures found" is kept without the registry's own read | fails `a_signature_read_that_the_registry_fails_is_failed_never_not_signed` (`not_signed` for a signed image) |
| D3 | `artifact.rs`: a returned digest gets no check | fails `a_policy_change_rechecks_without_an_sbom_job` (`pending` under version 3) |
| D8 | `software/signature.rs`: a result of an older policy version is shown as current | fails `the_detail_carries_the_signature_result` (`verified`, expected `pending`) |
| D9 | `software/signature.rs`: an empty policy does not read `no_policy` | fails `a_removed_key_is_not_verified` |
| D14 | `job.rs`: a failure reason is stored without redaction | fails `a_registry_failure_is_failed_with_its_reason_and_retried` (the reason holds the password) |
| D15 | `job.rs`: a failed check does not error, so River does not retry it | fails `an_answer_that_is_no_verification_is_never_verified` |
| D17 | `software/check.rs`: Check again queues no signature check | fails `check_again_checks_the_signature_again` |
| D21 | `main.rs`: no sweep of cosign run folders at start | fails `a_withdrawn_helm_list_trusts_nobody` |
| WM1 | `Signed.svelte`: the state words in `text-clay` | fails 7 cases of `software-signature.test.ts` |
| WM2 | `software.ts`: `not_checked` reads "No" | fails 2 cases |
| WM3 | `+page.svelte`: a Helm policy is editable for an admin | fails "a policy from the Helm values is read-only" |
| WM5 | `Signed.svelte`: no reason line | fails "a failed check gives its reason" |
| WM6 | `Signed.svelte`: no policy version line | fails 2 cases |
| WM7 | `+page.svelte`: the save error is not shown | vitest green; fails `policy.spec.ts` "a refused save shows its reason" |
| WM8 | `+page.svelte`: every signed-in role gets the controls | fails `policy.test.ts`, `surfaces.test.ts` |
| WM9 | `software.ts`: `untrusted` reads "Yes" | fails 2 cases |
| WM4 | `+page.svelte`: a remove drops the last signer, not the clicked one | **green** (vitest 91 of 91, `policy.spec.ts` 2 of 2) → TR1 |
| WM10 | `+page.svelte`: a remove sends an empty list | **green** (vitest, `policy.spec.ts`) → TR1 |
| B1 | `cosign.rs:42`: `--allow-http-registry` on every call | **green** (S1) → TR2 |
| W3 | `job.rs:93`: a check that cannot start returns `Ok` and records nothing | **green** (S1) → TR3 |
| B5 | `software/signature.rs:49-54`: the `no_policy` rule before the `not_checked` rule | **green** (S1) → TR4 |
| B2 | `job.rs:187`: the guard's failure is ignored | **green** (S1) → TR5 |
| B6 | `record.rs:59`: the ledger payload has no `checked_at` and no `reason` | **green** (S1) → TR6 |
| B7 | `policy.rs:155`: the policy entry has no `source` and no `changed_by` | **green** (S1) → TR6 |
| B8 | `policy.rs:128`: a `PUT` with a version above the current one is accepted | **green** (S1) → TR6 |

S1 is one build with B1, B2, B5, B6, B7, B8 and W3 together: the 18 unit tests and the 19 database tests all passed (492 s). So each of the seven survives.

## AC audit

| AC | Table row true | Notes |
|---|---|---|
| 1 | yes (manual) | `architecture.md` "Decided 2026-12-20"; not a test |
| 2 | yes, with TR1 | The policy, role, Helm and refusal tests fail on U13, D9, D21, WM3, WM8. The e2e asserts the version of each remove, not its signer list for a list of two (WM4, WM10) |
| 3 | yes, with TR2 and TR6 | D3, D17, U10 fail. The password, argv and Docker config are pinned for an HTTP registry only (B1). The ledger entry's check time is not asserted (B6) |
| 4 | yes | U16 fails; the recorder test has a control. The air-gap e2e did not run here and runs no signature check (DW-158, already deferred) |
| 5 | yes, with TR3 and TR4 | WM1, WM2, WM5, WM6, WM9, D1, D14, D15 fail. A check that cannot start has no test (W3). The `not_checked` rule is read only while a signer is set (B5) |
| 6 | yes | U1, U3, U4, U5, U7, U8 fail; the three refusal tests have controls |
| 7 | yes | D8 fails; each field is asserted for every role |

## Findings

### TR1 (medium; AC 2 "an admin adds or removes trusted signers", D3 "each add or remove saves at once")

`removeAt` sends `withoutSigner(shown.signers, index)` (`web/src/routes/(app)/settings/policy/+page.svelte:59-60`, button at `:102`). `policy.test.ts` asserts `withoutSigner` alone. `web/e2e/policy.spec.ts:100-102` clicks "Remove" on the key of a two-signer list and asserts only `saves[2].version`. The other remove empties a one-signer list. Proven: a remove that drops the last signer (WM4) and a remove that sends an empty list (WM10) pass vitest and `policy.spec.ts` on a build of the mutated page. With WM4 an admin removes one signer and Armoury keeps it trusted.
**Fix**: in `policy.spec.ts:102`, assert the full body: `expect(saves[2]).toEqual({ version: 2, signers: [{ kind: 'keyless', issuer: ISSUER, subject: SUBJECT }] })`.

### TR2 (medium; AC 3 "the connection's read-only credentials", Code Map "`--allow-http-registry` for http")

`prepare` adds `--allow-http-registry` only for an HTTP registry (`control-plane/src/inventory/signatures/cosign.rs:42`). Every database test uses the HTTP stub. The unit test with `http: false` (`cosign.rs:203`) asserts only the `insecure` flags. Proven: the flag on every call keeps all 37 tests green (B1). With that flag, go-containerregistry tries HTTPS first and then plain HTTP, so a blocked port 443 sends the registry credentials in clear text (my reading of the library; not run here).
**Fix**: in `only_a_key_signer_skips_the_transparency_log` (or a case beside it), assert that neither call has `--allow-http-registry`.

### TR3 (medium; AC 5 "a missing or failed signature is never hidden", D4 "anything else is `failed`", matrix row "Registry down")

A check that cannot start is recorded as `failed` and retried (`control-plane/src/inventory/signatures/job.rs:91-94`). Its causes are: cosign reported no version at start (`:123`), the stored credentials do not open (`:143`), the registry session does not open, for example a provider token failure (`:146-148`), and the proxy guard does not start (`:157`). The "Registry down" test steers the watched cosign, so cosign runs and the classifier makes the result. Proven: `Err(_) => return Ok(())` at `:93` keeps all 37 tests green (W3). The artifact then reads "Not checked yet" for ever, with no ledger entry and no retry.
**Fix**: one database case with a watched cosign that exits 1 for `version` and runs the real cosign for each other call. Assert `failed`, a reason that names the version, `cosign_version` `unknown` in the ledger entry, and a job that waits for its retry.

### TR4 (low; D2 "out-of-scope type → `not_checked`; empty policy → `no_policy`", matrix row "Out of scope")

Both `not_checked` assertions read while a signer is set (`signature_checks.rs:121`, `:232`). Proven: with the `no_policy` rule first, all tests stay green (B5). On a default install each package would read "Not checked: no trusted signers are set", which says that a signer would change it.
**Fix**: in `a_default_install_has_no_policy_and_checks_nothing`, read the signature manifest of the signed image (`signature_tags`) and assert `not_checked`.

### TR5 (low; Build review R3, Code Review F3)

`guarded` has a unit test, but its call in `job.rs:187` has none. Proven: with the guard's failure ignored, all tests stay green (B2). The harm is small after F1: for a bundle that cosign could not read, the registry's own read still gives `failed`, and a failed `.sig` read is a cosign error. The remaining case is the `untrusted` residual of DW-190, which has an owner. F3 is marked fixed; the fix pins the function only.
**Fix (optional)**: a registry stub answer that redirects a blob to a host that the guard cannot reach, and an assertion that the reason names that host.

### TR6 (low; AC 2 and AC 3 "appended to the evidence ledger", D1 "409 when `version` is not the current one")

Proven by S1: the `artifact.signature_checked` payload without `checked_at` and `reason` (B6), the `signature.policy.changed` payload without `source` and `changed_by` (B7), and a `PUT` with a version above the current one (B8) keep all tests green. The ledger row has its own `recorded_at`, and a future version does not occur in use.
**Fix**: assert `checked_at` in `discovery_checks_with_cosign_and_ledgers_the_result`, `source` and `changed_by` in `a_policy_change_is_a_ledgered_version_and_needs_admin`, and one `PUT` with version 2 against version 1 (409).

### TR7 (low; registry H1 and H4, triaged low)

- H1: `tokio::time::sleep(50 ms)` between `drop(guard)` and the check that the port is closed (`control-plane/src/inventory/signatures/guard.rs:262`). Under load the abort can come later, so the test can fail falsely. **Fix**: poll for the refused connection with a bound.
- H4: `web/e2e/policy.spec.ts` keeps `stored`, `saves` and `refuseNext` at file level, and the second test needs the signers of the first. The file sets `mode: 'serial'`, so the order is fixed; the second test cannot run alone. **Fix (optional)**: one test with two `test.step` blocks, which TR1 can use.
- H10 did not fire on `referrers.rs` `a_read_that_fails_is_an_error_and_never_none`: `Err` against `Ok(false)` is the behaviour under test, and U17 makes it fail.

### TR8 (low; registry M3, M4, M2, L1, L6)

- M3: `a_policy_change_rechecks_without_an_sbom_job` (`signature_checks.rs:134`), `a_policy_change_is_a_ledgered_version_and_needs_admin` (`signature_policy.rs:92`) and `a_withdrawn_helm_list_trusts_nobody` (`signature_helm.rs:25`) each hold three or more unrelated subjects. A split adds database test starts (DW-169), so it is optional.
- M4: `policy.test.ts:62` (seven tests) and `chart-signatures.test.mjs:19` (four tests) have no `describe`; the repository's `node:test` files use none.
- M2: the keyless signer literal is written three times in `policy.test.ts` (`:31`, `:116`, `:136`).
- L1: `getByText('No trusted signers.')` in `policy.spec.ts:70` and `:108`; the paragraph has `data-policy-empty`.
- L6: `fingerprint.len() == 71` (`signatures/tests.rs:39`), `line.len() > 40` (`signature_policy_refusals.rs:71`), `from_secs(60)` (`signature_policy.rs:93`) have no name.

### Advisory (no deduction)

- Test duration: each database test of the story takes 140 to 320 s in a parallel run (19 tests, 524 s). This adds to DW-169; the TR3 fix adds one more case.
- `signature_failures.rs:110-114` proves that Check again ran the retry with a 30 s window against the 60 s backoff. Under load the window can fail falsely; it cannot pass falsely.
- Already deferred, not counted again: the write-side order of checks across policy versions (DW-187), the `untrusted` residual and the deleted-connection skip (DW-190), the air-gap e2e without a signature check (DW-158).
- No test runs a discovery during a policy change, so the chain lock in `policy.rs:124` can be removed with all tests green (by reading; a race test is costly). DW-186 holds the lock question.
- `tea_use_playwright_utils` is true and the package is absent: run the `framework` workflow if Daniel wants it. Rows M9, L9 and M10 do not exist for this run.
- The Tasks section says "six tests" for `policy.test.ts`; the file has seven. The Code Map names `chart-signing.test.mjs`; the tests are in `chart-signatures.test.mjs`. The `## AC-to-test` table has the true names.

## Quality Criteria Assessment

| Criterion | Status | Violations | Notes |
|---|---|---|---|
| BDD Format | ✅ PASS | 0 | behaviour sentences (Convention `bddNaming`, 8 of 8 sampled, established) |
| Test IDs | ✅ PASS (n/a) | 0 | the repo uses no test IDs (0 of 8 sampled) |
| Priority Markers | ✅ PASS (n/a) | 0 | the repo uses no priority markers (0 of 8 sampled) |
| Hard Waits | ❌ FAIL | 1 | H1: `guard.rs:262` (TR7) |
| Determinism | ✅ PASS | 0 | polls are bounded; fake timers in the web tests |
| Isolation | ❌ FAIL | 1 | H4: `policy.spec.ts` (TR7); each Rust test has its own database, server, registry stub, folder and keys |
| Fixture Patterns | ⚠️ WARN | 1 | M2: `policy.test.ts` |
| Data Factories | ✅ PASS (n/a) | 0 | the repo uses no factories (0 of 8 sampled) |
| Network-First Pattern | ✅ PASS | 0 | `page.route` (`policy.spec.ts:40`) before `page.goto` (`:59`) |
| Playwright Utils Adoption | ✅ PASS (n/a) | 0 | flag on, package absent |
| Pact.js Utils Adoption | ✅ PASS (n/a) | 0 | no contract tests |
| Explicit Assertions | ✅ PASS | 0 | H10 not fired (TR7) |
| Test Length | ✅ PASS | 0 | the longest reviewed test file has 292 lines |
| Test Duration | ❌ FAIL | 1 | from H1 |
| Flakiness Patterns | ❌ FAIL | 2 | from H1 and H4 |
| Disabled or Focused Tests | ✅ PASS | 0 | |
| Mobile Flow Patterns | ✅ PASS (n/a) | 0 | no Maestro flows |

Convention baseline: `corpusSize` 162, 40 scanned, 8 sampled (`control-plane/tests/agent_connection_states.rs`, `agent_long_poll_refusals.rs`, `agent_reconnects.rs`, `agent_transports.rs`, `bundle_create_refusals.rs`, `bundle_operator.rs`, `bundle_verify_tar.rs`, `enrichment_catch_up.rs`).

## Quality Score Breakdown

```text
Starting Score:          100
Critical Violations:     -0 × 10 = -0
High Violations:         -2 × 5 = -10
Medium Violations:       -6 × 2 = -12
Low Violations:          -4 × 1 = -4

Bonus Points:
  Excellent BDD:         +5
  Comprehensive Fixtures: +0
  Data Factories:        +0
  Network-First:         +0
  Perfect Isolation:     +0
  All Test IDs:          +0
                         --------
Total Bonus:             +5

Raw Deduction Score:     79/100
Score Cap:               79/100 (HIGH)
Effective Score:         79/100
Grade:                   C
```

Violations: HIGH H1 and H4; MEDIUM M3 × 3, M4 × 2 and M2; LOW L1 and L6 × 3. Critical = 0 and High > 0 => Request Changes (2 High).

The team verdict follows story-lifecycle.md. The two HIGH rows are triaged low (TR7), as in the Story 4.5 and 4.11 reviews. The open medium AC findings TR1, TR2 and TR3 give `changes-requested`.

## Dev deployment

`mise run dev` (started by this session): `/readyz` 200. The Pod's `job.rs`, `outcome.rs`, `guard.rs` and `registry/referrers.rs` have the workstation's SHA-256. `GET /api/v1/signature-policy` gave version 10 with no signer. `PUT` with the podinfo 7.0.0 keyless identity gave version 11 by `admin`; a second `PUT` with version 10 answered 409 `policy_changed`. After the checks, of the 474 artifacts 1 read `verified` (podinfo 7.0.0, its signer, cosign `v3.1.6`, policy version 11), 52 `untrusted`, 48 `not_signed`, 373 `not_checked` and 0 `failed`, the same counts as in the Code Review. The policy was set back to no signer (version 12): 373 `not_checked` and 101 `no_policy`, and a package reads `not_checked`. `GET /api/v1/evidence/verification` answered `intact` (5738 entries). `web/e2e/policy.spec.ts` passed against the deployment (2 of 2).

## Excluded From Review Set

None.

## Reviewed Files

`control-plane/tests/signature_checks.rs`, `signature_cosign_calls.rs`, `signature_detail.rs`, `signature_failures.rs`, `signature_guard.rs`, `signature_helm.rs`, `signature_policy.rs`, `signature_policy_refusals.rs`, `signature_refusals.rs`, `signature_settings.rs`, `signature_trusted_root.rs`, `tests/blackbox/signatures/{mod,fleet,keyless,signer,watch}.rs`, `tests/blackbox/registry_push.rs`, `src/inventory/signatures/tests.rs`, `src/inventory/signatures/outcome/tests.rs`, the tests of `src/inventory/signatures/cosign.rs`, `src/inventory/signatures/guard.rs` and `src/inventory/registry/referrers.rs`, `mise-tasks/check/chart-signatures.test.mjs`, `web/src/routes/(app)/settings/policy/policy.test.ts`, `web/src/routes/(app)/software/software-signature.test.ts`, `web/e2e/policy.spec.ts`.

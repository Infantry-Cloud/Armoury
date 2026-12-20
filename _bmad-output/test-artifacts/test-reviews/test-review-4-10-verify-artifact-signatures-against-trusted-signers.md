---
workflowType: 'testarch-test-review'
stepsCompleted: ['step-01-load-context', 'step-02-discover-tests', 'step-03-quality-evaluation', 'step-03f-aggregate-scores', 'step-04-generate-report']
lastStep: 'step-04-generate-report'
lastSaved: '2026-12-20'  # second and third pass added on the same date
inputDocuments:
  - _bmad-output/implementation-artifacts/spec-4-10-verify-artifact-signatures-against-trusted-signers.md
  - .agents/skills/bmad-testarch-test-review/steps-c/criteria-registry.md
  - _bmad/custom/story-lifecycle.md
---

# Test Quality Review: Story 4.10 (Verify artifact signatures against trusted signers)

## Third review (2026-12-20): passed

**Reviewed tip**: `rrtmstov` (`99aa376a8a80`, `test(story-4.10): address the second test review findings`); the fix range is `9233dc3cb893`..`99aa376a8a80`. **Review change**: `wuplszsp` (`docs(story-4.10): record the third TEA test review`).
**Date**: 2026-12-20 (unattended run, BMAD loop stage `test-review`, fresh session).
**Execution Mode**: subagent. Four read-only reviewers on `anthropic/claude-fable-5-2` (determinism and isolation; maintainability and performance; an AC auditor for the Rust and chart tests; an AC auditor for the web tests); all four completed. This session ran every test and every mutation itself.
**Context basis**: `pr_diff` (the story spec, its `## AC-to-test` table, the findings TR1 to TR10 and the product code that the fixes test).

**Score**: 79/100 (C) by the registry (raw 82, capped at 79 by one HIGH row). **Recommendation (registry)**: Request Changes (1 HIGH).
**Team verdict**: `test_review: 'passed'`. No high or medium finding is open.

TR9 is fixed. A remove that always drops the first signer (WM11) now fails `policy.spec.ts:111`, and each web mutation of the earlier passes still fails. The TR10 changes (a) to (d) are correct, and the two that a mutation can reach each fail a test. No assertion became weaker. The `## AC-to-test` rows are true. One new low finding is recorded (TR11): a unit test does not pin a refusal or a rate limit with a plain body. The one HIGH registry row (H4, `policy.spec.ts`) is not changed and stays triaged low for the team verdict, as in the first two passes.

### Runs of this pass

| Run | Where | Result |
|---|---|---|
| The 21 database tests that match `signature_` (the 20 story tests and `ledger_checkpoint_tamper::a_trusted_fingerprint_without_its_signature_is_refused`) | real tree, own test database Pod `armoury-test-db-tr410c-88788-11076` (deleted by the script) | 21 of 21 passed (561 s; each test 146 to 297 s) |
| 19 unit tests (`inventory::signatures`, `inventory::registry::referrers`) and `signature_settings` (standalone) | real tree, before the mutation builds and again after them | 20 of 20 passed, both times |
| Web: `policy.test.ts`, `software-signature.test.ts`, `software-detail.test.ts`, `surfaces.test.ts` | real tree | 91 of 91 passed |
| Chart: `chart-signatures.test.mjs` | real tree | 4 of 4 passed |
| e2e: `web/e2e/policy.spec.ts` | `mise run dev`, `localhost:8080` | 2 of 2 passed |
| 9 product mutations | a copy of the repository (`/tmp/tr410c/m`, removed); each web build of the copy on port 8099 with the dev API behind it | 8 fail a test, 1 green (N4, TR11) |

The copy built into the repository's `target` folder (16 GiB before, 19 GiB after). After the last mutation run this session built `armoury` again from the real tree and ran the 20 unit and standalone tests there. `jj st` showed no change in the real tree after the mutation runs. Not run: the full `mise run check` and `mise run check:test-db` (Build ran `check` on this tip; DW-169 holds the Pod deadline), `mise run check:codeql`, the full `mise run e2e` and the air-gap e2e (close stage and `ci:e2e`). B2 (TR5, optional and not changed) was not run again.

### Mutation runs of this pass

| ID | Product change | Result |
|---|---|---|
| control | no change (the build of the copy) | `policy.spec.ts` 2 of 2 passed on port 8099: the harness is sound |
| WM11 | `+page.svelte:60`: a remove always drops the first signer (`withoutSigner(shown.signers, 0)`) | fails `policy.spec.ts:111` (the list keeps `THIRD`, the clicked signer) |
| WM4 | `+page.svelte:60`: a remove drops the last signer, not the clicked one | fails `policy.spec.ts:105` |
| WM10 | `+page.svelte:60`: a remove sends an empty list | fails `policy.spec.ts:105` (the first run stopped at the 30 s timeout of the `beforeAll` hook, before any test step; the second run gave this result) |
| WM12 | `+page.svelte:42`: a refused save does not read the policy again | fails `policy.spec.ts:106` |
| WM14 | `+page.svelte:58`: an add sends only the new signer | fails `policy.spec.ts:86` |
| N2 | `registry/mod.rs:91`: `http` is "the URL has a port" | fails `cosign::tests::only_an_http_registry_allows_plain_http` at `cosign.rs:255` (`https://registry.example:5000`) → TR10 (c) holds |
| B9 | `record.rs:35`: a new result keeps the old `checked_at` | fails `signature_unstarted::a_check_without_a_cosign_version_is_failed_and_retried` at `:92` → TR10 (b) holds |
| N4 | `registry/referrers.rs:64`: `code: 400..=499` in `no_api` (each 4xx with a plain body means "no referrers API") | **green**: the 19 unit tests pass → TR11 |

N2 and B9 ran in one build. B9 ran with `signature_checks::discovery_checks_with_cosign_and_ledgers_the_result` as a second test, which passed, as expected (one check only). TR10 (a) and (d) remove a possible false failure and a longer run; no product mutation reaches them.

### Second-pass findings

| Finding | Result | Evidence |
|---|---|---|
| TR9 (medium) | fixed | WM11 fails `policy.spec.ts:111`; WM4 and WM10 fail `:105`. The test removes index 0 of two (`:102`) and index 1 of two (`:110`), each with its full `PUT` body (`:105`, `:114`), then the last signer (`:116`, `:118`) |
| TR10 (a) | done | `jobs_finalised` before the restart (`signature_trusted_root.rs:45`); the job of an `untrusted` check ends `completed`, so the wait ends |
| TR10 (b) | done | the first `checked_at` kept and a later one asserted (`signature_unstarted.rs:61`, `:92`); B9 fails it |
| TR10 (c) | done | four URLs, with and without a port, for both signer kinds (`cosign.rs:245-257`); N2 fails it |
| TR10 (d) | done | `check_retryable` before the second `POST .../checks` (`signature_failures.rs:268`); the poll is bounded (240 × 250 ms) and the awaited state always comes (the registry stays broken until `:271`, the first backoff is 60 s) |
| TR10 (e) | not changed, as the note says | W3 pins the arm |
| TR10 (f) | done | the AC-to-test rows 2 and 3, the Acceptance tests list and the T8 line name the true tests |

Not changed and still optional: TR5 (B2), TR7 H4 and TR8 M3, M4 and L6.

### AC audit of this pass

Each test that rows 2 to 7 of the `## AC-to-test` table name exists under its name in its file, and each one exercises its AC and can fail (two reviewers read each of them; this session ran them). `tests/database.rs:94-104` declares the 11 database files and `tests/standalone.rs:20` declares `signature_settings`. `okteto.yaml:91` lists `e2e/policy.spec.ts` for `ci:e2e`. The `Level` column is right. No statement of the table is false. Two statements were imprecise, and this review corrected them in the spec as bookkeeping: the Result of row 4 did not name the test review fixes (`guard.rs:262-271`, `signature_trusted_root.rs:45`), and the Support line of the Acceptance tests list did not name `jobs`.

### Findings of this pass

#### TR11 (low; AC 5 "a missing or failed signature is never hidden", D4, Code Review F27)

`a_read_that_fails_is_an_error_and_never_none` (`registry/referrers.rs:195-217`) gives the 403 and the 429 of the referrers API with an OCI error body only. With a plain body (an HTML page of a proxy, for example), oci-client gives `ServerError`, and only the list `400 | 405 | 406` at `:64` keeps that an error. Proven: with `code: 400..=499` (N4) the 19 unit tests stay green; the database test `a_signature_read_that_the_registry_fails_is_failed_never_not_signed` breaks reads with 500 only (by reading). With N4, a signed image whose registry refuses the referrers read with a plain 403 reads "No signature found", with no retry.
**Rating**: low. The mutation is a deliberate change of an allow-list, not a slip. The rule is pinned for the OCI error form (403 `DENIED`, 429 `TOOMANYREQUESTS`), for 401, and for the default arm (500, 503). The product code is right today.
**Fix (optional)**: add `(403, "<html>forbidden</html>".to_owned())` and `(429, "slow down".to_owned())` to `faults` at `referrers.rs:197`. Run in the copy: with the two rows the test fails under N4 (`:207`, "the referrers API answers 403") and passes on the current code. DW-190 has a progress line for it.

#### Notes (low, optional; no deduction unless a registry row names them)

- `job.rs:169-173`: the 18-minute budget of an attempt (Build review R2) has no test. A test needs a seam for the constants. By reading; DW-190 has a progress line.
- `record.rs:54-55`: no test reads `digest` or `artifact_id` of the `artifact.signature_checked` entry (no `payload["digest"]` in `tests/signature_*.rs`). One `assert_eq!(entry.payload["digest"], image.digest)` in `signature_checks.rs` pins it. The same class as TR6.
- `job.rs:154`: no test puts a provider or session token in cosign's stderr; `signature_failures.rs:53-56` puts the Basic password there. By reading; DW-189 is the neighbour.
- `software-signature.test.ts:124`: `not.toContain(FINGERPRINT)` cannot fail, because the input has no signer. `:103-106` and `:121-123` assert the values of the technical details (`47`, `3.1.6`) and not their labels.
- `signature_failures.rs:1-3`: the file comment names two behaviours; the file has a third test (`:223`, the real cosign). `:164`: the message says "each failed check is in the ledger" and the assertion is `!so_far.is_empty()`.
- `signature_failures.rs:181-196`: `check_jobs_become` is a third poll of the River jobs, with a 60 s bound where `jobs.rs` has 120 s; `jobs.rs` is its home. Four files map ledger entries to their states (`signature_failures.rs:26`, `signature_refusals.rs:25`, `signature_detail.rs:146`, `signature_trusted_root.rs:53`).
- Possible false results, each by reading and each rare: `signature_helm.rs:81-83` and `:180-182` (first pass, F17); the "closed" port of `guard.rs:253-258` can be taken by another process; `signature_failures.rs:100-104` (the 30 s window; the Advisory of the first pass).

### Registry rows of this pass

| Row | Severity | Where | Note |
|---|---|---|---|
| H4 | HIGH | `web/e2e/policy.spec.ts:28-34` | not changed: `stored`, `saves` and `refuseNext` at file level; the second test needs the first; `mode: 'serial'` fixes the order (triaged low, TR7) |
| M3 | MEDIUM × 3 | `signature_checks.rs:139`, `signature_policy.rs:92`, `signature_helm.rs:26` | not changed. One reviewer of this pass reads the last two as two subjects each. This pass keeps the first-pass reading, because the tests did not change |
| M4 | MEDIUM × 2 | `policy.test.ts:62`, `chart-signatures.test.mjs:19` | not changed |
| M2 | MEDIUM × 2 | `policy.test.ts:31`, `policy.spec.ts:42` | `policy.spec.ts`: the keyless literal is cleared by `keyless(subject)` (`:36`). The row fires on another basis: the `Policy` literal three times (`:42`, `:60`, `:96-101`), which the second pass did not count |
| L6 | LOW × 4 | `signatures/tests.rs:39`, `signature_policy_refusals.rs:71`, `signature_policy.rs:93`, `cosign.rs:157` | the last one is new in the count: `arg.contains("regexp")` without a name or a comment, in an assertion that it shares with the password check (the code is not new) |

Not fired: C1 to C7, H1, H2, H3, H5, H10, M1, M5, M6, M7, L1, L3, L5, L7; M9, L9 and M10 do not exist for this run (the packages are not installed). M2 did not fire on `cosign.rs:136-139` (the second-pass reading: the test module's own `signers()` helper is not a repository factory; one reviewer of this pass would fire it). The five changed files: no determinism or isolation row fires in `cosign.rs`, `signature_failures.rs`, `signature_trusted_root.rs` and `signature_unstarted.rs`; `policy.spec.ts` has H4 and M2. No reviewed file is above 300 lines (the longest: `guard.rs` 294, `signature_cosign_calls.rs` 290). Convention baseline: as measured in the first two passes (`priorityMarkers` 0 of 8, `testIds` 0 of 8, `networkFirst` 0 of 8, `playwrightUtils` 0 of 8, `dataFactories` 0 of 8; `bddNaming` 8 of 8, `fixtures` 7 of 8, `assertionStyle` 8 of 8).

```text
Starting Score:          100
Critical Violations:     -0 × 10 = -0
High Violations:         -1 × 5 = -5
Medium Violations:       -7 × 2 = -14
Low Violations:          -4 × 1 = -4
Bonus Points:            +5 (Excellent BDD)
Raw Deduction Score:     82/100
Score Cap:               79/100 (HIGH)
Effective Score:         79/100
Grade:                   C
```

The team verdict follows story-lifecycle.md. The HIGH row is triaged low (TR7) and the MEDIUM rows are the optional notes of TR8, as in the first two passes and in the Story 4.5 and 4.11 reviews. No AC finding is open at medium or high, so the verdict is `passed`. Daniel can reverse the triage of H4 and the low rating of TR11.

### Dev deployment of this pass

`mise run dev` (started by this session): `/api/v1/readyz` 200 (`schema_version` 30). The Pod's `job.rs`, `cosign.rs`, `record.rs`, `policy.rs`, `outcome.rs`, `guard.rs`, `software/signature.rs`, `registry/referrers.rs` and `registry/mod.rs` have the workstation's SHA-256. This stage changed tests only. `GET /api/v1/signature-policy` gave version 16 with no signer. `PUT` with the podinfo 7.0.0 keyless identity gave version 17 by `admin`. A second `PUT` with version 16 answered 409 `policy_changed`, and a `PUT` with version 9999 answered 409 `policy_changed`. After the checks, of the 474 artifacts 1 read `verified` (podinfo 7.0.0, its signer, cosign `v3.1.6`, policy version 17), 52 `untrusted`, 48 `not_signed`, 373 `not_checked`, 0 `failed` and 0 `pending`: the same counts as in the first two passes. The policy was set back to no signer (version 18): 101 `no_policy` and 373 `not_checked`. `GET /api/v1/evidence/verification` answered `intact` (5952 entries). `web/e2e/policy.spec.ts` passed against the deployment (2 of 2). Versions 15 and 16 are the same test from a first run of this session's script, which read only the first page of the artifact list.

The sections below are the second pass (reviewed tip `onrzsomr`) and the first pass (reviewed tip `zkvslpqw`), kept as the record.

## Re-review (2026-12-20): changes-requested

**Reviewed tip**: `onrzsomr` (`6a061db78279`, `test(story-4.10): address the test review findings`); the fix range is `6f1691e8261e`..`6a061db78279`. **Review change**: `pwysoyyy` (`docs(story-4.10): record the second TEA test review`).
**Date**: 2026-12-20 (unattended run, BMAD loop stage `test-review`, fresh session).
**Execution Mode**: subagent. Four read-only reviewers on `anthropic/claude-fable-5-2` (determinism and isolation; maintainability and performance; an AC auditor for the Rust fixes; an AC auditor for the table and the web fix); all four completed. This session ran every test and every mutation itself.
**Context basis**: `pr_diff` (the story spec, its `## AC-to-test` table, the first-pass findings TR1 to TR8 and the product code that the fixes test).

**Score**: 79/100 (C) by the registry (raw 83, capped at 79 by one HIGH row). **Recommendation (registry)**: Request Changes (1 HIGH).
**Team verdict**: `test_review: 'changes-requested'`. One medium finding is open: TR9, the rest of TR1.

TR2, TR3, TR4 and TR6 are fixed, and each mutation that survived the first pass now fails a test. The H1 hard wait is fixed. TR1 is fixed for the mutations that the first pass named (WM4, WM10). One mutation of the same kind still keeps every test green: a remove that always drops the first signer (WM11). The first pass prescribed one assertion, and Build added exactly that assertion. That assertion cannot tell "the clicked signer" from "the first signer", because the test clicks the first signer. So the gap is in the first-pass fix text, not in the Build work.

### Runs of this pass

| Run | Where | Result |
| The 21 database tests that match `signature_` (the 20 story tests and `ledger_checkpoint_tamper::a_trusted_fingerprint_without_its_signature_is_refused`) | real tree, own test database Pod `armoury-test-db-tr410b-61207` | 21 of 21 passed (539 s; each test 142 to 306 s) |
| 19 unit tests (`inventory::signatures`, `inventory::registry::referrers`) and `signature_settings` (standalone) | real tree | 20 of 20 passed |
| Web: `policy.test.ts`, `software-signature.test.ts`, `software-detail.test.ts`, `surfaces.test.ts` | real tree | 91 of 91 passed |
| Chart: `chart-signatures.test.mjs` | real tree | 4 of 4 passed |
| e2e: `web/e2e/policy.spec.ts` | `mise run dev`, `localhost:8080` | 2 of 2 passed |
| 10 product mutations | a copy of the repository (`/tmp/tr410b/m`, removed); the web build of the copy on port 8099 with the dev API behind it | 9 fail a test, 1 green (WM11) |

The baseline ran before the first mutation build. The copy used the repository's `target` folder, so after the last mutation run this session built `armoury` again from the real tree and ran the `cosign` unit tests and `signature_settings` there (4 of 4 passed). Not run: the full `mise run check` and `mise run check:test-db` (Build ran `check` on this tip; DW-169 holds the Pod deadline), `mise run check:codeql`, the full `mise run e2e` and the air-gap e2e (close stage and `ci:e2e`). B2 (TR5, optional and not changed) was not run again.

### Mutation runs of this pass

| ID | Product change | Result |
| B1 | `cosign.rs:42`: `--allow-http-registry` on every call | fails `cosign::tests::only_an_http_registry_allows_plain_http` |
| N1 | `registry/mod.rs:91`: `http: true` in `pull_access` | fails `cosign::tests::only_an_http_registry_allows_plain_http` |
| W3 | `job.rs:93`: a check that cannot start returns `Ok` and records nothing | fails `signature_unstarted::a_check_without_a_cosign_version_is_failed_and_retried` (`pending`, not `failed` under version 1) |
| B5 | `software/signature.rs:49-54`: the `no_policy` rule before the `not_checked` rule | fails `signature_policy::a_default_install_has_no_policy_and_checks_nothing` at `:80` (`no_policy`, expected `not_checked`) |
| B6 | `record.rs:59-60`: the ledger payload has no `checked_at` and no `reason` | fails `signature_checks::discovery_checks_with_cosign_and_ledgers_the_result` ("not a time") and `signature_failures::a_registry_failure_is_failed_with_its_reason_and_retried` at `:80` (a null reason) |
| B7 | `policy.rs:155-157`: the policy entry has no `source` and no `changed_by` | fails `signature_policy::a_policy_change_is_a_ledgered_version_and_needs_admin` at `:153` and `signature_helm::a_helm_policy_is_read_only` at `:155` |
| B8 | `policy.rs:128`: a `PUT` with a version above the current one is accepted | fails `signature_policy::a_policy_change_is_a_ledgered_version_and_needs_admin` at `:166` (200, expected 409) |
| WM4 | `+page.svelte:60`: a remove drops the last signer, not the clicked one | fails `policy.spec.ts:104` (the key stays in the body) |
| WM10 | `+page.svelte:60`: a remove sends an empty list | fails `policy.spec.ts:104` |
| WM11 | `+page.svelte:60`: a remove always drops the first signer (`withoutSigner(shown.signers, 0)`) | **green**: vitest 53 of 53 (`policy.test.ts`, `surfaces.test.ts`), `policy.spec.ts` 2 of 2 on a build of the mutated page → TR9 |

B1, W3, B5, B6 and B7 ran in one build; each has target tests of its own, and each failure message names its assertion. B8 and N1 ran in a second build.

### First-pass findings

| Finding | Result | Evidence |
| TR1 (medium) | partly fixed | WM4 and WM10 fail `policy.spec.ts:104`. WM11 is green → TR9 |
| TR2 (medium) | fixed | B1 and N1 fail the new unit test; the access comes from `Registry::pull_access` and a saved URL |
| TR3 (medium) | fixed | W3 fails the new database test; the test also asserts `unknown` in the row and the ledger, no `verify` call, a retry with 5 attempts and a control that verifies |
| TR4 (low) | fixed | B5 fails |
| TR5 (low, optional) | not changed | B2 was green in the first pass; the residual is DW-190 |
| TR6 (low) | fixed | B6, B7 and B8 fail |
| TR7 (low) | H1 fixed (a poll of 250 × 20 ms for the refused connection, `guard.rs:263-271`); H4 not changed | the H4 registry row still fires |
| TR8 (low, optional) | L1 fixed; M3, M4, M2 and L6 not changed | see the registry rows below |

No assertion became weaker and no test was lost in the moves. `a_helm_policy_is_read_only` is in `signature_helm.rs:108` with its old body and a stronger ledger block. The River helpers in `blackbox/signatures/jobs.rs` have their old text. `tests/database.rs:94-104` declares the 11 database files and `tests/standalone.rs:20` declares `signature_settings`.

### AC audit of this pass

Each test that rows 2 to 7 of the `## AC-to-test` table name exists under its name in its file, and each one exercises its AC (one reviewer read each of them; this session ran them). The `Level` column is right. No statement of the table is false. Four statements are imprecise (low, TR10): in row 3 the `::` short form of the two `signature_checks.rs` tests follows a `signatures/cosign.rs` path; the TR6 item of row 2 and the run folder sweep of row 3 name no test; the "Acceptance tests" list in the Tasks section still has `a_helm_policy_is_read_only` under `signature_policy.rs`.

### Findings of this pass

#### TR9 (medium; AC 2 "an admin adds or removes trusted signers", D3 "each add or remove saves at once"; the rest of TR1)

No test removes a signer that is not the first one of its list. `policy.spec.ts:101` clicks the Remove of the key, which is index 0 of two signers, and `:112` clicks the only signer. `policy.test.ts:139-140` asserts `withoutSigner` alone, and `:97-100` counts the two Remove buttons. Proven: with `removeAt` always at index 0 (WM11), vitest and `policy.spec.ts` stay green on a build of the mutated page. With WM11 an admin removes the second signer, and Armoury removes the first one and keeps the clicked one trusted. This is the same harm as WM4, which the first pass rated medium.
**Fix**: in the second test of `web/e2e/policy.spec.ts`, give `refuseNext.signers` two keyless signers (`OTHER` and one more subject). After the refusal, click the Remove of the last signer by its label, and assert `saves[3]` as `{ version: 3, signers: [the first signer] }`. Then remove the last signer and assert the empty words and `saves[4]` as `{ version: 4, signers: [] }`. A `keyless(subject)` helper for the literal also clears the new M2 row.

#### TR10 (low, optional; this pass)

- A false failure is possible in `signature_trusted_root.rs:43`. The test stops the server as soon as the detail reads `untrusted`. The check writes its result (`job.rs:103`) before River marks the job as completed. A stop between the two leaves the job `running`, the `POST .../checks` at `:45` is then a duplicate that is not retried (`signatures/mod.rs:183-189`), and `:49` waits 120 s for nothing. The test passed in each run of this story. **Fix**: `jobs_finalised(&mut sql, &artifact)` before `:43`.
- `signature_unstarted.rs:88`: the comment says that each field is new, but `assert_checked(..., restarted)` allows 60 s before `restarted`, so the old check time also passes. `signature_checks.rs:207` and `:220` already catch a check time that is not replaced. **Fix**: keep the first `checked_at` and assert that the new one is later.
- `cosign.rs:246-249`: the HTTPS case has no port and the HTTP case has one, so `http` from "the URL has a port" passes. **Fix**: add `https://registry.example:5000` (no flag) and `http://registry.example` (the flag) to the loop.
- `signature_failures.rs:243-257`: the second `POST .../checks` can arrive while the failed job is still `running`. Then the job's own retry after 60 s makes the test pass, inside the 120 s wait. The test cannot fail falsely from this; it runs longer. **Fix**: wait for `retryable` first, as `:75` does.
- `signature_helm.rs:81-83` and `:180-182` read "a start with the same list writes nothing" at once after the restart, while the Helm sync runs in the background. The end assertions (`:87-98`, `:190-204`) catch a wrong version only when it is written before the next stop. Not changed by this stage; the first pass read it (Code Review F17).
- Only one of the four causes of a check that cannot start runs (no cosign version). The other three (credentials that do not open, a registry session that does not open, a guard that does not start) reach `failed` through the same arm (`job.rs:91-94`), which W3 now pins.
- The four imprecise statements of the `## AC-to-test` table and the Tasks list (see "AC audit of this pass").

### Registry rows of this pass

| Row | Severity | Where | Note |
| H4 | HIGH | `web/e2e/policy.spec.ts:27-33` | not changed: `stored`, `saves` and `refuseNext` at file level; the second test needs the first; `mode: 'serial'` fixes the order (triaged low, TR7) |
| M3 | MEDIUM × 3 | `signature_checks.rs:139`, `signature_policy.rs:92`, `signature_helm.rs:26` | not changed. `a_helm_policy_is_read_only` (`signature_helm.rs:108`) is the body that the first pass did not fire on; one reviewer would fire it. This pass keeps the first-pass reading |
| M4 | MEDIUM × 2 | `policy.test.ts:62`, `chart-signatures.test.mjs:19` | not changed |
| M2 | MEDIUM × 2 | `policy.test.ts:31`, `policy.spec.ts:88` | the second one is new: the TR1 fix wrote the keyless signer a third time (`:88`, `:98`, `:106`) |
| L6 | LOW × 3 | `signatures/tests.rs:39`, `signature_policy_refusals.rs:71`, `signature_policy.rs:93` | not changed |

Fixed: H1 (`guard.rs`) and L1 (`policy.spec.ts`). Not fired: C1 to C7, H2, H3, H5, H10, M1, M5, M6, M7, L3, L5, L7; M9, L9 and M10 do not exist for this run (the packages are not installed). M2 did not fire on `cosign.rs:136-139` (the test module's own `signers()` helper is not a repository factory; the keyless literal is there twice). Convention baseline: the same 8 sampled files as in the first pass, measured again (`priorityMarkers` 0 of 8, `testIds` 0 of 8, `networkFirst` 0 of 8, `playwrightUtils` 0 of 8, `dataFactories` 0 of 8; `bddNaming` 8 of 8, `fixtures` 7 of 8, `assertionStyle` 8 of 8).

```text
Starting Score:          100
Critical Violations:     -0 × 10 = -0
High Violations:         -1 × 5 = -5
Medium Violations:       -7 × 2 = -14
Low Violations:          -3 × 1 = -3
Bonus Points:            +5 (Excellent BDD)
Raw Deduction Score:     83/100
Score Cap:               79/100 (HIGH)
Effective Score:         79/100
Grade:                   C
```

The team verdict follows story-lifecycle.md. The HIGH row is triaged low, as in the first pass. The open medium finding TR9 gives `changes-requested`.

### Dev deployment of this pass

`mise run dev` (started by this session): `/readyz` 200. The Pod's `job.rs`, `cosign.rs`, `guard.rs`, `record.rs`, `policy.rs` and `software/signature.rs` have the workstation's SHA-256, and `cargo run` started the built binary without a rebuild. This stage changed tests only. `GET /api/v1/signature-policy` gave version 12 with no signer. `PUT` with the podinfo 7.0.0 keyless identity gave version 13 by `admin`. A second `PUT` with version 12 answered 409 `policy_changed`, and a `PUT` with version 99 (a version ahead, the TR6 case) answered 409 `policy_changed`. After the checks, of the 474 artifacts 1 read `verified` (podinfo 7.0.0, cosign `v3.1.6`, policy version 13), 52 `untrusted`, 48 `not_signed`, 373 `not_checked`, 0 `failed` and 0 `pending`: the same counts as in the first pass. The policy was set back to no signer (version 14): 101 `no_policy` (76 images, 25 OCI artifacts) and 373 `not_checked` (327 packages, 46 signature manifests), which is the TR4 rule on real data. `GET /api/v1/evidence/verification` answered `intact` (5842 entries). `web/e2e/policy.spec.ts` passed against the deployment (2 of 2).

The sections below are the first pass (reviewed tip `zkvslpqw`), kept as the record.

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

Added in the second and third pass: `control-plane/tests/signature_unstarted.rs` and `tests/blackbox/signatures/jobs.rs` (both from the first fix stage).

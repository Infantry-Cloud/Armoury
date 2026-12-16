---
workflowType: 'testarch-test-review'
stepsCompleted: ['step-01-load-context', 'step-02-discover-tests', 'step-03-quality-evaluation', 'step-03f-aggregate-scores', 'step-04-generate-report']
lastStep: 'step-04-generate-report'
lastSaved: '2026-12-16'
reReview: '2026-12-16, change qyqrnlyu, tip vulyzort (00a40bec): passed'
inputDocuments:
  - _bmad-output/implementation-artifacts/spec-4-11-signed-ledger-checkpoints.md
  - .agents/skills/bmad-testarch-test-review/steps-c/criteria-registry.md
  - _bmad/custom/story-lifecycle.md
---

# Test Quality Review: Story 4.11 (Signed ledger checkpoints)

## Re-review (2026-12-16): passed

**Reviewed tip**: `vulyzort` (`00a40bec`, `test(story-4.11): address the test review findings`). **Review change**: `qyqrnlyu` (`docs(story-4.11): record the TEA test re-review`). Fresh session, unattended, sequential mode on the session model (no reviewer subagent: the scope is one test change of 99 lines).
**Team verdict**: `test_review: 'passed'`. No high or medium finding is open. The registry score stays 79/100 (C), because the two H1 rows of TR3 did not change; they stay triaged low, as in the first pass.

| Finding | Fix in `vulyzort` | Proof in this session |
| TR1 (medium) | `WrappedCosign::refuse_verifying` (`control-plane/tests/blackbox/checkpoints/key.rs:269`); a new step at the end of `a_signing_failure_keeps_the_previous_checkpoint_and_is_retried` (`control-plane/tests/ledger_checkpoint_failures.rs:111-135`) | Real tree: 3 of 3 `ledger_checkpoint_failures` tests pass (108 s). M11 (the `verify_sealed` call before the append removed, `run.rs:180-182`) in a copy: the test fails at line 117, because the job appended and its next run refused at `the newest checkpoint kept outside the database does not verify` |
| TR2 (low) | four non-canonical `head.id` forms (upper case, no hyphens, braces, `urn:uuid:`) in `a_statement_that_is_not_exactly_version_1_is_refused`, and a check that each form parses as a UUID (`control-plane/src/evidence/checkpoint/tests.rs:84-106`) | Real tree: 6 of 6 `evidence::checkpoint` unit tests pass. M23 (`.is_ok()` in place of the canonical text check) in the copy: the test fails on the upper-case form |
| TR3, TR4 (low, optional) | not changed | open as notes; no product decision, so no deferred entry |

The new step is deterministic. The verification cache (`signing/key.rs:168`, a `HashSet` that is never pruned) holds the newest outside checkpoint since its seal, so only the new signature reaches the refusing `verify-blob`. The error prefix `the new checkpoint:` comes only from `run.rs:182`. The step adds no fixed wait. It polls with `checkpoint_warning_becomes` and `sealed(3)`, which have bounds.

New observations (no finding): `ledger_checkpoint_failures.rs` has 321 lines (above the 300-line warning, below 500; Build review R32). The test duration adds to DW-169.

**Runs**: own test database Pod `armoury-test-db-tr411r-52387` (deleted by name); mutation copy `/tmp/tr411r-m` (removed). Not run: the full `mise run check` (Build ran it on this tip), the full `check:test-db` (Pod deadline, DW-169), `check:codeql` and `mise run e2e` (close stage).

**Dev deployment**: `mise run dev` (started by this session, stopped at the end): `/readyz` 200. The Pod's `run.rs`, `statement.rs` and `checkpoint/tests.rs` have the workstation's SHA-256. The log shows `signing key loaded` with `private_key: "[redacted]"` and the interval `86400s`. In the Pod, `armoury ledger checkpoint` printed `Idle` and exited 0. `GET /api/v1/evidence/verification`: `intact`, 3477 entries, `uncovered_entries` 0, `latest_checkpoint` seq 3477 with `head_seq` 3476. `GET /api/v1/health`: `ok`, no warning.

## First pass (2026-12-16): changes requested

**Reviewed tip**: `txytpvxt` (`9d6cb5f5476e`, `fix(story-4.11): address review findings`); the story range is `239fa3c8`..`9d6cb5f5`.
**Review change**: `xwtxsyyy` (`docs(story-4.11): record the TEA test review`).
**Date**: 2026-12-16 (unattended run, BMAD loop stage `test-review`, fresh session).
**Execution Mode**: sequential. Seven reviewer launches on `anthropic/claude-fable-5-2` failed with HTTP 429 (rate limit) before they did any work, so this session did the registry pass and the AC audit itself, on the session model.
**Context basis**: `pr_diff` (the story spec, its AC-to-test table and the product code of the story range).

## Executive Summary

**Score**: 79/100 (C) by the registry. **Recommendation (registry)**: Request Changes (2 HIGH rows).
**Team verdict**: `test_review: 'changes-requested'`. One medium AC finding is open (TR1).

Every test in the `## AC-to-test` table exists under its exact name, and `tests/database.rs` declares each database file. Each test exercises its AC. The tests are strong: 21 of 25 product mutations fail a test. Two of the four green mutations are equivalent, and one is a low edge. The fourth is a real gap: the job's own signature check before the append can be removed with every test green (TR1).

### Key Strengths

- The tamper tests assert the exact `seq`, `id` and reason of the first broken entry, and they put the ledger back and require `intact` again. So a test cannot pass on a ledger that was already broken.
- The failure tests use a cosign wrapper that the test controls, and they assert the ledger, the object store, the health warning and the retry together.
- The concurrency check (three `armoury ledger checkpoint` runs at once) caught the removed `sealed_meanwhile` guard (M10).
- The polls are bounded (`SEALS_WITHIN` 90 s, 240 × 250 ms) and print the server log on a timeout.

### Key Weaknesses

- TR1: no test makes the job's own `verify_sealed` call refuse a new signature.
- Two fixed waits prove an absence (H1).
- Each database test takes 130 to 330 s in a parallel run, which adds to the `check:test-db` deadline risk of DW-169.

## Runs

| Run | Where | Result |
| Baseline: `ledger_checkpoint*`, `ledger_checkpoints`, `evidence_verification`, `posture` | own test database Pod `armoury-test-db-tea411-24652` | 27 of 27 passed (635 s) |
| Chart and API tests: `chart-signing.test.mjs`, `api.test.mjs` | workstation | 11 of 11 passed |
| 25 product mutations (31 runs) | copy `/tmp/tea411-m`, same Pod | 21 fail a test, 4 green |
| Dev deployment | `mise run dev`, `localhost:8080` | see "Dev deployment" |

Not run: the full `mise run check` and `mise run check:test-db` (the code review's runs of record on this tree), `mise run check:codeql` and `mise run e2e` (close stage).

## Mutation runs

Each mutation was applied in the copy, the targeted tests ran, and the file was restored. "DB" is the database tests; "unit" is `armoury::bin/armoury`.

| ID | Product change | Result |
| M01 | `check_entries` without the rising-head rule (`head.seq > previous_head`) | fails `an_older_checkpoint_appended_again_is_refused` |
| M02 | `matches` compares the `id` only | fails `a_full_recompute_fails_at_the_first_checkpoint_after_the_change` |
| M03 | `matches` compares the hash only | green; equivalent: the entry hash covers the `id`, so a changed `id` breaks the chain at a lower `seq` |
| M04 | `uncovered_entries` counts above the checkpoint entry (the old rule) | fails `an_older_checkpoint_appended_again_is_refused` |
| M05 | `uncovered_entries` also counts the checkpoint entry | fails `the_verification_names_...`, `an_older_checkpoint_...` |
| M06 | `ENDS_BEFORE` and `DIFFERS_OUTSIDE` swapped | fails 3 (recompute, removed tail, `record_restore_...`) |
| M07 | job step 4 skips at any head checkpoint (no `leaves_unsealed`) | fails `an_older_checkpoint_appended_again_is_refused` |
| M08 | no continuity check | fails `a_ledger_without_the_outside_head_is_not_sealed`, `a_chain_that_breaks_after_...` |
| M09 | continuity ignores a broken chain after the outside head | fails `a_chain_that_breaks_after_the_outside_head_is_not_sealed` |
| M10 | no `sealed_meanwhile` guard | fails `a_checkpoint_seals_the_head_and_is_kept_outside_the_database` |
| M11 | no `verify_sealed` of the new signature before the append | **green** (12 tests: tamper, key, trust, signing failure) → TR1 |
| M12 | PUT without `If-None-Match: *` | DB: fails 3 (`a_failed_outside_write_...`, `an_outside_checkpoint_is_never_overwritten`, `a_checkpoint_seals_...`); unit: green |
| M13 | a 412 with equal bytes is a failure | DB: fails `a_failed_outside_write_...`; unit: fails 2 `blob::once` tests |
| M14 | the key entry appended at every run | fails `each_public_key_in_use_is_appended_once`, `an_operator_cosign_key_signs_the_checkpoints` |
| M15 | `ARMOURY_SIGNING_PREVIOUS_PUBLIC_KEYS` ignored | fails `a_previous_key_from_the_chart_keeps_old_checkpoints_verifiable` |
| M16 | the highest `seq` problem wins | fails the recompute test and `a_ledger_longer_than_one_page_...` (Story 2.1) |
| M17 | `record-restore` not refused while the ledger holds the outside head | fails `record_restore_names_the_lost_checkpoint_and_seals_the_restored_ledger` |
| M18 | default interval 2 s | DB: fails `an_outside_checkpoint_is_never_overwritten`; unit: fails `the_interval_is_daily_unless_set_and_never_zero` |
| M19 | a successful run does not clear the failure | fails `a_failed_outside_write_...`, `a_signing_failure_...` |
| M20 | the verify cache key without the key | green; equivalent: the cached statement names its fingerprint, which selects one key, and the trust set is fixed for the process |
| M21 | strict parse without `entries == head.seq` | DB: green; unit: fails `a_statement_that_is_not_exactly_version_1_is_refused` |
| M22 | first wait ignores a missing outside copy | DB: fails `a_failed_outside_write_...`; unit: green |
| M23 | strict parse accepts a non-canonical head `id` | green → TR2 (low) |
| M24 | a cosign ended by a signal is a refusal | fails `a_cosign_that_a_signal_ends_is_an_error_and_not_a_refusal` |
| M25 | the trust set keeps duplicate keys | fails `trust_holds_each_key_once_and_debug_shows_no_private_key` |

## AC audit

| AC | Table row true | Notes |
| 1 | yes (manual) | `architecture.md` Retention item 2; not a test |
| 2 | yes | M18 fails a unit and a DB test; the chart test pins `24h` |
| 3 | yes | M14, M15, M25 fail; the secrecy test reads DB, API, health and logs |
| 4 | yes, with TR1 | M07 to M13, M17, M19, M22 fail; M11 is green |
| 5 | yes | M01 to M06, M16 fail; M03, M20 equivalent; M23 low |
| 6 | yes | M04, M05 fail; README and chart tests pass; dev report checked |

## Findings

### TR1 (medium; AC 4 "no unsigned checkpoint is ever written", architecture "Build changes": the job's own signature check; Build review R9)

`seal_snapshot` verifies its new signature with the trusted keys before the append (`control-plane/src/evidence/checkpoint/run.rs:180`). The ledger is append-only, so a bad signature there breaks verification for good. Proven: without that call, all 12 tamper, key, trust and signing-failure tests stay green (M11). R9 of the Build review is marked "patch" with only the code as evidence.
**Fix**: give `WrappedCosign` (`control-plane/tests/blackbox/checkpoints/key.rs:239`) a `refuse_verifying(bool)` flag: while it is set, `verify-blob` exits 1 and `sign-blob` runs the real cosign. In `ledger_checkpoint_failures.rs::a_signing_failure_keeps_the_previous_checkpoint_and_is_retried` (or a new case beside it), set the flag after the first checkpoint, add one entry and assert: the health warning names `the new checkpoint` and `not signed by a trusted key`, no new `ledger.checkpoint_signed` entry, no new outside object. Then clear the flag and see the checkpoint made. The earlier checkpoints stay verified from the cache, so only the new signature reaches the wrapper.

### TR2 (low; Boundaries "each `ledger.checkpoint_signed` entry must parse strictly")

`Statement::parse` requires the canonical UUID text of `head.id` (`control-plane/src/evidence/checkpoint/statement.rs:88`). Proven: `.is_ok()` in place of the canonical check keeps all unit tests green (M23). The harm is small: `matches` compares the text with `id::text`, so a non-canonical `id` gives `the chain does not match the signed checkpoint`, not `the checkpoint is malformed`.
**Fix**: one case in `a_statement_that_is_not_exactly_version_1_is_refused` with the head `id` in upper case.

### TR3 (low; registry H1, triaged low)

Two fixed waits prove an absence: `tokio::time::sleep(5 s)` in `control-plane/tests/ledger_checkpoint_failures.rs:209` and `pg_sleep` until `made_at + 7 s` in `control-plane/tests/ledger_checkpoints.rs:232`. Neither can fail falsely. Under load, a late wrong checkpoint can come after the window, so each can pass falsely. No product decision is needed. **Fix (optional)**: after the window, run `armoury ledger checkpoint` once and assert `Idle` where the rule allows it, or accept.

### TR4 (low; registry M3, L6)

M3: `a_checkpoint_seals_the_head_and_is_kept_outside_the_database` (`ledger_checkpoints.rs:62`) asserts the statement, the signature, the outside objects, the idle run and the concurrent runs. `a_failed_outside_write_is_written_from_the_ledger` (`ledger_checkpoint_failures.rs:112`) also holds the restart. A failure still prints its message. L6: the inline poll `0..240` × 250 ms in `ledger_checkpoint_key.rs:77` repeats `SEALS_WITHIN` without its name. **Fix (optional)**: split the concurrency case into its own test; use a named limit for the poll.

### Advisory (no deduction)

- Test duration: each database test of the story takes 130 to 330 s in a parallel run (27 tests, 635 s). This adds to DW-169.
- `ledger_checkpoint_tamper.rs` (345 lines), `ledger_checkpoints.rs` (302 lines) are above the 300-line warning of `check/lob`, below the 500 limit.
- M12 is caught only by the database tests; the `blob::once` unit tests do not check the request header.

## Quality Criteria Assessment

| Criterion | Status | Violations | Notes |
| BDD Format | ✅ PASS | 0 | behaviour sentences (Convention `bddNaming`, established) |
| Test IDs | ✅ PASS (n/a) | 0 | the repo uses no test IDs |
| Priority Markers | ✅ PASS (n/a) | 0 | the repo uses no priority markers |
| Hard Waits | ❌ FAIL | 2 | H1: TR3 |
| Determinism | ✅ PASS | 0 | polls are bounded |
| Isolation | ✅ PASS | 0 | own database, stub and folder per test; the harness key is made once and never changed |
| Fixture Patterns | ✅ PASS | 0 | `Signer`, `S3Stub`, `WrappedCosign` |
| Data Factories | ✅ PASS (n/a) | 0 | the repo uses no factories |
| Network-First Pattern | ✅ PASS (n/a) | 0 | no browser navigation in scope |
| Playwright Utils Adoption | ✅ PASS (n/a) | 0 | flag on, package absent: run `framework` if Daniel wants it |
| Pact.js Utils Adoption | ✅ PASS (n/a) | 0 | no contract tests |
| Explicit Assertions | ✅ PASS | 0 | |
| Test Length | ✅ PASS | 0 | no file above 1000 lines |
| Test Duration | ❌ FAIL | 2 | from H1 |
| Flakiness Patterns | ❌ FAIL | 2 | from H1 |
| Disabled or Focused Tests | ✅ PASS | 0 | |
| Mobile Flow Patterns | ✅ PASS (n/a) | 0 | no Maestro flows |

## Quality Score Breakdown

- Violations: CRITICAL 0, HIGH 2 (H1), MEDIUM 2 (M3), LOW 1 (L6).
- Deductions: 2 × 5 + 2 × 2 + 1 × 1 = 15. Bonuses: excellentBdd 5, perfectIsolation 5 = 10.
- Raw score: 100 − 15 + 10 = 95. Highest severity HIGH caps the score at 79: min(95, 79) = 79.
- Grade C. Critical = 0 and High > 0 => Request Changes (2 High).

The team verdict follows story-lifecycle.md: the two H1 rows are triaged low (TR3), as in the Story 4.5 reviews. The open medium AC finding TR1 alone gives `changes-requested`.

## Dev deployment

`mise run dev` (started by this session after the Okteto lab answered again): `/readyz` 200. The Pod's `run.rs`, `verify/mod.rs` and `key.rs` have the same SHA-256 as the workstation's, and the log shows `signing key loaded` with `private_key: "[redacted]"` and `ledger checkpoints configured` with `86400s`. In the Pod, `armoury ledger checkpoint` printed `Sealed { id: 01a28066-..., head_seq: 3091 }` and exited 0. `GET /api/v1/evidence/verification`: `intact`, 3101 entries, `uncovered_entries` 9 (seq 3093 to 3101), `latest_checkpoint` seq 3092 with `head_seq` 3091. `GET /api/v1/health`: `ok`, no warning.

## Excluded From Review Set

None.

## Reviewed Files

`control-plane/tests/ledger_checkpoints.rs`, `ledger_checkpoint_failures.rs`, `ledger_checkpoint_restore.rs`, `ledger_checkpoint_key.rs`, `ledger_checkpoint_secrecy.rs`, `ledger_checkpoint_tamper.rs`, `ledger_checkpoint_trust.rs`, `evidence_verification.rs` (changed parts), `tests/blackbox/checkpoints/{mod,key,signer,statement}.rs`, `tests/blackbox/s3_stub/{mod,answers}.rs`, `tests/blackbox/exit.rs`, `src/evidence/checkpoint/tests.rs`, `src/evidence/verify/tests.rs`, `src/signing/key/tests.rs`, the tests of `src/blob/once.rs`, `mise-tasks/check/chart-signing.test.mjs`, `mise-tasks/check/api.test.mjs`.

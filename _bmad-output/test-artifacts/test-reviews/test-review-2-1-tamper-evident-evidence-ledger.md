---
stepsCompleted: ['step-01-load-context', 'step-02-discover-tests', 'step-03-quality-evaluation', 'step-03f-aggregate-scores', 'step-04-generate-report']
lastStep: 'step-04-generate-report'
lastSaved: '2026-12-05'
workflowType: 'testarch-test-review'
inputDocuments:
  - '_bmad-output/implementation-artifacts/spec-2-1-tamper-evident-evidence-ledger.md'
  - '_bmad/custom/story-lifecycle.md'
  - 'project-context.md'
  - '.agents/skills/bmad-testarch-test-review/steps-c/criteria-registry.md'
  - '.agents/skills/bmad-testarch-test-review/resources/knowledge/test-quality.md'
---

# Test Quality Review: Story 2.1, tamper-evident evidence ledger (second review)

**Quality Score**: 89/100 (B - Good)
**Raw Deduction Score**: 96/100
**Score Cap**: 89/100
**Score Override Rule**: Highest severity MEDIUM caps effective score at 89: min(raw deduction score 96, 89) = 89.
**Review Date**: 2026-12-05
**Review Scope**: directory (the 25 test files that the story range `38e55d6d25e8..9ea8226c66bb` adds or changes)
**Reviewer**: TEA (Master Test Architect), unattended BMAD loop, stage `test-review`

---

Note: This review audits existing tests; it does not generate tests.
Coverage mapping and coverage gates are out of scope here. Use `trace` for coverage decisions.

This is the second review of the story. The first review (tip `ea774012ba7f`, 74/100, Request Changes) is in the history of this file (change `knwoxpyu`). The developer agent fixed its findings in the change `vylvxnps`.

## Executive Summary

**Overall Assessment**: Good

**Recommendation**: Approve with Comments
**Verdict Rule**: No Critical or High, effective score >= 70, and findings remain => Approve with Comments.

**Story verdict (team policy, not a part of the computed recommendation)**: `test_review: 'changes-requested'`. One finding from the check against the acceptance criteria is open at medium: the page test of AC 7 cannot fail when verification stops after the first 1,000 entries (see "AC-to-test check"). The registry has no row for it, so it has no deduction and does not change the computed recommendation.

**Context Basis**: pr_diff

**Context Waivers Applied**: 0

**Execution Mode**: subagent

Model of the five subagents: `anthropic/claude-fable-5-2` (four dimension workers and one AC reviewer, fresh context, read-only).

### Key Strengths

✅ Every finding of the first review is fixed, and no fix made a test weaker. The AC reviewer compared each fix with the diff `8255df272a2c..9ea8226c66bb`.
✅ No timer orders a step. The bucket retry test binds first, drops the first connection and asserts the `RETRY_DELAY` wait as a lower bound only.
✅ The six month-relative tests call `clear_of_month_change` first. The helper reads the database clock in UTC, which is the clock that the product reads.
✅ Negative assertions have controls: the `CREATE` query must find the owner's schema, and a partition made by hand must accept `TRUNCATE` before the upkeep runs.
✅ Isolation is strong: each database test has its own database and logins, no module holds mutable state, and no test is skipped or focused.

### Key Weaknesses

❌ [M3] `mise-tasks/check/chart.test.mjs:79`: one test asserts six unrelated subjects (Story 1.2 test, DW-79).
❌ [M3] `control-plane/tests/migrate.rs:53`: one test asserts five unrelated subjects (Story 1.2 test, DW-79).
❌ [M2] `control-plane/src/httpapi/tests.rs:200`: the same sign-in body is written three times (Story 1.3 test; the file is new in the review set).
❌ [L6] `mise-tasks/check/api.test.mjs:68`: the floor `9` has no name and no comment (DW-79).
❌ [L6] `mise-tasks/check/chart-external.test.mjs:89`: the floor `4` has no name and no comment (DW-79).

### Advisory Observations

ℹ️ AC 7, no registry row: `evidence_verification.rs:231-232` asserts `intact` and the count 1005 for a ledger of two pages. Both hold when the control plane verifies only the first page. This is the open story finding; see "AC-to-test check".
ℹ️ `control-plane/tests/health_storage.rs:268`: the 10 s upper bound holds a request with a 3 s product timeout. A runner under heavy load can exceed it with correct behaviour. Keep the lower bound; a wider upper bound (for example 20 s) is safer.
ℹ️ `control-plane/tests/blackbox/evidence.rs:131`: `clear_of_month_change` can hold each of six tests for up to 601 s in the last 10 minutes of a UTC month. `.config/nextest.toml` has no terminate timeout and `ci.yml` has no job timeout, so nothing stops the run. This is the cost of the fix that the first review recommended.
ℹ️ `web/e2e/evidence.spec.ts:91`: `.catch(() => null)` drops the cause of a network error of the sign-out. The soft assertion still reports the failure.
ℹ️ `control-plane/tests/health_storage.rs:249`: the kubeconfig file stays in the temporary directory when `serve()` fails at line 261.
ℹ️ `control-plane/tests/blackbox/mod.rs:363` and `control-plane/src/blob/tests.rs:27`: a port is chosen by bind and release (known, recorded in the first review; support code).
ℹ️ `web/e2e/evidence.spec.ts:46`: each run uses one of the 20 sign-in attempts of a 15-minute window, which every spec and every run shares.
ℹ️ Small duplicates without a registry row: `maintenance.rs:135` writes the statement of the constant `UPKEEP` again; `tests/blackbox/evidence.rs:15` (`FIXTURE`) has no user; `web/e2e/cluster.ts:1` names Story 1.2 only.

### Summary

The first review asked for changes for three HIGH and two MEDIUM findings in this story's tests. All are fixed, and the eight low items too. No HIGH row fires now. The four runs of this review passed: `mise run check:test-rust` 72/72, `mise run check:test-tasks` 66/66, `mise run check:test-db` 56/56, and `evidence.spec.ts` 2/2 against the `mise run dev` deployment.

The registry fired six rows: three MEDIUM and three LOW. Five are in tests of earlier stories; one LOW is in a test of this story. The computed recommendation is Approve with Comments.

The story verdict is `changes-requested` for one reason. The AC reviewer found that the paging test of AC 7 has no assertion that fails when the control plane stops after the first page. The Build review of this story rated "paging past 1,000 entries is not tested" as medium (Review Triage Log, row 1), and the test that closed that finding does not show the paging. The fix is one case in the same test.

---

## Quality Criteria Assessment

| Criterion                            | Status         | Violations | Basis                                                            | Notes |
| ------------------------------------ | -------------- | ---------- | ---------------------------------------------------------------- | ----- |
| BDD Format (Given-When-Then)         | ✅ PASS        | 0          | Convention: bddNaming (8 of 8 sampled)                           | L5 fired nowhere; the two unit tests of `health/storage.rs` now state behaviour |
| Test IDs                             | ✅ PASS (n/a)  | 0          | Convention: testIds (0 of 8 sampled)                             | The repository uses no such convention; no reviewed spec locates DOM elements |
| Priority Markers (P0/P1/P2/P3)       | ✅ PASS (n/a)  | 0          | Convention: priorityMarkers (0 of 8 sampled)                     | The repository uses no such convention |
| Disabled or Focused Tests            | ✅ PASS        | 0          | Absolute                                                         | The destructive e2e specs are left out of `mise run e2e` by configuration; `ci:e2e` runs them |
| Hard Waits (sleep, waitForTimeout)   | ✅ PASS        | 0          | Absolute                                                         | Not H1: the bounded poll in `maintenance.rs:170`, `pg_sleep(0.005)` in `evidence_ledger.rs:144`, the month guard |
| Determinism (no conditionals)        | ✅ PASS        | 0          | Absolute + Applicability: the file builds a time-bounded value    | H2 and H3 did not fire; see the rulings below |
| Isolation (cleanup, no shared state) | ✅ PASS        | 0          | Absolute                                                         | C5 and H4 fired nowhere; four close calls are advisory |
| Fixture Patterns                     | ⚠️ WARN        | 1          | Applicability: the file constructs domain payloads               | M2: `httpapi/tests.rs:200`; M5 gate closed |
| Data Factories                       | ⚠️ WARN        | 1          | Applicability: the file constructs domain payloads               | The same M2 finding (counted one time) |
| Network-First Pattern                | ✅ PASS (n/a)  | 0          | Applicability: the file navigates and then reads data            | The three e2e specs use the `request` fixture only |
| Playwright Utils Adoption            | ✅ PASS (n/a)  | 0          | Convention: playwrightUtils (0 of 8 sampled)                     | Rows M9 and L9 do not exist for this run: the package is not installed |
| Pact.js Utils Adoption               | ✅ PASS (n/a)  | 0          | Applicability: the file is a Pact artifact                       | No Pact artifact; the package is not installed |
| Explicit Assertions                  | ✅ PASS        | 0          | Absolute + Applicability                                         | C3, C4, H10 and M6 fired nowhere |
| Test Length (≤1000 lines)            | ✅ PASS        | 0          | Absolute                                                         | Largest file: `chart.test.mjs` (432 lines) |
| Test Duration (≤1.5 min)             | ✅ PASS        | 0          | Absolute                                                         | No row fired. Measured under 56 parallel database tests: ten tests above 60 s, longest 134 s |
| Flakiness Patterns                   | ✅ PASS        | 0          | Absolute + Applicability                                         | H1, H2, H3, H4, M1 and M6 fired nowhere |

Rows outside the table: M3 twice (multi-concern test), L6 three times (magic value).

**Total Violations**: 0 Critical, 0 High, 3 Medium, 3 Low

**Convention Baseline**: 8 test files sampled outside the review set

Corpus: 59 test files outside the review set, the closest 40 scanned, 8 read (`control-plane/tests/{grants,preferences,val_3_age}.rs`, `mise-tasks/check/{lob,workflows}.test.mjs`, `web/e2e/shell.spec.ts`, `mise-tasks/cluster-context.test.mjs`, `mise-tasks/ci/publish.test.mjs`). Measured again for this run with a file search. `networkFirst`: 1 of 8 (emerging); `fixtures`: 4 of 8 (established); `dataFactories`: 0 of 8 (absent); `assertionStyle`: 8 of 8 (established, one dialect in each file).

playwright-utils: `tea_use_playwright_utils` is true and the package is not installed. Run the `framework` workflow if the project wants these utilities; no deduction.

---

## Quality Score Breakdown

```text
Starting Score:          100
Critical Violations:     -0 × 10 = -0
High Violations:         -0 × 5 = -0
Medium Violations:       -3 × 2 = -6
Low Violations:          -3 × 1 = -3

Bonus Points:
  Excellent BDD:         +5
  Comprehensive Fixtures: +0
  Data Factories:        +0
  Network-First:         +0
  Perfect Isolation:     +0
  All Test IDs:          +0
                         --------
Total Bonus:             +5

Raw Deduction Score:     96/100
Score Cap:               89/100 (MEDIUM)
Effective Score:         89/100
Grade:                   B
```

Dimension scores from the workers (information only): determinism 100, isolation 100, maintainability 79, performance 100.

### Orchestrator rulings

- **H2 on the month-relative tests: not fired.** The tests still read the live database clock (`maintenance.rs:50`, `health_storage.rs:292`, `evidence_verification.rs:121`). Each one calls `clear_of_month_change` first, which waits past a UTC month change closer than 600 s. The run limits bound the longest guarded test at 480 s; the longest measured one took 62 s. The fixture is not time-sensitive during the run, so the first clause of the row is false. This guard is the fix that the first review recommended.
- **H3 on case-table values: not fired** (`health_storage.rs:214` and `:218`, `chart-evidence.test.mjs:111`, `chart.test.mjs:179`, and earlier lines in `migrate.rs`, `httpapi/tests.rs`, `roles.rs`, `chart-external.test.mjs`). The condition is a column of the test's own case table, so each run asserts the same things. Same ruling as the first review.
- **M4: not fired.** No worker brought new evidence against the measured ruling of the first review (a failure prints the file and the test name).
- **M2 on `httpapi/tests.rs:200`: fired.** The file was not in the first review set. The story changed three fixture lines of it, so it is in the review set now. The predicate is literal: one identical body, three times.
- **L6 on `evidence_verification.rs:122`: fired.** The first review read the line and did not fire. Nothing in that test explains the `3`; the same assertion in `maintenance.rs:49` has a message that does.
- **Bonus "Excellent BDD": awarded.** L5 fired in no reviewed file. No other bonus criterion holds across every file.

---

## Critical Issues (Must Fix)

No critical issue. No test is disabled, focused, tautological, without assertions or unreachable.

---

## Recommendations (Should Fix)

### 1. The same sign-in body is written three times

**Severity**: P2 (Medium)
**Location**: `control-plane/src/httpapi/tests.rs:200` (also `:256` and `:268`)
**Row**: M2
**Provenance**: pre_existing (Story 1.3 test; this story changed the fixture `api()` only)
**Criterion**: Fixture Patterns, Data Factories

**Current Code**:

```rust
let wrong = r#"{"username":"admin","password":"wrong"}"#;
```

**Recommended Improvement**: one module constant next to `PEER`, for example `const WRONG_SIGN_IN: &str = r#"{"username":"admin","password":"wrong"}"#;`, used by the three tests.

### 2. Two Story 1.2 tests assert several unrelated subjects

**Severity**: P2 (Medium)
**Location**: `mise-tasks/check/chart.test.mjs:79`, `control-plane/tests/migrate.rs:53`
**Row**: M3 (two findings)
**Provenance**: pre_existing (Story 1.2 tests; this story removed the `VAL-n` prefix only)
**Criterion**: Maintainability

**Issue Description**: unchanged from the first review. `bundled install separates the logins and pins every image` asserts image pins, Secrets, hook annotations, probe paths, a SeaweedFS flag and claim sizes. `migrate_prepares_the_database_once` asserts the catalogue, the bucket, the rights of the application login, the output and the second run.

**Recommended Improvement**: split each test by subject. Recorded as DW-79 (open); not open for this story.

### 3. Low findings

- **L6**, `control-plane/tests/evidence_verification.rs:122` (introduced): `assert!(dropped.len() >= 3, "dropped {dropped:?}");`. The `3` is the number of months ahead that `armoury migrate` makes. Add one comment or a message that says so, as `maintenance.rs:49` does.
- **L6**, `mise-tasks/check/api.test.mjs:68` (pre_existing, DW-79): the floor `9` has no name and no comment.
- **L6**, `mise-tasks/check/chart-external.test.mjs:89` (pre_existing, DW-79): the floor `4` has no name and no comment.

---

## Best Practices Found

### 1. A control for each "nothing found" assertion

**Location**: `control-plane/tests/evidence_owner_guards.rs:204`
**Pattern**: positive control

The query that lists the schemas in which a role may create objects must find `evidence` for the owner login. Only then does the test assert an empty list for the application login. A wrong filter cannot pass.

### 2. A stub that plays a starting store without a timer

**Location**: `control-plane/src/blob/tests.rs:125`
**Pattern**: deterministic order from the protocol

The stub thread drops the first accepted connection and answers the second one. The test joins the thread, so the dropped connection is shown, and it asserts the retry wait as a lower bound only.

### 3. A branch is shown by its own signal

**Location**: `control-plane/tests/health_storage.rs:272`
**Pattern**: assert the path, not only the result

The three "volume not readable" cases give the same report. The test also asserts whether the start-up log holds "no Kubernetes client", in both directions, so each case shows which branch ran.

---

## Test File Analysis

### File Metadata

| File | Lines | Runner | Tests | Provenance |
| ---- | ----- | ------ | ----- | ---------- |
| `control-plane/tests/evidence_ledger.rs` | 299 | nextest, `sqlx::test` | 4 | new |
| `control-plane/tests/evidence_rights.rs` | 247 | nextest, `sqlx::test` | 3 | new |
| `control-plane/tests/evidence_owner_guards.rs` | 231 | nextest, `sqlx::test` | 3 | new |
| `control-plane/tests/evidence_history.rs` | 296 | nextest, `sqlx::test` | 4 | new |
| `control-plane/tests/evidence_history_table.rs` | 143 | nextest, `sqlx::test` | 2 | new |
| `control-plane/tests/evidence_coverage.rs` | 235 | nextest, `sqlx::test` | 2 | new |
| `control-plane/tests/evidence_verification.rs` | 254 | nextest, `sqlx::test` | 4 | new |
| `control-plane/tests/maintenance.rs` | 178 | nextest, `sqlx::test` | 3 | new |
| `control-plane/tests/health_storage.rs` | 343 | nextest, `sqlx::test` | 5 | new |
| `control-plane/tests/store_check.rs` | 99 | nextest (no database) | 2 | new |
| `control-plane/tests/migrate.rs` | 272 | nextest, `sqlx::test` | 3 | changed (DW-28) |
| `control-plane/tests/queue.rs` | 115 | nextest, `sqlx::test` | 1 | changed (DW-28) |
| `control-plane/tests/roles.rs` | 272 | nextest, `sqlx::test` | 2 | changed (two IDs) |
| `control-plane/src/blob/tests.rs` | 201 | nextest (unit) | 6 | moved, one new test, one rewritten |
| `control-plane/src/blob/content.rs` | 125 | nextest (unit) | 1 | new |
| `control-plane/src/evidence/verify.rs` | 233 | nextest (unit) | 3 | new |
| `control-plane/src/health/storage.rs` | 266 | nextest (unit) | 2 | new |
| `control-plane/src/httpapi/tests.rs` | 286 | nextest (unit) | 8 | changed (three fixture lines) |
| `mise-tasks/check/chart-evidence.test.mjs` | 172 | `node --test` | 6 | new |
| `mise-tasks/check/api.test.mjs` | 157 | `node --test` | 5 | one new test |
| `mise-tasks/check/chart.test.mjs` | 432 | `node --test` | 13 | changed (DW-28) |
| `mise-tasks/check/chart-external.test.mjs` | 93 | `node --test` | 5 | changed (DW-28, DW-59) |
| `web/e2e/evidence.spec.ts` | 106 | Playwright | 2 | new |
| `web/e2e/object-store.spec.ts` | 151 | Playwright (`ci:e2e` only) | 1 | new |
| `web/e2e/durability.spec.ts` | 181 | Playwright (`ci:e2e` only) | 1 | changed (S3 helper) |

25 files, 91 tests. `control-plane/src/httpapi/tests.rs` is new in the review set: the story range changes it, and the first review did not list it.

Support files, read and not scored: `control-plane/tests/blackbox/{mod,database,evidence,s3_stub}.rs`, `mise-tasks/check/chart-render.mjs`, `web/e2e/cluster.ts`, `web/playwright.config.ts`, `.config/nextest.toml`, `okteto.yaml`.

### Test Scope

Test IDs and priority markers: none (the repository uses neither). Waits: no timer that orders steps; one bounded poll (`maintenance.rs:170`); `expect.poll` in the e2e specs; the month guard, which sleeps only near a UTC month change.

---

## Excluded From Review Set

None. Every test file that the story range adds or changes is in the review set.

---

## Context and Integration

### What the Context Said

The spec `spec-2-1-tamper-evident-evidence-ledger.md` holds AC 1 to AC 10, the `## AC-to-test` table and the findings of the first review. The context raised one finding against a test (AC 7, below) and one against the table (a wrong name). It lowered none.

### Fixes of the first review

| First-review item | State | Evidence |
| ----------------- | ----- | -------- |
| H2, month change (two findings) | fixed | `tests/blackbox/evidence.rs:129-138`; called first at `maintenance.rs:35`, `:98`, `:147`, `health_storage.rs:283`, `evidence_verification.rs:73`, `:107`. No other test compares a month that it reads with a month that the product reads |
| H1, timer in the bucket retry test | fixed | `src/blob/tests.rs:125-150`; without the retry wait in `blob/mod.rs` the assertion at `:140` fails |
| M7, four block levels | fixed | `evidence_ledger.rs:134-150` (`append_in_turns`) |
| M2, three `Entry` literals | fixed | `evidence_ledger.rs:54`, `:70`, `:203` use `..Entry::fact(..)` with the same values |
| Low, `CREATE` on schemas | fixed | `evidence_owner_guards.rs:204-214`, control at `:207` |
| Low, partition made by hand | fixed | `evidence_owner_guards.rs:106-151`, ledger and a history table, control at `:129` |
| Low, no Kubernetes client | fixed | `health_storage.rs:234`, `:272-276` |
| Low, back-dating write | fixed | `evidence_rights.rs:227`; the times are still asserted at `:241-245` |
| Low, unit test names | fixed | `src/health/storage.rs:245`, `:261` |
| Low, sign-out in `finally` | fixed | `web/e2e/evidence.spec.ts:58`, `:89-93` |
| Low, AC-to-test rows 7 and 10 | fixed in this review | Row 10 named the test before its rename; the reviewer corrected the name and the level of row 7 in the spec |

No fix removed or loosened an assertion.

### AC-to-test check (team policy)

| AC | A test exercises each clause | Can fail | Note |
| -- | ---------------------------- | -------- | ---- |
| 1 | yes | yes | `CREATE` on schemas is now denied by a test |
| 2 | yes | yes | |
| 3 | yes | yes | Guarded against the month change |
| 4 | yes | yes | Runs in `check:test-db` and CI (DW-67) |
| 5 | yes | yes | |
| 6 | yes | no | Fixture connection type only (DW-74, Story 2.2); no new evidence |
| 7 | yes | **in part** | The `seq` check and the `prev_hash` check fail only at the unit level, which is the cheapest level. **Open:** no assertion fails when entries after the first page are not verified |
| 8 | yes | yes | |
| 9 | yes | yes | `object-store.spec.ts` runs in `ci:e2e` only; not run in this stage |
| 10 | yes | yes | The value 80 of the default is pinned by the chart test only (recorded before) |

**Open finding, AC 7 (medium by team policy; no registry row, no deduction).** `control-plane/tests/evidence_verification.rs:231-232`:

```rust
let report = verify(&server, &auditor)?;
assert_eq!(report["status"], "intact", "{report}");
assert_eq!(report["entries"], 1005, "{report}");
```

The test `a_ledger_longer_than_one_page_verifies_and_a_stray_seq_breaks_it` makes 1,005 entries, which is two pages of `PAGE = 1000`. Its two stray cases (`:249-251`) are found by `STRAY_QUERY`, which reads no pages. A product change that stops after the first page keeps every assertion true (found by reading; no mutation was run):

- `status` stays `intact`: no entry of page one is broken (`src/evidence/mod.rs:49`).
- `entries` stays 1005: it is `count(*)`, not the number of verified entries (`src/evidence/verify.rs:160`).
- The other verification tests hold six or seven entries.

A changed entry at `seq` 1001 or later would then verify as `intact` in each ledger of real size, and no test would show it. The Build review rated "paging past 1,000 entries is not tested" as medium (Review Triage Log, row 1); this test was its patch.

**Smallest fix**: one case in the same test, after line 232. In a session with `session_replication_role = replica`, change one field of the entry with `seq` 1003. Assert `status` `broken` and `first_broken.seq` 1003. Restore the field before the stray cases.

Every test name in the table exists in the named file after the correction of row 10 (38 Rust names, 6 node titles, 3 Playwright titles).

### Runs in this review (commit `9ea8226c66bb`, change `vylvxnps`)

| Command | Result |
| ------- | ------ |
| `mise run check:test-rust` | 72 passed, 0 skipped |
| `mise run check:test-tasks` | 66 passed |
| `mise run check:test-db` | 56 passed, 0 skipped, 358 s; ten tests above 60 s, longest 134 s (`superuser_tamper_reports_the_first_broken_entry`) |
| `playwright test e2e/evidence.spec.ts` against `localhost:8080` (`mise run dev`, `readyz` 200, schema 8) | 2 passed |

The change `vylvxnps` holds test code only, so the deployment serves the product code that the tests exercise. Not run in this stage: `mise run check`, `object-store.spec.ts` and `durability.spec.ts` (`ci:e2e` only; the code review ran them on 2026-12-05), and `check:codeql`.

---

## Knowledge Base References

- `steps-c/criteria-registry.md`: the rows, severities and gates of every finding (read in full by the orchestrator and by each worker).
- `resources/knowledge/test-quality.md`: loaded by the four dimension workers.
- The other core fragments of step 1 were not loaded in this run; no finding cites them.

---

## Decision

**Recommendation**: Approve with Comments

**Rationale**: no CRITICAL or HIGH row fired. Three MEDIUM and three LOW rows remain; five of the six are in tests of earlier stories. The registry result alone does not ask for changes.

**Story verdict in the spec**: `test_review: 'changes-requested'`, because the AC 7 finding above is open at medium by the team policy. The computed recommendation is unchanged by it.

**Next**: Build adds the page-two case to `evidence_verification.rs` and fixes the two small items in the same pass (the M2 constant in `httpapi/tests.rs`, the L6 comment). Then this workflow runs again. Coverage decisions go to `trace` at the epic end.

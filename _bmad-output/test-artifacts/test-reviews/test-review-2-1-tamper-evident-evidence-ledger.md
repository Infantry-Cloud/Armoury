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
  - '.agents/skills/bmad-testarch-test-review/resources/knowledge/test-levels-framework.md'
---

# Test Quality Review: Story 2.1, tamper-evident evidence ledger

**Quality Score**: 74/100 (C - Acceptable)
**Raw Deduction Score**: 74/100
**Score Cap**: 79/100
**Score Override Rule**: Highest severity HIGH caps effective score at 79: min(raw deduction score 74, 79) = 74.
**Review Date**: 2026-12-05
**Review Scope**: directory (the 24 test files that the story range `38e55d6d25e8..ea774012ba7f` adds or changes)
**Reviewer**: TEA (Master Test Architect), unattended BMAD loop, stage `test-review`

---

Note: This review audits existing tests; it does not generate tests.
Coverage mapping and coverage gates are out of scope here. Use `trace` for coverage decisions.

## Executive Summary

**Overall Assessment**: Acceptable

**Recommendation**: Request Changes
**Verdict Rule**: Critical = 0 and High > 0 => Request Changes (3 High).

**Context Basis**: pr_diff

**Context Waivers Applied**: 0

**Execution Mode**: subagent

Model of the five subagents: `anthropic/claude-fable-5-2` (four dimension workers and one AC reviewer, fresh context, read-only).

### Key Strengths

✅ Every clause of AC 1 to AC 10 has a test, and each test can fail, except AC 6 (known, DW-74). The AC reviewer tried one product change for each clause and read the assertions that stop it.
✅ The tests assert stored values, not shapes: the 15 tamper cases assert `status`, `seq` and `id` and then restore the ledger; the rights tests check the catalogue and also run the statements; several tests carry a control case that shows that the check can fail.
✅ Isolation is strong: each database test makes its own database and logins, no module holds mutable state, and no test is skipped or focused.
✅ The levels are right: SQL rules at the database level, the binary as a black box, the chart by render, and only the NetworkPolicy and the PVC read at the e2e level.

### Key Weaknesses

❌ [H1] `control-plane/src/blob/tests.rs:127`: a 1500 ms timer in a thread orders the steps of the retry test (earlier Story 1.2 test, moved by this story).
❌ [H2] `control-plane/tests/maintenance.rs:49`: the month fixtures come from the live database clock; a UTC month change during a test fails it.
❌ [H2] `control-plane/tests/health_storage.rs:279`: the same month dependence in the partition warning test.
❌ [M7] `control-plane/tests/evidence_ledger.rs:142`: the body of the concurrent test has four block levels.
❌ [M2] `control-plane/tests/evidence_ledger.rs:52`: three full `Entry` literals, although `Entry::fact` exists.

### Advisory Observations

ℹ️ No test denies `CREATE` on the `evidence` schema to the application login. `GRANT ALL ON SCHEMA evidence` in `postgres/migrate.rs:205` passes every test (AC 1; `evidence_owner_guards.rs:152`).
ℹ️ No test runs the 0008 guard on a partition that exists before the upkeep run (`evidence_owner_guards.rs:36`).
ℹ️ No test runs the `client: None` branch of the volume read (`health_storage.rs:250`; both cases give a valid `KUBECONFIG`).
ℹ️ `evidence_rights.rs:228` accepts a refusal (42501) or an accepted write. The trigger always accepts, so a later refusal passes without notice.
ℹ️ `control-plane/tests/blackbox/mod.rs:363` (`closed_port`) picks a port by bind and release; a parallel test process can take it. Support file, not scored.
ℹ️ `web/e2e/evidence.spec.ts:84`: the sign-out is not in a `finally` block; a failed assertion leaves a session in the deployment.
ℹ️ `web/e2e/object-store.spec.ts:42`: the probe tries 15 closed targets one after the other (up to 75 s where the CNI drops packets).
ℹ️ AC-to-test table: row 7 does not list `evidence/verify.rs::tests::reports_a_gap_a_wrong_link_and_changed_content`, the only test that fails when the `seq` check or the `prev_hash` check is removed; rows 7 and 10 name `evidence.spec.ts` without the test title.

### Summary

The story's tests are strong where it matters for tamper evidence. No test is disabled, tautological or without assertions, and no acceptance criterion lacks a test that can fail. The three runs of this review passed: `mise run check:test-db` 55/55, `mise run check:test-rust` 71/71, `mise run check:test-tasks` 66/66, and `evidence.spec.ts` 2/2 against the `mise run dev` deployment.

The registry fired ten rows: three HIGH (two for the month dependence of the partition tests, one for a timer in an earlier test that this story moved), four MEDIUM and three LOW. The computed recommendation is Request Changes. The fixes are small and are test changes only. Two MEDIUM rows and two LOW rows are in Story 1.2 tests that this story renamed but did not write; they go to the deferred-work ledger (DW-79).

---

## Quality Criteria Assessment

| Criterion                            | Status         | Violations | Basis                                                            | Notes |
| ------------------------------------ | -------------- | ---------- | ---------------------------------------------------------------- | ----- |
| BDD Format (Given-When-Then)         | ⚠️ WARN        | 1          | Convention: bddNaming (8 of 8 sampled)                           | L5: `headroom_and_quantities` names two functions, not a behaviour |
| Test IDs                             | ✅ PASS (n/a)  | 0          | Convention: testIds (0 of 8 sampled)                             | The repository uses no such convention; no reviewed spec locates DOM elements |
| Priority Markers (P0/P1/P2/P3)       | ✅ PASS (n/a)  | 0          | Convention: priorityMarkers (0 of 8 sampled)                     | The repository uses no such convention |
| Disabled or Focused Tests            | ✅ PASS        | 0          | Absolute                                                         | The destructive e2e specs are left out of `mise run e2e` by configuration; `ci:e2e` runs them |
| Hard Waits (sleep, waitForTimeout)   | ❌ FAIL        | 1          | Absolute                                                         | H1: `blob/tests.rs:127`. Not H1: the bounded poll in `maintenance.rs:161`, `pg_sleep(0.005)` in `evidence_ledger.rs:149` |
| Determinism (no conditionals)        | ❌ FAIL        | 2          | Absolute + Applicability: the file builds a time-bounded value    | H2 twice (month change). H3 did not fire |
| Isolation (cleanup, no shared state) | ✅ PASS        | 0          | Absolute                                                         | C5 and H4 fired nowhere |
| Fixture Patterns                     | ⚠️ WARN        | 1          | Applicability: the file constructs domain payloads               | M2: `evidence_ledger.rs:52`; M5 gate closed |
| Data Factories                       | ⚠️ WARN        | 1          | Applicability: the file constructs domain payloads               | The same M2 finding (counted one time) |
| Network-First Pattern                | ✅ PASS (n/a)  | 0          | Applicability: the file navigates and then reads data            | The three e2e specs use the `request` fixture only |
| Playwright Utils Adoption            | ✅ PASS (n/a)  | 0          | Convention: playwrightUtils (0 of 8 sampled)                     | Rows M9 and L9 do not exist for this run: the package is not installed |
| Pact.js Utils Adoption               | ✅ PASS (n/a)  | 0          | Applicability: the file is a Pact artifact                       | No Pact artifact; the package is not installed |
| Explicit Assertions                  | ✅ PASS        | 0          | Absolute + Applicability                                         | C3, C4, H10 and M6 fired nowhere |
| Test Length (≤1000 lines)            | ✅ PASS        | 432        | Absolute                                                         | Largest file: `chart.test.mjs` (432 lines) |
| Test Duration (≤1.5 min)             | ⚠️ WARN        | 4 slow     | Absolute                                                         | No row fired. Measured: four database tests ran longer than 60 s under 55 parallel tests (longest 102 s) |
| Flakiness Patterns                   | ❌ FAIL        | 3          | Absolute + Applicability                                         | H1 and H2 above |

Rows outside the table: M3 twice (multi-concern test), M7 one time (nesting), L6 twice (magic value).

**Total Violations**: 0 Critical, 3 High, 4 Medium, 3 Low

**Convention Baseline**: 8 test files sampled outside the review set

Corpus: 59 test files outside the review set, the closest 40 scanned, 8 read (`control-plane/tests/{grants,preferences,val_3_age}.rs`, `mise-tasks/check/{lob,workflows}.test.mjs`, `web/e2e/shell.spec.ts`, `mise-tasks/cluster-context.test.mjs`, `mise-tasks/ci/publish.test.mjs`). `networkFirst`: 1 of 8 (emerging); `fixtures`: 4 of 8 (established); `dataFactories`: 0 of 8 (absent); `assertionStyle`: 8 of 8 (established, one dialect in each file).

playwright-utils: `tea_use_playwright_utils` is true and the package is not installed. Run the `framework` workflow if the project wants these utilities; no deduction.

---

## Quality Score Breakdown

```text
Starting Score:          100
Critical Violations:     -0 × 10 = -0
High Violations:         -3 × 5 = -15
Medium Violations:       -4 × 2 = -8
Low Violations:          -3 × 1 = -3

Bonus Points:
  Excellent BDD:         +0
  Comprehensive Fixtures: +0
  Data Factories:        +0
  Network-First:         +0
  Perfect Isolation:     +0
  All Test IDs:          +0
                         --------
Total Bonus:             +0

Raw Deduction Score:     74/100
Score Cap:               79/100 (HIGH)
Effective Score:         74/100
Grade:                   C
```

Dimension scores from the workers (information only): determinism 70, isolation 80, maintainability 74, performance 100.

### Orchestrator ruling on M4

The isolation worker fired M4 (ungrouped suite) on four `node:test` files. The maintainability worker did not, and both asked for a ruling. The row fires when a file has three or more tests without a group, "so failures print without a subject". Measured on Node 26.13.1 with the reporter that `check:test-tasks` uses: a failure prints `test at <file>:<line>:<col>` and then the test name. nextest prints `armoury::<file> <test>`. The file is the printed subject, so the predicate is false and M4 does not fire. The four entries are not in the ledger. With them the score is 66.

---

## Critical Issues (Must Fix)

No critical issue. No test is disabled, focused, tautological, without assertions or unreachable.

---

## Recommendations (Should Fix)

### 1. A UTC month change fails the partition tests

**Severity**: P1 (High)
**Location**: `control-plane/tests/maintenance.rs:49`, `control-plane/tests/health_storage.rs:279`
**Row**: H2 (two findings)
**Provenance**: introduced
**Criterion**: Determinism

**Issue Description**:
`months_covered`, `drop_months` and `month_start` (`tests/blackbox/evidence.rs:128`) take the month from `now()`. The product takes it from its own clock later: `armoury migrate` and `armoury maintain` run as the owner login, which cannot set `armoury.clock`, and the health query reads `now() + interval '1 month'` (`src/health/storage.rs:26`). When the UTC month changes between the two reads, the expected months are one month off. The same holds for `evidence_verification.rs:116` (`created >= dropped.len()`) and `evidence_verification.rs:92` (`partitions == 2`).

**Current Code**:

```rust
let dropped = drop_months(&mut sql, table, 1).await?;
assert!(dropped.len() >= 3, "{table}: dropped {dropped:?}");
assert_eq!(months_covered(&mut sql, table).await?, [0], "{table}");
```

**Recommended Improvement** (a sketch, not run):
One helper in `tests/blackbox/evidence.rs`, called first in each month-relative test. It reads the database clock and, when the next UTC month starts in less than 10 minutes, waits until it has started.

```rust
/// Waits past a UTC month change that is closer than 10 minutes: the tests compare months with the product's clock.
pub async fn clear_of_month_change(connection: &mut PgConnection) -> sqlx::Result<()> {
    query("SELECT pg_sleep(CASE WHEN left_s < 600 THEN left_s + 1 ELSE 0 END) FROM (SELECT extract(epoch FROM \
           date_trunc('month', now() AT TIME ZONE 'UTC') + interval '1 month' - (now() AT TIME ZONE 'UTC')) AS left_s) AS t")
        .execute(connection).await?;
    Ok(())
}
```

**Benefits**: the tests give the same result at every time of the month; no product change. The wait runs in at most one CI run per month.

**Priority**: the window is the run time of the test (40 s to 100 s) one time per month, so the failure is rare. The code review recorded it as low. The registry row is HIGH and context cannot lower it.

### 2. A timer orders the steps of the bucket retry test

**Severity**: P1 (High)
**Location**: `control-plane/src/blob/tests.rs:127`
**Row**: H1
**Provenance**: pre_existing (Story 1.2 test; this story moved it from `blob/mod.rs` without a change)
**Criterion**: Hard Waits

**Issue Description**:
The store "starts" when a thread has slept for 1500 ms and binds a port that `closed_address()` released. The assertion `started.elapsed() >= 1 s` holds only when the timer wins. A parallel test process can take the released port before the late bind.

**Current Code**:

```rust
let late = std::thread::spawn(move || {
    std::thread::sleep(Duration::from_millis(1500));
    answer(TcpListener::bind(addr).expect("bind late"), vec![200])
});
```

**Recommended Improvement**:
Bind the listener first. Let the stub close the first connection without an answer and answer 200 to the second one (the pattern of `tests/migrate.rs` `migrate_retries_then_names_the_host`). Assert the number of connections and `seen.len() == 1`.

**Benefits**: no timer, no second bind of a released port, and the test still proves the retry.

### 3. The concurrent test body has four block levels

**Severity**: P2 (Medium)
**Location**: `control-plane/tests/evidence_ledger.rs:142`
**Row**: M7
**Provenance**: introduced
**Criterion**: Maintainability

**Issue Description**: `for worker` → `async move` → `for number` → `if number % 2 == 0`.

**Recommended Improvement**: move the loop of one worker into a named function, for example `async fn append_in_turns(connection: PgConnection, worker: usize) -> sqlx::Result<()>`, and call `workers.spawn(append_in_turns(connection, worker))`.

### 4. Three full `Entry` literals where `Entry::fact` exists

**Severity**: P2 (Medium)
**Location**: `control-plane/tests/evidence_ledger.rs:52` (also `:69` and `:200`)
**Row**: M2
**Provenance**: introduced
**Criterion**: Fixture Patterns, Data Factories

**Recommended Improvement**: use struct update over the factory, as `evidence_verification.rs:38-53` does. Line 52 becomes `Entry { entry_type: "triage.decision", actor: "user:bootstrap-admin", ..Entry::fact(subject, decision.clone()) }`.

### 5. Two Story 1.2 tests assert several unrelated subjects

**Severity**: P2 (Medium)
**Location**: `mise-tasks/check/chart.test.mjs:79`, `control-plane/tests/migrate.rs:53`
**Row**: M3 (two findings)
**Provenance**: pre_existing (Story 1.2 tests; this story removed the `VAL-n` prefix only)
**Criterion**: Maintainability

**Issue Description**: `bundled install separates the logins and pins every image` asserts image pins, Secrets, hook annotations, probe paths, a SeaweedFS flag and claim sizes. `migrate_prepares_the_database_once` asserts the catalogue, the bucket, the rights of the application login, the output and the second run.

**Recommended Improvement**: split each test by subject. For `migrate.rs` each new test costs one more `armoury migrate` run (10 s to 40 s), so the split is a cost decision. Recorded as DW-79.

### 6. Low findings

- **L5**, `control-plane/src/health/storage.rs:245` (introduced): `headroom_and_quantities` is not a behaviour sentence. Rename it, or split it into the parser cases and the used-share cases.
- **L6**, `mise-tasks/check/api.test.mjs:68` (pre_existing): the floor `9` has no name and no comment.
- **L6**, `mise-tasks/check/chart-external.test.mjs:89` (pre_existing): the floor `4` has no name and no comment.

---

## Best Practices Found

### 1. A check that proves that it can fail

**Location**: `control-plane/tests/evidence_coverage.rs:90`
**Pattern**: control case

The coverage test adds two tables, reads both in the "uncovered" list, then gives one a marker and the other a history table, and then turns the trigger off again. `no_credential_reaches_ledger_or_history` (`:215`) and `unchanged_write_creates_no_version` (`evidence_history.rs:221`) do the same. Use this pattern for every "nothing found" assertion.

### 2. Rights are checked two ways

**Location**: `control-plane/tests/evidence_rights.rs:39`
**Pattern**: catalogue check and attempt

The UPDATE and DELETE attempts alone cannot tell a missing grant from the `append_only` trigger (both give 42501). The catalogue check (`has_table_privilege`, parent and every partition) closes that gap.

### 3. Tamper cases restore and verify again

**Location**: `control-plane/tests/evidence_verification.rs:193`
**Pattern**: case table with a reset

Each of the 15 cases asserts that its statement changed a row, asserts the first broken `seq` and `id`, restores the copy and asserts `intact`. A case cannot pass because an earlier case left the ledger broken.

---

## Test File Analysis

### File Metadata

| File | Lines | Runner | Tests | Provenance |
| ---- | ----- | ------ | ----- | ---------- |
| `control-plane/tests/evidence_ledger.rs` | 297 | nextest, `sqlx::test` | 4 | new |
| `control-plane/tests/evidence_rights.rs` | 253 | nextest, `sqlx::test` | 3 | new |
| `control-plane/tests/evidence_owner_guards.rs` | 168 | nextest, `sqlx::test` | 2 | new |
| `control-plane/tests/evidence_history.rs` | 296 | nextest, `sqlx::test` | 4 | new |
| `control-plane/tests/evidence_history_table.rs` | 143 | nextest, `sqlx::test` | 2 | new |
| `control-plane/tests/evidence_coverage.rs` | 235 | nextest, `sqlx::test` | 2 | new |
| `control-plane/tests/evidence_verification.rs` | 249 | nextest, `sqlx::test` | 4 | new |
| `control-plane/tests/maintenance.rs` | 175 | nextest, `sqlx::test` | 3 | new |
| `control-plane/tests/health_storage.rs` | 330 | nextest, `sqlx::test` | 5 | new |
| `control-plane/tests/store_check.rs` | 99 | nextest (no database) | 2 | new |
| `control-plane/tests/migrate.rs` | 272 | nextest, `sqlx::test` | 3 | changed (DW-28) |
| `control-plane/tests/queue.rs` | 115 | nextest, `sqlx::test` | 1 | changed (DW-28) |
| `control-plane/tests/roles.rs` | 272 | nextest, `sqlx::test` | 2 | changed (two IDs) |
| `control-plane/src/blob/tests.rs` | 192 | nextest (unit) | 6 | moved, one new test |
| `control-plane/src/blob/content.rs` | 125 | nextest (unit) | 1 | new |
| `control-plane/src/evidence/verify.rs` | 233 | nextest (unit) | 3 | new |
| `control-plane/src/health/storage.rs` | 262 | nextest (unit) | 1 | new |
| `mise-tasks/check/chart-evidence.test.mjs` | 172 | `node --test` | 6 | new |
| `mise-tasks/check/api.test.mjs` | 157 | `node --test` | 5 | one new test |
| `mise-tasks/check/chart.test.mjs` | 432 | `node --test` | 13 | changed (DW-28) |
| `mise-tasks/check/chart-external.test.mjs` | 93 | `node --test` | 5 | changed (DW-28, DW-59) |
| `web/e2e/evidence.spec.ts` | 97 | Playwright | 2 | new |
| `web/e2e/object-store.spec.ts` | 151 | Playwright (`ci:e2e` only) | 1 | new |
| `web/e2e/durability.spec.ts` | 181 | Playwright (`ci:e2e` only) | 1 | changed (S3 helper) |

Support files, read and not scored: `control-plane/tests/blackbox/{mod,database,evidence,s3_stub}.rs`, `mise-tasks/check/chart-render.mjs`, `web/e2e/cluster.ts`, `web/playwright.config.ts`, `.config/nextest.toml`, `okteto.yaml`.

### Test Scope

Test IDs and priority markers: none (the repository uses neither). Waits: one timer (H1), one bounded poll, `expect.poll` in the e2e specs.

---

## Excluded From Review Set

None. Every test file that the story range adds or changes is in the review set.

---

## Context and Integration

### What the Context Said

The spec `spec-2-1-tamper-evident-evidence-ledger.md` holds AC 1 to AC 10 and the `## AC-to-test` table. The context raised no finding against a test. It did not lower one: the spec records the month change as an accepted low risk, and H2 still fired.

### AC-to-test check (team policy)

| AC | A test exercises each clause | Can fail | Note |
| -- | ---------------------------- | -------- | ---- |
| 1 | yes | yes | "Owns nothing" is read at one moment; `CREATE` on the `evidence` schema is not denied by a test (low) |
| 2 | yes | yes | The key `valid_to` is pinned by the dropped-month test |
| 3 | yes | yes | Month change: H2. The 0008 guard on older partitions has no test (low) |
| 4 | yes | yes | Runs in `check:test-db` and CI (DW-67) |
| 5 | yes | yes | Test clock; a control shows that the current rows differ |
| 6 | yes | no | Fixture connection type only: the test writes the rows itself (DW-74, Story 2.2) |
| 7 | yes | yes | 15 tamper cases, paging, time zone, known answer |
| 8 | yes | yes | |
| 9 | yes | yes | The README test checks four port numbers, not the reasons (documentation) |
| 10 | yes | yes | The PVC read is tested at the e2e level only; the `client: None` branch has no test (low) |

Every test name in the table exists in the named file (35 Rust names, 7 node and Playwright titles). The Result column is true for this revision: see the runs below.

### Runs in this review (commit `ea774012ba7f`)

| Command | Result |
| ------- | ------ |
| `mise run check:test-db` | 55 passed, 0 skipped, 336 s; four tests above 60 s |
| `mise run check:test-rust` | 71 passed, 0 skipped |
| `mise run check:test-tasks` | 66 passed |
| `playwright test e2e/evidence.spec.ts` against `localhost:8080` (`mise run dev`, `readyz` 200, schema 8) | 2 passed |

Not run in this stage: `object-store.spec.ts` and `durability.spec.ts` (`ci:e2e` only; the code review ran them on 2026-12-05).

---

## Decision

**Recommendation**: Request Changes

**Rationale**: three HIGH rows fired. Two are the month dependence of this story's partition tests; one is a timer in an earlier test that this story moved. Each fix is a small test change. Story verdict in the spec: `test_review: 'changes-requested'`.

**Next**: Build fixes the open findings in `### Test Review Findings` of the spec; then this workflow runs again. Coverage decisions go to `trace` at the epic end.

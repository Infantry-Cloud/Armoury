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
  - '.agents/skills/bmad-testarch-test-review/resources/knowledge/timing-debugging.md'
---

# Test Quality Review: Story 2.1, tamper-evident evidence ledger (third review)

**Quality Score**: 89/100 (B - Good)
**Raw Deduction Score**: 99/100
**Score Cap**: 89/100
**Score Override Rule**: Highest severity MEDIUM caps effective score at 89: min(raw deduction score 99, 89) = 89.
**Review Date**: 2026-12-05
**Review Scope**: directory (the 25 test files that the story range `38e55d6d25e8..a54c72c3ace6` adds or changes)
**Reviewer**: TEA (Master Test Architect), unattended BMAD loop, stage `test-review`

---

Note: This review audits existing tests; it does not generate tests.
Coverage mapping and coverage gates are out of scope here. Use `trace` for coverage decisions.

This is the third review of the story. The first review (tip `ea774012ba7f`, 74/100, Request Changes) and the second review (tip `9ea8226c66bb`, 89/100, story verdict `changes-requested`) are in the history of this file (changes `knwoxpyu` and `kmsqwsvn`). The developer agent fixed the findings of the second review in the change `zswzzomw`.

## Executive Summary

**Overall Assessment**: Good

**Recommendation**: Approve with Comments
**Verdict Rule**: No Critical or High, effective score >= 70, and findings remain => Approve with Comments.

**Story verdict (team policy, not a part of the computed recommendation)**: `test_review: 'passed'`. No high or medium finding is open for this story. The two MEDIUM rows that fired are in Story 1.2 tests and have the ledger entry DW-79. The check against the acceptance criteria found five low items (DW-80).

**Context Basis**: pr_diff

**Context Waivers Applied**: 0

**Execution Mode**: subagent

Model of the six subagents: `anthropic/claude-fable-5-2` (four dimension workers and two AC reviewers, fresh context, read-only).

### Key Strengths

✅ The open finding of the second review is fixed. The page test of AC 7 changes the entry with `seq` 1003 and expects `broken` at 1003. A verification that stops after the first page fails at `evidence_verification.rs:248`.
✅ Every fix of the second review is in place, and no fix removed or loosened an assertion. The AC reviewer compared each fix with the diff `04fc9f23e8d1..a54c72c3ace6`.
✅ Each tamper case restores the ledger and asserts `intact` before the next case, so one case cannot hide the next.
✅ Negative assertions have controls: the `CREATE` query must find the owner's schema, a partition made by hand must accept `TRUNCATE` before the upkeep runs, and the probe Pod must reach a control target.
✅ Isolation is strong: each database test has its own database and logins, no module holds mutable state, and no test is skipped or focused.

### Key Weaknesses

❌ [M3] `mise-tasks/check/chart.test.mjs:79`: one test asserts six unrelated subjects (Story 1.2 test, DW-79).
❌ [M3] `control-plane/tests/migrate.rs:53`: one test asserts five unrelated subjects (Story 1.2 test, DW-79).
❌ [L6] `mise-tasks/check/api.test.mjs:68`: the floor `9` has no name and no comment (DW-79).
❌ [L6] `mise-tasks/check/chart-external.test.mjs:89`: the floor `4` has no name and no comment (DW-79).

### Advisory Observations

ℹ️ AC 7, no registry row: the link across a page boundary is shown only because the chain must start at `seq` 1 with the genesis hash. See "AC-to-test check", item 1 (DW-80, and a note in DW-72).
ℹ️ AC 7, no registry row: no test has a stray row and a chain break together, so the rule "the lower `seq` is the first broken entry" (`src/evidence/verify.rs:148-152`) has no assertion. See item 2.
ℹ️ AC 9, no registry row: the helper `ports()` (`mise-tasks/check/chart-render.mjs:83`) drops `endPort`, and the ingress test does not pin the list of sources. See item 3.
ℹ️ AC 3, no registry row: the CronJob test does not assert that the job is not suspended, and a warning limit below one month passes the partition test on some dates. See items 4 and 5.
ℹ️ `control-plane/tests/blackbox/mod.rs:143` and `:363` (support code): `serve()` takes a port by bind and release, and the child binds it later. nextest runs each test in its own process, so another test can take the port in the gap. The chance is small and was not measured. See item 6.
ℹ️ `web/e2e/evidence.spec.ts:46`: the address limit admits 20 sign-ins in 15 minutes, and one `mise run e2e` run makes 10. A third full run inside 15 minutes against one deployment gets 429. This is run frequency, not test order, so H4 did not fire.
ℹ️ `control-plane/tests/health_storage.rs:268`: the 20 s upper bound fails on a runner that needs 20 s for one health request. The 2 s lower bound cannot fail at random.
ℹ️ Measured duration: three database tests ran longer than 60 s under 56 parallel tests, and `superuser_tamper_reports_the_first_broken_entry` took 110 s (the knowledge base asks for less than 90 s). No registry row covers it.
ℹ️ Small items without a registry row: `maintenance.rs:135` writes the statement of the constant `UPKEEP` again; `durability.spec.ts` does not sign out; `chart-external.test.mjs:8-22` keeps its own finders (DW-59).

### Summary

The second review left one medium finding open for this story: the page test of AC 7 could pass when verification stops after the first 1,000 entries. The change `zswzzomw` adds a case that changes an entry on the second page. The AC reviewer traced a verification that stops after one page through the test, and the assertion at line 248 fails. The Build stage also ran that mutation (spec Change Log).

The four runs of this review passed on `a54c72c3ace6`: `mise run check:test-rust` 72/72, `mise run check:test-tasks` 66/66, `mise run check:test-db` 56/56, and `evidence.spec.ts` 2/2 against the `mise run dev` deployment.

The registry fired four rows: two MEDIUM and two LOW. All four are in Story 1.2 tests and are recorded as DW-79. No row fired in a test of this story. The two AC reviewers found no high or medium item and five low items, all by reading. The computed recommendation is Approve with Comments, and the story verdict is `passed`.

---

## Quality Criteria Assessment

| Criterion                            | Status         | Violations | Basis                                                            | Notes |
| ------------------------------------ | -------------- | ---------- | ---------------------------------------------------------------- | ----- |
| BDD Format (Given-When-Then)         | ✅ PASS        | 0          | Convention: bddNaming (8 of 8 sampled)                           | L5 fired nowhere; all 91 names state behaviour |
| Test IDs                             | ✅ PASS (n/a)  | 0          | Convention: testIds (0 of 8 sampled)                             | The repository uses no such convention; no reviewed spec locates DOM elements |
| Priority Markers (P0/P1/P2/P3)       | ✅ PASS (n/a)  | 0          | Convention: priorityMarkers (0 of 8 sampled)                     | The repository uses no such convention |
| Disabled or Focused Tests            | ✅ PASS        | 0          | Absolute                                                         | The destructive e2e specs are left out of `mise run e2e` by configuration; `ci:e2e` runs them |
| Hard Waits (sleep, waitForTimeout)   | ✅ PASS        | 0          | Absolute                                                         | Not H1: the bounded poll in `maintenance.rs:170`, `pg_sleep(0.005)` in `evidence_ledger.rs:144`, the month guard |
| Determinism (no conditionals)        | ✅ PASS        | 0          | Absolute + Applicability: the file builds a time-bounded value    | H2 and H3 did not fire; see the rulings below |
| Isolation (cleanup, no shared state) | ✅ PASS        | 0          | Absolute                                                         | C5 and H4 fired nowhere; the sign-in window is advisory |
| Fixture Patterns                     | ✅ PASS        | 0          | Applicability: the file constructs domain payloads               | M2 fired nowhere (the `WRONG_SIGN_IN` constant fixed the earlier finding); M5 gate closed |
| Data Factories                       | ✅ PASS        | 0          | Applicability: the file constructs domain payloads               | M2 fired nowhere |
| Network-First Pattern                | ✅ PASS (n/a)  | 0          | Applicability: the file navigates and then reads data            | The three e2e specs use the `request` fixture only |
| Playwright Utils Adoption            | ✅ PASS (n/a)  | 0          | Convention: playwrightUtils (0 of 8 sampled)                     | Rows M9 and L9 do not exist for this run: the package is not installed |
| Pact.js Utils Adoption               | ✅ PASS (n/a)  | 0          | Applicability: the file is a Pact artifact                       | No Pact artifact; the package is not installed |
| Explicit Assertions                  | ✅ PASS        | 0          | Absolute + Applicability                                         | C3, C4, H10 and M6 fired nowhere |
| Test Length (≤1000 lines)            | ✅ PASS        | 0          | Absolute                                                         | Largest file: `chart.test.mjs` (432 lines) |
| Test Duration (≤1.5 min)             | ✅ PASS        | 0          | Absolute                                                         | No row fired. Measured under 56 parallel database tests: three tests above 60 s, longest 110 s |
| Flakiness Patterns                   | ✅ PASS        | 0          | Absolute + Applicability                                         | H1, H2, H3, H4, M1 and M6 fired nowhere |

Rows outside the table: M3 twice (multi-concern test), L6 twice (magic value).

**Total Violations**: 0 Critical, 0 High, 2 Medium, 2 Low

**Convention Baseline**: 8 test files sampled outside the review set

Corpus: 60 test files outside the review set (measured with a file list for this run; the earlier reviews counted 59), the closest 40 scanned, 8 read. The sampled list is the list of the two earlier reviews, so that the three runs compare: `control-plane/tests/{grants,preferences,val_3_age}.rs`, `mise-tasks/check/{lob,workflows}.test.mjs`, `web/e2e/shell.spec.ts`, `mise-tasks/cluster-context.test.mjs`, `mise-tasks/ci/publish.test.mjs`. Each count comes from a search of these files in this run. `networkFirst`: 1 of 8 (emerging); `fixtures`: 6 of 8 (established; the earlier reviews counted 4, and no row depends on this key); `dataFactories`: 0 of 8 (absent); `assertionStyle`: 8 of 8 (established, one dialect in each file).

playwright-utils: `tea_use_playwright_utils` is true and the package is not installed. Run the `framework` workflow if the project wants these utilities; no deduction.

---

## Quality Score Breakdown

```text
Starting Score:          100
Critical Violations:     -0 × 10 = -0
High Violations:         -0 × 5 = -0
Medium Violations:       -2 × 2 = -4
Low Violations:          -2 × 1 = -2

Bonus Points:
  Excellent BDD:         +5
  Comprehensive Fixtures: +0
  Data Factories:        +0
  Network-First:         +0
  Perfect Isolation:     +0
  All Test IDs:          +0
                         --------
Total Bonus:             +5

Raw Deduction Score:     99/100
Score Cap:               89/100 (MEDIUM)
Effective Score:         89/100
Grade:                   B
```

Dimension scores from the workers (information only): determinism 100, isolation 100, maintainability 86, performance 100.

### Orchestrator rulings

The workers gave three rows to the orchestrator for a ruling. Each ruling is the same as in the two earlier reviews, and no worker had new evidence against it.

- **H2 on the month-relative tests: not fired.** Six tests read the live database clock (`maintenance.rs:35`, `:98`, `:147`, `health_storage.rs:284`, `evidence_verification.rs:73`, `:107`). Each one calls `clear_of_month_change` first, which waits past a UTC month change closer than 600 s, so the test and the product read the same month. The determinism worker also traced the five unguarded uses of `month_start` (`evidence_history.rs:44`, `:141`, `:254`, `evidence_rights.rs:189`, `evidence_owner_guards.rs:114`): each value is read one time and drives the superuser test clock or a partition six months ahead, so a month change does not change the result.
- **H3 on case-table values: not fired** (`health_storage.rs:214` and `:218`, `migrate.rs:257`, `httpapi/tests.rs:193` and `:278`, `chart.test.mjs:179`, `chart-evidence.test.mjs:111`, `chart-external.test.mjs:81`, `roles.rs:149`). The condition is a column of the test's own case table or a constant, so each run asserts the same things. A literal reading of the row fires it in seven files; the row's purpose is a result that can differ between runs.
- **M4: not fired** on the four `node:test` files and the Rust files. The predicate needs failures that print without a subject. A measured failure of `node --test` prints the file, the line and the test name, and nextest prints the test binary with the test name (first review).
- **H4 on the shared sign-in window: not fired.** No order of the tests in one run changes a result. The limit is reached only by three full runs inside 15 minutes (advisory).
- **Bonus "Excellent BDD": awarded.** L5 fired in no reviewed file. No other bonus criterion holds across every file.

---

## Critical Issues (Must Fix)

No critical issue. No test is disabled, focused, tautological, without assertions or unreachable.

---

## Recommendations (Should Fix)

### 1. Two Story 1.2 tests assert several unrelated subjects

**Severity**: P2 (Medium)
**Location**: `mise-tasks/check/chart.test.mjs:79`, `control-plane/tests/migrate.rs:53`
**Row**: M3 (two findings)
**Provenance**: pre_existing (Story 1.2 tests; this story removed the `VAL-n` prefix only)
**Criterion**: Maintainability

**Issue Description**: unchanged from the first and second reviews. `bundled install separates the logins and pins every image` asserts image pins (83-87), Secrets (90-103), hook annotations (106-108), probe paths (110-112), a SeaweedFS flag (114-115) and claim sizes (117-121). `migrate_prepares_the_database_once` asserts the catalogue (61-78), the bucket (79-83), the rights of the application login (85-119), the second run (121-132) and the output (134-146).

**Recommended Improvement**: split each test by subject. Recorded as DW-79 (open); not open for this story.

### 2. Two floors have no name

**Severity**: P3 (Low)
**Location**: `mise-tasks/check/api.test.mjs:68`, `mise-tasks/check/chart-external.test.mjs:89`
**Row**: L6 (two findings)
**Provenance**: pre_existing (DW-79)
**Criterion**: Maintainability

**Recommended Improvement**: one comment or one named constant for the floor `9` and for the floor `4`.

---

## Best Practices Found

### 1. A tamper on the far side of a boundary

**Location**: `control-plane/tests/evidence_verification.rs:237-254`
**Pattern**: put the changed input where a short loop does not reach

The ledger has 1,005 entries and the product reads pages of 1,000. The test changes `seq` 1003, expects `broken` at 1003, restores the subject and expects `intact`. The restore is exact, because the hash covers the subject.

### 2. A control for each "nothing found" assertion

**Location**: `control-plane/tests/evidence_owner_guards.rs:204`, `web/e2e/object-store.spec.ts:143`
**Pattern**: positive control

The query that lists the schemas in which a role may create objects must find `evidence` for the owner login. The probe Pod must reach a control target before `closed` counts as the effect of the policy.

### 3. A soft assertion in `finally` that keeps the first failure and no secret

**Location**: `web/e2e/evidence.spec.ts:89-97`
**Pattern**: checked clean-up

The sign-out asserts the status 204 with `expect.soft`, so it never hides the first failure. A network error gives only its first line, because the call log holds the session cookie.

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
| `control-plane/tests/evidence_verification.rs` | 276 | nextest, `sqlx::test` | 4 | new; changed in `zswzzomw` |
| `control-plane/tests/maintenance.rs` | 178 | nextest, `sqlx::test` | 3 | new |
| `control-plane/tests/health_storage.rs` | 344 | nextest, `sqlx::test` | 5 | new; changed in `zswzzomw` |
| `control-plane/tests/store_check.rs` | 99 | nextest (no database) | 2 | new |
| `control-plane/tests/migrate.rs` | 272 | nextest, `sqlx::test` | 3 | changed (DW-28) |
| `control-plane/tests/queue.rs` | 115 | nextest, `sqlx::test` | 1 | changed (DW-28) |
| `control-plane/tests/roles.rs` | 272 | nextest, `sqlx::test` | 2 | changed (two IDs) |
| `control-plane/src/blob/tests.rs` | 201 | nextest (unit) | 6 | moved, one new test, one rewritten |
| `control-plane/src/blob/content.rs` | 125 | nextest (unit) | 1 | new |
| `control-plane/src/evidence/verify.rs` | 234 | nextest (unit) | 3 | new |
| `control-plane/src/health/storage.rs` | 266 | nextest (unit) | 2 | new |
| `control-plane/src/httpapi/tests.rs` | 289 | nextest (unit) | 8 | changed (fixture lines, `WRONG_SIGN_IN`) |
| `mise-tasks/check/chart-evidence.test.mjs` | 172 | `node --test` | 6 | new |
| `mise-tasks/check/api.test.mjs` | 157 | `node --test` | 5 | one new test |
| `mise-tasks/check/chart.test.mjs` | 432 | `node --test` | 13 | changed (DW-28) |
| `mise-tasks/check/chart-external.test.mjs` | 93 | `node --test` | 5 | changed (DW-28, DW-59) |
| `web/e2e/evidence.spec.ts` | 110 | Playwright | 2 | new; changed in `zswzzomw` |
| `web/e2e/object-store.spec.ts` | 151 | Playwright (`ci:e2e` only) | 1 | new |
| `web/e2e/durability.spec.ts` | 181 | Playwright (`ci:e2e` only) | 1 | changed (S3 helper) |

25 files, 91 tests. The review set is the set of the second review.

Support files, read and not scored: `control-plane/tests/blackbox/{mod,database,evidence,s3_stub}.rs`, `mise-tasks/check/chart-render.mjs`, `web/e2e/cluster.ts`, `web/playwright.config.ts`, `.config/nextest.toml`.

### Test Scope

Test IDs and priority markers: none (the repository uses neither). Waits: no timer that orders steps; one bounded poll (`maintenance.rs:170`); `expect.poll` in the e2e specs; the month guard, which sleeps only near a UTC month change.

---

## Excluded From Review Set

None. Every test file that the story range adds or changes is in the review set.

---

## Context and Integration

### What the Context Said

The spec `spec-2-1-tamper-evident-evidence-ledger.md` holds AC 1 to AC 10, the `## AC-to-test` table and the findings of the two earlier reviews. The context raised five low items against tests (below). It lowered none.

### Fixes of the second review

| Second-review item | State | Evidence |
| ------------------ | ----- | -------- |
| AC 7, the page test (medium) | fixed | `evidence_verification.rs:237-254`. A loop that stops after page one keeps `:234-235` true and fails at `:248` |
| M2, sign-in body three times | fixed | `httpapi/tests.rs:18` (`WRONG_SIGN_IN`), used at `:206`, `:209`, `:261`, `:277`; statuses and codes unchanged |
| L6, floor `3` | fixed | `evidence_verification.rs:122-125`; the condition `>= 3` is unchanged |
| Low, sign-out drops the cause | fixed | `web/e2e/evidence.spec.ts:89-97`; 204 is the answer of `deleteCurrentSession` (`api/openapi.yaml:152-158`) |
| Low, 10 s upper bound | fixed | `health_storage.rs:267-271`: 20 s; the lower bound `waits` is kept |
| Build review row 60, `PAGE` | fixed | `src/evidence/verify.rs:14`: a `NOTE:` names the page test (comment only) |

No fix removed or loosened an assertion.

The page case, checked by reading: the tamper runs on the superuser connection with `session_replication_role = replica`, so the `append_only` row trigger does not fire and the row changes. The fixture writes `'entry:' || n` as the subject, so the restore to `entry:1003` is exact, and `:254` shows it. Both stray statements set the session role themselves, so the setting does not change what they show.

### AC-to-test check (team policy)

| AC | A test exercises each clause | Can fail | Note |
| -- | ---------------------------- | -------- | ---- |
| 1 | yes | yes | The catalogue check on the table, the columns and each partition is the assertion that fails for a wrong grant |
| 2 | yes | yes | The product grant path is shown by `migrate_gives_the_application_login_only_reads_of_a_new_history_table` |
| 3 | yes | yes | Low items 4 and 5 |
| 4 | yes | yes | Runs in `check:test-db` and CI (DW-67) |
| 5 | yes | yes | |
| 6 | yes | no | Fixture connection type only (DW-74, Story 2.2); no new evidence |
| 7 | yes | yes | The second-page clause can fail now. Low items 1 and 2 |
| 8 | yes | yes | |
| 9 | yes | yes | `object-store.spec.ts` runs in `ci:e2e` only; not run in this stage. Low item 3 |
| 10 | yes | yes | The value 80 of the default is pinned by the chart test only (recorded before) |

Every test name in the table exists in the named file: the two AC reviewers checked rows 1 to 6 (24 Rust names and one node title) and rows 7 to 10 with a search.

**Low items (no registry row, no deduction, not open for the verdict; DW-80).** Each was found by reading; no mutation was run.

1. **The link across a page boundary is shown by accident** (`control-plane/tests/evidence_verification.rs:237-254`, `src/evidence/verify.rs:92-94`). A verification that checks each page alone, and takes the expected `seq` and `prev_hash` of a page's first entry from that entry, passes every test. A plain reset of `previous` at a page start fails `:234` today, but only because `check(None)` requires `seq` 1 and the genesis hash. The anchor of DW-72 (Story 9.7) changes that rule, and then the plain mistake passes too. Smallest fix: make the second-page tamper a removed boundary entry (keep `seq` 1001 in a temporary table, delete it, expect `first_broken.seq` 1002, put it back, expect `intact`).
2. **The order of a stray row and a chain break has no test** (`src/evidence/verify.rs:148-152`, `evidence_verification.rs:266-274`). The condition `seq <= broken.seq` can become `true` or `is_none()` and every assertion holds, because no case has both. The status stays `broken` in each case; only the reported entry changes. Smallest fix: in the loop at `:266`, also change the subject of `seq` 3, expect `first_broken.seq` equal to the lower of the two, then restore `entry:3`.
3. **The shape of the ingress rule is not pinned** (`mise-tasks/check/chart-evidence.test.mjs:48-54`, `mise-tasks/check/chart-render.mjs:83`). `ports()` drops `endPort`, so `port: 8333` with `endPort: 8888` passes "only the S3 port". A second source with a label that no chart workload carries also passes. Smallest fix: `assert.deepEqual(rule.ports, [{ protocol: 'TCP', port: 8333 }])` and `only(rule.from, ...)`.
4. **A suspended CronJob passes the chart test** (`mise-tasks/check/chart-evidence.test.mjs:84-88`). The test asserts the schedule, the policy, the deadline, the arguments and the login, and nothing on `spec.suspend`. Smallest fix: one line, `assert.notEqual(cron.spec.suspend, true, ...)`.
5. **A warning limit below one month passes on some dates** (`control-plane/tests/health_storage.rs:295-301`, `src/health/storage.rs:25-26`). With `interval '15 days'` the test passes in the second half of each month. A longer limit and "warn only when the current month is missing" fail on every date. No cheap fix: the query reads `now()` in an application session, and the test clock is for a superuser only. Recorded and accepted.
6. **The reason recorded for `closed_port` was wrong** (`control-plane/tests/blackbox/mod.rs:143`, `:363`; support code). The first review kept it with the reason "the port is used at once, in one test process". nextest runs each test in its own process, and `serve()` releases the port before the child binds it. A collision sends a test's requests to another test's server. The chance is small and was not measured; the 56 database tests passed in this run and in the earlier runs of this story. Partial fix, one line: after the connect succeeds, fail when `server.child.try_wait()?` shows that the child has exited.

### Runs in this review (commit `a54c72c3ace6`, change `zswzzomw`)

| Command | Result |
| ------- | ------ |
| `mise run check:test-rust` | 72 passed, 0 skipped |
| `mise run check:test-tasks` | 66 passed, 0 failed |
| `mise run check:test-db` | 56 passed, 0 skipped, 327 s; three tests above 60 s, longest 110 s (`superuser_tamper_reports_the_first_broken_entry`) |
| `playwright test e2e/evidence.spec.ts` against `localhost:8080` (`mise run dev`, `readyz` 200, schema 8) | 2 passed (verification `intact`, no warning, sign-out 204; 401 without a session) |

The change `zswzzomw` holds test code and one product comment, so the deployment serves the product code that the tests exercise. A first start of the Playwright command was stopped by a 30 s tool limit before it gave a result; the second start is the result above. Not run in this stage: `mise run check`, `object-store.spec.ts` and `durability.spec.ts` (`ci:e2e` only; the code review ran them on 2026-12-05), and `check:codeql`.

---

## Knowledge Base References

- `steps-c/criteria-registry.md`: the rows, severities and gates of every finding (read in full by the orchestrator and by each worker).
- `resources/knowledge/test-quality.md`: loaded by the four dimension workers; the orchestrator read its checklist.
- `resources/knowledge/test-levels-framework.md` (selection rules) and `timing-debugging.md` (Example 4, live-clock fixtures): read in part by the orchestrator for the level check and the H2 ruling.
- The other core fragments of step 1 were not loaded in this run; no finding cites them.

---

## Decision

**Recommendation**: Approve with Comments

**Rationale**: no CRITICAL or HIGH row fired. Two MEDIUM and two LOW rows remain, all in tests of an earlier story (DW-79). No row fired in a test of this story.

**Story verdict in the spec**: `test_review: 'passed'`. No high or medium finding is open for this story. The five low items of the AC check are in DW-80; the page-boundary item is also a note in DW-72 for Story 9.7.

**Next**: the close stage of the loop (`mise run check:codeql`, `mise run e2e`, the push of `develop`, the `ci-gate` run). Coverage decisions go to `trace` at the epic end.

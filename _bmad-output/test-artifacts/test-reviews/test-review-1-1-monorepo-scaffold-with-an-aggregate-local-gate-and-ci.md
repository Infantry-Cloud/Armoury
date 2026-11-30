---
workflowType: 'testarch-test-review'
stepsCompleted: ['step-01-load-context', 'step-02-discover-tests', 'step-03-quality-evaluation', 'step-03f-aggregate-scores', 'step-04-generate-report']
lastStep: 'step-04-generate-report'
lastSaved: '2026-11-30'
storyKey: '1-1-monorepo-scaffold-with-an-aggregate-local-gate-and-ci'
contractId: 'STORY-1.1'
contractRevision: 2
contractDigest: 'sha256:7e80df3a1f581e9f0b2c87eedce5a6f9eeb04bc64cc13bf58c91294eca7b390b'
reviewChange: 'rwznynvp'
reviewedParentCommit: 'caaea87ac363'
runTimestamp: '2026-11-30T15-18-51-109Z'
inputDocuments:
  - _bmad-output/implementation-artifacts/spec-1-1-monorepo-scaffold-with-an-aggregate-local-gate-and-ci.md
  - _bmad-output/test-artifacts/atdd-checklist-1-1-monorepo-scaffold-with-an-aggregate-local-gate-and-ci.md
  - _bmad-output/implementation-artifacts/evidence/1-1/
  - _bmad/custom/story-contract.md
  - .agents/skills/bmad-testarch-test-review/steps-c/criteria-registry.md
  - .agents/skills/bmad-testarch-test-review/resources/knowledge/test-quality.md
  - .agents/skills/bmad-testarch-test-review/resources/knowledge/data-factories.md
  - .agents/skills/bmad-testarch-test-review/resources/knowledge/test-levels-framework.md
  - .agents/skills/bmad-testarch-test-review/resources/knowledge/selective-testing.md
  - .agents/skills/bmad-testarch-test-review/resources/knowledge/test-healing-patterns.md
  - .agents/skills/bmad-testarch-test-review/resources/knowledge/selector-resilience.md
  - .agents/skills/bmad-testarch-test-review/resources/knowledge/timing-debugging.md
  - .agents/skills/bmad-testarch-test-review/resources/knowledge/playwright-cli.md
---

# Test Quality Review: Story 1.1 acceptance and task tests (STORY-1.1 r2)

**Quality Score**: 79/100 (C - Acceptable)
**Raw Deduction Score**: 88/100
**Score Cap**: 79/100
**Score Override Rule**: Highest severity HIGH caps effective score at 79: min(raw deduction score 88, 79) = 79.
**Review Date**: 2026-11-30
**Review Scope**: suite
**Reviewer**: Daniel (TEA Agent, Murat)

---

Note: This review audits existing tests; it does not generate tests.
Coverage mapping and coverage gates are out of scope here. Use `trace` for coverage decisions.

## Executive Summary

**Overall Assessment**: Acceptable

**Recommendation**: Request Changes
**Verdict Rule**: Critical = 0 and High > 0 => Request Changes (1 High).

**Context Basis**: pr_diff

**Context Waivers Applied**: 0

**Execution Mode**: subagent

### Key Strengths

✅ Every test has reachable assertions that constrain values, not only types. The task tests compare an observed table with an expected table in one `deepEqual`, so one failure lists every case.
✅ The shim tests (`cluster-context`, `ci`, `check`, `build`, `gate`) call the real task scripts with recording shims on `PATH`. They prove the behaviour of the scripts, not of the shims.
✅ No hard waits, no skipped or focused tests, no live-clock fixtures. All locked tests are unchanged apart from removed skip markers (the `lock` output equals the `### Locked Tests` table).

### Key Weaknesses

❌ [H4] `mise-tasks/cluster-context.test.mjs:118` runs the real `ci/e2e`, which deletes `web/test-results` in the real checkout on every run (demonstrated).
❌ [M3] `mise-tasks/cluster-context.test.mjs:298` asserts five or more unrelated subjects in one test.
❌ [M3] `mise-tasks/gen/api.cluster.test.mjs:100` asserts four unrelated subjects in one test.
❌ [M2] `mise-tasks/check/pins.test.mjs:65` repeats the `package.json` and `ci.yml` payloads inline.
❌ [L1] `web/e2e/smoke.spec.ts:20` locates the product name by text plus `.first()` where a heading role is available.

### Advisory Observations

ℹ️ `cluster-context.test.mjs:330-333` accepts `guarded || independent`. The `independent` branch does not check the exit status, so a task that silently defaults a missing `ARMOURY_NAMESPACE` (for example `${ARMOURY_NAMESPACE:-default}`) would pass this block. Today every task guards the variable with `:?`.
ℹ️ `ci/build.test.mjs:20` gives both images the same fake digest, so swapped `control_plane_image`/`agent_image` outputs would still pass.
ℹ️ No test locks in the review patches to the pins checker (EC4 dotted keys, EC5 `git` without `rev`, EC6 `=1`) or the CI fixes `OKTETO_SMART_BUILDS_ENABLED=false` (`ci/build:22`) and `--ram` (`check/codeql:26`). The patches work today (manual probe: dotted key, `=1` and a `git` dependency each exit 1).
ℹ️ `check.test.mjs:35` and `ci.test.mjs:49` do not check that a passing run prints no failure name.
ℹ️ `smoke.spec.ts:21` checks page errors right after the visibility check, so a later hydration error is not seen.
ℹ️ `httpapi/mod.rs` test helper `get` leaks its temp web root when a test panics; an RAII temp directory would clean it.
ℹ️ VAL-7 takes 150-160 s (over the 1.5-minute guideline, inside its own seven-run budget). Its header asks for the step time in `docs/agent-readiness.md`; it is not recorded there.
ℹ️ Playwright Utils: `tea_use_playwright_utils` is true but `@seontechnologies/playwright-utils` is not installed. Run the `framework` workflow only if you want adoption; one smoke spec does not need it.

### Summary

The suite is small, fast where it can be, and honest: 14 tests in 12 files, no hollow green. The acceptance tests trace to VAL IDs and run at the cheapest level that can prove each AC (unit, task-script shims, one Playwright smoke test, two cluster-backed integration tests). The independent rerun of `mise run check` passed every step in tier order.

One HIGH finding sets the verdict. `cluster-context.test.mjs` states that each task runs in a temporary directory, but its `ci/e2e` cases run the real task, which changes into the real checkout and runs `rm -rf web/test-results`. A sentinel file there was deleted by one test run. The fix does not need Correct Course: change the task (`ci/e2e`), not the locked test. The three MEDIUM and one LOW findings are in locked files, so they wait for a future revision.

---

## Quality Criteria Assessment

| Criterion | Status | Violations | Basis | Notes |
| --- | --- | --- | --- | --- |
| BDD Format (Given-When-Then) | ✅ PASS (n/a) | 0 | Convention: bddNaming (0 of 0 sampled) | Baseline unavailable: every test file is in the review set |
| Test IDs | ✅ PASS (n/a) | 0 | Convention: testIds (0 of 0 sampled) | Baseline unavailable |
| Priority Markers (P0/P1/P2/P3) | ✅ PASS (n/a) | 0 | Convention: priorityMarkers (0 of 0 sampled) | Baseline unavailable; tests carry VAL/AC IDs instead |
| Disabled or Focused Tests | ✅ PASS | 0 | Absolute | Skip mentions are header comments only; `forbidOnly` in CI |
| Hard Waits (sleep, waitForTimeout) | ✅ PASS | 0 | Absolute | `spawnSync` timeouts are bounds, not waits |
| Determinism (no conditionals) | ✅ PASS | 0 | Absolute + Applicability: time-bounded values (closed) | See advisory on `guarded \|\| independent` |
| Isolation (cleanup, no shared state) | ❌ FAIL | 1 | Absolute | H4: `ci/e2e` deletes `web/test-results` in the real checkout |
| Fixture Patterns | ⚠️ WARN | 1 | Applicability: the file constructs domain payloads | M2 in `pins.test.mjs` |
| Data Factories | ⚠️ WARN | 1 | Applicability: the file constructs domain payloads | Same M2 finding |
| Network-First Pattern | ✅ PASS (n/a) | 0 | Applicability: navigates then reads data-dependent content (closed) | Smoke spec reads static shell content only |
| Playwright Utils Adoption | ✅ PASS (n/a) | 0 | Convention: playwrightUtils (0 of 0 sampled) | Precondition false: package not installed |
| Pact.js Utils Adoption | ✅ PASS (n/a) | 0 | Applicability: JS/TS Pact artifact (closed) | No Pact files; package not installed |
| Explicit Assertions | ✅ PASS | 0 | Absolute | Value assertions in every test |
| Test Length (≤1000 lines) | ✅ PASS | 418 | Absolute | Largest: `cluster-context.test.mjs` |
| Test Duration (≤1.5 min) | ✅ PASS | 150-160 s (VAL-7) | Absolute | No H1/M1 row fires; duration noted as advisory |
| Flakiness Patterns | ❌ FAIL | 1 | Absolute + Applicability | H4 (cross-process race with a real `ci:e2e` on the same checkout) |

**Total Violations**: 0 Critical, 1 High, 3 Medium, 1 Low

**Convention Baseline**: unavailable: every test file in the repository is in the review set, so no corpus exists outside it

---

## Quality Score Breakdown

```text
Starting Score:          100
Critical Violations:     -0 × 10 = -0
High Violations:         -1 × 5 = -5
Medium Violations:       -3 × 2 = -6
Low Violations:          -1 × 1 = -1

Bonus Points:
  Excellent BDD:         +0
  Comprehensive Fixtures: +0
  Data Factories:        +0
  Network-First:         +0
  Perfect Isolation:     +0
  All Test IDs:          +0
                         --------
Total Bonus:             +0

Raw Deduction Score:     88/100
Score Cap:               79/100 (HIGH)
Effective Score:         79/100
Grade:                   C
```

Dimension scores (informational): determinism 100 (A), isolation 90 (A), maintainability 83 (B), performance 100 (A).

---

## Critical Issues (Must Fix)

No critical issues detected. ✅

---

## Recommendations (Should Fix)

### 1. `cluster-context.test.mjs` deletes `web/test-results` in the real checkout

**Severity**: P1 (High)
**Location**: `mise-tasks/cluster-context.test.mjs:118`
**Row**: H4
**Criterion**: Isolation (cleanup, no shared state)
**Knowledge Base**: [test-quality.md](../../../.agents/skills/bmad-testarch-test-review/resources/knowledge/test-quality.md)

**Issue Description**:
The `ci:e2e` cases (lines 118-119, 378) run the real `mise-tasks/ci/e2e`. The task resolves `root` from its own path (`ci/e2e:6`), runs `cd "$root"` (line 27) and then `rm -rf web/test-results` (line 47). The shims let it reach that line about six times per test run. Demonstration: a sentinel in `web/test-results/` was gone after one `node --test mise-tasks/cluster-context.test.mjs` (pass 1, fail 0); see `evidence/1-1/test-review-tea-observations.md`. A concurrent real `mise run ci:e2e` on the same checkout can lose its `e2e.xml` report.

**Current Code**:

```bash
# mise-tasks/ci/e2e:47-54
rm -rf web/test-results
status=0
okteto test e2e "${okteto_flags[@]}" --namespace "$namespace" --timeout 15m || status=$?
if [ -f web/test-results/e2e.xml ]; then
  mkdir -p "$reports"
  mv web/test-results/e2e.xml "$reports/e2e.xml"
fi
```

**Recommended Improvement** (task change, so no Correct Course):

```bash
# Remove only a stale report this task owns; leave other Playwright output alone.
rm -f web/test-results/e2e.xml
```

Then rerun `check:test-tasks` and `ci:e2e` (VAL-14 and VAL-15 are affected checks).

**Benefits**: The fast tier no longer changes the working tree, and a local `mise run e2e` keeps its traces.

**Priority**: P1. It is the only HIGH finding and the only one fixable without a new contract revision.

### 2. One VAL-15 test asserts five or more unrelated subjects

**Severity**: P2 (Medium)
**Location**: `mise-tasks/cluster-context.test.mjs:298`
**Row**: M3
**Criterion**: Explicit Assertions / maintainability
**Knowledge Base**: [test-quality.md](../../../.agents/skills/bmad-testarch-test-review/resources/knowledge/test-quality.md)

**Issue Description**: Guards, call shape, `test-db` Pod cleanup, `ci:e2e` namespace cleanup, the `ci:publish` main-only guard and the data-loss guard share one test. A failure in the publish guard reports as a context failure. The header (line 48) keeps one flat test for JUnit name matching; that reason cannot waive the row.

**Recommended Improvement**: In a future revision, move lines 374-414 into sibling flat top-level tests (for example `VAL-15 cleanup on failure and interrupt`). Flat top-level tests stay JUnit testcases.

**Priority**: P2. Locked file: change only through Correct Course.

### 3. One VAL-7 test asserts four unrelated subjects

**Severity**: P2 (Medium)
**Location**: `mise-tasks/gen/api.cluster.test.mjs:100`
**Row**: M3
**Criterion**: Explicit Assertions / maintainability

**Issue Description**: gen:api repeatability, committed-repo sync (line 123), `check/api` drift detection and the forbidden-tool ledger share one test.

**Recommended Improvement**: Split into flat top-level tests in a future revision, or leave committed-repo sync to the `api` gate step.

**Priority**: P2. Locked file.

### 4. Repeated inline payloads in the pins fixtures

**Severity**: P2 (Medium)
**Location**: `mise-tasks/check/pins.test.mjs:65`
**Row**: M2
**Criterion**: Data Factories

**Issue Description**: The `web/package.json` body is written six times (lines 40, 65-69) and the `ci.yml` shape three times (47, 60, 61).

**Recommended Improvement**:

```javascript
const packageJson = (vite) => `{ "devDependencies": { "vite": "${vite}" } }\n`;
['a ^ npm range', 'web/package.json', packageJson('^7.2.2'), 'web/package.json'],
```

**Priority**: P2. Locked file.

### 5. Text locator with `.first()` in the smoke test

**Severity**: P3 (Low)
**Location**: `web/e2e/smoke.spec.ts:20`
**Row**: L1
**Criterion**: Fragile selector
**Knowledge Base**: [selector-resilience.md](../../../.agents/skills/bmad-testarch-test-review/resources/knowledge/selector-resilience.md)

**Recommended Improvement**: `await expect(page.getByRole('heading', { name: 'Armoury', level: 1 })).toBeVisible();`

**Priority**: P3. Locked file.

---

## Best Practices Found

### 1. Observed-versus-expected tables

**Location**: `mise-tasks/check/pins.test.mjs:100-113`, `mise-tasks/ci/ci.test.mjs:59-69`
**Pattern**: Table-driven assertion with one `deepEqual`
**Why This Is Good**: Every case runs, and a failure prints all failing cases with their names, not only the first one.

### 2. Shims that prove a negative

**Location**: `mise-tasks/gen/api.cluster.test.mjs:49-62`, `mise-tasks/cluster-context.test.mjs:125-151`
**Pattern**: Forbidden tools (`git`, `jj`, `java`, `docker`, `mise`) are shims that record and fail
**Why This Is Good**: "No VCS command" and "no local container runtime" become checkable facts instead of review claims.

### 3. Spawn errors in the outcome

**Location**: `mise-tasks/gen/api.cluster.test.mjs:79-82`
**Pattern**: `{ status, error: result.error?.code }`
**Why This Is Good**: A timeout or missing task cannot look like a pass.

---

## Test File Analysis

14 tests in 12 files; 1,038 lines of test code. Frameworks: cargo nextest (5 tests, 1 with `#[sqlx::test]`), Vitest (1), Playwright (1), node:test (7 files, 1 test each). No fixtures or factories; setup is local helper functions. Tests carry VAL or AC IDs in their names; no P0-P3 markers.

| File | Lines | Tests | Locked | Findings |
| --- | ---: | ---: | --- | --- |
| agent-proto/tests/val_2_roundtrip.rs | 21 | 1 | yes | none |
| control-plane/tests/val_3_age.rs | 27 | 1 | yes | none |
| control-plane/src/httpapi/mod.rs (`mod tests`) | 56 | 3 | no | none (advisory: temp dir on panic) |
| web/src/routes/val-4.test.ts | 12 | 1 | yes | none |
| web/e2e/smoke.spec.ts | 22 | 1 | yes | L1 |
| mise-tasks/check/pins.test.mjs | 119 | 1 | yes | M2 |
| mise-tasks/check/check.test.mjs | 51 | 1 | no | none |
| mise-tasks/ci/ci.test.mjs | 70 | 1 | yes | none |
| mise-tasks/ci/gate.test.mjs | 31 | 1 | no | none |
| mise-tasks/ci/build.test.mjs | 71 | 1 | no | none (advisory: one shared digest) |
| mise-tasks/cluster-context.test.mjs | 418 | 1 | yes | H4, M3 |
| mise-tasks/gen/api.cluster.test.mjs | 140 | 1 | yes | M3 |

---

## Context and Integration

### What the Context Said

The context is the STORY-1.1 Build spec (Revision 2, risk medium, approved 2026-11-30T14:46:27Z), its ATDD checklist and the evidence folder. Approved-phase validation passes and the eight lock digests match. Each mechanical VAL (2, 3, 4, 5, 7, 10, 15, 16) names an existing, unskipped test whose assertions match its planned oracle. The H4 finding contradicts the VAL-15 header claim "in a temporary working directory".

### Test Contract Review (story contract obligations)

**Commands and raw results** (all files under `_bmad-output/implementation-artifacts/evidence/1-1/`):

| Command | Result | Evidence |
| --- | --- | --- |
| `validate_story_contract.py validate --phase approved <spec>` | VALID, exit 0 | `test-review-tea-observations.md` |
| `validate_story_contract.py lock <spec>` vs `### Locked Tests` | identical | `test-review-tea-observations.md` |
| `mise run check` (change `rwznynvp`, no code change from `caaea87a`) | exit 0, 11 m 20 s, every AC-3 step in order | `test-review-check-full.log` |
| `node --test mise-tasks/cluster-context.test.mjs` with a sentinel in `web/test-results` | pass 1; sentinel deleted | `test-review-tea-observations.md` |
| `env -u GITHUB_TOKEN -u RENOVATE_TOKEN mise run renovate` with branch lists before and after | exit 0; 23 package files, 148 deps (cargo, dockerfile, github-actions, helmv3, kubernetes, mise, npm, regex); no `renovate/` branch before or after | `test-review-val-18-renovate-dry-run.log` |
| `crane export` agent, control-plane and base image | agent adds only `/usr/local/bin/armoury-agent`; control plane adds `armoury` and the SPA; no scanner tool | `test-review-tea-observations.md` |
| `crane digest` of both GHCR images; `gh run view` of 5 runs; fork-approval API | digests equal the built digests; run conclusions as recorded; `all_external_contributors` | `test-review-tea-observations.md` |
| `validate --phase delivered <spec>` | INVALID, exit 1: only missing evidence rows and Review Record | `test-review-tea-observations.md` |

**Evidence candidates for Code Review** (Code Review must verify each one and is the only writer of Delivery Evidence):

| VAL | Owner | Candidate | Evidence files | Note |
| --- | --- | --- | --- | --- |
| VAL-1 | Dev | PASS | `val-1-fresh-copy-okteto.log`; rerun `test-review-check-full.log` | Rerun is not a fresh copy; the fresh-copy log is from 2026-11-20, before review patches |
| VAL-2 | Dev | PASS | `test-review-check-full.log` | |
| VAL-3 | Dev | PASS | `test-review-check-full.log` | |
| VAL-4 | Dev | PASS | `test-review-check-full.log` | |
| VAL-5 | Dev | PASS | `test-review-check-full.log` | |
| VAL-6 | Dev | PASS | `val-6-defects.log`, `val-6-defects-cluster.log` | Not rerun |
| VAL-7 | Dev | PASS | `test-review-check-full.log` | |
| VAL-8 | Test Architect | PASS | `test-review-tea-observations.md`, `val-12-publish.md` | Images inspected are the published `main` build |
| VAL-9 | Test Architect | INCOMPLETE | `val-9-dev.log`, `val-9-pod-images.log`, `val-9-pgrep.log` | The "stop and restart `mise run dev`, edit again" step is not recorded |
| VAL-10 | Dev | PASS | `val-10-e2e-okteto-dev.log`, `val-14-run3.log`, `val-14-run4.log`, `val-10-e2e.log` | Not rerun |
| VAL-11 | Test Architect | PASS | `ci-runs.md`, `val-11-defect-and-preview.md`, `val-11-local-ci-defect.log`, `test-review-tea-observations.md` | Runs and fork setting re-verified |
| VAL-12 | Test Architect | PASS | `val-12-publish.md`, `test-review-tea-observations.md` | Digests re-verified |
| VAL-13 | Test Architect | PASS | `test-review-tea-observations.md` | Inspection; command walk covered by VAL-1, 9, 10, 14 logs |
| VAL-14 | Dev | PASS | `val-14-run3.log`, `val-14-run4.log`, `val-14-run5-interrupt.log`, `val-14-namespaces-after.log` | Rerun after the H4 fix to `ci/e2e` |
| VAL-15 | Dev | PASS | `test-review-check-full.log` | Oracle holds; H4 is a side effect of the test, not a failed oracle |
| VAL-16 | Dev | PASS | `test-review-check-full.log` | |
| VAL-17 | Dev | PASS | `val-17-whole-gate.log`; clean `codeql` in `test-review-check-full.log` | |
| VAL-18 | Test Architect | INCOMPLETE | `test-review-val-18-renovate-dry-run.log` | Dry run passes. No `renovate.yml` run or pull request exists: GitHub has not registered the workflow (`gh workflow list --all` omits it) and no repository `RENOVATE_TOKEN` secret is visible |

**Skipped, flaky or weak tests**: none skipped, none flaky in the observed runs. Weak oracles are listed under Advisory Observations.

**Uncovered or out-of-contract behaviour**: review patches to the pins checker (EC4, EC5, EC6) and the CI fixes in `ci/build` (Smart Builds off) and `check/codeql` (`--ram`) have no regression test. Each was verified once by hand or by a CI run.

**Proposed waivers**: none. Test Review cannot waive VAL-9 or VAL-18.

**Predicted delivered-validation gaps**: once Code Review writes a result row for each VAL with existing evidence files and a Review Record, the planned-test, lock and evidence-file checks should pass. VAL-9 and VAL-18 cannot get a PASS row until their missing steps run. The CI `contracts` step with JUnit identity is AR phase 3 (out of scope), so delivered validation is local only.

**Required Code Review actions**:

1. Apply the H4 fix in `mise-tasks/ci/e2e` (not the locked test), then rerun `check:test-tasks` and one `ci:e2e`.
2. VAL-9: record the stop, restart and second edit of `mise run dev` (Daniel or Test Architect).
3. VAL-18: register `renovate.yml` on GitHub, confirm the `RENOVATE_TOKEN` secret, dispatch it once, and record the run and one pull request (or its log when there is no update). Dispatch opens real pull requests, so Daniel must authorise it.
4. Independently verify each PASS candidate above before writing Delivery Evidence.
5. Optional: add a non-locked regression test for the pins review patches and the two CI fixes.

### Related Artifacts

- **Story File**: [spec-1-1-monorepo-scaffold-with-an-aggregate-local-gate-and-ci.md](../../implementation-artifacts/spec-1-1-monorepo-scaffold-with-an-aggregate-local-gate-and-ci.md)
- **ATDD Checklist**: [atdd-checklist-1-1-monorepo-scaffold-with-an-aggregate-local-gate-and-ci.md](../atdd-checklist-1-1-monorepo-scaffold-with-an-aggregate-local-gate-and-ci.md)
- **Risk Assessment**: medium (contract)

---

## Knowledge Base References

- test-quality.md, data-factories.md, test-levels-framework.md, selective-testing.md, test-healing-patterns.md, selector-resilience.md, timing-debugging.md, playwright-cli.md (under `.agents/skills/bmad-testarch-test-review/resources/knowledge/`)
- criteria-registry.md (severity source)

For coverage mapping, consult `trace` workflow outputs.

---

## Next Steps

### Immediate Actions (Before Merge)

1. **Fix H4 in `ci/e2e`** - remove only `web/test-results/e2e.xml`.
   - Priority: P1
   - Owner: Dev (Build or Code Review fix change)
   - Estimated Effort: 15 minutes plus one `ci:e2e` run
2. **Complete VAL-9 and VAL-18** - restart step; registered `renovate.yml` dispatch.
   - Priority: P1
   - Owner: Daniel / Test Architect
   - Estimated Effort: 30 minutes

### Follow-up Actions (Future PRs)

1. **M3, M2, L1 in locked files** - fold into the next Correct Course that touches these tests.
   - Priority: P2/P3
   - Target: backlog
2. **Regression tests for the review patches** - pins EC4/EC5/EC6, Smart Builds, CodeQL `--ram`.
   - Priority: P2
   - Target: backlog

### Re-Review Needed?

⚠️ Re-review after the H4 fix: Code Review can confirm it with the sentinel check in `test-review-tea-observations.md`.

---

## Decision

**Recommendation**: Request Changes

**Rationale**:
Test quality needs improvement with 79/100 score. One HIGH isolation finding (H4) caps the score and sets the verdict. It is cheap to fix in the task script and needs no change to a locked test. The tests otherwise give real evidence for their VAL obligations, and the independent gate rerun passed.

Green automation alone is not approval. VAL-9 and VAL-18 lack required evidence, so the story stays In Review until Code Review accepts delivery.

---

## Addendum: fixes after this review (2026-11-30, change `roqpuyym`)

The score and verdict above describe the reviewed state and do not change. Code Review must confirm these items.

- **H4 fixed in the task, not the locked test.** `mise-tasks/ci/e2e` now removes only `web/test-results/e2e.xml`. The sentinel check keeps the file (`h4-fix-verify.log`), and a real `ci:e2e` passes (`h4-fix-ci-e2e.log`).
- **VAL-9 found a defect.** After a stop, the restart of `mise run dev` failed with a Helm conflict on `.spec.replicas`. The control-plane chart no longer sets `replicas`. Two restarts then passed, and each first edit compiled only `armoury` (`val-9-restart.md`). VAL-9 candidate: PASS.
- **Gate after the fixes:** `mise run check` exit 0 (`fix-roqpuyym-check-full.log`); a fresh install passes `ci:e2e` (`chart-replicas-fix-ci-e2e.log`).
- **VAL-18 moved to the Mend Renovate app (Correct Course r3, approved 2026-11-30T16:57:48Z).** VAL-18 candidate: PASS (`val-18-mend-app.md`, `val-18-r3-dry-run.log`).

---

## Appendix

### Violation Summary by Location

| Line | Severity | Criterion | Issue | Fix |
| --- | --- | --- | --- | --- |
| `pins.test.mjs:65` | P2 | M2 | Payload repeated inline | Local builders |
| `api.cluster.test.mjs:100` | P2 | M3 | Four subjects in one test | Split flat tests |
| `cluster-context.test.mjs:118` | P1 | H4 | Real `ci/e2e` deletes `web/test-results` | `rm -f web/test-results/e2e.xml` in the task |
| `cluster-context.test.mjs:298` | P2 | M3 | Five or more subjects in one test | Split flat tests |
| `smoke.spec.ts:20` | P3 | L1 | Text locator with `.first()` | Heading role locator |

---

## Review Metadata

**Generated By**: BMad TEA Agent (Test Architect)
**Workflow**: testarch-test-review v5.0
**Review ID**: test-review-1-1-20261130
**Timestamp**: 2026-11-30 15:45:00 UTC
**Version**: 1.0

---

## Reviewed Files

- agent-proto/tests/val_2_roundtrip.rs
- control-plane/tests/val_3_age.rs
- control-plane/src/httpapi/mod.rs
- web/src/routes/val-4.test.ts
- web/e2e/smoke.spec.ts
- mise-tasks/check/pins.test.mjs
- mise-tasks/check/check.test.mjs
- mise-tasks/ci/ci.test.mjs
- mise-tasks/ci/gate.test.mjs
- mise-tasks/ci/build.test.mjs
- mise-tasks/cluster-context.test.mjs
- mise-tasks/gen/api.cluster.test.mjs

## Review Context

- _bmad-output/implementation-artifacts/spec-1-1-monorepo-scaffold-with-an-aggregate-local-gate-and-ci.md
- _bmad-output/test-artifacts/atdd-checklist-1-1-monorepo-scaffold-with-an-aggregate-local-gate-and-ci.md
- _bmad-output/implementation-artifacts/evidence/1-1/

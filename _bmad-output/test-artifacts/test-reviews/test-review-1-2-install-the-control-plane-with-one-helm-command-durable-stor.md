---
stepsCompleted: ['step-01-load-context', 'step-02-discover-tests', 'step-03-quality-evaluation', 'step-03f-aggregate-scores', 'step-04-generate-report']
lastStep: 'step-04-generate-report'
lastSaved: '2026-12-03'
workflowType: 'testarch-test-review'
inputDocuments:
  - _bmad-output/implementation-artifacts/spec-1-2-install-the-control-plane-with-one-helm-command-durable-stor.md
  - _bmad-output/test-artifacts/atdd-checklist-1-2-install-the-control-plane-with-one-helm-command-durable-stor.md
  - _bmad/custom/story-contract.md
  - _bmad/tea/config.yaml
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

# Test Contract Review: STORY-1.2 (Install the control plane with one Helm command, durable storage included)

**Quality Score**: 70/100 (C - Acceptable)
**Raw Deduction Score**: 70/100
**Score Cap**: 79/100
**Score Override Rule**: Highest severity HIGH caps effective score at 79: min(raw deduction score 70, 79) = 70.
**Review Date**: 2026-12-03
**Review Scope**: directory (the STORY-1.2 test set)
**Reviewer**: Murat (TEA Test Architect), for Daniel

---

Note: This review audits existing tests; it does not generate tests.
Coverage mapping and coverage gates are out of scope here. Use `trace` for coverage decisions.

## Contract Baseline

| Item | Value |
| --- | --- |
| Contract | STORY-1.2, Revision 2, Risk high |
| Approval | approved by Daniel; validation approved by Murat (TEA ATDD 2026-12-03); 2026-12-03T21:22:43Z; sealed change `oopsrrvn` |
| Digest | `sha256:536e4d66f6c629a43c11bb89d2db1f780f17b8f62cf86ae45c5c4e37e199222f` |
| Reviewed tree | jj change `rvmxpznu`, baseline `917cd406`. The runs used commit `09b35d2d4624`; moving the review files out of that change rewrote it to `352377aecb37` with an identical tree (`jj diff --from 09b35d2d4624 --to 352377aecb37` is empty). |
| Review change | `zvnklvtz` `test(story-1.2): review the acceptance tests` (this report and the `tea-review-*` evidence files only) |
| Approved-phase validation | `validate --phase approved --require-jj` → `VALID` |
| Locked tests | All 11 lock digests match (validator). The only diff in a locked file since the approval is the removal of skip markers (`#[ignore]`, `test.skip` → `test`). No locked test is skipped. |
| Delivered-phase validation | `INVALID`, as expected: no Validation Results rows and no Review Record. Code Review owns both. No other error (see `tea-review-junit-binding.log`). |

## Executive Summary

**Overall Assessment**: Acceptable

**Recommendation**: Request Changes
**Verdict Rule**: Critical = 0 and High > 0 => Request Changes (4 High).

**Context Basis**: pr_diff

**Context Waivers Applied**: 0

**Execution Mode**: subagent

### Key Strengths

✅ Every mechanical VAL (15 of 15) passed in an independent rerun, and each result binds to STORY-1.2 with its full test identity (local preview of the CI binding).
✅ The tests check observable contract behaviour: the Rust tests run the built binary as a black box; the chart tests find objects by what they do, not by internal names; the e2e specs read the real cluster.
✅ Strong control design: VAL-13 proves the blocked targets are reachable from an unselected container in the same test; the destructive specs refuse every namespace except `armoury-ci-*` and `pr-<n>`.

### Key Weaknesses

❌ [H3] `chart.test.mjs:302`: the VAL-16 external-storage loop runs zero times. The external air-gapped policy holds only the DNS rule, so "no rule selects a bundled Pod" is never checked.
❌ [H3] `migrate.rs:265`: in VAL-9, the message checks sit in loops over lists that are empty for two cases, and one check is behind an `if`.
❌ [H3] `chart.test.mjs:245`: in VAL-8, an `if`/`continue` selects the expected Ingress outcome for each mode.
❌ [H1] `queue.rs:92`: VAL-5 waits a fixed 5 s with `tokio::time::sleep` and reads the outcome only afterwards.
❌ [M3] `chart.test.mjs:146`: VAL-6 asserts seven unrelated render properties in one test.

### Advisory Observations

ℹ️ VAL-6 accepts the S3 Secret as "generated" when any key differs between two renders. The contract names the secret key. The chart generates both keys today, so the check passes for the right reason.
ℹ️ VAL-4 proves "database unreachable" only for a server that starts without a database. It does not prove that a running server goes back to 503 when the database goes away. The contract oracle ("the pool pointed at a closed port") is met.
ℹ️ `install.spec.ts:31` reads `readyReplicas` once without a poll, and `install.spec.ts:51` sorts Jobs by a 1-second `creationTimestamp`.
ℹ️ `airgap.spec.ts:124-126` needs internet egress from the test container (by design: it is the control). `airgap.spec.ts:140` compares 1-second `date +%s` values with a limit of 6 s.
ℹ️ `postgres/mod.rs:183` `the_compiled_version_is_the_highest_migration` asserts only `>= 1`.
ℹ️ The headers of the locked tests still say "activates by removing `#[ignore]`/`.skip`". No skip marker remains. A change needs Correct Course.
ℹ️ `durability.spec.ts` leaves a marker table and an object; `airgap.spec.ts` leaves an ephemeral container; `database.rs` leaves run-unique roles and databases. The names are unique, so no later result changes. They accumulate in a reused `pr-<n>` namespace or test-db Pod.
ℹ️ `chart-external.test.mjs` copies about 30 lines of helpers from the locked `chart.test.mjs`. ARCH25 allows this until a third use.

### Summary

The STORY-1.2 test set is a strong acceptance suite at the right levels. All 15 mechanical VAL checks passed again in this session, on the reviewed tree, against real images and a real AGE database. The manual VAL-15 inspection passed, and the read-only part of VAL-14 passed. No test is skipped, focused, tautological or without assertions, and no locked test was weakened.

The ledger finds 4 HIGH findings, so the computed recommendation is **Request Changes**. One HIGH finding has real impact: the external-storage branch of VAL-16 checks nothing, because the policy for external host names has only the DNS rule. The non-locked `chart-external.test.mjs` covers the IPv4 case, but the locked oracle for "bundled and external values" proves only the DNS rule for external values. The other three HIGH findings are deterministic table branches and a contract-mandated observation window. Their practical risk is low, but each matches its registry row. Seven of the eleven findings are in locked files, so a fix needs Correct Course or an explicit decision by Daniel. Test Review cannot waive them.

---

## Quality Criteria Assessment

| Criterion                            | Status         | Violations | Basis | Notes |
| ------------------------------------ | -------------- | ---------- | ----- | ----- |
| BDD Format (Given-When-Then)         | ⚠️ WARN        | 2 | Convention: bddNaming (8 of 8 sampled) | L5: two unit tests restate the function name (`parses_timeouts`, `quotes_identifiers`). Acceptance tests follow the house form `<ID> <subject> <behaviour>`. |
| Test IDs                             | ✅ PASS (n/a)  | 0 | Convention: testIds (0 of 8 sampled) | The repo uses no test-id convention (0 of 8 sampled). |
| Priority Markers (P0/P1/P2/P3)       | ✅ PASS (n/a)  | 0 | Convention: priorityMarkers (0 of 8 sampled) | The repo uses no priority markers (0 of 8 sampled); tests carry VAL IDs instead. |
| Disabled or Focused Tests            | ✅ PASS        | 0 | Absolute | No `.skip`, `.only` or `#[ignore]` remains. |
| Hard Waits (sleep, waitForTimeout)   | ❌ FAIL        | 1 | Absolute | H1 `queue.rs:92` (VAL-5 window). Poll loops and `expect.poll` are condition waits. |
| Determinism (no conditionals)        | ❌ FAIL        | 3 | Absolute | H3 `chart.test.mjs:302`, `chart.test.mjs:245`, `migrate.rs:265`. |
| Isolation (cleanup, no shared state) | ✅ PASS        | 0 | Absolute | No H4 or C5. Leftovers have unique names (advisory). |
| Fixture Patterns                     | ✅ PASS (n/a)  | 0 | Applicability: the file constructs domain payloads | No domain payload is built three or more times; no user-event API applies. |
| Data Factories                       | ✅ PASS (n/a)  | 0 | Applicability: the file constructs domain payloads | No repeated payloads. |
| Network-First Pattern                | ✅ PASS        | 0 | Applicability: the file navigates and then reads data-dependent content | `install.spec.ts` navigates once, checks only the static title, then awaits its API calls. |
| Playwright Utils Adoption            | ✅ PASS (n/a)  | 0 | Convention: playwrightUtils (0 of 8 sampled) | Run-level: `tea_use_playwright_utils` is true but the package is not installed; run the `framework` workflow if the project wants it. |
| Pact.js Utils Adoption               | ✅ PASS (n/a)  | 0 | Applicability: the reviewed file is a JS/TS Pact artifact | No Pact artifacts; the package is not installed. |
| Explicit Assertions                  | ✅ PASS        | 0 | Absolute | No C3, C4, C6 or H10. |
| Test Length (≤1000 lines)            | ✅ PASS        | 339 | Absolute | Largest file: `chart.test.mjs`, 339 lines. |
| Test Duration (≤1.5 min)             | ✅ PASS        | 35.6s | Absolute | Slowest: durability 35.6 s (27.3 s in this session's rerun); slowest DB test 34.6 s. |
| Flakiness Patterns                   | ❌ FAIL        | 4 | Absolute | The H1 and H3 findings above. No H2, H4, M1 or M6. |

Other scored rows: M3 (2), M4 (1), L6 (2).

**Total Violations**: 0 Critical, 4 High, 3 Medium, 4 Low

**Convention Baseline**: 8 test files sampled outside the review set

Sampled (22 eligible, closest-first, every `floor(i × 22 / 8)`-th file): `control-plane/tests/val_3_age.rs`, `mise-tasks/check/contracts.test.mjs`, `mise-tasks/check/pins.test.mjs`, `mise-tasks/check/workflows.test.mjs`, `mise-tasks/push.test.mjs`, `mise-tasks/ci/ci.test.mjs`, `mise-tasks/ci/junit-contract.test.mjs`, `mise-tasks/ci/ruleset.test.mjs`. Measured: priorityMarkers 0 (the one `[P0]` match is fixture text), testIds 0, bddNaming 8 established, networkFirst 0, playwrightUtils 0, dataFactories 0, fixtures 3 emerging, assertionStyle 8 established.

---

## Quality Score Breakdown

```text
Starting Score:          100
Critical Violations:     -0 × 10 = -0
High Violations:         -4 × 5 = -20
Medium Violations:       -3 × 2 = -6
Low Violations:          -4 × 1 = -4

Bonus Points:
  Excellent BDD:         +0
  Comprehensive Fixtures: +0
  Data Factories:        +0
  Network-First:         +0
  Perfect Isolation:     +0
  All Test IDs:          +0
                         --------
Total Bonus:             +0

Raw Deduction Score:     70/100
Score Cap:               79/100 (HIGH)
Effective Score:         70/100
Grade:                   C
```

Dimension scores (informational): determinism 60 (D), isolation 95 (A), maintainability 77 (C), performance 100 (A). The isolation and maintainability workers both reported M4 at `chart.test.mjs:146`; it is counted once.

---

## Critical Issues (Must Fix)

No critical issues detected. ✅

---

## Recommendations (Should Fix)

### 1. VAL-16 external branch checks nothing

**Severity**: P1 (High)
**Location**: `mise-tasks/check/chart.test.mjs:302`
**Row**: H3
**Provenance**: introduced
**Criterion**: Determinism (no conditionals)
**Knowledge Base**: [test-quality.md](../../../.agents/skills/bmad-testarch-test-review/resources/knowledge/test-quality.md)

**Issue Description**:
With `ci/external-values.yaml` and `airGapped=true`, the chart renders only the DNS rule, because the external database and store are host names (the contract allows rules only for endpoints given by address). After the DNS rule is filtered out, the loop has no element. `assertNamedDestinations(external)` also sees only the DNS rule. The check stays green if the chart later emits a `podSelector` rule or a wrong rule. Confirmed with `helm template` in this session.

**Current Code**:

```javascript
// ⚠️ the loop runs zero times for the external values file
for (const peer of external.filter((rule) => rule !== externalDns).flatMap((rule) => rule.to)) {
	assert.equal(peer.podSelector, undefined, `external storage has no bundled Pod to select: ${JSON.stringify(peer)}`);
}
```

**Recommended Improvement**:

```javascript
// ✅ state what the external host-name case must render
const nonDns = external.filter((rule) => rule !== externalDns);
assert.deepEqual(nonDns, [], 'host-name endpoints get no chart rule; extraEgress covers them');
```

**Benefits**: The external branch of the VAL-16 oracle then fails on any unexpected rule.

**Priority**: The file is locked. Two routes exist: (a) Correct Course r3 to change the locked assertion; (b) a non-locked assertion in `chart-external.test.mjs` now, which closes the behaviour gap but leaves this finding in the ledger. `chart-external.test.mjs` already proves the IPv4 `/32` rules.

### 2. VAL-9 message checks depend on per-case data

**Severity**: P1 (High)
**Location**: `control-plane/tests/migrate.rs:265`
**Row**: H3
**Provenance**: introduced
**Criterion**: Determinism (no conditionals)
**Knowledge Base**: [test-quality.md](../../../.agents/skills/bmad-testarch-test-review/resources/knowledge/test-quality.md)

**Issue Description**:
`whole_words` is empty for two cases and `stems` is empty for one. The application-login check runs only inside `if missing == Missing::ApplicationLogin`. Each case asserts something today, but a new case with empty lists passes on its exit code alone.

**Current Code**:

```rust
for word in whole_words { /* assert */ }
for stem in stems { /* assert */ }
if missing == Missing::ApplicationLogin { assert!(run.output.contains(&database.app), ...); }
```

**Recommended Improvement**:

```rust
// each case carries one required expectation, asserted unconditionally
let names_it = (case.expect)(&database, &words(&run.output));
assert!(names_it, "{missing:?}: the output must name the precondition:\n{}", run.output);
```

**Benefits**: A case cannot pass without a message check.

**Priority**: Locked file: Correct Course at the next revision.

### 3. VAL-8 selects the expected Ingress result with an `if`

**Severity**: P1 (High)
**Location**: `mise-tasks/check/chart.test.mjs:245`
**Row**: H3
**Provenance**: introduced
**Criterion**: Determinism (no conditionals)
**Knowledge Base**: [test-quality.md](../../../.agents/skills/bmad-testarch-test-review/resources/knowledge/test-quality.md)

**Issue Description**:
`if (!mode.ingress) { assert.deepEqual(ingresses, []); continue; }` chooses the expected value per mode. Both branches assert, and the modes are a constant table, so the practical risk is low.

**Recommended Improvement**:

```javascript
{ name: 'Ingress', args: ['--values', INGRESS_VALUES], type: 'ClusterIP', ingresses: 1 },
// ...
assert.equal(ingresses.length, mode.ingresses, `${mode.name}: Ingresses for the agent port`);
```

**Priority**: Locked file: Correct Course at the next revision.

### 4. VAL-5 observation window is a blind sleep

**Severity**: P1 (High)
**Location**: `control-plane/tests/queue.rs:92`
**Row**: H1
**Provenance**: introduced
**Criterion**: Hard Waits
**Knowledge Base**: [timing-debugging.md](../../../.agents/skills/bmad-testarch-test-review/resources/knowledge/timing-debugging.md)

**Issue Description**:
The contract requires a 5-second observation window. The test sleeps for it and reads `val_5_runs` only afterwards. The window is correct; the blind sleep is the defect.

**Current Code**:

```rust
rolled_back.rollback().await?;
tokio::time::sleep(OBSERVE_AFTER).await;
```

**Recommended Improvement**:

```rust
rolled_back.rollback().await?;
// The window stays 5 s, but any further completion fails at once.
assert!(tokio::time::timeout(OBSERVE_AFTER, completed.recv()).await.is_err(), "no further job completes");
```

**Priority**: Locked file: Correct Course at the next revision. The oracle does not change, so Test Architect approval is enough (validation-mechanism refinement).

### 5. VAL-6 asserts seven properties in one test

**Severity**: P2 (Medium)
**Location**: `mise-tasks/check/chart.test.mjs:146`
**Row**: M3
**Provenance**: introduced
**Criterion**: Maintainability
**Knowledge Base**: [test-quality.md](../../../.agents/skills/bmad-testarch-test-review/resources/knowledge/test-quality.md)

**Issue Description**: Image digests, Secret separation, generated passwords, hook annotations, probes, the telemetry flag and PVC defaults fail under one name. The contract's VAL-6 evidence lists all seven, so the bundle is forced by the contract.

**Recommended Improvement**: At the next revision, split VAL-6 into per-property tests or sub-tests (`t.test`) that keep the VAL-6 ID.

### 6. VAL-2 asserts three subjects in one test

**Severity**: P2 (Medium)
**Location**: `control-plane/tests/migrate.rs:65`
**Row**: M3
**Provenance**: introduced
**Criterion**: Maintainability

**Issue Description**: Database state, the bucket (91-95) and credential redaction (146-158) fail under "prepares the database once". AC-2 contains all three; the VAL-2 expected evidence names only the database state.

**Recommended Improvement**: At the next revision, give the bucket and redaction checks their own tests with the VAL-2 ID.

### 7. Chart render suite has no grouping

**Severity**: P2 (Medium)
**Location**: `mise-tasks/check/chart.test.mjs:146`
**Row**: M4
**Provenance**: introduced
**Criterion**: Isolation / Maintainability

**Issue Description**: Five top-level tests, no `describe`. The house corpus also uses no `describe`, but M4 is an Absolute row.

**Recommended Improvement**: Wrap the five tests in `describe('chart render (STORY-1.2)', ...)` at the next revision. A `describe` changes the reported test name; keep the CI binding (`junit-contract`) in step.

### 8. Unnamed agent port

**Severity**: P3 (Low) · **Location**: `mise-tasks/check/chart.test.mjs:235` (also 241, 254) · **Row**: L6
Name the port: `const AGENT_PORT = 8443; // AC-11`. Locked file.

### 9. Unnamed external sentinels

**Severity**: P3 (Low) · **Location**: `mise-tasks/check/chart-external.test.mjs:63` · **Row**: L6
`'db.external.example'`, `'verify-full'` and `'eu-west-1'` come from `ci/external-values.yaml` with no name or comment. Not locked: fix now.

### 10. Implementation-shaped unit test names

**Severity**: P3 (Low) · **Location**: `control-plane/src/postgres/migrate.rs:182`, `control-plane/src/postgres/mod.rs:176` · **Row**: L5
Rename `parses_timeouts` and `quotes_identifiers` to the behaviour they prove. Not locked: fix now.

---

## Best Practices Found

### 1. Black-box binary harness with a clean environment

**Location**: `control-plane/tests/blackbox/mod.rs:64`
**Pattern**: The tests set only the documented `ARMOURY_*` variables after `env_clear()`, so the environment names are the contract, and nothing leaks from the caller.

### 2. Control in the same test

**Location**: `web/e2e/airgap.spec.ts:124`
**Pattern**: The unselected test container reaches every blocked target in the same test, so a failure from the control-plane Pod can only come from the policy.

### 3. Objects found by behaviour

**Location**: `mise-tasks/check/chart.test.mjs:102`
**Pattern**: `bundledSecrets` finds each Secret by which Pods read it, not by name, so a rename cannot hide a wrong reference.

### 4. Destructive guard

**Location**: `web/e2e/cluster.ts:93`, `web/playwright.config.ts:7`
**Pattern**: Destructive specs are excluded by file (no tag that changes the reported name) and refuse any namespace except `armoury-ci-*` and `pr-<n>`.

---

## Contract Traceability (AC ↔ VAL ↔ test)

| VAL | Covers | Level (planned = actual) | Test | Bidirectional | Observable oracle | Note |
| --- | --- | --- | --- | --- | --- | --- |
| VAL-1 | AC-1, AC-12 | e2e | `install.spec.ts::fresh install is ready with bundled storage @VAL-1` | yes | yes | Runs before durability (R5 fix confirmed in `okteto.yaml`). |
| VAL-2 | AC-2 | integration | `migrate.rs::val_2_…` | yes | yes | Order of AC-2 not evidenced by decision of Daniel (TEA ATDD). M3. |
| VAL-3 | AC-2 | integration | `migrate.rs::val_3_…` | yes | yes | Exits no earlier than the timeout; host named; no password. |
| VAL-4 | AC-3 | integration | `readiness.rs::val_4_…` | yes | yes | Advisory: no mid-run database loss. |
| VAL-5 | AC-5 | integration | `queue.rs::val_5_…` | yes | yes | River kept; H1. |
| VAL-6 | AC-4, AC-3 | analysis | `chart.test.mjs::VAL-6 …` | yes | yes | AC-4 "creates both logins and the AGE extension" is proven at run time by VAL-1/VAL-2, not by the render (route to `trace`). M3. |
| VAL-7 | AC-6 | analysis | `chart.test.mjs::VAL-7 …` | yes | yes | Extended by non-locked `chart-external.test.mjs`. |
| VAL-8 | AC-11 | analysis | `chart.test.mjs::VAL-8 …` | yes | yes | H3 (low practical risk). |
| VAL-9 | AC-7 | integration | `migrate.rs::val_9_…` | yes | yes | H3. |
| VAL-10 | AC-8 | e2e | `durability.spec.ts::… @VAL-10` | yes | yes | Three Pods replaced (new UIDs); markers read back. |
| VAL-11 | AC-9 | e2e | `install.spec.ts::… @VAL-11` | yes | yes | — |
| VAL-12 | AC-10 | integration | `instance.rs::val_12_…` | yes | yes | Fast tier (no database). |
| VAL-13 | AC-10 | e2e | `airgap.spec.ts::… @VAL-13` | yes | yes | Same-test control. |
| VAL-14 | AC-12 | manual demonstration | `ci:e2e` + `mise run e2e` | yes | yes | Dev-owned; rerun here. |
| VAL-15 | AC-13 | manual inspection | README review | yes | yes | Test Architect-owned; executed here. |
| VAL-16 | AC-10 | analysis | `chart.test.mjs::VAL-16 …` | yes | partly | External branch proves only the DNS rule (H3 #1). |
| VAL-17 | AC-1 | analysis | `chart.test.mjs::VAL-17 …` | yes | yes | — |

Every AC maps to at least one VAL, and every VAL maps to an AC. No acceptance test duplicates another at a more expensive level; the four e2e specs cover only cluster behaviour (install, origin, durability, egress). Non-contract tests: `grants.rs`, `chart-external.test.mjs`, the `blob` unit tests (review-loop additions; in contract scope, no VAL ID by design).

## Evidence Candidates (independent, for Code Review to verify)

All on change `rvmxpznu` (commit `09b35d2d4624`, same tree as `352377aecb37`). These are local runs. No CI run exists yet; delivered-phase validation needs the CI JUnit results.

| VAL | Result candidate | Evidence (project files) | Run |
| --- | --- | --- | --- |
| VAL-1 | PASS | `evidence/1-2/tea-review-ci-e2e.log` (line 341); `evidence/1-2/tea-review-val-14-e2e-dev.log` | `mise run ci:e2e`, namespace `armoury-ci-20261203225741-35908-17059` |
| VAL-2 | PASS | `evidence/1-2/tea-review-test-db.log` | `mise run check:test-db` (7/7) |
| VAL-3 | PASS | `evidence/1-2/tea-review-test-db.log` | same |
| VAL-4 | PASS | `evidence/1-2/tea-review-test-db.log` | same |
| VAL-5 | PASS | `evidence/1-2/tea-review-test-db.log` | same |
| VAL-6 | PASS | `evidence/1-2/tea-review-chart-tests.log`; `evidence/1-2/tea-review-test-tasks.log` | `node --test`; `mise run check:test-tasks` (26/26) |
| VAL-7 | PASS | same | same |
| VAL-8 | PASS | same | same |
| VAL-9 | PASS | `evidence/1-2/tea-review-test-db.log` | `mise run check:test-db` |
| VAL-10 | PASS | `evidence/1-2/tea-review-ci-e2e.log` (line 348) | `mise run ci:e2e` |
| VAL-11 | PASS | `evidence/1-2/tea-review-ci-e2e.log` (line 342) | `mise run ci:e2e` |
| VAL-12 | PASS | `evidence/1-2/tea-review-test-rust.log` | `mise run check:test-rust` (11/11) |
| VAL-13 | PASS | `evidence/1-2/tea-review-ci-e2e.log` (line 692) | `mise run ci:e2e`, after the air-gapped redeploy |
| VAL-14 | PASS | `evidence/1-2/tea-review-ci-e2e.log` (all specs pass, namespace deleted, lines 696-733); `evidence/1-2/tea-review-val-14-e2e-dev.log` (only `install.spec.ts` and `smoke.spec.ts` ran; Pod names, UIDs and restarts unchanged) | manual demonstration, rerun by TEA |
| VAL-15 | PASS | `evidence/1-2/tea-review-val-15-inspection.md` | manual inspection by TEA |
| VAL-16 | PASS (oracle partly vacuous, see H3 #1) | `evidence/1-2/tea-review-chart-tests.log`; `evidence/1-2/tea-review-test-tasks.log` | `node --test` |
| VAL-17 | PASS | same | same |

CI binding preview: `evidence/1-2/tea-review-junit-binding.log`. `junit-contract` binds all 15 mechanical VALs to STORY-1.2 with full file identity, and `validate --phase delivered --json` reports `passed` for each.

## Proposed Waivers

None. Test Review does not waive the H1/H3 findings. Only Daniel (product) and the Test Architect at a Correct Course can accept them, with reason, owner, impact, mitigation and expiry.

## Predicted Delivered-Validation Gaps

1. Validation Results table is empty (all 17 VALs): Code Review writes it.
2. Review Record fields (`Reviewed by`, `Review session`, `Reviewed at`) are pending: Code Review writes them with a session ID that differs from `e1c6b09c-…` and `4a0cea65-…`.
3. CI results: no CI run of this tree exists. `ci` with `--require-jj` needs the CI JUnit reports; the local preview passes.
4. No other delivered-phase error.

---

## Test File Analysis

| File | Lines | Framework | Tests | Locked |
| --- | --- | --- | --- | --- |
| `control-plane/tests/migrate.rs` | 280 | Rust, `#[sqlx::test]` | 3 | yes |
| `control-plane/tests/readiness.rs` | 106 | Rust, `#[sqlx::test]` | 1 | yes |
| `control-plane/tests/queue.rs` | 105 | Rust, `#[sqlx::test]` | 1 | yes |
| `control-plane/tests/instance.rs` | 40 | Rust | 1 | yes |
| `control-plane/tests/grants.rs` | 51 | Rust, `#[sqlx::test]` | 1 | no |
| `control-plane/tests/blackbox/{mod,database,s3_stub}.rs` | 293, 132, 160 | Rust harness | — | mod, database: yes |
| `control-plane/src/{blob/mod,postgres/mod,postgres/migrate}.rs` (test modules) | 122, 13, 13 | Rust unit | 3, 2, 1 | no |
| `mise-tasks/check/chart.test.mjs` | 339 | node:test | 5 | yes |
| `mise-tasks/check/chart-external.test.mjs` | 91 | node:test | 2 | no |
| `web/e2e/install.spec.ts` | 81 | Playwright | 2 | yes |
| `web/e2e/durability.spec.ts` | 159 | Playwright | 1 | yes |
| `web/e2e/airgap.spec.ts` | 144 | Playwright | 1 | yes |
| `web/e2e/cluster.ts` | 171 | Playwright helper | — | yes |

Priority distribution: the tests carry VAL IDs, not priority markers. All ACs in scope are P0 except AC-11 to AC-13 (P1).

---

## Context and Integration

### What the Context Said

The context is the approved r2 contract, its ATDD checklist and the implementation diff `917cd406..rvmxpznu`. The context raised the H3 #1 impact (the VAL-16 oracle says "bundled and external values") and the VAL-6 note. It waived nothing.

### Related Artifacts

- **Story File**: [spec-1-2-install-the-control-plane-with-one-helm-command-durable-stor.md](../../implementation-artifacts/spec-1-2-install-the-control-plane-with-one-helm-command-durable-stor.md)
- **Test Design**: [atdd-checklist-1-2-install-the-control-plane-with-one-helm-command-durable-stor.md](../atdd-checklist-1-2-install-the-control-plane-with-one-helm-command-durable-stor.md)
- **Risk Assessment**: high
- **Linear**: story INF-24 stays In Review. The manifest has no agreed `bmad-testarch-test-review` item, so no Linear issue changes.

---

## Knowledge Base References

- [test-quality.md](../../../.agents/skills/bmad-testarch-test-review/resources/knowledge/test-quality.md)
- [data-factories.md](../../../.agents/skills/bmad-testarch-test-review/resources/knowledge/data-factories.md)
- [test-levels-framework.md](../../../.agents/skills/bmad-testarch-test-review/resources/knowledge/test-levels-framework.md)
- [selective-testing.md](../../../.agents/skills/bmad-testarch-test-review/resources/knowledge/selective-testing.md)
- [test-healing-patterns.md](../../../.agents/skills/bmad-testarch-test-review/resources/knowledge/test-healing-patterns.md)
- [selector-resilience.md](../../../.agents/skills/bmad-testarch-test-review/resources/knowledge/selector-resilience.md)
- [timing-debugging.md](../../../.agents/skills/bmad-testarch-test-review/resources/knowledge/timing-debugging.md)
- [playwright-cli.md](../../../.agents/skills/bmad-testarch-test-review/resources/knowledge/playwright-cli.md)

For coverage mapping, consult `trace` workflow outputs.

---

## Next Steps

### Immediate Actions (Before Code Review closes the story)

1. **Decide the route for the locked-file findings** (H3 #1-#3, H1 #4, M3 #5-#6, M4 #7, L6 #8)
   - Options: Correct Course r3 now; or Code Review records them as known test debt for the next revision. Only Daniel decides.
   - Priority: P1 · Owner: Daniel
2. **Close the VAL-16 external gap without touching a locked file**: in `chart-external.test.mjs`, assert that host-name endpoints render exactly the DNS rule.
   - Priority: P1 · Owner: Dev (Build) · Effort: minutes
3. **Fix the non-locked LOW findings** (#9, #10).
   - Priority: P3 · Owner: Dev
4. **Run CI on this tree** so that delivered-phase validation reads real CI JUnit results.
   - Priority: P0 · Owner: Code Review

### Follow-up Actions

1. Clean up the durability markers and the test-db roles (advisory). Target: backlog.
2. Consider `bmad-testarch-trace` for this high-risk story (AC-4 render vs. run-time proof).

### Re-Review Needed?

⚠️ Re-review after the route decision: only the changed tests need a new review.

---

## Decision

**Recommendation**: Request Changes

**Rationale**:
The ledger has 4 HIGH findings, so the rule computes Request Changes. The suite is strong as acceptance evidence: every VAL passed again independently, and no locked test was weakened. The one finding with real impact is the vacuous external branch of VAL-16. The other HIGH findings have low practical risk but match their registry rows. Green automation alone is not approval. Code Review owns the final evidence and the acceptance decision.

> Test quality needs improvement with 70/100 score. 0 critical violations; 4 HIGH violations pose a false-pass or timing risk, and most sit in locked files that need Correct Course.

---

## Appendix

### Violation Summary by Location

| Location | Severity | Row | Issue | Fix |
| --- | --- | --- | --- | --- |
| `control-plane/src/postgres/mod.rs:176` | P3 | L5 | name restates the function | rename |
| `control-plane/src/postgres/migrate.rs:182` | P3 | L5 | name restates the function | rename |
| `control-plane/tests/migrate.rs:65` | P2 | M3 | three subjects in VAL-2 | split (CC) |
| `control-plane/tests/migrate.rs:265` | P1 | H3 | per-case conditional assertions | one required expectation per case (CC) |
| `control-plane/tests/queue.rs:92` | P1 | H1 | blind 5 s sleep | timeout on `completed.recv()` (CC) |
| `mise-tasks/check/chart-external.test.mjs:63` | P3 | L6 | unnamed sentinels | name them |
| `mise-tasks/check/chart.test.mjs:146` | P2 | M3 | seven properties in VAL-6 | split (CC) |
| `mise-tasks/check/chart.test.mjs:146` | P2 | M4 | no grouping | `describe` (CC) |
| `mise-tasks/check/chart.test.mjs:235` | P3 | L6 | unnamed port 8443 | constant (CC) |
| `mise-tasks/check/chart.test.mjs:245` | P1 | H3 | `if` selects expected Ingress result | table value (CC) |
| `mise-tasks/check/chart.test.mjs:302` | P1 | H3 | loop runs zero times | explicit expectation (CC or non-locked test) |

CC: the file is locked; the change needs Correct Course.

### Related Reviews

| File | Score | Grade | Critical | Status |
| --- | --- | --- | --- | --- |
| [Story 1.1 test review](test-review-1-1-monorepo-scaffold-with-an-aggregate-local-gate-and-ci.md) | — | — | — | previous story |

---

## Review Metadata

**Generated By**: BMad TEA Agent (Test Architect)
**Workflow**: testarch-test-review v5.0
**Review ID**: test-review-1-2-install-the-control-plane-with-one-helm-command-durable-stor-20261203
**Timestamp**: 2026-12-03 23:10:00 UTC
**Run ID**: 2026-12-03T22-56-29-990Z
**Version**: 1.0

---

## Reviewed Files

- control-plane/tests/migrate.rs
- control-plane/tests/readiness.rs
- control-plane/tests/queue.rs
- control-plane/tests/instance.rs
- control-plane/tests/grants.rs
- control-plane/tests/blackbox/mod.rs
- control-plane/tests/blackbox/database.rs
- control-plane/tests/blackbox/s3_stub.rs
- control-plane/src/blob/mod.rs
- control-plane/src/postgres/mod.rs
- control-plane/src/postgres/migrate.rs
- mise-tasks/check/chart.test.mjs
- mise-tasks/check/chart-external.test.mjs
- web/e2e/install.spec.ts
- web/e2e/durability.spec.ts
- web/e2e/airgap.spec.ts
- web/e2e/cluster.ts

## Review Context

- _bmad-output/implementation-artifacts/spec-1-2-install-the-control-plane-with-one-helm-command-durable-stor.md
- _bmad-output/test-artifacts/atdd-checklist-1-2-install-the-control-plane-with-one-helm-command-durable-stor.md
- web/playwright.config.ts
- okteto.yaml
- mise-tasks/ci/e2e
- mise-tasks/e2e
- .config/nextest.toml
- README.md
- charts/armoury/README.md

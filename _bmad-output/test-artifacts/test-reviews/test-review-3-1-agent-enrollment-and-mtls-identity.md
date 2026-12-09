---
workflowType: 'testarch-test-review'
stepsCompleted: ['step-01-load-context', 'step-02-discover-tests', 'step-03-quality-evaluation', 'step-03f-aggregate-scores', 'step-04-generate-report']
lastStep: 'step-04-generate-report'
lastSaved: '2026-12-09'
inputDocuments:
  - '_bmad-output/implementation-artifacts/spec-3-1-agent-enrollment-and-mtls-identity.md'
  - '_bmad-output/test-artifacts/atdd-checklist-3-1-agent-enrollment-and-mtls-identity.md'
  - 'project-context.md'
  - '_bmad/custom/story-lifecycle.md'
  - '.agents/skills/bmad-testarch-test-review/steps-c/criteria-registry.md'
---

# Test Quality Review: Story 3.1 (agent enrollment and mTLS identity)

**Quality Score**: 85/100 (B - Good)
**Raw Deduction Score**: 85/100
**Score Cap**: none (no Critical or High finding)
**Review Date**: 2026-12-09 (second run; the first run gave 79/100, Request Changes)
**Review Scope**: directory (the story's test files); the second run checked the fix change `znvzovsm` against each finding
**Reviewer**: TEA Agent (unattended loop run)

---

Note: This review audits existing tests; it does not generate tests.
Coverage mapping and coverage gates are out of scope here. Use `trace` for coverage decisions.

## Executive Summary

**Overall Assessment**: Good

**Recommendation**: Approve with Comments
**Verdict Rule**: No Critical or High, effective score >= 70, and findings remain => Approve with Comments.

**Context Basis**: pr_diff
**Execution Mode**: sequential (second run); subagent (first run)

The story's tests are strong. Every test that the `## AC-to-test` table names exists, runs the served binary or the real code, and asserts behaviour that a caller can see. The second run found all six findings of the first run fixed in `znvzovsm` (test code only):

1. The expired-token case now waits on the database clock, the clock that `consume` uses (`store.rs:133`). The registry H2 row is closed.
2. A certificate of an earlier generation must now get `Answer::Closed`. Without the handshake check, the `admit` layer answers 403 `CERTIFICATE_REFUSED`, so the test fails. The AC 2 gap is closed.

Only structure and naming rows stay open (M1 to M4, L6). The team verdict treats them as low; they do not change whether a test can fail.

### Key Strengths

- Served tests with a `rustls` client prove AC 2 at the real port, including `Answer::Closed` after a revocation.
- Mutation-resistant checks: a CSR that claims another cluster, a forged CSR signature, a concurrent double enrolment, exact ledger entry lists and exact payload keys.
- Secret searches cover the database, the ledger, history tables and the server log, with a control that proves that the search can find a value.

### Key Weaknesses

- [M3] Three tests check several unrelated things (`clusters.rs:21`, `agent_gateway.rs:21`, `connections.spec.ts:15`).
- [M4] `clusters.test.ts` and `chart-agent.test.mjs` have no `describe` group.

### Advisory Observations

- The agent port's free-port pick releases the port before the server binds it, so a restart can race another test (fails loudly, never passes wrongly).
- `a_lifetime_outside_its_range_refuses_the_start` starts the binary seven times in the database test program, but uses no database.

### Summary

No test is disabled, focused, tautological or without an assertion. The first run found one registry HIGH (a clock comparison across two hosts), one medium AC finding (a mutation that no test caught) and four low findings. The second run found all of them fixed. The remaining registry rows are structure and style.

## Quality Criteria Assessment

| Criterion | Status | Violations | Notes |
| Disabled, focused, tautological, no assertion (C1-C4, C6) | PASS | 0 | none found |
| Mock asserted against itself (C5) | PASS | 0 | every test calls real code |
| Hard waits (H1) | PASS | 0 | bounded condition polls only |
| Wall-clock fixture (H2) | PASS | 0 | fixed: `agent_enrollment.rs:196-209` polls the database clock |
| Conditional assertions (H3) | PASS | 0 | chart RBAC `if` is backed by an unconditional check |
| Shared state (H4) | PASS | 0 | each served test has its own database, server and folder |
| Shape-only assertion (H10) | PASS | 0 | |
| File size (H5) | PASS | 0 | largest file 329 lines |
| Navigation without response wait (M1) | WARN | 1 | `connections.spec.ts:90` |
| Repeated payload (M2) | WARN | 1 | `clusters.rs:46` |
| Test checks unrelated things (M3) | WARN | 3 | see Key Weaknesses |
| No describe grouping (M4) | WARN | 2 | repo `node:test` files use no `describe` (0 of 19) |
| Unexplained values (L6) | WARN | 6 | tolerances and token probes |
| Convention rows (priority markers, test IDs, network-first, factories) | n/a | 0 | absent in the baseline |
| Playwright Utils (M9, L9, M10) | n/a | 0 | flag on, package absent: run `framework` if the utilities are wanted |

## Quality Score Breakdown

```text
Starting Score:          100
Critical Violations:     -0 × 10 = -0
High Violations:         -0 × 5 = -0
Medium Violations:       -7 × 2 = -14
Low Violations:          -6 × 1 = -6

Bonus Points:
  Excellent BDD:         +5
  Comprehensive Fixtures: +0
  Data Factories:        +0
  Network-First:         +0
  Perfect Isolation:     +0
  All Test IDs:          +0
                         --------
Total Bonus:             +5

Raw Deduction Score:     85/100
Score Cap:               none
Effective Score:         85/100
Grade:                   B
```

## Critical Issues (Must Fix)

None open. The first run's one HIGH is fixed (see "Fixed since the first run").

## Fixed since the first run

Checked in `znvzovsm` (`test(story-3.1): address the TEA test review findings`, test code only):

| First-run finding | Fix seen in the code | Can the test fail now? |
| --- | --- | --- |
| [H2, HIGH] The expired-token wait compares the local clock with the database clock (`agent_enrollment.rs:197`) | The test polls `SELECT now() > $1::timestamptz` on its own autocommit `PgConnection`, bound to `short.expires_at`, with a 30 s bound (`agent_enrollment.rs:196-209`) | Yes: it waits on the clock that `consume` checks (`store.rs:133`), so a skipped expiry check still gives a certificate and fails `TOKEN_EXPIRED` |
| [AC 2, medium] No test fails when the generation check goes from the handshake (`agent_gateway.rs:108`, `clusters.rs:224`) | Both places require `Answer::Closed` for the earlier-generation certificate on a new connection | Yes: without the handshake check (`listener.rs:118`), the `admit` layer answers 403 `CERTIFICATE_REFUSED` (`enrol.rs:96`), which is `Answer::Refused`. The open-connection case still asserts that 403 code for the `admit` layer |
| [low] e2e leaves a live token in the dev namespace (`connections.spec.ts:85`) | `finally` revokes the run's cluster again; the cleanup only warns, then signs out and closes the context in an inner `finally` | Not a test assertion; the dev database shows 0 unused live tokens for the last three e2e clusters |
| [low] AC 3 row names no single-use and lifetime test | The row names `agent_enrollment.rs::a_reused_or_expired_token_is_refused` | Table row true |
| [low] The one-entry check reads only the cluster subject (`clusters.rs:258`) | `ELSEWHERE` counts `cluster.%` entries under any other subject, asserted 0 after the events and after the second revocation | Yes: an entry under another subject fails it. Each `#[sqlx::test]` has its own database and this test makes one cluster, so the 0 is exact |
| [low] A client timeout reads as `Answer::Closed` (`blackbox/agent_port.rs:257`) | `error.is_timeout()` returns an error on send and on the body read | Yes: a hung server now fails the test instead of passing a refusal check |

## Recommendations (Should Fix)

### 1. Structure rows (registry MEDIUM, triaged low for the verdict)

- [M3] Split the RBAC and name checks out of `clusters.rs:21`, and the port and TLS-only checks out of `agent_gateway.rs:21`. The e2e test (`connections.spec.ts:15`) keeps one sign-in on purpose.
- [M2] `clusters.rs:46,57,63` build `json!({"name": …})` inline; add `Server::post_cluster`.
- [M4] `clusters.test.ts:54` and `chart-agent.test.mjs:16` have no `describe`. The repository's `node:test` files use none (0 of 19), so a change is optional.
- [M1] `connections.spec.ts:90` reloads and asserts without a response wait; the web-first assertion retries, so it is not flaky now.
- [L6] Name the tolerances (`agent_enrollment.rs:108`, `clusters.rs:166`), `NAME_LIMIT + 1` at `api.rs:245`, the lifetime bounds at `mod.rs:142`, and the token probe lengths (`identity/tests.rs:106`, `clusters.test.ts:32`).

These rows do not change whether a test can fail. The team verdict treats them as low.

## Best Practices Found

### 1. A CSR that claims another cluster

`agent_enrollment.rs:35-46` sends a CSR with a forged cluster URN and asserts that the certificate names the token's cluster and holds the agent's own key.

### 2. Secret searches with a positive control

`evidence_coverage.rs::no_cluster_secret_reaches_ledger_or_history` plants a value first, so an empty search result cannot come from a broken search.

### 3. A concurrent double enrolment

`agent_enrollment.rs:113-131` races two enrolments with one token and asserts exactly one certificate and one ledger entry.

## Test File Analysis

### File Metadata

- Served Rust tests (`check:test-db`): `agent_enrollment.rs` (292 lines, 3 tests), `agent_gateway.rs` (255, 4), `clusters.rs` (329, 3), `evidence_coverage.rs` (313, the AC 6 test and markers), `roles.rs` (293, the route-role table).
- Support: `tests/blackbox/{agent_identity,agent_messages,agent_port,clusters,tls_capture,evidence_search}.rs`.
- Unit tests: `agent/src/identity/tests.rs` (242 lines, 8 tests); inline modules in `control-plane/src/agentgw/{listener,authority,token,api,mod}.rs`.
- Node: `mise-tasks/check/chart-agent.test.mjs` (125 lines, 5 tests). Web: `clusters.test.ts` (100 lines, 4 tests), `web/e2e/connections.spec.ts` (113 lines, 1 test).

### Assertions Analysis

Std `assert!`/`assert_eq!` with a message that prints the answer; Vitest `expect`; Playwright web-first `expect`. No assertion is conditional or unreachable.

## Context and Integration

### What the Context Said

The spec's six ACs, the I/O matrix and the `## AC-to-test` table. Each row is true: the named tests exist and exercise the AC (details in the spec's `### Test Review Findings`). The agent binary's own enrolment and renewal loop have no automated test; DW-123 (Story 3.2) owns that.

### Related Artifacts

- Spec: `_bmad-output/implementation-artifacts/spec-3-1-agent-enrollment-and-mtls-identity.md`
- ATDD checklist: `_bmad-output/test-artifacts/atdd-checklist-3-1-agent-enrollment-and-mtls-identity.md`

### Dev environment

- First run: `localhost:8080/readyz` answered 200. `mise run e2e` passed 53 of 53 against the dev deployment (2026-12-09, 10.3 min), `connections.spec.ts` included.
- Second run: `/readyz` and `/api/v1/readyz` answered 200. The product code is unchanged since `ppnqxvsm`, which the dev deployment serves. Playwright `e2e/connections.spec.ts` passed against `localhost:8080` (26.0 s): add a cluster, the token block, revoke, "New token", reload, and the new cleanup. The dev database shows `e2e-1796812461822` `revoked` with 0 unused live tokens.

## Knowledge Base References

`test-quality.md`, `test-levels-framework.md`, `selective-testing.md`, `timing-debugging.md`, `criteria-registry.md`.

## Next Steps

### Immediate Actions (Before Merge)

None. The close stage runs `mise run check:codeql`, `mise run e2e` and CI as the lifecycle says.

### Optional

1. The structure and naming rows under Recommendations, in a later story that touches these files.

## Decision

**Recommendation**: Approve with Comments (team verdict `test_review: 'passed'`: no high or medium finding is open).

Model note: the team policy names `anthropic/claude-fable-5-2` for the workers. In the first run it answered HTTP 429 (rate limit) for every launch, so the six workers ran on the session model. The second run checked six fixes in five test files and used no workers.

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

**Quality Score**: 79/100 (C - Acceptable)
**Raw Deduction Score**: 80/100
**Score Cap**: 79/100
**Score Override Rule**: Highest severity HIGH caps effective score at 79: min(raw deduction score 80, 79) = 79.
**Review Date**: 2026-12-09
**Review Scope**: directory (the story's test files)
**Reviewer**: TEA Agent (unattended loop run)

---

Note: This review audits existing tests; it does not generate tests.
Coverage mapping and coverage gates are out of scope here. Use `trace` for coverage decisions.

## Executive Summary

**Overall Assessment**: Acceptable

**Recommendation**: Request Changes
**Verdict Rule**: Critical = 0 and High > 0 => Request Changes (1 High).

**Context Basis**: pr_diff
**Execution Mode**: subagent

The story's tests are strong. Every test that the `## AC-to-test` table names exists, runs the served binary or the real code, and asserts behaviour that a caller can see. Most mutations of the security rules fail a test: a second use of a token, a skipped expiry check, a plain token in the database, a missing handshake revocation check, a secret in a ledger payload. Two gaps stay open, and both are cheap to fix:

1. The generation check at the handshake and on each request can go without a failing test (medium, AC 2).
2. The expired-token case compares the local clock with the database clock (registry H2, HIGH; nondeterministic, AC 4).

### Key Strengths

- Served tests with a `rustls` client prove AC 2 at the real port, including `Answer::Closed` after a revocation.
- Mutation-resistant checks: a CSR that claims another cluster, a forged CSR signature, a concurrent double enrolment, exact ledger entry lists and exact payload keys.
- Secret searches cover the database, the ledger, history tables and the server log, with a control that proves that the search can find a value.

### Key Weaknesses

- [H2] `control-plane/tests/agent_enrollment.rs:198` waits on the local clock for a token whose expiry is the database clock.
- [M3] Three tests check several unrelated things (`clusters.rs:21`, `agent_gateway.rs:21`, `connections.spec.ts:15`).
- [M4] `clusters.test.ts` and `chart-agent.test.mjs` have no `describe` group.

### Advisory Observations

- The `blackbox` port client maps every transport error, a client timeout included, to `Answer::Closed`, so a hung server reads as a refusal.
- The agent port's free-port pick releases the port before the server binds it, so a restart can race another test (fails loudly, never passes wrongly).
- `a_lifetime_outside_its_range_refuses_the_start` starts the binary seven times in the database test program, but uses no database.

### Summary

No test is disabled, focused, tautological or without an assertion. The one registry HIGH is a clock comparison across two hosts. The AC audit adds one medium finding (a mutation that no test catches) and three low findings. The remaining registry rows are structure and style.

## Quality Criteria Assessment

| Criterion | Status | Violations | Notes |
| Disabled, focused, tautological, no assertion (C1-C4, C6) | PASS | 0 | none found |
| Mock asserted against itself (C5) | PASS | 0 | every test calls real code |
| Hard waits (H1) | PASS | 0 | bounded condition polls only |
| Wall-clock fixture (H2) | FAIL | 1 | `agent_enrollment.rs:198` |
| Conditional assertions (H3) | PASS | 0 | chart RBAC `if` is backed by an unconditional check |
| Shared state (H4) | PASS | 0 | each served test has its own database, server and folder |
| Shape-only assertion (H10) | PASS | 0 | |
| File size (H5) | PASS | 0 | largest file 322 lines |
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
High Violations:         -1 × 5 = -5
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

Raw Deduction Score:     80/100
Score Cap:               79/100 (HIGH)
Effective Score:         79/100
Grade:                   C
```

## Critical Issues (Must Fix)

### 1. The expired-token wait compares two clocks [H2, HIGH]

- **Where:** `control-plane/tests/agent_enrollment.rs:197-206`.
- **What:** `expires_at` is the database `now() + 1s` (`agentgw/store.rs:80`), and `consume` checks `expires_at > now()` on the database (`store.rs:133`). The test waits until the clock of the test host passes `expires_at`. The database runs in a Pod on another host. If the test host runs ahead by more than the poll slack, the token is still valid, a certificate is issued and `assert_code("TOKEN_EXPIRED")` fails as if the expiry check were broken.
- **Smallest fix:** before the late enrolment, poll the database clock: `SELECT now() > $1` bound to `short.expires_at`, with the existing `becomes_true` bound of 30 s.

## Recommendations (Should Fix)

### 1. Prove the generation check at the handshake and per request [AC audit, medium]

- **Where:** `control-plane/tests/agent_gateway.rs:108-112`; the same weak check at `control-plane/tests/clusters.rs:224-227`.
- **What:** after a new enrolment, the earlier-generation certificate is only checked with `is_refusal()`. If `AND generation = $2` goes from `store::admitted` (`store.rs:173`), the listener (`listener.rs:118`) and the `admit` layer (`enrol.rs:93`) let the old certificate in, and the renew handler's own check (`enrol.rs:197`) still answers 403. The test passes. T5 and the frozen "Enrol again" row require the refusal at accept and on each request, and Story 3.2's stream routes will rely on `admit` only.
- **Smallest fix:** require `matches!(answer, Answer::Closed(_))` for the earlier-generation certificate, as the revoked loop at `agent_gateway.rs:131-138` does.

### 2. Do not leave a live token in the shared dev deployment [AC audit, low]

- **Where:** `web/e2e/connections.spec.ts:85`.
- **What:** after the revocation, the test clicks "New token" and never withdraws it. Each run leaves a valid token for one hour, and an enrolment with it clears the revocation.
- **Smallest fix:** in `finally`, revoke the cluster again through `POST /api/v1/clusters/{id}/revocations`; a second revocation withdraws an unused token.

### 3. Name the single-use and lifetime test in the AC 3 row [AC audit, low]

- **Where:** the spec's `## AC-to-test` table, AC 3 row.
- **What:** AC 3 says "single-use, time-limited". The tests in that row never use a token twice or check its expiry; `agent_enrollment.rs::a_reused_or_expired_token_is_refused` (AC 4 row) does.
- **Smallest fix:** add that test to the AC 3 row.

### 4. Count every cluster ledger entry, not only the cluster subject [AC audit, low]

- **Where:** `control-plane/tests/clusters.rs:258` and `:300`.
- **What:** `ledger_types` filters by `cluster:<id>`, so a second entry for one event under another subject passes.
- **Smallest fix:** also assert that `SELECT count(*) FROM evidence.ledger WHERE entry_type LIKE 'cluster.%'` equals the expected count.

### 5. Keep a client timeout apart from a refusal [advisory, low]

- **Where:** `control-plane/tests/blackbox/agent_port.rs:257-264`.
- **What:** every `reqwest` error becomes `Answer::Closed`. `clusters.rs:226` is the last call of its test, so a hung server passes it.
- **Smallest fix:** return an error when `error.is_timeout()`.

### 6. Structure rows (registry MEDIUM, triaged low for the verdict)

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

- Served Rust tests (`check:test-db`): `agent_enrollment.rs` (283 lines, 3 tests), `agent_gateway.rs` (254, 4), `clusters.rs` (322, 3), `evidence_coverage.rs` (313, the AC 6 test and markers), `roles.rs` (293, the route-role table).
- Support: `tests/blackbox/{agent_identity,agent_messages,agent_port,clusters,tls_capture,evidence_search}.rs`.
- Unit tests: `agent/src/identity/tests.rs` (242 lines, 8 tests); inline modules in `control-plane/src/agentgw/{listener,authority,token,api,mod}.rs`.
- Node: `mise-tasks/check/chart-agent.test.mjs` (125 lines, 5 tests). Web: `clusters.test.ts` (100 lines, 4 tests), `web/e2e/connections.spec.ts` (97 lines, 1 test).

### Assertions Analysis

Std `assert!`/`assert_eq!` with a message that prints the answer; Vitest `expect`; Playwright web-first `expect`. No assertion is conditional or unreachable.

## Context and Integration

### What the Context Said

The spec's six ACs, the I/O matrix and the `## AC-to-test` table. Each row is true: the named tests exist and exercise the AC (details in the spec's `### Test Review Findings`). The agent binary's own enrolment and renewal loop have no automated test; DW-123 (Story 3.2) owns that.

### Related Artifacts

- Spec: `_bmad-output/implementation-artifacts/spec-3-1-agent-enrollment-and-mtls-identity.md`
- ATDD checklist: `_bmad-output/test-artifacts/atdd-checklist-3-1-agent-enrollment-and-mtls-identity.md`

### Dev environment

`localhost:8080/readyz` answered 200. `mise run e2e` passed 53 of 53 against the dev deployment (2026-12-09, 10.3 min), `connections.spec.ts` included (add a cluster, the token block, revoke through the confirmation, "New token", reload).

## Knowledge Base References

`test-quality.md`, `test-levels-framework.md`, `selective-testing.md`, `timing-debugging.md`, `criteria-registry.md`.

## Next Steps

### Immediate Actions (Before Merge)

1. Fix Critical Issue 1 and Recommendation 1 (Build, as ordinary test changes).
2. Optionally fix Recommendations 2 to 5 in the same change.
3. Run `mise run check:test-db` and `mise run check`, then the TEA test review again.

## Decision

**Recommendation**: Request Changes

Model note: the team policy names `anthropic/claude-fable-5-2` for the workers. It answered HTTP 429 (rate limit) for every launch and a one-word probe, so the six workers ran on the session model.

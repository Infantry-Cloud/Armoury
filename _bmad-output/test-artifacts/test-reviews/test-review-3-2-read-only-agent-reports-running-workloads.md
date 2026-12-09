---
workflowType: 'testarch-test-review'
stepsCompleted: ['step-01-load-context', 'step-02-discover-tests', 'step-03-quality-evaluation', 'step-03f-aggregate-scores', 'step-04-generate-report']
lastStep: 'step-04-generate-report'
lastSaved: '2026-12-09'
inputDocuments:
  - '_bmad-output/implementation-artifacts/spec-3-2-read-only-agent-reports-running-workloads.md'
  - '_bmad-output/test-artifacts/atdd-checklist-3-2-read-only-agent-reports-running-workloads.md'
  - 'project-context.md'
  - '_bmad/custom/story-lifecycle.md'
  - '.agents/skills/bmad-testarch-test-review/steps-c/criteria-registry.md'
  - '.agents/skills/bmad-testarch-test-review/resources/knowledge/test-quality.md'
  - '.agents/skills/bmad-testarch-test-review/resources/knowledge/test-levels-framework.md'
  - '.agents/skills/bmad-testarch-test-review/resources/knowledge/timing-debugging.md'
---

# Test Quality Review: Story 3.2 (read-only agent reports running workloads)

**Quality Score**: 76/100 (C - Acceptable)
**Raw Deduction Score**: 76/100
**Score Cap**: 79 (highest severity HIGH); min(76, 79) = 76
**Review Date**: 2026-12-09
**Review Scope**: directory (the 35 test and test-support files that the story range `bebd479d..cb9d92d5` adds or changes)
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

The story's tests are strong at the security rules. Every rule of the spec's Always list has a test that fails under its direct mutation. Each test that the `## AC-to-test` table names exists, the test runner reaches it, and it exercises its AC.

Eight findings are open at medium or above. Six of them are AC rules that survive a one-line product change; four of the six were proven by a mutation run in a copy of the repository (see "Mutation runs"). The other two are timing defects in the Playwright specs. Each fix is a small change in an existing test, except the renewal test (finding 4).

### Key Strengths

- Refusals are enclosed by controls: a valid stream before, the current certificate after, and a row count after every refused stream (`agent_report_refusals.rs:91-146`).
- The handler's own statuses are exact: `PERMISSION_DENIED` on an open stream of an earlier generation and of a revoked cluster, `UNAUTHENTICATED` over HTTP/1.1.
- Cluster isolation is tested on writes, on removals (a delta names the other cluster's pod UID), on reads and on heartbeats.
- The RBAC test is an allow-list: the flattened rule set of each binding of the agent's ServiceAccount is compared for equality, in both scopes.
- The identity Secret tests record what the mocked API server saw (method, path, content type, whole body), so a create or a replace fails.
- Agent timing tests run on paused tokio time with exact instants; the heartbeat test of the control plane reads the database clock on both sides.

### Key Weaknesses

- [H2] `web/e2e/connections.spec.ts:96`: the 2 s life of "Copied" is measured in real time and accepted from 1.5 s to 3.0 s.
- [M3] `control-plane/tests/agent_reports.rs:34`: one 228-line test asserts eight subjects.
- [M3] `control-plane/tests/agent_report_refusals.rs:60`: one test covers five refusal behaviours.
- [M3] `web/e2e/connections.spec.ts:82`: the story adds four subjects to a test of two earlier stories.
- [M1] `web/e2e/connections.spec.ts:87`: a one-shot read of the command with no readiness signal for the instance call.

### Advisory Observations

- `web/e2e/home.spec.ts:165` stubs the posture but not the findings call, so the new test reads the deployment's real findings.
- `web/e2e/agent.spec.ts` signs in at line 39 but opens its `try` at line 70; the revoke and the sign-out in `finally` are not guarded.
- `a_bad_page_of_running_containers_is_refused` enrols an agent that it does not need; `create_cluster` is sufficient.
- The trust sentence is copied into five test files, and the gRPC status codes are named in two files and bare in `blackbox/agent_stream.rs:57`.
- `agent/src/report/channel/tests.rs:58` frees a port and then expects a refusal, while other tests of the same program bind port 0.
- `install.test.ts:63` finds the scroll block with a structural regex. The worker reported it as L1; it is not a DOM locator, so it has no deduction.

### Summary

No test is disabled, focused, tautological or without an assertion. No mock is asserted against itself. The registry found 1 HIGH, 10 MEDIUM and 4 LOW rows. The AC audit found 6 surviving mutations at medium and 2 timing defects at medium (one is the registry HIGH), plus 12 low findings. The team verdict is `changes-requested`.

## Quality Criteria Assessment

| Criterion | Status | Violations | Notes |
| --- | --- | --- | --- |
| Disabled or focused tests (C1, C2) | PASS | 0 | `requireDisposableNamespace` throws, it does not skip |
| Explicit assertions (C3, C4, C6, H10, M6) | PASS | 0 | every async call in the story hunks is awaited |
| Mock asserted against itself (C5) | PASS | 0 | every mock has a call into the code under test before the assertion |
| Hard waits (H1) | PASS | 0 | bounded condition polls only in the story hunks |
| Wall-clock fixture (H2) | FAIL | 1 | `connections.spec.ts:96` |
| Conditional assertions (H3) | PASS | 0 | loops run over fixed tables |
| Shared state (H4) | PASS | 0 | each served test has its own database, server and folder |
| File size (H5) | PASS | 0 | largest file 433 lines |
| Network-first (M1) | WARN | 1 | `connections.spec.ts:87` |
| Repeated payload (M2) | WARN | 1 | `clusters.test.ts:131` |
| Test checks unrelated things (M3) | WARN | 4 | see Recommendations |
| No describe grouping (M4) | WARN | 4 | two new files, two files that the story extends |
| Fragile selector (L1) | WARN | 2 | `page.locator('code')` in two e2e specs |
| Unexplained values (L6) | WARN | 2 | cursor and limit probes |
| BDD naming (L5), assertion style (L7) | PASS | 0 | established 8 of 8 sampled |
| Priority markers (L2), test IDs (L3) | PASS (n/a) | 0 | the repo uses no such convention (0 of 8 sampled) |
| Playwright Utils (M9, L9), Pact.js Utils (M10) | n/a | 0 | the flag is on, the package is not installed: run `framework` if the utilities are wanted |
| Mobile and Pact rows (C7, H6-H9, M8, L4, L8) | PASS (n/a) | 0 | no Maestro flow, no Pact file |

Convention baseline: 153 test files outside the review set, 40 scanned, 8 read (`control-plane/tests/{agent_enrollment,enumeration_failures,evidence_ledger,feed_kinds,health_storage,migrate,onboarding_runs,readiness_store}.rs`).

## Quality Score Breakdown

```text
Starting Score:          100
Critical Violations:     -0 × 10 = -0
High Violations:         -1 × 5 = -5
Medium Violations:       -10 × 2 = -20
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

Raw Deduction Score:     76/100
Score Cap:               79
Effective Score:         76/100
Grade:                   C
```

Dimension scores of the workers (information only): determinism 90, isolation 80, maintainability 55, performance 95.

## Critical Issues (Must Fix)

No registry CRITICAL row fired. The findings below are the ones that the team verdict counts at medium or above. Finding 7 is the registry HIGH row.

### 1. A digest-only change of a container has no test (AC 2, AC 3; matrix "Pod change")

**Location**: `control-plane/tests/agent_reports.rs:175`
**Problem**: The one changed pod of the delta changes the image reference and the digest of `app` together. So each comparison in `running.rs:140` hides the other. A moved tag that runs on a new digest is the main datum of the story.
**Surviving mutation** (by reading the SQL): delete `AND i.digest IS NOT DISTINCT FROM c.digest` in `running.rs:140`. The old row stays open, `ON CONFLICT DO NOTHING` drops the new sighting, and the inventory shows a digest that does not run.
**Fix**: In `changed`, keep the `app` image `registry.example/shop/web:1.4` and change only its digest to `rolled`. Give `proxy` a new image with its old digest. Update `after_delta`.

### 2. No unresolved container is reported two times (AC 2; matrix "Snapshot again")

**Location**: `control-plane/tests/agent_reports.rs:73`
**Problem**: "Present rows keep `first_seen_at`" is asserted only for a container with a digest. The comparison of two `NULL` digests is never exercised.
**Surviving mutation** (by reading the SQL): `IS NOT DISTINCT FROM` becomes `=` in `running.rs:140`. Each snapshot then ends and opens every unresolved row again.
**Fix**: Make the `shell` container of `debug_pod` unresolved (`None`) and update the expected lines. The assertions at lines 241-251 then fail under the mutation. As an alternative, add an unresolved container to `kept` in `agent_report_validity.rs:37`: the table dump comparison then fails.

### 3. A change inside a listed pod has no test in the agent (AC 2; matrix "Pod change")

**Location**: `agent/src/watch/change_tests.rs:58`
**Problem**: The test reads only the key set of the published map and never applies a known pod with other containers.
**Surviving mutation** (proven by a run, 28 of 28 pass): `agent/src/watch/mod.rs:230` `if set.contains_key(&uid) == found.is_some()`. A container that starts again on a new digest is then never published, so no delta is sent.
**Fix**: After the `Apply(b)` step at line 85, apply pod `b` with a second running container or another `imageID`. Assert that the channel changed and that `uid-b` holds the new containers.

### 4. No test shows that a renewed identity opens a new stream (AC 3, T7)

**Location**: `agent/src/report/tests.rs:112`
**Problem**: The test proves that `until_ended` returns `Ended::Renewed`. Nothing drives `run` to a second dial or shows that the new stream uses the renewed certificate. The e2e spec never renews.
**Surviving mutation** (proven by a run, 28 of 28 pass): `agent/src/report/mod.rs:60` `Ended::Renewed => return,`. The agent then stops its reports at the first renewal.
**Fix**: Add one `run`-level test. After the first stream opens, send a second identity and assert that a second connection arrives with the second certificate and without the 5 s backoff. This needs an in-process `rustls` and HTTP/2 acceptor, or a small product seam (pass the connect function into `run`).

### 5. The protocol test reads only the `Report` call (AC 5; Always "no SBOM, package, finding or scan field in `proto/agent/v1`")

**Location**: `agent-proto/tests/report_fields.rs:36`
**Problem**: The allow-list holds the messages that `AgentReports.Report` reaches. The banned-word loop runs over the same set after the equality check, so it cannot fail by itself.
**Surviving mutations** (both proven by a run): `repeated string packages = 2;` on `RenewRequest`; a second call `rpc Sboms(stream Sbom) returns (ReportReceipt)` with `message Sbom { bytes document = 1; repeated string packages = 2; }`. The control (`packages` on `Container`) fails the test.
**Fix**: Assert that the services of the package are exactly `[AgentReports]` and its methods exactly `[Report]`. Run the banned-word loop over every field of every message of `armoury.agent.v1`.

### 6. The exact-rule check never renders the one-liner's own values (AC 1, NFR9)

**Location**: `mise-tasks/check/chart-agent-rbac.test.mjs:122`
**Problem**: Each exact-rule assertion renders without `enrollment.token` and `controlPlane.address`, which the one-liner always sets. The render with both values (line 136) checks only the environment and the enrollment Secret.
**Surviving mutation** (proven by a run, 43 of 43 pass): a Role and a RoleBinding for the agent's ServiceAccount with `get`, `list`, `delete` on `secrets`, inside `{{- if .Values.enrollment.token }}` of `enrollment-secret.yaml`. The real one-liner install grants it.
**Fix**: At line 122, pass the one-liner values to `agentAlone` (`{ [install.values.address]: address, [install.values.token]: token }`). Run the two scope checks of the first test with `agent.enrollment.token` and `agent.controlPlane.address` set too.

### 7. [H2] The 2 s life of "Copied" is measured in real time (AC 6, UX-DR42)

**Location**: `web/e2e/connections.spec.ts:96`
**Problem**: Two `Date.now()` readings bound the label's life to 1.5 s to 3.0 s. A slow `toHaveText('Copied')` round trip (more than 500 ms) or a late poll (more than 1 s) fails the test at random. A reset at 1.6 s or at 2.9 s passes.
**Fix**: Use the Playwright clock (`@playwright/test` 1.65.1): `await page.clock.install()` before the click, `fastForward(1_999)` and expect "Copied", then `fastForward(1)` and expect "Copy". Delete the `Date.now()` arithmetic.

### 8. The agent's own row is asserted on an answer that did not wait for it (AC 7)

**Location**: `web/e2e/agent.spec.ts:157`
**Problem**: The poll at lines 119-136 waits for the control-plane row and a heartbeat. The agent sends its first heartbeat at once (`tokio::time::interval`, first tick at 0). The agent's own Pod can be absent from the first snapshot and arrive as a later delta. Two workers found this independently. The spec runs first in `ci:e2e` at the close push, so a random failure there stops the close.
**Fix**: Add the agent's own row to the polled value (`self: latest.rows.some(...)`) and expect `self: true`.

## Recommendations (Should Fix)

### 1. Low findings of the AC audit

- `control-plane/tests/blackbox/running.rs:138`: `Server::running` asks for `limit=2` but never checks the page size. A dropped `LIMIT` (`running/page.rs:134`) passes. Fix: return an error when `items.len() > 2`.
- `agent/src/report/mod.rs:91`: `HEARTBEAT * 10` at the one production call site passes (proven by a run); the constant itself is pinned. Fix: remove the `every` parameter so that `session` reads `HEARTBEAT`.
- `agent/src/watch/tests.rs:24`: each owner fixture is one reference with `controller: true`. `owners.first()` in `controller()` passes (proven by a run). Fix: two table cases.
- `control-plane/tests/agent_heartbeats.rs:28`: "no heartbeat yet" does not wait for the snapshot, so it cannot fail. Fix: wait for one row first, or delete the assertion.
- `control-plane/tests/agent_reports.rs:236`: only the open count of `uid-web` is asserted. Fix: `(0, 3)`. No test pins the absent `DELETE` right on `agentgw.containers`.
- `control-plane/src/agentgw/running/tests.rs:66`: the test says that the last duplicate wins but asserts only the count.
- `mise-tasks/check/chart-agent-rbac.test.mjs:54`: `aggregationRule` on the agent ClusterRole is not read. Fix: one `assert.equal(role.aggregationRule, undefined)`.
- `agent/src/report/tests.rs:158`: the positive control has the same 500 ms real-time window as the negative case. Fix: 10 s for the control.
- `web/src/lib/clusters/install.test.ts:46`: the order "rules before the command" is asserted on a form of `AgentInstall` that no page renders. The rule that matters is covered: the rules show before a token exists.
- `web/e2e/agent.spec.ts:57,119`: the Role form is read from an environment variable only; the test sees one snapshot and one heartbeat, no delta.
- Spec `## AC-to-test` row 7 and `agent.spec.ts:1` say that the test settles DW-123. The renewal half of DW-123 is not in the test.

### 2. Registry rows (triaged low for the team verdict)

- [M3] `agent_reports.rs:34`, `agent_report_refusals.rs:60`, `agent_report_refusals.rs:205` (the 404 of an unknown cluster inside the revocation test), `connections.spec.ts:82`.
- [M4] `chart-agent-rbac.test.mjs:61`, `install.test.ts:24`, `home.spec.ts:165`, `clusters.test.ts:118`.
- [M2] `clusters.test.ts:131`: the `EnrollmentToken` props are built inline three times.
- [M1] `connections.spec.ts:87`: add `await expect(command).toContainText(filled)` before the read.
- [L6] `running/tests.rs:138`, `agent_report_refusals.rs:267`. [L1] `home.spec.ts:214`, `connections.spec.ts:85`: use `getByRole('region', { name: 'The install command' })`.

These rows do not change whether a test can fail.

## Mutation runs

Run in a copy of the repository outside the synced folder (`/tmp/armoury-mut`, its own target folder, removed afterwards), so the dev deployment never saw a mutated file.

| Mutation | Result |
| --- | --- |
| `watch/mod.rs:230` content comparison becomes key presence | survives: `cargo test -p armoury-agent` 28 of 28 |
| `report/mod.rs:60` `Ended::Renewed => return` | survives: 28 of 28 |
| `report/mod.rs:91` `HEARTBEAT * 10` | survives: 28 of 28 |
| `watch/mod.rs:68` `owners.first()` | survives: 28 of 28 |
| `agent.proto` `packages` on `RenewRequest`; a second `rpc Sboms` | survive: `report_fields` passes |
| `enrollment-secret.yaml` extra Role and RoleBinding under the token condition | survives: chart tests 43 of 43 |
| Control: `HEARTBEAT` 300 s | killed: `heartbeats_are_due_every_30_seconds` fails |
| Control: `packages` on `Container` | killed: `the_report_carries_only_locations_and_digests` fails |

The two control-plane mutations (findings 1 and 2) were judged from the SQL text; their tests need the database Pod.

## Best Practices Found

### 1. A delta that names another cluster's pod

`agent_reports.rs:186` puts the bystander cluster's pod UID into the `removed_pod_uids` of the other cluster and asserts that the bystander's row stays.

### 2. A size limit tested from both sides

`agent_report_refusals.rs:226-256` sends 4,300 valid pods (above 16 MiB, refused) and 1,300 valid pods (5 MiB, above tonic's default, stored).

### 3. A whole-table dump for "nothing was written"

`agent_report_validity.rs:17` compares every row as text, open or ended, after each of ten invalid reports.

## Test File Analysis

### File Metadata

- Served Rust tests (`check:test-db`): `agent_reports.rs` (262 lines, 1 test), `agent_report_refusals.rs` (281, 4), `agent_report_validity.rs` (128, 1), `agent_heartbeats.rs` (71, 1), `agent_unresolved.rs` (56, 1); changed hunks in `roles.rs`, `evidence_coverage.rs`, `instance.rs`.
- Support: `tests/blackbox/{agent_stream,running}.rs` (new), `agent_port.rs`, `agent_messages.rs`.
- Unit tests: `agent/src/{watch/{tests,list_tests,change_tests}.rs, report/tests.rs, report/channel/tests.rs, identity/{secret,renewal}/tests.rs}` (28 tests in the agent), `control-plane/src/agentgw/running/tests.rs`, `agent-proto/tests/{report_fields,val_2_roundtrip}.rs`.
- Node: `mise-tasks/check/chart-agent-rbac.test.mjs` (148 lines, 6 tests); changed hunks in three chart test files.
- Web: `install.test.ts` (82 lines, 5 tests), changed hunks in `clusters.test.ts`, `home.test.ts`, `surfaces.test.ts`; `web/e2e/agent.spec.ts` (180, 1 test), changed hunks in `connections.spec.ts`, `home.spec.ts`.

### Assertions Analysis

Std `assert!`/`assert_eq!` with a message that prints the answer; `node:assert/strict`; Vitest `expect`; Playwright web-first `expect` and `expect.poll`. No assertion is conditional or unreachable.

## Context and Integration

### What the Context Said

The spec's seven ACs, the I/O matrix, the Always list and the `## AC-to-test` table. Each row is true in this sense: the named tests exist, the runner reaches them, and they exercise the AC. Two rows claim more than the tests show: row 3 for "a renewed identity opens a new stream" (finding 4) and row 7 for DW-123 (the renewal half).

### Related Artifacts

- Spec: `_bmad-output/implementation-artifacts/spec-3-2-read-only-agent-reports-running-workloads.md`
- ATDD checklist: `_bmad-output/test-artifacts/atdd-checklist-3-2-read-only-agent-reports-running-workloads.md`

### Excluded From Review Set

None. `control-plane/tests/database.rs` and `control-plane/src/httpapi/tests.rs` changed by `mod` lines and one route line only; they were read.

### Test runs of this session

- `cargo test -p armoury-agent`: 28 of 28. `cargo test -p agent-proto`: 2 of 2.
- `node --test mise-tasks/check/chart*.test.mjs`: 43 of 43.
- Vitest, the four story files: 69 of 69.
- Not run here: `mise run check:test-db` (157 of 157) and the full `mise run check` are the Code Review runs of record on the same product code (`cb9d92d5`). `web/e2e/agent.spec.ts` has not run in any environment; it refuses the dev namespace.

### Dev environment

`localhost:8080/readyz` and `/api/v1/readyz` answered 200. The control-plane Pod holds the same 242 source files as the workstation (`control-plane/src`, migrations, `agent-proto/src`, `proto`, `web/build`, `Cargo.lock`; equal SHA-256 sum). `GET /api/v1/instance` names `armoury-agent-port.danielboothcloud.svc:8443`. `mise run e2e` passed 54 of 54 against the deployment (12.4 min), with `connections.spec.ts` (27.6 s) and the new Home test (5.1 s).

## Knowledge Base References

`test-quality.md`, `test-levels-framework.md`, `timing-debugging.md`, `criteria-registry.md`.

## Next Steps

### Immediate Actions (Before Merge)

1. Build fixes findings 1 to 8 as ordinary test changes (finding 4 can need a small product seam).
2. Build runs `mise run check`, `mise run check:test-db` and `mise run e2e`, then the test review runs again.

### Optional

1. The low findings and the registry structure rows under Recommendations.

## Decision

**Recommendation**: Request Changes (team verdict `test_review: 'changes-requested'`: eight findings at medium or above are open).

Model note: the seven read-only reviewers (four registry workers and three AC auditors) ran on `anthropic/claude-fable-5-2`, the model that the team policy names. No launch failed.

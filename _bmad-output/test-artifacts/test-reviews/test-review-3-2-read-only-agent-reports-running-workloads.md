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

**Quality Score**: 83/100 (B - Good)
**Raw Deduction Score**: 83/100
**Score Cap**: 89 (highest severity MEDIUM); min(83, 89) = 83
**Review Date**: 2026-12-09 (second run; the first run gave 76/100, C, Request Changes)
**Review Scope**: directory (the story's test files); the second run checked the fix change `nymvntnl` (`19b19fa0`) against each finding of the first run
**Reviewer**: TEA Agent (unattended loop run)

---

Note: This review audits existing tests; it does not generate tests.
Coverage mapping and coverage gates are out of scope here. Use `trace` for coverage decisions.

## Executive Summary

**Overall Assessment**: Good

**Recommendation**: Approve with Comments
**Verdict Rule**: No Critical or High, effective score >= 70, and findings remain => Approve with Comments.

**Context Basis**: pr_diff
**Execution Mode**: subagent

The second run found all 20 findings of the first run fixed in `nymvntnl`: the eight at medium or above and the twelve low ones. The change holds test code only, plus one product line (`report::session` reads `HEARTBEAT`).

This run did not rely on the record of Build. It ran 21 product mutations in a copy of the repository; each one fails a test of the story (see "Mutation runs"). It also ran `mise run ci:e2e` on the workstation. That run is the first run of `web/e2e/agent.spec.ts` in any environment, and the test passed.

Only structure and naming rows stay open (M2, M3, M4, L1, L6). They do not change whether a test can fail, so the team verdict counts them as low.

### Key Strengths

- Each AC rule that the first run found unprotected now has a test that fails under its direct mutation (21 of 21 mutations fail a test).
- The renewal test reads the client certificate of each connection at an in-process TLS acceptor. It fails for no reconnect, a late reconnect, a reconnect with the old certificate and an old connection that stays open.
- The protocol test is an allow-list of the whole package `armoury.agent.v1`: its one service, its one method, each message, each field and each enum.
- The RBAC test compares the bound rules for equality with no values and with the values of the one-liner, in both scopes.
- The "Copied" check runs on a paused page clock: 1,999 ms keeps "Copied", one more millisecond gives "Copy".
- The inventory test separates a digest change from an image change, and reports an unresolved container two times.

### Key Weaknesses

- [M3] `control-plane/tests/agent_reports.rs:34`: one test of about 240 lines asserts eight subjects (the table rights are a new one).
- [M3] `control-plane/tests/agent_report_refusals.rs:55`: one test covers five refusal behaviours.
- [M3] `control-plane/tests/agent_report_refusals.rs:200`: the revocation test also asserts the 404 of an unknown cluster.
- [M3] `web/e2e/connections.spec.ts:84`: the story adds five subjects to a test of two earlier stories.
- [M4] `mise-tasks/check/chart-agent-rbac.test.mjs:69`: six tests without a `describe` group.

### Advisory Observations

- `agent/src/report/renewal_tests.rs:131`: the message "the first connection stays open" states the failure. The other messages of the test state the expected result.
- `agent/src/report/renewal_tests.rs:124`: the reconnect has 3 s of real time, which must stay below the 5 s first retry. A runner without CPU time for 3 s fails the test with no defect.
- `control-plane/tests/agent_heartbeats.rs:71`: `assert!(later > first)` repeats the filter of the poll before it.
- `control-plane/tests/agent_report_refusals.rs:242`: the valid 5 MiB report now stores one row. No served test stores a report of many rows; DW-122 holds the 30 s observation.
- `control-plane/tests/agent_report_refusals.rs:259` enrols an agent that it does not need; `create_cluster` is sufficient.
- `web/e2e/agent.spec.ts:52-59` repeats the sign-in and the cookie parse of five other specs.

### Summary

No test is disabled, focused, tautological or without an assertion. No mock is asserted against itself. The registry found 0 HIGH, 9 MEDIUM and 4 LOW rows (first run: 1 HIGH, 10 MEDIUM, 4 LOW). The registry HIGH row (H2) and the M1 row are closed. The team verdict is `passed`: no high or medium finding is open.

## Quality Criteria Assessment

| Criterion | Status | Violations | Notes |
| --- | --- | --- | --- |
| Disabled or focused tests (C1, C2) | PASS | 0 | `agent.spec.ts` is left out of `mise run e2e` with a true reason; `ci:e2e` runs it |
| Explicit assertions (C3, C4, C6, H10, M6) | PASS | 0 | each spawned task is joined or aborted |
| Mock asserted against itself (C5) | PASS | 0 | each test double is read by the code under test first |
| Hard waits (H1) | PASS | 0 | the one `sleep` is the 250 ms interval of a bounded condition poll |
| Wall-clock fixture (H2) | PASS | 0 | fixed: `connections.spec.ts:100-108` uses the paused page clock |
| Conditional assertions (H3) | PASS | 0 | loops run over fixed tables |
| Shared state (H4) | PASS | 0 | each served test has its own database, server and port |
| File size (H5) | PASS | 0 | largest file 277 lines |
| Network-first (M1) | PASS | 0 | fixed: `toContainText(filled)` waits for the address before the one read |
| Repeated payload (M2) | WARN | 1 | `clusters.test.ts:131` (unchanged file) |
| Test checks unrelated things (M3) | WARN | 4 | see Key Weaknesses |
| No describe grouping (M4) | WARN | 4 | `chart-agent-rbac.test.mjs:69` and three unchanged files |
| Fragile selector (L1) | WARN | 2 | `page.locator('code')` in two e2e specs |
| Unexplained values (L6) | WARN | 2 | cursor and limit probes |
| BDD naming (L5), assertion style (L7) | PASS | 0 | established 8 of 8 sampled |
| Priority markers (L2), test IDs (L3) | PASS (n/a) | 0 | the repo uses no such convention (0 of 8 sampled) |
| Playwright Utils (M9, L9), Pact.js Utils (M10) | n/a | 0 | the flag is on, the package is not installed: run `framework` if the utilities are wanted |
| Mobile and Pact rows (C7, H6-H9, M8, L4, L8) | PASS (n/a) | 0 | no Maestro flow, no Pact file |

Convention baseline: 174 test files outside the review set, 40 scanned, 8 read (`control-plane/tests/{agent_enrollment,enumeration_failures,evidence_ledger,feed_kinds,health_storage,migrate,onboarding_runs,readiness_store}.rs`).

The four workers scored the 13 test files that `nymvntnl` changed (5 MEDIUM, 3 LOW after the removal of one duplicate M4). The rows of the files that the change did not touch come from the first run (4 MEDIUM, 1 LOW): M4 at `install.test.ts:24`, `home.spec.ts:165` and `clusters.test.ts:118`, M2 at `clusters.test.ts:131`, L1 at `home.spec.ts:214`.

## Quality Score Breakdown

```text
Starting Score:          100
Critical Violations:     -0 × 10 = -0
High Violations:         -0 × 5 = -0
Medium Violations:       -9 × 2 = -18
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

Raw Deduction Score:     83/100
Score Cap:               89
Effective Score:         83/100
Grade:                   B
```

Dimension scores of the workers on the 13 changed files (information only): determinism 100, isolation 95, maintainability 69, performance 100.

## Critical Issues (Must Fix)

None open. No registry CRITICAL or HIGH row fired. The first run's eight findings at medium or above are fixed (see "Fixed since the first run").

## Fixed since the first run

Checked in `nymvntnl` (`test(story-3.2): address test review findings`, `19b19fa0`). "Fails now" names a mutation that this run made in a copy of the repository.

| First-run finding | Fix seen in the code | Can the test fail now? |
| --- | --- | --- |
| 1. A digest-only change has no test (`agent_reports.rs:175`) | The delta keeps the image of `app` on a new digest and gives `proxy` a new image on its old digest; `uid-web` is `(2, 2)` after it (`agent_reports.rs:170-214`) | Yes. Without the digest comparison, and without the image comparison, "the inventory after the delta" does not arrive in 30 s |
| 2. No unresolved container is reported two times (`agent_reports.rs:73`) | The `shell` container of `debug_pod` is unresolved and is in both snapshots (`:66-74`, `:230-253`) | Yes. `i.digest = c.digest` gives `uid-debug` `(1, 1)` in place of `(1, 0)` (`:243`) |
| 3. No change inside a listed pod in the agent (`change_tests.rs:58`) | After `Apply(b)`, the test applies `b` on a new digest and then with a second container, and compares the published containers with their digests (`:105-129`) | Yes. `set.contains_key(&uid) == found.is_some()` fails at `:113` |
| 4. No test shows that a renewed identity opens a new stream (`report/tests.rs:112`) | New `report/renewal_tests.rs`: `run` against an in-process TLS acceptor that reads the client certificate of each connection | Yes. `Ended::Renewed => return`, a 5 s wait before the reconnect, the first identity used again and a leaked first channel each fail it |
| 5. The protocol test reads only the `Report` call (`report_fields.rs:36`) | Exactly the service `AgentReports` with the method `Report`; the exact set of messages and fields of `armoury.agent.v1`; the enum list; the banned words over all of them and over the enum values (`:33-42`, `:82-131`) | Yes. `packages` on `RenewRequest`, a second `rpc`, an enum value with "SCAN", a new unused message and a streamed receipt each fail it |
| 6. The exact-rule checks never render the one-liner's values (`chart-agent-rbac.test.mjs:122`) | The scope checks and the Secret check run with no values and with the one-liner values from `agent-install.json`; the on-screen check renders the one-liner values (`:12-17`, `:69-88`, `:105-125`, `:134-146`) | Yes. A Role with `get`, `list`, `delete` on Secrets under the token condition fails three tests |
| 7. [H2] The 2 s of "Copied" is measured in real time (`connections.spec.ts:96`) | `page.clock.install()` before the page loads, `pauseAt` before the click, `runFor(1_999)` keeps "Copied", `runFor(1)` gives "Copy" (`:56`, `:98-108`) | Yes, by construction: with the clock paused, a reset at any time other than 2,000 ms fails one of the two checks. Build's run with `SHOWN_MS = 1_600` failed it against dev. This run: 3 of 3 passes against dev, 1 pass in `ci:e2e` |
| 8. The agent's own row is asserted on an answer that did not wait for it (`agent.spec.ts:157`) | One poll waits for the control-plane row, the heartbeat and the agent's own row (`:121-142`) | The spec passed in `mise run ci:e2e` on the workstation (7.3 s): its first run in any environment |

The twelve low findings are fixed too. Checked: the page size error in `Server::running` (`LIMIT ($7 * 2)` fails `agent_reports`); `session` without `every` (`HEARTBEAT * 10` fails `heartbeats_are_due_every_30_seconds`); four owner cases (`owners.first()` fails); "no heartbeat yet" after the stored snapshot (a heartbeat at the snapshot fails at `agent_heartbeats.rs:41`); `uid-web` `(0, 4)` and no `DELETE` or `TRUNCATE` right; the last digest of a repeated container; `aggregationRule` (fails three chart tests); the 10 s control; `toContainText(filled)`; the guarded cleanup of `agent.spec.ts`; "the enrol half of DW-123" in the header and in row 7.

## Recommendations (Should Fix)

### 1. New low findings of this run (optional)

- `agent/src/report/renewal_tests.rs:131`: change the message to the expected result, for example "the first connection closes after the renewal".
- `control-plane/tests/agent_heartbeats.rs:71`: remove `assert!(later > first)`, or assert something that the poll does not.

### 2. Registry rows (triaged low for the team verdict)

- [M3] `agent_reports.rs:34`, `agent_report_refusals.rs:55`, `agent_report_refusals.rs:200`, `connections.spec.ts:84`.
- [M4] `chart-agent-rbac.test.mjs:69`, `install.test.ts:24`, `home.spec.ts:165`, `clusters.test.ts:118`. The repository's `node:test` files use no `describe`.
- [M2] `clusters.test.ts:131`: the `EnrollmentToken` props are built inline three times.
- [L6] `running/tests.rs:143`, `agent_report_refusals.rs:263`: name the refused cursors and the limit 501.
- [L1] `connections.spec.ts:87`, `home.spec.ts:214`: use `getByRole('region', { name: 'The install command' })`.

These rows do not change whether a test can fail.

## Mutation runs

Run in a copy of the repository outside the synced folder (`/tmp/armoury-mut`, its own target folder, removed afterwards), so the dev deployment never saw a mutated file. Each product file was restored from the workstation tree and compared with `cmp`. The served tests of the copy used their own database Pod (`armoury-test-db-tea-r2-2007` in `danielboothcloud`, deleted by name afterwards).

| Mutation | Result |
| --- | --- |
| `watch/mod.rs:230` content comparison becomes key presence | fails `a_change_after_the_first_list_updates_the_running_set` (`change_tests.rs:113`) |
| `watch/mod.rs:67` `owners.first()` | fails `owners_resolve_to_their_workload` |
| `report/mod.rs:60` `Ended::Renewed` returns | fails the renewal test (no second connection) |
| `report/mod.rs:60` `Ended::Renewed` waits `FIRST_RETRY` | fails the renewal test (no connection in 3 s) |
| `report/mod.rs:56` the first identity is used for each stream | fails the renewal test (`renewal_tests.rs:125`, the certificate) |
| `report/mod.rs:88` the first channel is leaked | fails the renewal test (`renewal_tests.rs:131`, the first connection stays open) |
| `report/mod.rs:135` `interval(HEARTBEAT * 10)` | fails `heartbeats_are_due_every_30_seconds` |
| `agent.proto` `repeated string packages` on `RenewRequest` | fails `the_report_carries_only_locations_and_digests` |
| `agent.proto` a second `rpc` on `AgentReports` | fails it (the method list) |
| `agent.proto` enum value `IDENTITY_ERROR_CODE_SCAN_PENDING` | fails it (the banned words) |
| `agent.proto` a new message that nothing uses | fails it (the message set) |
| `agent.proto` `returns (stream ReportReceipt)` | fails it |
| `enrollment-secret.yaml` a Role and RoleBinding (`get`, `list`, `delete` on Secrets) under the token condition | fails three chart tests |
| `rbac.yaml` `aggregationRule` on the workloads role | fails three chart tests |
| `rbac.yaml` `patch` becomes `update` on the identity Secret | fails four chart tests |
| `rbac.yaml` `get` added on pods | fails three chart tests |
| `running.rs:140` no digest comparison | fails `a_snapshot_and_deltas_update_the_running_inventory` (the delta's digest never shows) |
| `running.rs:140` `IS NOT DISTINCT FROM` becomes `=` | fails it (`uid-debug` `(1, 1)`) |
| `running.rs:140` no image comparison | fails it (the delta's image never shows) |
| `running/page.rs:134` `LIMIT ($7 * 2)` | fails it (the page size error of `Server::running`) |
| `report.rs:163` a snapshot also records a heartbeat | fails `a_heartbeat_records_its_time` (`agent_heartbeats.rs:41`) |

Baselines of the copy before the mutations: agent 29 of 29, `report_fields` pass, the two agent chart files 11 of 11, the eight served tests of the story 8 of 8.

## Best Practices Found

### 1. A TLS acceptor that reads the client certificate

`renewal_tests.rs:87-103` accepts each connection of the real `run` loop and returns the certificate that the agent presented. The test needs no product seam.

### 2. An allow-list of a whole protocol package

`report_fields.rs:82-131` compares every message and field of `armoury.agent.v1` with a fixed set. A new message, field, enum, service or method fails the test, whatever its name.

### 3. A paused page clock for an exact time

`connections.spec.ts:98-108` pauses the page clock before the click, then moves it by 1,999 ms and by 1 ms. The check does not depend on the load of the runner.

## Test File Analysis

### File Metadata

Changed in `nymvntnl` (13 files): `agent/src/report/{renewal_tests.rs (134 lines, new, 1 test), tests.rs (175)}`, `agent/src/watch/{change_tests.rs (155), tests.rs (187)}`, `agent-proto/tests/report_fields.rs (132)`, `control-plane/src/agentgw/running/tests.rs (158)`, `control-plane/tests/{agent_heartbeats.rs (80), agent_report_refusals.rs (277), agent_reports.rs (277), blackbox/running.rs (178)}`, `mise-tasks/check/chart-agent-rbac.test.mjs (162)`, `web/e2e/{agent.spec.ts (188), connections.spec.ts (144)}`. The other 22 files of the first run's review set are unchanged.

### Assertions Analysis

Std `assert!`/`assert_eq!` with a message; `node:assert/strict`; Vitest `expect`; Playwright web-first `expect` and `expect.poll`. No assertion is conditional or unreachable.

## Context and Integration

### What the Context Said

The spec's seven ACs, the I/O matrix, the Always list and the `## AC-to-test` table. Each row is true: each named test exists (27 Rust test functions, 6 chart tests, 2 e2e tests checked by name), the runner reaches it (`tests/database.rs`, `tests/standalone.rs`, the `okteto.yaml` e2e command), and it exercises its AC. Row 3 now names the renewal test, and row 7 says "the enrol half of DW-123". Row 7 has a new result from this run: `agent.spec.ts` passed in `mise run ci:e2e`.

### Related Artifacts

- Spec: `_bmad-output/implementation-artifacts/spec-3-2-read-only-agent-reports-running-workloads.md`
- ATDD checklist: `_bmad-output/test-artifacts/atdd-checklist-3-2-read-only-agent-reports-running-workloads.md`

### Excluded From Review Set

None.

### Test runs of this session

All on the tree of `nymvntnl` (`19b19fa0`).

- `cargo test -p armoury-agent`: 29 of 29. `cargo test -p agent-proto`: pass (2 test programs).
- `node --test mise-tasks/check/chart*.test.mjs`: 43 of 43.
- Vitest, the four story files: 69 of 69.
- The eight served tests of the story (`agent_reports`, `agent_heartbeats`, `agent_report_refusals`, `agent_report_validity`, `agent_unresolved`) with `cargo nextest --profile ci-db` and a filter, in the copy: 8 of 8 (47.5 s).
- `mise run ci:e2e` on the workstation: exit 0. Namespace `armoury-ci-20261209201058-1080-24159` (created and deleted by the task). 56 of 56 e2e tests passed (5.9 min), with `agent.spec.ts` (7.3 s), `connections.spec.ts` (3.8 s) and the Home one-liner test (1.3 s); durability 1 of 1 (48.0 s); the air-gap spec 1 of 1 (20.1 s) after the air-gapped redeploy.
- Not run here: the full `mise run check` and the full `mise run check:test-db` (Build's runs of record on this tree: exit 0, and 157 of 157); `mise run check:codeql` (close stage).

### Dev environment

`localhost:8080/readyz` and `/api/v1/readyz` answered 200. The control-plane Pod holds the workstation's files: equal SHA-256 sums for `control-plane/src/agentgw/running.rs`, `control-plane/tests/agent_reports.rs` (changed in this stage), `web/src/lib/design/CopyButton.svelte` and `web/build/index.html`. `GET /api/v1/instance` names `armoury-agent-port.danielboothcloud.svc:8443`. `web/e2e/connections.spec.ts` passed 3 of 3 against the deployment with `--repeat-each=3` (27.0 s, 19.6 s, 25.2 s). The product code that the deployment serves is unchanged since the first run (`cb9d92d5`).

## Knowledge Base References

`test-quality.md`, `test-levels-framework.md`, `timing-debugging.md`, `criteria-registry.md`.

## Next Steps

### Immediate Actions (Before Merge)

None. The close stage runs `mise run check:codeql`, `mise run e2e` and CI as the lifecycle says.

### Optional

1. The two new low findings and the structure rows under Recommendations, in a later story that changes these files.

## Decision

**Recommendation**: Approve with Comments (team verdict `test_review: 'passed'`: no high or medium finding is open).

Model note: the four registry workers ran on `anthropic/claude-fable-5-2`, the model that the team policy names. No launch failed. This session did the check of the fixes, the mutation runs and the test runs.

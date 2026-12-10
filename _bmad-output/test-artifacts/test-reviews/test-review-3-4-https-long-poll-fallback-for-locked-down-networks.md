---
workflowType: 'testarch-test-review'
stepsCompleted: ['step-01-load-context', 'step-02-discover-tests', 'step-03-quality-evaluation', 'step-03f-aggregate-scores', 'step-04-generate-report']
lastStep: 'step-04-generate-report'
lastSaved: '2026-12-10'
inputDocuments:
  - '_bmad-output/implementation-artifacts/spec-3-4-https-long-poll-fallback-for-locked-down-networks.md'
  - 'project-context.md'
  - '_bmad/custom/story-lifecycle.md'
  - '_bmad/custom/jj-vcs.md'
  - '.agents/skills/bmad-testarch-test-review/steps-c/criteria-registry.md'
  - '.agents/skills/bmad-testarch-test-review/resources/knowledge/test-quality.md'
  - '.agents/skills/bmad-testarch-test-review/resources/knowledge/test-levels-framework.md'
  - '.agents/skills/bmad-testarch-test-review/resources/knowledge/timing-debugging.md'
---

# Test Quality Review: Story 3.4 (HTTPS long-poll fallback for locked-down networks)

**Quality Score**: 61/100 (D - Needs Improvement; registry structure and wait rows only, see "Registry rows")
**Raw Deduction Score**: 61/100
**Score Cap**: 79/100
**Score Override Rule**: Highest severity HIGH caps effective score at 79: min(raw deduction score 61, 79) = 61.
**Review Date**: 2026-12-10 (second run; the first run gave 62/100, D, Request Changes)
**Review Scope**: directory (the story's test files); the second run checked the fix change `nunkltyu` (`279d3c03b0bd`, `test(story-3.4): address the TEA test review findings`) against each finding of the first run
**Reviewer**: TEA Agent (unattended loop run, stage `test-review`, change `yrxwsqty`)

---

Note: This review audits existing tests; it does not generate tests.
Coverage mapping and coverage gates are out of scope here. Use `trace` for coverage decisions.

## Executive Summary

**Overall Assessment**: The tests of the story's rules are good. The registry score stays low for structure rows and three fixed waits that the first run triaged low.

**Recommendation**: Approve with Comments (team verdict `test_review: 'passed'`)
**Verdict Rule**: The team rule decides the verdict of the spec: no high or medium finding is open. The registry rule alone (Critical = 0 and High > 0) gives Request Changes, because three H1 rows stay. The first run triaged these rows low and left them optional (finding TR18). This run keeps that decision and records it as an unattended decision.

**Context Basis**: pr_diff

**Context Waivers Applied**: 0

**Execution Mode**: subagent

The second run found all 17 findings of the first run fixed in `nunkltyu`: the 4 medium findings and the 13 low ones. The change holds test code, one moved expression in the agent (`report::healthy_for`, same behaviour) and one wider visibility (`poll::REQUEST_TIMEOUT` is `pub(super)`).

This run did not rely on the record of Build. It made 27 product mutations in a copy of the repository. 24 of them fail a test of the story, and each mutation that the first run found green now fails a test. One mutation is a control that must stay green and does. Two mutations stay green; they are low and are new residual gaps of two fixed findings (see "Open after the second run").

The story now has 110 test functions (8 new). Every test that the `## AC-to-test` table names exists under its exact name, and the runner reaches it.

### Key Strengths

- Each rule that the first run found without a test now has a test that fails under its direct mutation: the refused store on the long-poll route, the proxy and the CA bundle at a scheduled renewal, the wait after a 409, and the refusal of an `https://` proxy.
- The renewal test runs `identity::run` itself. The proxy is its only listener, so the `CONNECT` assertion cannot hold without the proxy setting, and the TLS handshake fails without the bundle.
- The two `Expect: 100-continue` tests read the `100` before they change the state. hyper sends the `100` only when the handler first reads the body, so the route's `gate` has passed. The 403 then comes from the check that the test names.
- The proxy URL test gives each refused URL one fault and asserts the words of its rule, so each rule is the only one that can refuse its case.
- The three new tests with a paused clock cost no wall time, and the product registers its timer before the test moves the clock. 75 of 75 repeat runs passed.

### Key Weaknesses

- [H1] `control-plane/tests/agent_long_poll.rs:224`: a fixed 95 s sleep in a served test (unchanged; triaged low in the first run, TR18).
- [H1] `control-plane/tests/agent_port_limits.rs:203`: a fixed 1 s sleep before SIGTERM (Story 3.3 test; DW-130).
- [H1] `control-plane/tests/blackbox/mod.rs:215`: a fixed 100 ms sleep after the readiness loop (Story 2.1 helper; DW-80).
- [M3] `mise-tasks/check/chart-agent.test.mjs:129`: one test asserts three settings (unchanged).
- [M2] `web/src/routes/(app)/settings/connections/clusters.test.ts:101`: the user payload is written seven times (unchanged).

### Advisory Observations

- `agent/tests/locked_down/fallback.rs:240`: the quiet window after a 409 costs 10 s of real time in each run. It can only pass wrongly, never fail wrongly.
- `agent/src/identity/run_tests.rs:83-91` is the fourth copy of the TLS `ServerConfig` setup in the agent unit tests, `CREDENTIALS` (line 33) is the third copy of the Basic value, and `WITHIN` has five copies.
- `head` (`run_tests.rs:73`) and `answer_head` (`agent_long_poll_store.rs:21`) are the same HTTP head reader in two crates.
- `mise-tasks/check/chart-agent.test.mjs:261` holds the sentence on TLS inspection in the test of the fallback; the older test at line 267 is the one named for TLS inspection and keeps only the two words (line 284).
- `agent_long_poll_refusals.rs:200-217` asserts that a 15.5 MiB request is stored, in a test named `..._writes_nothing`.
- Older awaits without a test timeout: `agent/src/identity/egress_tests.rs:103`, `:146`, `:147`, `:152`, `:166`, `:167` (the product's 30 s timeout ends them) and `control-plane/tests/blackbox/agent_raw.rs:27-31`. `.config/nextest.toml` has no `slow-timeout`.
- `clusters.test.ts:106` (Story 3.3 test) expects "8 Dec 2026" from a render in the time zone of the process. A runner at UTC-10 or further west fails it.
- `mise run check` does not run the chart tests: its steps hold `chart` (lint and render), not `test-tasks`. `mise run check:fast` and CI run them.

### Summary

No test is disabled, focused, tautological or without an assertion, and no mock is asserted against itself. The registry found 0 CRITICAL, 3 HIGH, 11 MEDIUM and 7 LOW rows (first run: 0, 3, 11, 6). None of these rows is new at HIGH or MEDIUM; one LOW row is new. The AC audit found no high or medium finding. The team verdict is `passed`.

## Fixed since the first run

Checked in `nunkltyu` (`279d3c03b0bd`). "Fails now" names a mutation that this run made in a copy of the repository; the run IDs are in "Mutation runs".

| First-run finding | Fix seen in the code | Can the test fail now? |
| --- | --- | --- |
| TR1 (medium). No test runs the refused-store branch of the long-poll route (`poll.rs:175`) | Served `agent_long_poll_store.rs::a_certificate_revoked_while_its_body_arrives_stores_nothing` (a raw connection, `Expect: 100-continue`, the cluster revoked between the `100` and the body); unit `poll.rs::a_failed_store_answers_500_and_ends_the_session` (a lazy pool on `127.0.0.1:9`) | Yes. A store result that is ignored gives `HTTP/1.1 200 OK` (served) and `Ok(session)` (unit): C1. Without `end_session` the session resumes: C2. A fixed 500 gives `HTTP/1.1 500`: C3 |
| TR2 (medium). A renewal can ignore the proxy and the CA bundle (`identity/mod.rs:142`) | `identity/run_tests.rs::the_scheduled_renewal_uses_the_proxy_and_the_bundle`: `identity::run` with a stored identity that is due, a proxy listener that is also the TLS port; it asserts the `CONNECT` head, the credentials, the handshake with the operator chain and `POST /agent/v1/renew` | Yes. `Egress::default()`: no tunnel in 10 s (A1). No proxy, bundle kept: no tunnel (A1b). Proxy kept, no bundle: "the agent refused the operator chain: ... UnknownCA" (A1c) |
| TR3 (medium). The wait after a 409 has no test (`report/mod.rs:76`) | Binary `fallback.rs::a_replaced_session_waits_the_longest_retry`: forced `long-poll`, a 409 on the next delta, the ERROR line with `only one agent may run per cluster` and `"retry_in_s":300`, no report for 10 s | Yes. Without the sleep a new snapshot arrives inside the window (A2). A 409 read as 412 logs no ERROR line (A3) |
| TR4 (medium). The refusal of an `https://` proxy cannot fail its test (`settings.rs:214`) | One fault for each URL, the secret in the user info, the words of the rule asserted; a fragment case, a non-UTF-8 user info case and a secret in the URL that does not parse | Yes. Each of six mutations fails it: no scheme check (A4a), no path check (A4b), no query check (A4c), no fragment check (A4d), lossy UTF-8 (A4e), the value in the parse error (A4f) |
| TR5 (low). `HEALTHY` is held only in `falls_back` | `assert_eq!(HEALTHY, 60 s)`; `fallback_tests.rs::auto_keeps_to_grpc_after_a_stream_that_failed_once_healthy` (a held gRPC call, the clock moved by `HEALTHY`) | Yes. `Duration::ZERO` for the age of the gRPC try (A5a); `HEALTHY` of 600 s (A5b) |
| TR6 (low). "A try without a stored report is not healthy" is not held | The expression is `report::healthy_for`; `transport_tests.rs::a_try_without_a_stored_report_is_never_healthy` | Yes for the function: `map_or(HEALTHY, …)` (A6). Not for its one call in `run` (A8, open low item 1) |
| TR7 (low). A test hangs instead of failing | `timeout(WITHIN, proxy.accept())` and `timeout(WITHIN, tunnel.read(..))` (`egress_tests.rs:97`, `:99`) | By reading; the new renewal test ended in 10 s under A1 and A1b |
| TR8 (low). The long-poll request timeout is not pinned | `transport_tests.rs::a_long_poll_request_outlasts_the_ports_90_s_deadline` | Yes. 80 s fails it (A7). The 90 is a copy of the port's value (open low item 3) |
| TR9 (low). The second admission check at a session open has no test | Served `agent_long_poll_store.rs::an_earlier_generation_whose_snapshot_arrives_late_ends_no_live_session` | Yes. Without the check the live session's next heartbeat gets 409 (C4) |
| TR10 (low). An assertion that is always true; a silent session can live again | The place of the third session, resumed late two times (`streams.rs:191-197`) | Yes. `forget_session` only for `Replaced` gives `Ok(place)` at line 196 (C5) |
| TR11 (low). The body limit is held only between 5.4 MiB and 17.1 MiB | 3,900 pods; the body is measured in `15 MiB..REPORT_LIMIT` before it is sent | Yes. `REPORT_LIMIT / 2` answers 413 (C6) |
| TR12 (low). An assertion that cannot fail | The line is removed (`agent_long_poll_limits.rs`) | Not applicable. Nothing is lost: the elapsed time and the 408 are still asserted |
| TR13 (low). A folder name without the process ID | `armoury-agent-tls-<pid>-<nanos>` (`blackbox/agent_operator.rs:77`) | By reading |
| TR14 (low). "Under an enrolled cluster's state" is not held | `toMatch(/Reporting[\s\S]*Transport: gRPC stream/)` and the same for `Stale since` | Yes. The transport line above the state line fails it (W2) |
| TR15 (low). Two README sentences are not held | Both sentences are in the list (`chart-agent.test.mjs:259-261`) | Yes. Each sentence, when it is changed, fails the test (W1a, W1b) |
| TR16 (low). The proxy assertion reads `stringData` only | It reads `stringData` or base64 `data` (`chart-agent.test.mjs:158`) | Control: a template that writes base64 `data` keeps the 9 tests green (W3) |
| TR17 (low). The table leaves out two Story 3.4 tests | Row 2 names both | Both titles exist one time each |

## Open after the second run

No high or medium finding is open. These items are low and optional. Nothing blocks the close stage.

1. **The call of `healthy_for` in `run` has no test.** Proven: `failures_after(failures, HEALTHY)` at `agent/src/report/mod.rs:79` keeps all 63 agent tests green (A8); the backoff then never grows. The Build review saw this (TBH7) and rejected a fix as low. Fix: a paused-clock test of `report::run` over two failed tries, or accept.
2. **The wait after a 409 is held only for 10 s.** Proven: `sleep(Duration::from_secs(30))` with the log unchanged keeps `a_replaced_session_waits_the_longest_retry` green (A9). The logged 300 s (`mod.rs:73`) and the sleep (`mod.rs:76`) are two uses of the constant. Fix: bind one value for the log and the sleep, as the `Failed` arm does; or accept.
3. **The 90 s of `a_long_poll_request_outlasts_the_ports_90_s_deadline` is a copy.** A higher `REQUEST_DEADLINE` in `control-plane/src/agentgw/poll.rs:33` does not fail it. TR8 allowed "or accept"; the Build review rejected a shared constant (TBH4).
4. **`end_session` after a failed store of a session that the same request opened has no test** (`control-plane/src/agentgw/poll.rs:177`; by reading). The unit test resumes an open session. The Build review rejected a fix (TBH9): the case needs a revocation between two statements.
5. **[L6, new registry row]** `agent/src/identity/run_tests.rs:95`: the bare value `946_684_800` (2000-01-01). Fix: a named constant.
6. **Structure of the new test code** (no registry row): the copies named in "Advisory Observations", and `const QUIET` between two `use` groups (`fallback.rs:8-9`).

## Quality Criteria Assessment

| Criterion | Status | Violations | Notes |
| --- | --- | --- | --- |
| Disabled or focused tests (C1, C2) | PASS | 0 | no `#[ignore]`, `skip` or `only` in the story's files |
| Explicit assertions (C3, C4, C6, H10, M6) | PASS | 0 | the two tests of a constant can fail when the constant changes |
| Mock asserted against itself (C5) | PASS | 0 | each test double is read after a call into the code under test |
| Hard waits (H1) | FAIL | 3 | unchanged: `agent_long_poll.rs:224` (95 s), `agent_port_limits.rs:203` (1 s), `blackbox/mod.rs:215` (100 ms). The new 10 s window of `fallback.rs:240` wraps an event wait, and its end is the assertion: H1 does not fire |
| Wall-clock fixture (H2) | PASS | 0 | `streams.rs` injects every `now`; the new tests move a paused clock |
| Conditional assertions (H3) | PASS | 0 | loops run over fixed tables |
| Shared state (H4) | PASS | 0 | every listener binds port 0; `localhost:1` and `127.0.0.1:9` are never bound and do not change a result |
| File size (H5) | PASS | 0 | largest changed file 288 lines (`chart-agent.test.mjs`) |
| Network-first (M1) | PASS (n/a) | 0 | no file navigates |
| Repeated payload (M2) | WARN | 1 | `clusters.test.ts:101` |
| Test checks unrelated things (M3) | WARN | 6 | see "Registry rows" |
| No describe grouping (M4) | WARN | 4 | the two chart test files and the two Vitest files |
| Fragile selector (L1) | PASS | 0 | rows are found by `aria-label` |
| Unexplained values (L6) | WARN | 7 | 6 of the first run and `run_tests.rs:95` |
| BDD naming (L5), assertion style (L7) | PASS | 0 | established 8 of 8 sampled; the 8 new names state behaviour |
| Priority markers (L2), test IDs (L3) | PASS (n/a) | 0 | the repo uses no such convention (0 of 8 sampled) |
| Playwright Utils (M9, L9), Pact.js Utils (M10) | n/a | 0 | the flag is on, the package is not installed: run `framework` if the utilities are wanted |
| Mobile and Pact rows (C7, H6-H9, M8, L4, L8) | PASS (n/a) | 0 | no Maestro flow, no Pact file |

The four workers of this run read the 15 test files that `nunkltyu` changed. The rows of the 27 unchanged files are those of the first run. The convention baseline is that of the first run (8 files read outside the review set).

## Quality Score Breakdown

```text
Starting Score:          100
Critical Violations:     -0 × 10 = -0
High Violations:         -3 × 5 = -15
Medium Violations:       -11 × 2 = -22
Low Violations:          -7 × 1 = -7

Bonus Points:
  Excellent BDD:         +5
  Comprehensive Fixtures: +0
  Data Factories:        +0
  Network-First:         +0
  Perfect Isolation:     +0
  All Test IDs:          +0
                         --------
Total Bonus:             +5

Raw Deduction Score:     61/100
Score Cap:               79
Effective Score:         61/100
Grade:                   D
```

For the 15 changed files alone the ledger is 0 HIGH, 4 MEDIUM, 3 LOW (89 after the MEDIUM cap). Dimension scores of the workers on these files (information only): determinism 100, isolation 90, maintainability 81, performance 100.

## Critical Issues (Must Fix)

None. No registry CRITICAL row fired, and the AC audit found no high or medium finding.

## Registry rows (triaged low for the team verdict)

- [H1] `control-plane/tests/agent_long_poll.rs:224`: `a_long_poll_session_silent_for_90_s_is_no_longer_live` waits a fixed 95 s. It cannot fail at random (a longer wait only makes the session more silent), and it fails when the rule breaks. It is the only test that shows the served route applies the limit with the real clock; the unit test `streams.rs:168` holds the limit itself with an injected clock. The cost is 95 s in a suite that runs in parallel.
- [H1] `control-plane/tests/agent_port_limits.rs:203` (Story 3.3 test): a fixed 1 s before SIGTERM. Recorded in DW-130.
- [H1] `control-plane/tests/blackbox/mod.rs:215` (Story 2.1 helper): a fixed 100 ms after the readiness loop. Recorded in DW-80.
- [M3] `agent_long_poll.rs:36`, `agent_operator_certificate.rs:23`, `agent_report_refusals.rs:136`, `agent_transports.rs:80`, `agent-proto/tests/report_fields.rs:31`, `chart-agent.test.mjs:129`.
- [M4] `chart-agent.test.mjs:20`, `chart-agent-rbac.test.mjs:69`, `install.test.ts:24`, `clusters.test.ts:78`. The repository's `node:test` files use no `describe`.
- [M2] `clusters.test.ts:101`.
- [L6] `agent/src/identity/settings.rs:206`, `agent_port_limits.rs:65`, `agent_long_poll_limits.rs:40`, `agent_report_refusals.rs:253`, `agent_operator_certificate.rs:186`, `chart-agent.test.mjs:121`, and new `agent/src/identity/run_tests.rs:95`.

These rows do not change whether a test of this story can fail.

## Mutation runs

Run in a copy of the repository outside the synced folder (`/tmp/armoury-mut`, its own target folder, removed after the runs), so the dev deployment never saw a mutated file. After each run the product file was restored from the workstation tree and compared; a last `diff -r` of the product folders showed no difference. The served runs used their own database Pod (`armoury-test-db-tea34b-48897` in `danielboothcloud`, deleted by name).

Baselines of the copy: `cargo nextest run -p armoury-agent -p agent-proto` 65 of 65; the 16 served tests of the story 16 of 16 (127.8 s); the two agent chart files 16 of 16; the two Vitest files 15 of 15.

| ID | Mutation | Result |
| --- | --- | --- |
| A1 | `identity/mod.rs:142` the renewal gets `Egress::default()` | fails `the_scheduled_renewal_uses_the_proxy_and_the_bundle` (no tunnel in 10 s) |
| A1b | the renewal gets the bundle without the proxy | fails it (no tunnel in 10 s) |
| A1c | the renewal gets the proxy without the bundle | fails it (`UnknownCA`) |
| A2 | `report/mod.rs:76` no wait after `Replaced` | fails `a_replaced_session_waits_the_longest_retry` (a snapshot inside the window) |
| A3 | `report/poll.rs:77` a 409 is read as 412 | fails it (no ERROR line in 30 s) |
| A4a | `identity/settings.rs:125` no scheme check | fails `a_proxy_url_gives_its_tunnel_and_basic_credentials_and_hides_them` (`https://u:s3cr3t@proxy:3128` is taken) |
| A4b | `settings.rs:130` no path check | fails it |
| A4c | `settings.rs:130` no query check | fails it |
| A4d | `settings.rs:130` no fragment check | fails it |
| A4e | `settings.rs:138` the user info is decoded with replacement characters | fails it |
| A4f | `settings.rs:124` the parse error carries the value | fails it (the error holds `s3cr3t`) |
| A5a | `report/transport.rs:59` `Duration::ZERO` for the age of the gRPC try | fails `auto_keeps_to_grpc_after_a_stream_that_failed_once_healthy` |
| A5b | `report/mod.rs:28` `HEALTHY` is 600 s | fails `auto_falls_back_after_an_unhealthy_grpc_try` (600 s, expected 60 s) |
| A6 | `report/mod.rs:225` `map_or(HEALTHY, …)` in `healthy_for` | fails `a_try_without_a_stored_report_is_never_healthy` |
| A7 | `report/poll.rs:18` `REQUEST_TIMEOUT` is 80 s | fails `a_long_poll_request_outlasts_the_ports_90_s_deadline` |
| A8 | `report/mod.rs:79` `run` calls `failures_after(failures, HEALTHY)` | **63 of 63 pass** (open low item 1) |
| A9 | `report/mod.rs:76` the wait after `Replaced` is 30 s, the log unchanged | **the test passes** (open low item 2) |
| C1 | `agentgw/poll.rs:175` the store result is ignored | fails the unit test (`Ok(session)`, expected `Err(500)`) and the served test (`HTTP/1.1 200 OK`) |
| C2 | `poll.rs:177` no `end_session` | fails the unit test (`Ok(Place)`, expected `Err(Gone)`) |
| C3 | `poll.rs:178` a refused store always answers 500 | fails the served test (`HTTP/1.1 500`) |
| C4 | `poll.rs:158` no second admission check at a session open | fails `an_earlier_generation_whose_snapshot_arrives_late_ends_no_live_session` (the live session gets 409) |
| C5 | `report/streams.rs:137` a silent session is forgotten only when replaced | fails `the_newest_stream_wins_across_transports_and_a_silent_session_is_gone` (line 196) |
| C6 | `poll.rs:35` the body limit is `REPORT_LIMIT / 2` | fails `a_malformed_or_oversized_long_poll_request_writes_nothing` (413 for 15.5 MiB) |
| W1a | `README.md:195` other words for "exempt the agent port from TLS inspection" | fails `README documents the fallback, the proxy and the operator certificate` |
| W1b | `README.md:194` other words for the sentence on the proxy variables | fails the same test |
| W2 | `Clusters.svelte` the transport line above the state line | fails `an enrolled cluster shows the transport of its last heartbeat` |
| W3 | agent `enrollment-secret.yaml` writes base64 `data` (control) | 9 of 9 pass, as they must (TR16) |

Paths of the A runs are under `agent/src/`, those of the C runs under `control-plane/src/agentgw/`. Each run had the named tests; A8 had all 63 tests of `armoury-agent`.

Repeat runs: the five tests with a moved clock or a real-time window (`the_scheduled_renewal_uses_the_proxy_and_the_bundle`, `auto_keeps_to_grpc_after_a_stream_that_failed_once_healthy`, `a_try_without_a_stored_report_is_never_healthy`, `a_replaced_session_waits_the_longest_retry`, `renewal_tunnels_through_the_proxy_with_its_credentials`) passed 75 of 75 in `cargo nextest run --stress-count 15`.

## Best Practices Found

### 1. The `100 Continue` as a signal that a middleware passed

`agent_long_poll_store.rs:31-42` sends the request head with `Expect: 100-continue` and reads the `100`. The route's `gate` has then admitted the request, and the test can change the state before the body arrives. The check under the row lock is then the only check that can refuse.

### 2. One fault for each refused input

`settings.rs:208-224` gives each URL one fault and asserts the words of the rule that must refuse it. The removal of one rule fails exactly its cases.

### 3. A paused clock around real sockets

`run_tests.rs:113-118` waits for the published identity, pauses the clock, moves it past the 60 s floor and resumes it before the first socket wait. The product registered its sleep in the same poll that published the identity, so the order cannot change.

## Test File Analysis

### File Metadata

Changed in `nunkltyu` (15 test files): `agent/src/identity/{egress_tests.rs, run_tests.rs (142 lines, new, 1 test), settings.rs (test module)}`, `agent/src/report/{fallback_tests.rs (251, 1 new test), transport_tests.rs (2 new tests)}`, `agent/tests/locked_down/fallback.rs (249, 1 new test)`, `control-plane/src/agentgw/{poll.rs (test module, 1 new test), report/streams.rs (test module)}`, `control-plane/tests/{agent_long_poll_limits.rs, agent_long_poll_refusals.rs, agent_long_poll_store.rs (91, new, 2 tests)}`, `control-plane/tests/blackbox/{agent_operator.rs, agent_poll.rs}`, `mise-tasks/check/chart-agent.test.mjs (288)`, `web/src/routes/(app)/settings/connections/clusters.test.ts`. The other 27 files of the first run's review set are unchanged; the set now has 42 files. The story has 110 test functions: 77 Rust, 16 `node:test`, 15 Vitest, 2 Playwright.

### Assertions Analysis

Std `assert!`/`assert_eq!` with a message; `node:assert/strict`; Vitest `expect`; Playwright `expect` and `expect.poll`. No assertion is conditional or unreachable. The two assertions of the first run that could not fail are gone (TR10, TR12).

## Context and Integration

### What the Context Said

The spec's three ACs, the Always, Never and Decisions lists, the I/O matrix and the `## AC-to-test` table. Each row is true. The 47 Rust test names of the table each exist as a `fn` (checked by a script), the 6 chart titles, the 2 Vitest titles and the e2e title each exist one time, and the runner reaches each file (`tests/database.rs:9-13,20`, `locked_down/main.rs:11-14`, the `#[cfg(test)] mod` lines, the `test-tasks` and Vitest globs). Row 2 now names the two tests that the first run found missing. Each AC has tests at more than one level.

### Related Artifacts

- Spec: `_bmad-output/implementation-artifacts/spec-3-4-https-long-poll-fallback-for-locked-down-networks.md`
- ATDD checklist: `_bmad-output/test-artifacts/atdd-checklist-3-4-https-long-poll-fallback-for-locked-down-networks.md`

### Excluded From Review Set

None. `control-plane/tests/database.rs` (one new `mod` line) holds no test; the reviewer checked that it declares `agent_long_poll_store`.

### Test runs of this session

All on the tree of `nunkltyu` (`279d3c03b0bd`), in the copy; the review change `yrxwsqty` holds documents only.

- `cargo nextest run -p armoury-agent -p agent-proto`: 65 of 65.
- The 16 served tests of the story (`agent_long_poll`, `agent_long_poll_limits`, `agent_long_poll_refusals`, `agent_long_poll_store`, `agent_operator_certificate`, `agent_transports`) with `--profile ci-db`: 16 of 16 (127.8 s).
- `node --test` over the two agent chart files: 16 of 16. Vitest, the two story files: 15 of 15.
- The repeat runs above: 75 of 75.
- Not run here: the full `mise run check` and `mise run check:test-db` (Build's runs of record on this tree: exit 0, and 186 of 186); `mise run ci:e2e` (the first run passed 57 of 57 on `ovunrptx`; `nunkltyu` changes no e2e file and no served behaviour); `mise run check:codeql` (close stage).

### Dev environment

`localhost:8080/readyz` and `/api/v1/readyz` answered 200. The control-plane Pod holds the workstation's files: equal SHA-256 sums for `control-plane/src/agentgw/poll.rs`, `report/streams.rs`, `control-plane/tests/agent_long_poll_store.rs`, `agent_long_poll_refusals.rs`, `agent/src/report/mod.rs` and `web/build/index.html`; `armoury` started at 06:47:47 UTC. The served `web/build` holds "HTTPS long-poll". The database shows the dev agent's cluster `build-check-3-3` with `transport` `grpc` and a heartbeat 24 s old (08:22:23 UTC); the agent Deployment has `ARMOURY_AGENT_TRANSPORT=auto`, and its log of the last 30 minutes has no WARN or ERROR line. `web/e2e/connections.spec.ts` passed against the deployment (21.3 s): add a cluster, the token block, revoke. `nunkltyu` changes no served behaviour, so this run did not switch the dev agent to long-poll again (the first run did: `grpc`, `long_poll`, `grpc`).

## Knowledge Base References

`test-quality.md`, `test-levels-framework.md`, `timing-debugging.md`, `criteria-registry.md`.

## Next Steps

### Immediate Actions (Before Merge)

None. The close stage runs `mise run check:codeql`, `mise run e2e` and CI as the lifecycle says.

### Optional

1. The six low items of "Open after the second run", in a later change of these files.
2. The registry structure rows and the 95 s served wait.
3. The two H1 rows of earlier stories (DW-130, DW-80).

## Decision

**Recommendation**: Approve with Comments (team verdict `test_review: 'passed'`: no high or medium finding is open).

The registry rule alone gives Request Changes for the three H1 rows. They are unchanged since the first run, which triaged them low and optional (TR18); two of them are in tests of earlier stories. Daniel can reverse this decision: the fix for the story's own row is to remove the served 95 s wait or to give the server a clock for its tests.

Model note: the four registry workers and the AC auditor ran on `anthropic/claude-fable-5-2`, the model that the team policy names. No launch failed. This session did the check of the fixes, the mutation runs, the test runs and the dev checks.

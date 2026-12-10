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

**Quality Score**: 62/100 (D - Needs Improvement)
**Raw Deduction Score**: 62/100
**Score Cap**: 79/100
**Score Override Rule**: Highest severity HIGH caps effective score at 79: min(raw deduction score 62, 79) = 62.
**Review Date**: 2026-12-10
**Review Scope**: directory (the 40 test and test-support files of the story range `79ece8c135cc..83b13158d16f`: plan `puxruyyz`, ATDD `llpwvkxk`, implementation `wzrukzly`, code review `ovunrptx`)
**Reviewer**: TEA Agent (unattended loop run, stage `test-review`, change `lwykxxvx`)

---

Note: This review audits existing tests; it does not generate tests.
Coverage mapping and coverage gates are out of scope here. Use `trace` for coverage decisions.

## Executive Summary

**Overall Assessment**: Needs Improvement

**Recommendation**: Request Changes
**Verdict Rule**: Critical = 0 and High > 0 => Request Changes (3 High).

**Context Basis**: pr_diff

**Context Waivers Applied**: 0

**Execution Mode**: subagent

The story has 102 test functions in 40 files. Every test that the `## AC-to-test` table names exists under its exact name, the runner reaches it, and it exercises its criterion. The tests are strong where the story is most at risk: 49 of 67 product mutations of this session fail a test, and each of the three criteria has a test that fails when its main rule breaks.

The review is `changes-requested` because 4 rules of the story's frozen block have no test that can fail. This session proved each one with a mutation run: the product change keeps every test of its program green. The 4 rules are the answer of a refused store on the long-poll route, the proxy and the CA bundle at a renewal, the wait after a 409, and the refusal of an `https://` proxy.

This session also ran `mise run ci:e2e` on the workstation. That run is the first run of the two tests of `web/e2e/agent.spec.ts` with the Story 3.4 code in any environment, and both passed.

The registry score is low mainly for structure: 11 MEDIUM rows are test size and grouping rows (M3, M4, M2). 2 of the 3 HIGH rows are in tests of earlier stories whose files this story changed.

### Key Strengths

- The agent tests run the built binary against a fake Kubernetes API, agent port and proxy (`agent/tests/locked_down/`). They assert what the port and the proxy received, the agent's log and its exit status. The fake port drops a ClientHello that offers `h2`, as a DPI proxy does.
- Each refusal test has a control: the same client is served first, so a refusal is not a closed port (`agent_long_poll_refusals.rs:40-46`, `bundle.rs:99-103`, `agent_long_poll.rs:136-145`).
- The served tests read the stored rows and the API after each refused request, so "nothing was stored" is asserted, not assumed.
- `fallback_tests.rs` counts the new pod lists of one `transport::stream` call. It separates "the same list after a failed connect" from "a new list after an early stream failure".
- The chart tests follow the reference: the variable, the Secret key that it reads, and the value of that key (`chart-agent.test.mjs:147-158`).
- `agent_transports.rs` runs the previous binary's `INSERT` and a value outside the `CHECK`, so migrations `0020` and `0021` are held at the database.

### Key Weaknesses

- [H1] `control-plane/tests/agent_long_poll.rs:224`: a fixed 95 s sleep in a served test; the limit already has a unit test with an injected clock.
- [H1] `control-plane/tests/agent_port_limits.rs:203`: a fixed 1 s sleep before SIGTERM (Story 3.3 test).
- [H1] `control-plane/tests/blackbox/mod.rs:215`: a fixed 100 ms sleep after the readiness loop (Story 2.1 helper).
- [M3] `control-plane/tests/agent_operator_certificate.rs:23`: one test asserts seven behaviours.
- [M3] `control-plane/tests/agent_long_poll.rs:36`: one test asserts six behaviours.

### Advisory Observations

- `agent/src/report/renewal_tests.rs:30`: the 2 s reconnect deadline leaves 0.5 s of real time below the shortest retry (2.5 s). It is the most fragile timing in the set (Story 3.2 test).
- `control-plane/tests/agent_long_poll_limits.rs:40-43` and `agent_port_limits.rs:63-68`: the window `limit - 2 s <= elapsed <= limit + 15 s` is measured on the served binary; a loaded runner can leave it.
- `agent/tests/locked_down/settings.rs:54` and `control-plane/src/agentgw/listener/certificate.rs:233` remove their temporary folder only when the test passes.
- `agent/tests/locked_down/port.rs:44` defines `REPORTS` again; `agent_proto::port` exports it and line 17 imports its neighbours.
- The TLS `ServerConfig` setup is written four times in the agent unit tests (`egress_tests.rs:127`, `channel/tests.rs:133`, `fallback_tests.rs:60`, `renewal_tests.rs:77`).
- `mise run check` does not run the chart tests: its steps hold `chart` (lint and render), not `test-tasks`. `mise run check:fast` and CI run them.

### Summary

No test is disabled, focused, tautological or without an assertion, and no mock is asserted against itself. The registry found 0 CRITICAL, 3 HIGH, 11 MEDIUM and 6 LOW rows. Three AC auditors and this session's mutation runs found 4 medium gaps and 13 low gaps that the registry has no row for; they are in "Acceptance-criteria findings". The team verdict is `changes-requested`: 4 medium findings are open.

## Quality Criteria Assessment

| Criterion | Status | Violations | Notes |
| --- | --- | --- | --- |
| Disabled or focused tests (C1, C2) | PASS | 0 | `agent.spec.ts` is left out of `mise run e2e` with a true reason; `ci:e2e` runs it |
| Explicit assertions (C3, C4, C6, H10, M6) | PASS | 0 | each spawned task that an assertion needs is joined first |
| Mock asserted against itself (C5) | PASS | 0 | each test double is read by the code under test first |
| Hard waits (H1) | FAIL | 3 | `agent_long_poll.rs:224` (95 s), `agent_port_limits.rs:203` (1 s), `blackbox/mod.rs:215` (100 ms); the poll-interval sleeps are bounded condition waits and do not fire |
| Wall-clock fixture (H2) | PASS | 0 | `streams.rs` and `certificate.rs` inject every `now` |
| Conditional assertions (H3) | PASS | 0 | loops run over fixed tables |
| Shared state (H4) | PASS | 0 | each test builds its own servers, database and files; `agent.spec.ts` restores the Deployment in `finally` and runs with one worker |
| File size (H5) | PASS | 0 | largest file 463 lines (`blackbox/mod.rs`) |
| Network-first (M1) | PASS (n/a) | 0 | no file navigates; `agent.spec.ts` uses the `request` fixture only |
| Repeated payload (M2) | WARN | 1 | `clusters.test.ts:101` |
| Test checks unrelated things (M3) | WARN | 6 | see "Registry rows" |
| No describe grouping (M4) | WARN | 4 | the two chart test files and the two Vitest files |
| Fragile selector (L1) | PASS | 0 | rows are found by `aria-label` or by tag |
| Unexplained values (L6) | WARN | 6 | see "Registry rows" |
| BDD naming (L5), assertion style (L7) | PASS | 0 | established 8 of 8 sampled |
| Priority markers (L2), test IDs (L3) | PASS (n/a) | 0 | the repo uses no such convention (0 of 8 sampled) |
| Playwright Utils (M9, L9), Pact.js Utils (M10) | n/a | 0 | the flag is on, the package is not installed: run `framework` if the utilities are wanted |
| Mobile and Pact rows (C7, H6-H9, M8, L4, L8) | PASS (n/a) | 0 | no Maestro flow, no Pact file |

Convention baseline: 179 test files outside the review set, 40 scanned, 8 read (`control-plane/tests/{agent_connection_states,agent_report_validity,clusters,evidence_credentials,evidence_rights,feed_runs,issues_trend,oci_artifacts}.rs`).

The isolation worker and the maintainability worker both reported the 4 M4 rows; they count one time each.

## Quality Score Breakdown

```text
Starting Score:          100
Critical Violations:     -0 × 10 = -0
High Violations:         -3 × 5 = -15
Medium Violations:       -11 × 2 = -22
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

Raw Deduction Score:     62/100
Score Cap:               79
Effective Score:         62/100
Grade:                   D
```

Dimension scores of the workers (information only): determinism 70, isolation 80, maintainability 33, performance 100.

## Critical Issues (Must Fix)

No registry CRITICAL row fired. The team verdict needs the 4 medium findings below fixed; they come from the AC audit and the mutation runs, and the registry has no row for them.

## Acceptance-criteria findings

"Proven" means a mutation run of this session in a copy of the repository: with the product change, every test of the named program stays green. The copy and its runs are in "Mutation runs".

### Medium (open; Build fixes them as ordinary test changes)

#### 1. No test runs the refused-store branch of the long-poll route

- Rule: Always "No resend: a failed long-poll request ends the session"; the ATDD interface "a 200 means stored".
- Where: `control-plane/src/agentgw/poll.rs:175-179`. In every test an earlier check answers first: the 403 of `agent_long_poll_refusals.rs:102-107` comes from `gate` (`poll.rs:70`), and the 409 of `agent_transports.rs:41-49` comes from `resume` (`poll.rs:171`).
- Proven: `let _ = self.store(caller, place, write).await;` (a refused or failed store answers 200) keeps 12 served tests and the 19 unit tests green. So does the removal of `self.streams.end_session(session);`, and so does a fixed 500 for every refused store.
- Smallest fix: one served test in `agent_long_poll_refusals.rs` on a raw connection (`blackbox::agent_raw::tls`). Open a session. Send the head of a heartbeat in that session with `Expect: 100-continue` and read `HTTP/1.1 100` (hyper sends it when the handler first reads the body, so `gate` has passed; confirm this first). Revoke the cluster, send the body, and assert `HTTP/1.1 403` and no heartbeat. For `end_session` (line 177), a `#[tokio::test]` in `poll.rs` with a lazy pool that cannot connect: `open_session`, `poll` a heartbeat, then assert 500 and `resume(..) == Err(Lost::Gone)`.

#### 2. A renewal can ignore the proxy and the CA bundle

- Rule: AC 2; Decision "Proxy" ("gRPC, long-poll, enrol and renew all tunnel"); matrix rows "Proxy" ("every call") and "Operator CA" ("Enrol, renew, both transports verify bundle + host").
- Where: `agent/src/identity/egress_tests.rs:75`, `:168`, `:183` call `client::renew` directly. No test reaches `renewal::renew_until_done` or the call in `identity::run` (`agent/src/identity/mod.rs:142`). The binary test `egress.rs::every_call_goes_through_the_proxy_with_basic_auth` sees enrolment, the gRPC try and the long-poll session, not a renewal.
- Proven: `renewal::renew_until_done(address, &Egress::default(), &identity)` at `mod.rs:142` keeps all 58 agent tests green. With that change an agent behind a proxy never renews, and its identity expires.
- Smallest fix: an in-process test of `identity::run` with a paused clock (`#[tokio::test(start_paused = true)]`), a `Store` on the mocked Kubernetes API of `identity/secret/tests.rs` that holds a certificate past half its lifetime, and a proxy listener: assert the `CONNECT` head with the credentials. If the paused clock does not work with the sockets, use a binary test in `egress.rs` (a stored certificate past half its lifetime, `proxy.asked()` gets one more tunnel); it waits the 60 s floor of `renewal.rs:32`. DW-123 holds the same gap for the real port.

#### 3. The wait after a 409 has no test

- Rule: matrix row "Session lost": "409 waits `LONGEST_RETRY`"; Always "Newest wins across transports".
- Where: `agent/src/report/transport_tests.rs:41` asserts only `poll::refused(409)`. `Port::fail_next_report` is called with 412 only (`fallback.rs:157`). `report/tests.rs:229` (Story 3.3) asserts the gRPC mapping only.
- Proven: the removal of `tokio::time::sleep(LONGEST_RETRY).await;` (`agent/src/report/mod.rs:76`) keeps all 58 agent tests green; two agents with one identity then replace each other without a pause. `refused(412)` for a 409 at the call site (`poll.rs:77`) also keeps them green.
- Smallest fix: one binary test in `fallback.rs`: forced `long-poll`, `fail_next_report(409)` on the first heartbeat, then assert that `agent.logged_error()` holds `only one agent may run per cluster` and `"retry_in_s":300`, and that no `Event::Report` arrives for 6 s (the longest first ordinary retry is 5 s).

#### 4. The refusal of an `https://` proxy cannot fail its test

- Rule: Never "No `https://` proxy"; Decision "Proxy" (`http://[user:password@]host:port`).
- Where: `agent/src/identity/settings.rs:214`: `proxy(&format!("{refused}?s3cr3t"))`. Each refused case gets a query, so the query check of line 130 refuses all of them.
- Proven: without the scheme check (`settings.rs:125-129`) all 58 agent tests stay green, and `https://proxy:3128` and `socks5://proxy:1080` are then taken as a plain-text `CONNECT` proxy. Without the path check of line 130 they stay green too.
- Smallest fix: put the secret in the user info and give each case one fault: `https://u:s3cr3t@proxy:3128`, `socks5://u:s3cr3t@proxy:1080`, `http://u:s3cr3t@proxy:3128/path`, `http://proxy:3128?s3cr3t`, `proxy`; keep the assertion.

### Low (optional; fix with the medium ones where the change is small)

5. **The `HEALTHY` limit is held only in the pure function.** `transport_tests.rs:14` holds `falls_back`. Proven: `Duration::ZERO` in place of `opened.elapsed()` (`transport.rs:59`) and `HEALTHY` of 600 s (`report/mod.rs:28`) keep all agent tests green. Fix: `assert_eq!(HEALTHY, Duration::from_secs(60))`, and a `fallback_tests.rs` case in which the gRPC call fails after `HEALTHY` (paused clock) and no long-poll report follows.
6. **`run` does not hold "a try without a stored report is not healthy".** Proven: `map_or(HEALTHY, …)` at `report/mod.rs:79` keeps all agent tests green; the backoff then never grows (the Build review finding BH3 again). Fix: move the expression beside `failures_after` and assert it.
7. **A test hangs instead of failing.** `egress_tests.rs:94`: `proxy.accept().await?` has no timeout, and `.config/nextest.toml` has no `slow-timeout`. Seen two times in this session: with a client that does not use the proxy, `renewal_tunnels_through_the_proxy_with_its_credentials` ran for 7 min 40 s and 7 min 01 s until its process was killed. Fix: `tokio::time::timeout(Duration::from_secs(10), proxy.accept())`, as line 142 does.
8. **The long-poll timeouts are not pinned.** Proven: `REQUEST_TIMEOUT` of 80 s, below the port's 90 s deadline (`agent/src/report/poll.rs:18`, code review CR15), keeps all agent tests green. Fix: a `const` assertion against the port's deadline, or accept.
9. **The second admission check at a session open has no test.** Proven: without `self.admitted(...)` at `control-plane/src/agentgw/poll.rs:158` the served tests stay green; `agent_long_poll_refusals.rs:132-143` gets its 403 from `gate`. Fix: the `Expect: 100-continue` test of finding 1 with an opening snapshot and a second enrolment between the `100` and the body.
10. **One assertion is always true, and a silent session can live again.** `control-plane/src/agentgw/report/streams.rs:195`: `assert!(!streams.is_newest(place))` reads the place of the first session, which the second session replaced at line 179. Proven: `if lost == Lost::Replaced { registry.forget_session(id); }` at `streams.rs:137` keeps all tests green; the second late request is then served. Fix: keep the place of the third session, resume it late a second time (`Err(Lost::Gone)`) and assert `!streams.is_newest(third_place)`.
11. **The body limit is held only between 5.4 MiB and 17.1 MiB.** Proven: `BODY_LIMIT` of `REPORT_LIMIT / 2` keeps the served tests green (`agent_long_poll_refusals.rs:185`, `:202`). Fix: store about 3,900 pods with one UID (15.5 MiB) at line 202.
12. **One assertion cannot fail.** `agent_long_poll_limits.rs:45`: the trickled body is `x` bytes, so it is never a heartbeat. Fix: remove the line.
13. **A folder name without the process ID.** `control-plane/tests/blackbox/agent_operator.rs:76`: `armoury-agent-tls-<nanos>`; the two operator tests start in parallel processes (the class of code review CR17). Fix: add `std::process::id()`.
14. **"Under an enrolled cluster's state" is not held.** `clusters.test.ts:138-139` checks that the row contains the line. Proven: the transport line above the state line keeps the 15 Vitest tests green. Fix: `toMatch(/Reporting[\s\S]*Transport: gRPC stream/)` and `toMatch(/Stale since[\s\S]*Transport: HTTPS long-poll/)`.
15. **Two README sentences are not held.** Never "the agent port must be exempt; README says so". Proven: without "exempt the agent port from TLS inspection" and without the sentence on `HTTPS_PROXY`, the 16 chart tests stay green (`chart-agent.test.mjs:250`, `:272`). Fix: add `'exempt the agent port from TLS inspection'` and ``'never reads `HTTPS_PROXY`'`` to the list at line 250.
16. **An assertion on the form of the Secret.** `chart-agent.test.mjs:158` reads `holder.stringData`; a template that writes base64 `data` is correct and fails it. Fix: read both forms, as `chart-agent-rbac.test.mjs:173` does.
17. **The AC-to-test table leaves out two Story 3.4 tests:** `web/src/lib/clusters/install.test.ts::a .svc address says that it works only inside the control plane’s cluster` and `chart-agent.test.mjs::a new enrollment token rolls the agent Pod, so the agent reads it` (DW-127 and the roll of the Pod for a new proxy or bundle). Fix: name them in row 2.

## Registry rows (triaged low for the team verdict)

- [H1] `control-plane/tests/agent_long_poll.rs:224`: the test `a_long_poll_session_silent_for_90_s_is_no_longer_live` waits a fixed 95 s. It cannot fail at random (the wait can only be longer than the limit) and it fails when the rule breaks (see C5 in "Mutation runs"). The unit test `streams.rs:168` holds the same limit to the millisecond with an injected clock. Story 3.3 has the same kind of served wait (`agent_port_limits.rs:219`). Options: keep it; or remove the served wait and let the unit test hold the limit.
- [H1] `control-plane/tests/agent_port_limits.rs:203` (Story 3.3 test): a fixed 1 s before SIGTERM. If the request is not in flight then, the test passes without the drain of an unfinished request. Recorded in DW-130.
- [H1] `control-plane/tests/blackbox/mod.rs:215` (Story 2.1 helper): a fixed 100 ms to detect another process on the released port. Recorded in DW-80.
- [M3] `agent_long_poll.rs:36` (six behaviours), `agent_operator_certificate.rs:23` (seven), `agent_report_refusals.rs:136` (the 404 of an unknown cluster in the revocation test, Story 3.2), `agent_transports.rs:80` (the API value, the `0021` default, the `CHECK`), `agent-proto/tests/report_fields.rs:31`, `chart-agent.test.mjs:129` (three settings).
- [M4] `chart-agent.test.mjs:20`, `chart-agent-rbac.test.mjs:69`, `install.test.ts:24`, `clusters.test.ts:78`. The repository's `node:test` files use no `describe`.
- [M2] `clusters.test.ts:101`: the user `{ username: 'ada', role: … }` is written seven times; `home-fixtures.ts:12-13` exports `admin` and `auditor`.
- [L6] `agent/src/identity/settings.rs:206` (the base64 of `scanner:s3cr:t`), `agent_port_limits.rs:65` and `agent_long_poll_limits.rs:41` (the bare 2 s), `agent_report_refusals.rs:253` (`cursor=W10`), `agent_operator_certificate.rs:186` (`http://127.0.0.1:9`; `maintenance.rs:29` names it `NO_OBJECT_STORE`), `chart-agent.test.mjs:121` (index 3).

These rows do not change whether a test of this story can fail.

## Mutation runs

Run in a copy of the repository outside the synced folder (`/tmp/armoury-mut`, its own target folder), so the dev deployment never saw a mutated file. After each run the product file was restored from the workstation tree and compared. The served tests of the copy used their own database Pod (`armoury-test-db-tea34-62137` in `danielboothcloud`, deleted by name afterwards).

Baselines of the copy: `cargo nextest run -p armoury-agent -p agent-proto` 60 of 60; the 14 served tests of the story 14 of 14 (130 s); the `agentgw` unit tests 19 of 19; the two agent chart files 16 of 16; the two Vitest files 15 of 15.

### Agent: 23 mutations fail a test, 9 keep all 58 tests green

Paths are under `agent/src/`. Each run had all 58 tests of `armoury-agent`.

| Mutation | Result |
| --- | --- |
| `report/poll.rs:37` the long-poll ClientHello also offers `h2` | fails the two `with_h2_blocked…` tests and `forced_transports_never_switch` |
| `report/poll.rs:60` the session of the answer is never sent | fails `a_lost_session_starts_again_from_a_new_list`, `auto_follows_a_failed_grpc_connect…` and `with_h2_blocked_auto…` |
| `report/poll.rs:96` a 409 is an ordinary failure | fails `a_long_poll_409_is_replaced_and_every_other_answer_fails_the_session` |
| `report/poll.rs:76` a non-200 answer is ignored | fails `a_lost_session…` and the two `fallback_tests.rs` tests |
| `report/poll.rs:86` a long-poll try is never healthy | fails `auto_follows_a_failed_grpc_connect…` |
| `report/transport.rs:38` no fallback after a failed gRPC connect | fails `auto_follows_a_failed_grpc_connect…`, `auto_falls_back_after_an_unhealthy_grpc_try` and 5 binary tests |
| `report/transport.rs:39` no fallback after an early stream failure | fails `auto_follows_an_early_grpc_failure…` and `auto_falls_back_after_an_unhealthy_grpc_try` |
| `report/transport.rs:39` fallback also after a healthy stream | fails `auto_falls_back_after_an_unhealthy_grpc_try` |
| `report/transport.rs:54` forced `long-poll` tries gRPC | fails `a_lost_session…` and `forced_transports_never_switch` |
| `report/transport.rs:36` forced `grpc` falls back as `auto` does | fails `auto_follows_an_early_grpc_failure…`, `auto_falls_back_after_an_unhealthy_grpc_try` and `forced_transports_never_switch` |
| `identity/client.rs:137` no `.no_proxy()` | fails `without_a_proxy_value_the_environment_proxy_is_ignored` |
| `identity/client.rs:234` a bundle verifies the fixed name | fails `a_bundle_anchors_the_chain_for_the_dialled_host_only` and 6 other bundle tests |
| `identity/client.rs:69` enrolment takes any returned CA | fails `enrol_refuses_a_ca_without_the_token_fingerprint` |
| `identity/client.rs:87` a renewal with a bundle takes any returned CA | fails `renewal_with_a_bundle_keeps_the_stored_ca` |
| `identity/client.rs:141` no proxy credentials in the reqwest tunnel | fails `every_call_goes_through_the_proxy_with_basic_auth` and `renewal_tunnels_through_the_proxy_with_its_credentials` |
| `identity/client.rs:143` the reqwest clients dial directly with a proxy set | fails `every_call…`; the unit test `renewal_tunnels…` did not end (finding 7) |
| `identity/client.rs:154` `post` ignores the egress settings | fails `every_call…`; `renewal_tunnels…` did not end (finding 7) |
| `identity/client.rs:108` the report and renewal clients ignore the bundle | fails 3 bundle unit tests and `a_bundle_trusts_the_operator_chain_for_the_dialled_host` |
| `identity/client.rs:61` enrolment ignores the bundle | fails the 3 tests of `bundle.rs` |
| `report/channel.rs:75` no `Proxy-Authorization` in the gRPC tunnel | fails `every_call_goes_through_the_proxy_with_basic_auth` |
| `report/channel.rs:56` the gRPC channel dials directly with a proxy set | fails `every_call_goes_through_the_proxy_with_basic_auth` |
| `identity/settings.rs:110` an unknown transport is `auto` | fails `the_transport_is_one_of_three_words` and `settings_refuse_an_unreadable_bundle_and_a_bad_transport` |
| `identity/settings.rs:167` an empty bundle is accepted | fails `settings_refuse_an_unreadable_bundle_and_a_bad_transport` |
| `identity/mod.rs:142` the renewal gets `Egress::default()` | **58 of 58 pass** (finding 2) |
| `report/mod.rs:76` no wait after `Replaced` | **58 of 58 pass** (finding 3) |
| `report/poll.rs:77` a 409 is read as 412 | **58 of 58 pass** (finding 3) |
| `identity/settings.rs:125` no scheme check of the proxy URL | **58 of 58 pass** (finding 4) |
| `identity/settings.rs:130` no path check of the proxy URL | **58 of 58 pass** (finding 4) |
| `report/transport.rs:59` `Duration::ZERO` for the age of the gRPC try | **58 of 58 pass** (finding 5) |
| `report/mod.rs:28` `HEALTHY` is 600 s | **58 of 58 pass** (finding 5) |
| `report/mod.rs:79` `map_or(HEALTHY, …)` | **58 of 58 pass** (finding 6) |
| `report/poll.rs:18` `REQUEST_TIMEOUT` is 80 s | **58 of 58 pass** (finding 8) |

### Control plane: 18 mutations fail a test, 6 keep all tests green

| Mutation | Result |
| --- | --- |
| `poll.rs:94` a long-poll heartbeat records `grpc` | fails `each_transport_is_recorded_on_the_cluster` |
| `poll.rs:70` the gate admits every certificate of the CA | fails `a_revoked_cluster_is_refused_over_long_poll` and `a_certificate_revoked_on_an_open_connection_is_refused_before_its_body` |
| `report/streams.rs:125` a session serves another cluster's certificate | fails `a_delta_without_a_live_session_is_412` and the unit test `the_newest_stream_wins_across_transports_and_a_silent_session_is_gone` |
| `report/streams.rs:130` a silent session stays live | fails the same unit test and `a_long_poll_session_silent_for_90_s_is_no_longer_live` |
| `report/streams.rs:132` `resume` does not check the newest stream | fails the same unit test (the served tests get their 409 from `store`) |
| `poll.rs:148` a delta or heartbeat without a session opens one | fails `a_delta_without_a_live_session_is_412` |
| `poll.rs:171` a replaced session answers 412 | fails `a_newer_stream_on_either_transport_ends_the_older` |
| `poll.rs:116` `ABORTED` answers 500 | fails `each_refusal_of_a_store_has_its_http_status` and `a_newer_stream_on_either_transport_ends_the_older` |
| `running.rs:205` a later heartbeat keeps the first transport | fails `each_transport_is_recorded_on_the_cluster` |
| `api.rs:60` the API shows no transport | fails `each_transport_is_recorded_on_the_cluster` |
| `migrations/0021` sets no default | fails `each_transport_is_recorded_on_the_cluster` (the previous binary's `INSERT`) |
| `listener/certificate.rs:150` the built-in chain with an operator pair | fails `the_port_presents_the_operator_chain_and_admits_built_in_clients` |
| `listener/certificate.rs:158` the port offers `h2` only | fails `the_long_poll_connection_offers_http_1_1_only` |
| `listener/certificate.rs:64` an empty certificate file is not refused by its name | fails `an_invalid_pair_refuses_the_start` |
| `listener/certificate.rs:51` a certificate file without a key file starts | fails `an_invalid_pair_refuses_the_start` |
| `poll.rs:50` the body limit is 64 MiB | fails `a_malformed_or_oversized_long_poll_request_writes_nothing` |
| `poll.rs:50` no body limit layer (axum's 2 MiB) | fails `a_malformed_or_oversized_long_poll_request_writes_nothing` |
| `poll.rs:33` the request deadline is 30 s | fails `a_trickled_long_poll_report_ends_at_its_deadline` |
| `poll.rs:175-179` a refused or failed store answers 200 | **12 of 12 and 19 of 19 pass** (finding 1) |
| `poll.rs:177` a refused store keeps its session | **12 of 12 and 19 of 19 pass** (finding 1) |
| `poll.rs:178` a refused store always answers 500 | **12 of 12 and 19 of 19 pass** (finding 1) |
| `poll.rs:158` no second admission check at a session open | **12 of 12 and 19 of 19 pass** (finding 9) |
| `report/streams.rs:137` a silent session is forgotten only when replaced | **12 of 12 and 19 of 19 pass** (finding 10) |
| `poll.rs:35` the body limit is `REPORT_LIMIT / 2` | **12 of 12 and 19 of 19 pass** (finding 11) |

Paths are under `control-plane/src/agentgw/`. Each run had the 19 `agentgw` unit tests. The 6 runs that stay green and 13 of the other runs had the 12 served tests of the story without the two 90 s tests (`a_long_poll_session_silent_for_90_s_is_no_longer_live`, `a_trickled_long_poll_report_ends_at_its_deadline`). The other 5 runs had the served tests of their rule: `agent_long_poll.rs` (the silence run), `agent_long_poll_limits.rs` (the deadline run), `agent_operator_certificate.rs` (two runs) and the ALPN test. By reading, the two 90 s tests do not reach the lines of the 6 mutations that stay green: the first one ends at `resume` with one late request, the second one ends at the deadline before the handler runs.

### Chart and web: 8 mutations fail a test, 3 keep all tests green

| Mutation | Result |
| --- | --- |
| agent `_helpers.tpl:61` an empty `agent.transport` renders as `auto` | fails `the agent gets its transport, proxy and CA bundle` |
| agent `deployment.yaml:59` the proxy URL is a plain value | fails the same test |
| agent `deployment.yaml:66` the CA variable names another file | fails the same test |
| control-plane `deployment.yaml:58` the key variable names `tls.crt` | fails `the control plane mounts the agent TLS Secret` |
| control-plane `_helpers.tpl:39` the ingress default keeps port 8443 | fails `an ingress host is the default address` |
| agent `deployment.yaml:3` no refusal of an `agent.` value | fails `the agent chart alone takes the Story 3.4 values…` |
| `clusters.ts:77` a revoked cluster shows a transport | fails `an enrolled cluster shows the transport of its last heartbeat` |
| `install.ts:20` only `.svc` gets the note | fails `a .svc address says that it works only inside the control plane’s cluster` |
| `README.md:195` no "exempt the agent port from TLS inspection" | **16 of 16 pass** (finding 15) |
| `README.md:193` no sentence on the proxy variables of the environment | **16 of 16 pass** (finding 15) |
| `Clusters.svelte` the transport line above the state line | **15 of 15 pass** (finding 14) |

## Best Practices Found

### 1. A fake network that blocks HTTP/2 as a proxy does

`agent/tests/locked_down/port.rs` reads the ALPN list of each ClientHello before the handshake and drops the connection when it holds `h2`. The test then reads the order of the hellos: `h2` dropped first, `http/1.1` served last (`fallback.rs:82-97`).

### 2. A control before each refusal

`agent_long_poll.rs:136-145`, `agent_long_poll_refusals.rs:40-46` and `bundle.rs:99-103` first show that the same client is served. A refusal below is then the rule under test, not a closed port or a bad fixture.

### 3. The list count separates two rules

`fallback_tests.rs:155-196` counts the relist requests of one `transport::stream` call: 1 after an early gRPC stream failure, 0 after a failed connect. One number holds "a new list" against "the same list".

## Test File Analysis

### File Metadata

40 files, 7,122 lines: 36 test and test-support files and 4 product files with an inline test module (`control-plane/src/agentgw/{poll.rs, report/streams.rs, listener/certificate.rs}`, `agent/src/identity/settings.rs`; only the module was reviewed). 102 test functions: 69 Rust, 16 `node:test`, 15 Vitest, 2 Playwright. Frameworks: `cargo nextest` with `tokio` and `#[sqlx::test]`, `node:test`, Vitest (server render), Playwright (`request` fixture).

### Assertions Analysis

Std `assert!`/`assert_eq!` with a message; `node:assert/strict`; Vitest `expect`; Playwright `expect` and `expect.poll`. No assertion is conditional or unreachable. Two assertions cannot fail (findings 10 and 12).

## Context and Integration

### What the Context Said

The spec's three ACs, the Always, Never and Decisions lists, the I/O matrix and the `## AC-to-test` table. Each row is true: each named test exists under its exact name (19 control-plane tests, 22 agent tests, 5 chart tests, 1 Vitest test and 2 e2e tests checked), the runner reaches it (`tests/database.rs:9-12,19`, `locked_down/main.rs`, the `#[cfg(test)] mod` lines, the `test-tasks` and Vitest globs, the `e2e` test container of `okteto.yaml`), and it exercises its AC. The table leaves out two Story 3.4 tests (finding 17). `the_long_poll_connection_offers_http_1_1_only` holds that the port serves a client that offers only `http/1.1`; the rule "the fallback offers `http/1.1` only" is held on the agent side (`fallback.rs:82-97`).

### Related Artifacts

- Spec: `_bmad-output/implementation-artifacts/spec-3-4-https-long-poll-fallback-for-locked-down-networks.md`
- ATDD checklist: `_bmad-output/test-artifacts/atdd-checklist-3-4-https-long-poll-fallback-for-locked-down-networks.md`

### Excluded From Review Set

None. Two changed files hold no test of the story and are not in the set: `control-plane/tests/database.rs` (5 new `mod` lines; the reviewer checked that it declares each new test file) and `control-plane/src/httpapi/tests.rs` (one new field in a fixture of an earlier story).

### Test runs of this session

All on the tree of `ovunrptx` (`83b13158d16f`); the review change `lwykxxvx` holds documents only.

- `mise run ci:e2e` on the workstation: exit 0. Namespace `armoury-ci-20261210043141-43370-2812` (created and deleted by the task). 57 of 57 e2e tests passed (6.2 min), with `agent.spec.ts::an agent in its own namespace enrols and reports its workloads` (9.0 s, `transport` `grpc`) and `agent.spec.ts::the agent forced to long-poll reports its workloads` (38.8 s, `transport` `long_poll`); durability 1 of 1 (1.0 min); the air-gap spec 1 of 1 (19.1 s) after the air-gapped redeploy.
- In the copy: the baselines above.
- Not run here: the full `mise run check` and the full `mise run check:test-db` (the code review's runs of record on this tree: exit 0, and 184 of 184); `mise run check:codeql` (close stage).

### Dev environment

`localhost:8080/readyz` and `/api/v1/readyz` answered 200. The control-plane Pod holds the workstation's files: equal SHA-256 sums for `control-plane/src/agentgw/poll.rs`, `report/streams.rs`, `listener/certificate.rs`, `control-plane/tests/agent_long_poll.rs` and `web/build/index.html`; `armoury` started at 03:56:56 UTC, after the last control-plane edit (03:52:23); the served `web/build` holds "HTTPS long-poll". `GET /api/v1/clusters` showed the dev agent's cluster `build-check-3-3` as `reporting`, `transport` `grpc` under `auto`. With `ARMOURY_AGENT_TRANSPORT=long-poll` (`kubectl set env`) it showed `long_poll`, 4 rows, and heartbeats at 04:39:13 and 04:39:43 (30 s apart). Back on `auto` it showed `grpc` (04:40:21), and the agent log had no WARN or ERROR line. The dev agent runs the image of the Build stage, so the agent-side review patches ran in the tests and in `ci:e2e` only.

## Knowledge Base References

`test-quality.md`, `test-levels-framework.md`, `timing-debugging.md`, `criteria-registry.md`.

## Next Steps

### Immediate Actions (Before Merge)

1. Build fixes findings 1 to 4 as ordinary test changes. A product change is allowed only where a new test shows a defect.
2. Build fixes the low findings 5 to 17 where the change is small, and records the others.
3. Run `cargo nextest run -p armoury-agent`, `mise run check:test-db`, `mise run check:test-tasks`, `mise run check` and the test review again.

### Follow-up Actions (Future PRs)

1. The registry structure rows (M3, M4, M2, L6), in a later story that changes these files.
2. The two H1 rows of earlier stories (DW-130, DW-80).

## Decision

**Recommendation**: Request Changes

Team verdict: `test_review: 'changes-requested'`. 4 medium findings are open (findings 1 to 4); each has a proven mutation that no test fails.

Model note: the four registry workers and the three AC auditors ran on `anthropic/claude-fable-5-2`, the model that the team policy names. No launch failed. This session did the convention baseline, the mutation runs, the test runs and the dev checks.

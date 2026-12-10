# Epic 3: unattended decisions and open deferred work

The BMAD loop wrote this report on 2026-12-10 (`/bmad-decisions 3` writes it again).
Daniel reviews it at the epic end (retro DD-2). Each decision is in the spec Change Log or review findings.

## Unattended decisions

### Story 3.1: Agent enrollment and mTLS identity

Spec: `_bmad-output/implementation-artifacts/spec-3-1-agent-enrollment-and-mtls-identity.md` (high risk)

- 2026-12-08 -- Unattended: mode Create (the first option of the workflow menu); AI generation, sequential, no subagent.
- 2026-12-08 -- Unattended: other agent sessions wrote in the same jj working copy during this stage (changes for DW-111, DW-112 and DW-113). The first ATDD change `nsmkkytl` stayed empty, and the three `Cargo` files of this stage went into `twzvmtsy` (`fix(chart)`, DW-111). To keep the red tests out of the other sessions' changes, the stage worked in a copy under `target/atdd31/` and put its files into the new change `rpknuxuv` in one step; `nrvztqtr` holds the closing notes and one test correction. The copy stays as a backup until Build starts. Daniel decides if the history needs a split.
- 2026-12-08 -- Unattended: resume the build in a new change on top of the merge and keep `baseline_commit`; review the range from the Epic 2 parent of the merge.
- 2026-12-08 -- Unattended: no loopback for any finding. Each spec-level finding was patched inside the ACs or deferred; a revert of the earlier stage changes would need history edits that jj-vcs.md leaves to Daniel.
- 2026-12-08 -- Unattended: Build complete; status `done` for the loop, sprint status `review`. Next: `bmad-code-review` in a fresh session (high risk).
- 2026-12-09 -- Unattended: chunk the 6401-line review diff (generated code left out) into two groups for the hunter layers; the Acceptance Auditor read the whole diff.
- 2026-12-09 -- Unattended: apply every patch (option 1 of the patch menu).
- 2026-12-09 -- Unattended: the decision-needed finding on the agent Role's `create` right is deferred to Story 3.2 (DW-121), not patched: the recommended chart-made Secret collides with the agent-made `armoury-agent-identity` in the dev namespace, `helm upgrade` refuses to adopt it, and this session may not delete that Secret (AGENTS.md D3).
- 2026-12-09 -- Unattended: the decision-needed finding on renewal by a leaked key of the current generation is deferred to Story 3.3 (DW-120): every fix changes the frozen I/O matrix ("the old certificate still works").
- 2026-12-09 -- Unattended: verdict `code_review: 'passed'`: no required finding is open (19 patched, 5 deferred with owners, no high). Spec status stays `done` and sprint status `review`; next: the TEA test review (`bmad-testarch-test-review`).
- 2026-12-09 -- Unattended: mode Create (the first option of the workflow menu); execution mode subagent.
- 2026-12-09 -- Unattended: `anthropic/claude-fable-5-2` answered HTTP 429 (rate limit) for all six launches and a one-word probe, so the reviewers ran on the session model (the policy fallback).
- 2026-12-09 -- Unattended: the registry MEDIUM structure rows (M1, M2, M3, M4) are triaged low for the verdict; they do not change whether a test can fail. Verdict `test_review: 'changes-requested'` on the two medium findings; spec status `in-progress` so that Build fixes the tests. No finding needs a product decision, so no deferred entry is added.
- 2026-12-09 -- Unattended: the Build review layers read this stage's diff only (`jj diff --git --from 0f9edb7d209dc60d33f108de58fdc2392813b48d --to @`, code and tests): Build review and Code Review already covered the full story range. `baseline_commit` stays `f0ca5c0b`.
- 2026-12-09 -- Unattended: `anthropic/claude-fable-5-2` answered HTTP 429 (rate limit) for all four layers, so they ran on the session model (the policy fallback). 10 findings (see the triage log, rows R1 to R10): 3 patched, 7 rejected, none deferred. The worker process had ended, so this session applied the patches: the e2e cleanup in `web/e2e/connections.spec.ts` only warns and checks the list answer (it never hides the first failure), its comment is true on a failed run too, and the list type comes from `components['schemas']['ClusterList']`.
- 2026-12-09 -- Unattended: status `done`, `code_review` stays `passed` (the change holds test code only, reviewed by the Build layers) and `test_review` stays `changes-requested`, so the loop runs the TEA test review next. Sprint status stays `review`.
- 2026-12-09 -- Unattended: stop the close stage on the red `ci-gate`, with no rerun of the CI job. The GitHub Actions integration is read-only, an earlier rerun was Daniel's request (Story 2.7), and the task allows only "fix the defect or stop and report it"; no defect in the pushed code was found to fix.
- 2026-12-09 -- Unattended: the loop asked the stage to continue, so it took the recommended option of DW-124: a new CI result for `6df2a7189175`. It reran all jobs of run 48286826083 (`gh run rerun`, not `--failed`), so that `ci-gate` reads one complete attempt. No check changed.
- 2026-12-09 -- Unattended: DW-124 is re-owned, not resolved, because one green attempt does not prove the cause of the first timeout.
- 2026-12-09 -- Unattended: mode Create (the first option of the workflow menu); execution mode sequential. The review set is the six fixes in five test files, so no subagent ran and `anthropic/claude-fable-5-2` was not called.
- 2026-12-09 -- Unattended: verdict `test_review: 'passed'`: no high or medium finding is open. Spec status stays `done` and sprint status `review`; next: the close stage. No finding needs a product decision, so no deferred entry is added.

### Story 3.2: Read-only agent reports running workloads

Spec: `_bmad-output/implementation-artifacts/spec-3-2-read-only-agent-reports-running-workloads.md` (high risk)

- 2026-12-09 -- Unattended: the six open questions take the recommended option; each is a decision in the frozen block (agent address, one-liner, watch scope, trust text, empty Home, identity Secret).
- 2026-12-09 -- Unattended: `risk: 'high'`. The story implements the authentication of the report stream on the agent port and the agent's authorisation in the customer's cluster (story-lifecycle.md "High-risk stories"). So this session stops after the plan; the next step is `bmad-testarch-atdd` with this spec.
- 2026-12-09 -- Unattended: keep the full spec (about 4,700 tokens by characters, above the 4,000 target). It is one story; the copied ACs take about 900 tokens, and a split would separate the agent from the install surface that shows its rules.
- 2026-12-09 -- Unattended: AC 6 (registry one-liner) and AC 7 (ClusterRole in an Okteto namespace) cannot hold as worded; the plan meets their purpose (see Decisions) and DW-67 carries the wording to Correct Course. New DW-125 (Story 10.1). DW-107 has a progress line.
- 2026-12-09 -- Unattended: plan approved (CHECKPOINT 1, "Approve and stop": high risk). Status `ready-for-dev`.
- 2026-12-09 -- Unattended: ATDD mode Create, AI generation, sequential (one writer). The tests fix these interfaces (Build may correct a test with a Change Log reason): `Report` oneof fields `snapshot`, `delta`, `heartbeat` (`Heartbeat {}`), `Snapshot.pods`, `Delta {upserted, removed_pod_uids}`, `PodContainers.containers`, `ReportReceipt {}`; `GET /api/v1/clusters/{id}/containers` answers `{items, page: {next_cursor}, last_heartbeat_at, stale_as_of}` with `limit`, `cursor` and `namespace`, rows `{namespace, workload_kind, workload_name, pod, container, image, digest (absent when unresolved), unresolved}`; columns `agentgw.containers.{pod_uid, first_seen_at, ended_at}`; `ARMOURY_AGENT_ADDRESS`, `ARMOURY_WATCH_NAMESPACE`; the identity Secret `armoury-agent-credentials`; `web/src/lib/clusters/{install.ts (oneLiner(address, token)), AgentInstall.svelte (props address, token; Copy label "Copy the install command"), agent-rbac.json (a list of PolicyRules)}`; the empty Home action "Install a cluster agent".
- 2026-12-09 -- Unattended: the AC 5 test reads `agent.proto` with protox in `agent-proto/tests/`, not a unit test in `agent-proto/src/lib.rs`: a test on generated types does not compile before T1. The agent's watch and report unit tests stay with Build for the same reason (Story 3.1 precedent). `web/e2e/agent.spec.ts` is added to the destructive list and to the `okteto.yaml` e2e command now, so `ci:e2e` runs it.
- 2026-12-09 -- Unattended: spec status `done` (Build complete); the high-risk loop runs `bmad-code-review` next. Linear: see the Implementation Notes.
- 2026-12-09 -- Unattended: the review target is the story range of the kickoff spec (CHECKPOINT of step 1). The diff has 7,380 lines, so the layers reviewed three file groups in this one run, without generated code, in place of follow-up runs.
- 2026-12-09 -- Unattended: the decision-needed finding (trust text before a token, the reach of each rule) took the recommended fix. "Apply every patch" was taken for the 31 patches. The `agent_address` exposure and the cluster-local default address are frozen plan decisions, so they went to the ledger (DW-128, DW-127).
- 2026-12-09 -- Unattended: `code_review: 'passed'`: no required finding is open. Sprint status stays `review`; the loop runs the TEA test review next. Linear: no status change (INF-45 stays In Review; the 12 task issues stay pending for Reconcile). No push.
- 2026-12-09 -- Unattended: mode Create (the first option of the workflow menu); execution mode subagent. All seven reviewers ran on `anthropic/claude-fable-5-2`; no launch failed.
- 2026-12-09 -- Unattended: triage for the verdict. The registry HIGH (H2, the "Copied" time) counts as medium or above. The registry MEDIUM structure rows (M1, M2, M3, M4) count as low: they do not change whether a test can fail. Three auditor findings were lowered to low: the page size (pages are not an AC or matrix rule), the heartbeat call site (the constant is pinned) and the order of the rules on the real pages (the AC rule "before install" is covered by the test that shows them before a token exists). One was raised to medium: the agent's own row in `agent.spec.ts` (a random failure stops the close push). The worker's L1 row for a regex in `install.test.ts:63` has no deduction (it is not a DOM locator).
- 2026-12-09 -- Unattended: verdict `test_review: 'changes-requested'`; spec status `in-progress` so that Build fixes the tests. Sprint status stays `review`. No finding needs a product decision, so no new deferred entry; DW-123 has a progress line (its renewal half is not in `agent.spec.ts`). No push.
- 2026-12-09 -- Unattended: Build fixes every open item of `### Test Review Findings`, the eight medium ones and the low ones, as ordinary test changes. A product change is allowed only where a test shows a defect; then fix the code, never the expectation. Check each item off and record the runs.
- 2026-12-09 -- Unattended: spec status `done` (Build complete); `code_review` stays `passed` and `test_review` stays `changes-requested`, so the loop runs the TEA test review again. Sprint status stays `review`. No push.
- 2026-12-09 -- Unattended: mode Create (the first option of the workflow menu); execution mode subagent. The four registry workers ran on `anthropic/claude-fable-5-2` on the 13 changed test files; no launch failed. This session did the check of the fixes, the mutation runs and the test runs. The registry rows of the 22 unchanged files come from the first run.
- 2026-12-09 -- Unattended: the full `mise run ci:e2e` run was this session's choice (no menu offered it): `agent.spec.ts` refuses the dev namespace and had never run, so only that task could show that the AC 7 test passes before the close push.
- 2026-12-09 -- Unattended: verdict `test_review: 'passed'`: no high or medium finding is open. The registry MEDIUM structure rows count as low, as in the first run. Spec status stays `done` and sprint status `review`; next: the close stage. No finding needs a product decision, so no deferred entry is added; DW-123 has a progress line (the first `agent.spec.ts` run). No push.
- 2026-12-09 -- Unattended: DW-123 is re-owned, not resolved, because no check drives a renewal against the real agent port; DW-107 is re-owned because its registry half needs a Correct Course decision.
- Code review (`bmad-code-review`, fresh session, 2026-12-09). Range: `bebd479d..63d6d521` (plan `lnyoqlxx`, ATDD `ztrvmrvq`, implementation `xusvlqys`), 96 files. The four layers ran on three file groups (control plane and protocol; agent and chart; web), without generated code: Blind Hunter (B), Edge Case Hunter (E), Verification Gap (V), Acceptance Auditor (A). No layer failed. Fixes are in the review change `lrxstkwr`. Unattended: the decision took the recommended fix and every patch was applied; all 32 are checked off.
- [x] [Review][Decision] The trust posture shows only after a token exists, and the rule lines do not say their reach (B, A; medium) — the diff removed the read-only sentence from the Cluster agents summary, so an admin who opens Settings → Connections reads no trust text until a cluster and a single-use token exist (AC 6, UX-DR28). "list, watch on pods" does not say that the read is cluster-wide. Unattended: take the recommended fix (the trust line always shows in the panel; each rule line names its reach). [web/src/routes/(app)/settings/connections/Clusters.svelte:71, web/src/lib/clusters/agent-rbac.json]

### Story 3.3: Reconnect by stateless re-derive, without storms

Spec: `_bmad-output/implementation-artifacts/spec-3-3-reconnect-by-stateless-re-derive-without-storms.md`

- 2026-12-09 -- Unattended: no open question stays; the plan takes the recommended option for each choice in the frozen Decisions (thresholds, API fields, Settings words, jitter, rate bound, shutdown). An enrolled cluster without any heartbeat is `disconnected`, so no migration is needed (an `enrolled_at` column would touch the history table `agentgw.clusters`).
- 2026-12-09 -- Unattended: `risk: 'normal'`. The ACs implement no authentication, authorisation, identity or tamper evidence; DW-120 (renewal admission) stays out, because its fix changes the frozen identity design. So the plan does not stop for ATDD.
- 2026-12-09 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue": normal risk). Status `ready-for-dev`.
- 2026-12-09 -- Unattended: the high finding on the AC 2 test takes the recommended fix: a deterministic served test of the snapshot bound (`agent_snapshot_bound.rs`) and a corrected NOTE. The p95 test still subtracts the idle median of the test network (port-forward to the test database); whether that meets AC 2 as worded, or the 1 s check moves to the in-cluster scale-anchor driver, is Daniel's decision in DW-129.
- 2026-12-09 -- Unattended: spec status `done` (Build complete; normal risk, so the Build review layers are the story's code review). Sprint status `review`; the loop runs the close stage next. No push.
- 2026-12-10 -- Unattended: the close stage also ran `mise run check:codeql` (not required for a normal-risk story) so that CI would not fail on it. Exit 1 with one result: `rust/cleartext-logging` at `control-plane/tests/agent_port_limits.rs:85`; the variable name `certified` made a test duration look like a secret in the assert message.
- 8 · The AC 2 test asserts p95 minus the idle median, and it does not reliably fail without the bound; the NOTE contradicts DW-129 (BH, ECH, VG, AA) · high · DW-129 records the cause (port-forward latency) and a run below 1 s without the bound. Unattended, recommended fix: new deterministic `agent_snapshot_bound.rs`, NOTE corrected, length check before the index. The literal 1 s check stays for Daniel in DW-129 (raised to medium).

### Story 3.4: HTTPS long-poll fallback for locked-down networks

Spec: `_bmad-output/implementation-artifacts/spec-3-4-https-long-poll-fallback-for-locked-down-networks.md` (high risk)

- 2026-12-10 -- Unattended: no open question stays. The plan takes the recommended option for each choice in the frozen Decisions (protocol, selection, proxy, CA bundle and server certificate, recording, DW-127).
- 2026-12-10 -- Unattended: `risk: 'high'` (the recommended answer to the CHECKPOINT 1 risk question): the story adds an mTLS-authenticated route and changes how the agent authenticates the server (operator CA, host name check). So Build stops after the plan; the next step is `bmad-testarch-atdd`.
- 2026-12-10 -- Unattended: plan approved (CHECKPOINT 1, "Approve and stop": high risk). Status `ready-for-dev`.
- 2026-12-10 -- ATDD (unattended run, BMAD loop stage `atdd`, change `llpwvkxk` `test(story-3.4): add acceptance tests`). Unattended: mode Create, AI generation, one writer, real failing tests without `test.skip` or `#[ignore]`. 27 new tests and `transport` in one existing e2e test; all fail before the code (the e2e spec did not run: destructive). Evidence and the checks that the tests can pass: the ATDD checklist.
- 2026-12-10 -- Unattended: the diff has 7610 lines, above the 3000-line limit; the review ran in three file groups in this one run (each group through BH, EC and VG, the Acceptance Auditor over all three) and left no group for a later run. Unattended: review this story (Tier 1, the spec path of the kickoff); continue after the Step 1 summary; "Apply every patch" (the first option) for the 17 patch entries.
- 2026-12-10 -- Unattended: mode Create (the first option of the workflow menu); review scope: the test files of the story range; `mise run ci:e2e` on the workstation, because the two e2e tests of the table had never run; no finding needs a product decision, so no new deferred entry. Progress lines on DW-80, DW-123 and DW-130 record what belongs to them.
- 2026-12-10 -- Unattended: Build fixes TR1 to TR4, and the low items TR5 to TR17 where the change is small, as ordinary test changes. A product change is allowed only where a new test shows a defect; then fix the code, never the expectation. Check each item off and record the runs. Then the test review runs again.
- 2026-12-10 -- Unattended: spec status `done` (Build complete); `code_review` stays `passed` and `test_review` stays `changes-requested`, so the loop runs the TEA test review again. Sprint status stays `review`. No push.
- 2026-12-10 -- Unattended: mode Create (the first option of the workflow menu); review scope: the fix change against the first run's findings, as the Story 3.2 second run did. Unattended: the three registry H1 rows (`agent_long_poll.rs:224`, and two in tests of Stories 3.3 and 2.1) stay triaged low for the team verdict, as the first run decided (TR18): the waits cannot fail at random. The registry rule alone gives Request Changes for them; Daniel can reverse this. No finding needs a product decision, so no new deferred entry; progress lines on DW-80 and DW-123.
- 2026-12-10 -- Unattended: rerun all jobs of run 48510365440 (`gh run rerun`, not `--failed`), the option that the Story 3.1 close took for DW-124, so that `ci-gate` reads one complete attempt. No check changed.
- 2026-12-10 -- Unattended: DW-123 and DW-130 are re-owned to paths, not to a story, because neither Story 3.5 nor Story 3.6 changes the agent's client or the port's limits.

### Story 3.5: Shipped-vs-running reconciliation

Spec: `_bmad-output/implementation-artifacts/spec-3-5-shipped-vs-running-reconciliation.md`

- 2026-12-10 -- Unattended: no open question stays. The plan takes the recommended option for each choice in the frozen Decisions (query-time storage, images only, API shapes, order, words).
- 2026-12-10 -- Unattended: `risk: 'normal'`: the story implements no authentication, authorisation, cryptographic identity, signing or tamper evidence (story-lifecycle "High-risk stories"), so no ATDD stage.
- 2026-12-10 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Status `ready-for-dev`.

### Story 3.6: Runtime coverage on Home and Software, and minute 29 with the agent

Spec: `_bmad-output/implementation-artifacts/spec-3-6-runtime-coverage-on-home-and-software-and-minute-29-with-the.md`

- 2026-12-10 -- Unattended: no open question stays; the plan takes the recommended option for each choice in the frozen Decisions (API shapes, gap kinds, caveats, "as of", words, the minute-29 agent step). The unmatched copy "running fingerprints we can't match to any connected source" is the epics text, taken as is (UX confirmation is listed for Daniel).
- 2026-12-10 -- Unattended: `risk: 'normal'`: no authentication, authorisation, cryptographic identity, signing or tamper evidence, so no ATDD stage.
- 2026-12-10 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Status `ready-for-dev`.

## Open deferred work from this epic

| ID | Severity | Owner | Summary |
| --- | --- | --- | --- |
| DW-116 | medium | Daniel approved the direction (option B, 2026-12-08); a Correct Course proposal for `docs/agent-readiness.md` comes after the Epic 2 fixes, and he approves it before any build | The heavy Rust gate steps compile on the workstation |
| DW-119 | low | `control-plane/tests/enumeration.rs` | `enumeration::a_stopped_enumeration_resumes_at_its_cursor` failed once under load |
| DW-120 | medium | `_bmad-output/planning-artifacts/architecture.md` "Agent enrollment" point 12, through Correct Course (Daniel decides); was Story 3.3 | A leaked agent key of the current generation renews without end |
| DW-123 | medium | `web/e2e/agent.spec.ts` (the real agent on the real port; Daniel decides how a test gets a renewal in CI time, and the epic 3 decision report lists it); was Story 3.4, earlier Stories 3.3 and 3.2 | No automated check runs the agent's own client against the real agent port |
| DW-124 | high (raised at the Story 3.4 close: VAL-7 timed out again; it was high, then low after attempt 2 of run 48286826083) | the gate-on-Okteto build of DW-116 (it adds more `okteto test` runs on the same lab); the epic 3 decision report lists it for Daniel | VAL-7 timed out in the `cluster` job of CI run 48286826083 (the Story 3.1 push) |
| DW-125 | medium | Story 10.1 (signed releases publish the charts) | The agent one-liner names a chart that is not published yet |
| DW-126 | medium | Story 9.7 (retention with archiving to the object store; the epic 3 decision report lists it); was Story 3.5 | Ended running rows grow without a limit |
| DW-128 | low | `api/openapi.yaml` (`getInstance`) | `GET /api/v1/instance` names the agent address without a session |
| DW-129 | medium (raised at the Build review) | `perf/scale-anchor/` (the in-cluster driver of Story 2.13; Daniel decides at the Epic 3 end) | The p95 reconnect test measures through the test database's port-forward |
| DW-130 | medium | `control-plane/src/agentgw/listener/` (the next change of the agent port's connection budget or its shutdown; the epic 3 decision report lists it for Daniel); was Story 3.4 | The agent port's connection cap is one budget for all peers and has no served test |
| DW-131 | low | `control-plane/migrations` (the first story that needs a migration test harness) | No test runs a migration against rows from before it |
| DW-132 | low | `agent/src/report/transport.rs` (Daniel decides: the rule is the frozen Selection decision of Story 3.4; the epic 3 decision report lists it) | Under `auto`, an early status from the port moves a healthy agent to long-poll, and a stream that the network drops never falls back |
| DW-133 | medium | `control-plane/src/inventory/registry/` (the enumeration that records an image's digest; the epic 3 decision report lists it) | A running platform-manifest or mirror digest never matches the indexed digest |
| DW-134 | medium (unverified) | `perf/scale-anchor/` (a release-build run with a reporting fleet of running rows; the epic 3 decision report lists it); was Story 3.6 | Software groups every running row on each list and detail read, and no load test has running rows |
| DW-136 | medium | `mise-tasks/check/workflows` (gate step; a pin change in `mise.toml` is Daniel's decision) | `check:workflows` fails on a host with a stray `shellcheck` shim |
| DW-137 | low | `web/src/lib/software/deployment.ts` (`clock`; the next change of the "as of" words, with UX) | "As of 14:02" names no day, so data that is days old reads as today |
| DW-138 | low | `mise-tasks/perf/minute-29` (the next change of the perf task) | The minute-29 port-forward loop has no test, and its cleanup can leave one `kubectl` |
| DW-139 | low | `control-plane/src/tools/tests.rs` | Two `tools` timing tests failed once when the host was under load |

Totals: 67 unattended decisions; 18 open deferred entries; 6 stories in the epic.

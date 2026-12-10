---
stepsCompleted: ['step-01-load-context', 'step-02-discover-tests', 'step-03-map-criteria', 'step-04-analyze-gaps', 'step-05-gate-decision']
lastStep: 'step-05-gate-decision'
lastSaved: '2026-12-10'
workflowType: 'testarch-trace'
gateType: 'epic'
gateDecision: 'CONCERNS'
coverageBasis: 'acceptance_criteria'
oracleConfidence: 'high'
oracleResolutionMode: 'formal_requirements'
oracleSources: ['_bmad-output/planning-artifacts/epics.md#epic-3', '_bmad-output/implementation-artifacts/spec-3-*.md']
externalPointerStatus: 'not_used'
collectionMode: 'contract_static'
inputDocuments:
  - '_bmad-output/planning-artifacts/epics.md'
  - '_bmad-output/implementation-artifacts/spec-3-1 to spec-3-6 (AC-to-test tables)'
  - '_bmad-output/implementation-artifacts/epic-3-unattended-decisions.md'
  - '_bmad-output/implementation-artifacts/deferred-work.md'
  - 'perf/minute-29/record.md'
---

# Traceability Report: Epic 3 (Running inventory from read-only cluster agents)

- **Target:** Epic 3, Stories 3.1 to 3.6, 26 acceptance criteria (ACs) from `epics.md`
- **Date:** 2026-12-10
- **Evaluator:** TEA trace workflow (`bmad-testarch-trace`), unattended loop run
- **Code under trace:** `5a2b75e4b1b8` (`develop`, the last commit that changes code or tests). The later changes
  hold documents only.
- **Machine-readable matrix:** `epic-3-trace.json` (each AC with its priority, coverage, tests, gaps and weak spots)

## Gate Decision: CONCERNS

The decision rules of the workflow are deterministic. Rule 5 applies: P0 and the overall coverage meet their
thresholds, but P1 coverage is below the 90 % target for PASS.

| Rule | Required | Actual | Result |
| --- | --- | --- | --- |
| 1. P0 criteria with FULL coverage | 100 % | 100 % (12 of 12) | MET |
| 2. All criteria with FULL coverage | 80 % or more | 88 % (23 of 26) | MET |
| 3. P1 criteria with FULL coverage | 80 % or more (90 % for PASS) | 83 % (10 of 12) | CONCERNS |
| No criterion without a test | 0 with NONE | 0 with NONE | MET |
| Latest CI `ci-gate` | green | green (run 48578952946) | MET |

Three criteria are below FULL. Each one has an open ledger entry and needs a decision from Daniel, not more code from
the loop:

1. **Story 3.2 AC 6 (P1, DW-107):** the empty Home offers "Connect a registry" as a link. It has no copy-paste
   one-liner in a code block. The agent action has its one-liner.
2. **Story 3.3 AC 2 (P1, DW-129):** the ten-cluster test asserts p95 minus the idle median of the test network
   (port-forward to the test database). The raw p95 is not held to 1 s. DW-129 records raw values of 0.93 s to 1.09 s.
3. **Story 3.2 AC 7 (P2, DW-67):** the integration test runs the agent's rules as a namespaced Role, because an
   Okteto namespace cannot create a ClusterRole. The ClusterRole form never runs against a real API server in CI.

**A judgement call that decides the gate (Story 3.1 AC 4, P0).** The reviewer marked this AC PARTIAL, because no test
runs the agent's real `client::renew` against the real agent port (DW-123). The trace marks it FULL with a weak spot.
The workflow defines FULL as "every scenario the criterion states is established, whether that takes one level or
several" (`checklist.md`, Coverage Classification). Each part of "the agent renews its certificate before expiry
without re-enrolment" has a test that ran green in CI:

- renewal at half the lifetime: `agent/src/identity/tests.rs:52` (`fast`);
- the scheduled renewal calls `renew` with the proxy and the bundle: `agent/src/identity/run_tests.rs:82` (`fast`);
- the real `client::renew` sends `POST /agent/v1/renew` and takes an issued answer: `agent/src/identity/egress_tests.rs:186` (`fast`);
- `renew` uses the same `mutual` TLS configuration as both report transports (`agent/src/identity/client.rs:107`), and the real agent reports
  through it on the real port: `web/e2e/agent.spec.ts:212` and `:220` (`e2e`);
- the new identity is published, saved and used for a new stream: `agent/src/identity/renewal/tests.rs`,
  `agent/src/report/renewal_tests.rs:104` (`fast`);
- the control plane renews over mTLS without a token: `control-plane/tests/agent_enrollment.rs:225` (`cluster`).

The missing part is one run of the whole path on the real port. That is a weak spot, not a missing scenario. If Daniel
reads the AC as needing that run, P0 coverage is 92 % and the gate is **FAIL**. See "For Daniel".

## Coverage Summary

| Priority | Criteria | FULL | Coverage | Status |
| --- | --- | --- | --- | --- |
| P0 | 12 | 12 | 100 % | PASS (100 % required) |
| P1 | 12 | 10 | 83 % | CONCERNS (90 % for PASS) |
| P2 | 2 | 1 | 50 % | information |
| P3 | 0 | 0 | n/a | n/a |
| **Total** | **26** | **23** | **88 %** | **PASS (80 % minimum)** |

- PARTIAL: 3 criteria. NONE: 0 criteria.
- DOCUMENT: Story 3.1 AC 1 (the ARCH10 enrollment design) asks for a recorded and approved decision. The design is in
  `architecture.md:245`, the gap line is closed at `architecture.md:583`, and the spec Change Log records Daniel's
  approval at CHECKPOINT 1 (2026-12-08). The table counts it as FULL.
- Priorities: P0 is authentication, authorisation, cryptographic identity, credentials, tamper evidence, data loss and
  the rule that a gap never shows as clean. P1 is the primary journey of a story. P2 is secondary. P3 is polish.

## Method

1. The oracle is the ACs of Epic 3 in `epics.md` (formal requirements, high confidence). One AC is one Given/When/Then
   block with its And clauses.
2. The `## AC-to-test` table of each spec was the starting point. Four fresh-context reviewers read each named test and
   each AC clause, searched for tests that the tables do not list, and confirmed each test in the CI job logs. The
   review model `anthropic/claude-fable-5-2` answered HTTP 429 (rate limit) for all four launches, so the reviewers ran
   on the session model (the policy fallback).
3. FULL means that tests (or the document that the AC asks for) establish every clause. PARTIAL means that one clause or
   more has no test, or that the AC as worded is not met.
4. The trace changed no code and no test. CI results come from GitHub Actions (job logs of run 48578952946).
5. The trace checked the reviewers' main findings itself: the renewal path of Story 3.1 AC 4 (`client.rs`,
   `egress_tests.rs`), the e2e spec list of `ci:e2e` (`okteto.yaml:91` and the `e2e` job log), and the minute-29 record.

## Latest Test Results

| Where | Run | Commit | Result |
| --- | --- | --- | --- |
| CI `fast` | 48578952946, attempt 1 | `5a2b75e4b1b8` | success: nextest 307 of 307, Vitest 559 of 559 in 43 files, the task and chart tests |
| CI `cluster` | 48578952946 | `5a2b75e4b1b8` | success: nextest `ci-db` 199 of 199, 0 skipped; `api` in sync |
| CI `codeql` | 48578952946 | `5a2b75e4b1b8` | success, no results |
| CI `e2e` | 48578952946 | `5a2b75e4b1b8` | success: 58 of 58 (13 spec files, `agent.spec.ts` included), durability 1 of 1, air gap 1 of 1 |
| CI `ci-gate` | 48578952946 | `5a2b75e4b1b8` | success |
| CI, epic end push | 48618273724, attempt 1 | `17739992f35f` (this report) | success: `fast`, `cluster`, `codeql`, `e2e` and `ci-gate`; recorded after the push |
| Local `mise run e2e` | 2026-12-10, this trace | dev deployment (`/readyz` 200) | 55 of 55 in 8.6 min |
| `mise run perf:minute-29` | `perf/minute-29/record.md`, 2026-12-10T18:31Z, this trace | `669a3ff67ad5` (the code of `5a2b75e4b1b8`) | pass: 6m 32s against the 30-minute gate (agent 0m 47s, runtime 3m 45s), namespace deleted |

CI run: https://github.com/Infantry-Cloud/Armoury/actions/runs/48578952946

Every Playwright spec file except `minute-29.spec.ts` is now in the `ci:e2e` list, so the Epic 2 finding DW-112 does
not repeat. `minute-29.spec.ts` runs only in `mise run perf:minute-29`, by design (Story 2.12 AC 3).

**Dev deployment check (this trace).** `/readyz` answered 200. The synced `posture/runtime.rs`, `posture/caveats.rs`,
`agentgw/poll.rs` and `web/src/lib/software/deployment.ts` in the dev container have the same SHA-256 as the local
files. The dev binary started at 14:43:52 UTC, after the last control-plane source edit (14:43:50 UTC). Signed in as the
bootstrap admin: `GET /api/v1/posture` returned `coverage.runtime` `{reporting 1, stale 0, disconnected 2, running 4,
matched 0, unmatched 4, unresolved 0}`, two `not_reporting` gap rows, one `unmatched` gap row (4) and their caveats.
`GET /api/v1/artifacts` returned `deployment {deployed 0, not_deployed 473}` (the dev agent sees only its own namespace,
whose images come from no connected source).

## Traceability Matrix

"Where" names the CI job of run 48578952946 (all green): `fast`, `cluster` or `e2e`. `perf-record` is the committed
measured record, `document` a planning artifact. The column shows the strongest tests; the JSON file has the full lists.

### Story 3.1: Agent enrollment and mTLS identity

| AC | Priority | Coverage | Main tests (level) | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: ARCH10 enrollment design recorded and approved; outbound-only, operator CAs and proxies | P1 | DOCUMENT | `architecture.md:245` "Agent enrollment and identity" points 1-12; `architecture.md:583` gap closed; spec Change Log approval 2026-12-08 | document | |
| 2: Enrol, renew and revocation check on the agent port with `rustls`; a revoked or invalid client certificate is refused | P0 | FULL | `agent_gateway.rs:81` a_revoked_or_invalid_client_certificate_is_refused; `agent_gateway.rs:21` enrolment_is_the_only_call_without_a_client_certificate; `clusters.rs:138`; `chart-agent.test.mjs:110` | cluster, fast | |
| 3: Single-use, time-limited token shown once; only its hash stored | P0 | FULL | `clusters.rs:26` a_token_is_shown_one_time_and_only_its_hash_is_stored; `agent_enrollment.rs:101`; `evidence_coverage.rs:235`; `roles.rs:105`; `clusters.test.ts:157,170`; `connections.spec.ts:22` | cluster, fast, e2e | |
| 4: Agent generates its key, gets a short-lived cluster-bound certificate, token consumed; reused or expired token refused; renewal before expiry without re-enrolment | P0 | FULL (judgement, see above) | `agent_enrollment.rs:24`, `:101`, `:225`; `agent.spec.ts:212`; `locked_down/bundle.rs:81`; `identity/tests.rs:52`; `identity/run_tests.rs:82`; `identity/egress_tests.rs:186` | cluster, fast, e2e | weak spot W1 (DW-123) |
| 5: Revocation refuses later connections, marks the cluster revoked with the time, never deletes data | P0 | FULL | `clusters.rs:138` a_revoked_cluster_is_refused_and_keeps_its_row; `agent_gateway.rs:81`; `agent_report_refusals.rs:136`; `clusters.test.ts:157`; `connections.spec.ts:22` | cluster, fast, e2e | |
| 6: Each enrollment, renewal and revocation has an evidence entry without secrets | P0 | FULL | `clusters.rs:238` each_enrollment_renewal_and_revocation_has_one_entry; `evidence_coverage.rs:235` no_cluster_secret_reaches_ledger_or_history | cluster | |

### Story 3.2: Read-only agent reports running workloads

| AC | Priority | Coverage | Main tests (level) | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: ClusterRole only list/watch on pods and owners, a chart test fails on any other verb or resource; image and registry configurable for a mirror | P0 | FULL | `chart-agent-rbac.test.mjs:69` the agent reads only pods and their owners with list and watch; `:105`; `:140` a mirror image ref renders; `:147` | fast | |
| 2: Reflectors keep the running containers with location and digest, deltas over outbound mTLS gRPC; a report without a valid client certificate is refused; unresolved digests kept with `unresolved` | P0 | FULL | `agent_report_refusals.rs:45`; `agent_gateway.rs:21`; `agent_reports.rs:34`; `agent_unresolved.rs:12`; `watch/list_tests.rs:82`, `:123`; `agent.spec.ts:212` | cluster, fast, e2e | |
| 3: Deltas update the running inventory and the heartbeat time; heartbeat every 30 s | P1 | FULL | `agent_reports.rs:34`; `agent_heartbeats.rs:21`; `report/tests.rs:59` heartbeats_are_due_every_30_seconds; `watch/change_tests.rs:64`; `agent.spec.ts:212` | cluster, fast, e2e | |
| 4: A revoked cluster's runtime data is stale-as-of the revocation, not deleted | P0 | FULL | `agent_report_refusals.rs:136` a_revoked_cluster_keeps_its_rows_stale_as_of_the_revocation; `agent_reports.rs:264-275` (no DELETE or TRUNCATE privilege) | cluster | |
| 5: The agent sends only digests and locations, never SBOMs or findings | P1 | FULL | `agent-proto/tests/report_fields.rs:31` the_report_carries_only_locations_and_digests | fast | |
| 6: Install surface: one-liner with address and token, trust text and exact rules before install, Copy with "Copied" 2 s; empty Home with two actions, each with a one-liner | P1 | PARTIAL | `install.test.ts:24`, `:32`; `clusters.test.ts:187`; `chart-agent-rbac.test.mjs:147`, `:161`; `connections.spec.ts:22`; `home.spec.ts:165`; `home.test.ts:254`; `instance.rs:40` | fast, e2e | G1 |
| 7: Unit tests with a mocked kube client; integration test in a temporary Okteto namespace from an ARC runner, with the agent's own ClusterRole | P2 | PARTIAL | `watch/list_tests.rs:82`; `identity/secret/tests.rs:79`; `agent.spec.ts:212` (namespace `armoury-ci-*`, ARC runner) | fast, e2e | G2 |

### Story 3.3: Reconnect by stateless re-derive, without storms

| AC | Priority | Coverage | Main tests (level) | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: After a lost connection the agent relists and sends a full snapshot; the control plane adds, updates and ends rows; no agent-side buffer | P1 | FULL | `watch/relist_tests.rs:30`; `report/tests.rs:172` a_new_stream_asks_for_a_relist_before_its_snapshot_and_replays_no_delta; `agent_reconnects.rs:50` a_snapshot_after_a_restart_adds_updates_and_ends_rows; `locked_down/fallback.rs:146` | fast, cluster | |
| 2: Jittered reconnects and a bounded reconciliation rate; ten clusters at once keep API p95 below 1 s | P1 | PARTIAL | `agent_reconnects.rs:154` ten_clusters_reconnecting_at_once_keep_the_api_p95_below_1_s; `agent_snapshot_bound.rs:32`; `report/tests.rs:131` reconnect_waits_are_jittered_within_their_backoff; `agent_port_limits.rs:71`, `:126` | cluster, fast | G3 |
| 3: Past the warn, then the disconnect threshold (Helm values) the cluster is `stale`, then `disconnected` with last-seen time; data kept and marked stale-as-of | P0 | FULL | `agent_connection_states.rs:68`, `:141` the_thresholds_are_settings; `agentgw/mod.rs:226`, `:244`; `chart-agent.test.mjs:110`; `clusters.test.ts:87`, `:100` | cluster, fast | |

### Story 3.4: HTTPS long-poll fallback for locked-down networks

| AC | Priority | Coverage | Main tests (level) | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: With HTTP/2 blocked the agent falls back to HTTPS long-poll on the same mTLS identity and port, with the same snapshots and deltas | P1 | FULL | `locked_down/fallback.rs:67` with_h2_blocked_auto_sends_the_snapshot_and_deltas_over_long_poll; `:119`; `agent_long_poll.rs:36`; `agent_transports.rs:15`; `agent_long_poll_refusals.rs:25`; `agent.spec.ts:220` | fast, cluster, e2e | |
| 2: The agent uses a configured egress proxy and trusts a supplied CA bundle | P0 | FULL | `locked_down/egress.rs:28` every_call_goes_through_the_proxy_with_basic_auth; `locked_down/bundle.rs:86`, `:102`; `identity/run_tests.rs:82`; `chart-agent.test.mjs:129`; `agent_operator_certificate.rs:23` | fast, cluster | |
| 3: The control plane records the transport, visible in Settings → Connections | P2 | FULL | `agent_transports.rs:80` each_transport_is_recorded_on_the_cluster; `clusters.test.ts:113`; `agent.spec.ts:212` (`grpc`), `:220` (`long_poll`) | cluster, fast, e2e | |

### Story 3.5: Shipped-vs-running reconciliation

| AC | Priority | Coverage | Main tests (level) | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: Running records link to artifacts by digest, not tag; locations with first-seen and last-seen; relational tables only | P1 | FULL | `software_deployment.rs:17` a_running_digest_links_its_artifacts_and_their_locations; `:102` a_tag_never_links_another_digest; `:128`; `software_deployment_history.rs:140` | cluster | |
| 2: A running digest that matches no artifact is `unmatched` with image and location, and counted for coverage | P0 | FULL | `software_deployment.rs:154` each_running_container_says_whether_it_matched; `:102`; `:200`; `posture_runtime.rs:120`; `posture/tests.rs:225` | cluster, fast | |
| 3: Where it runs lists paths; the list splits into Deployed N and Not deployed N with line 2, the hint (also on focus) and the summary | P1 | FULL | `software-deployment.test.ts:54`; `software.spec.ts:285`; `software-detail.test.ts:177`, `:221`; `lib/software/software.test.ts:115`; `software_deployment.rs:200` | fast, e2e, cluster | |
| 4: Past running locations stay queryable with end times | P1 | FULL | `software_deployment_history.rs:16` a_stopped_artifact_keeps_its_past_locations_with_end_times; `:70`; `:103` | cluster | |

### Story 3.6: Runtime coverage on Home and Software, and minute 29 with the agent

| AC | Priority | Coverage | Main tests (level) | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: Software summary counts deployed and not deployed; freshness strip "N clusters reporting" | P1 | FULL | `posture_runtime.rs:59` the_posture_counts_clusters_and_running_fingerprints; `:90`; `home.test.ts:197`; `posture.test.ts:210`; `software-deployment.test.ts:54`; `posture/tests.rs:225` | cluster, fast | |
| 2: A quiet cluster's data reads "as of", not removed; each runtime gap is a plain gap row linked to its cause; `provenance.coverage` has the counts and a caveat | P0 | FULL | `posture_runtime.rs:120` a_quiet_cluster_and_unmatched_digests_are_gaps_with_caveats; `software_as_of.rs:49`; `software_deployment.rs:17`; `home.test.ts:225`; `software-deployment.test.ts:113`; `software-detail.test.ts:198` | cluster, fast | |
| 3: The install-to-posture script with the agent step shows deployed software and runtime coverage within 30 min; timing recorded | P1 | FULL | `perf/minute-29/record.md` row 2026-12-10T18:31Z, pass 6m 32s on the code under trace (agent 0m 47s, runtime 3m 45s), and row 2026-12-10T14:20Z, pass 6m 54s; `minute-29.spec.ts:153` (runtime step); `minute-29.test.mjs:118` | perf-record, fast | |

## Gaps

### Criteria below FULL

| Gap | AC | Priority | What is not established | Risk | Ledger |
| --- | --- | --- | --- | --- | --- |
| G1 | 3.2 AC 6 | P1 | "the empty Home now offers exactly two setup actions … each with its one-liner in a code block": "Connect a registry" is a link with no one-liner (`home.test.ts:258`). A registry has no one-line install form today. | medium: the AC and the product disagree | DW-107, DW-67 (Correct Course) |
| G2 | 3.2 AC 7 | P2 | "with the agent's own read-only ClusterRole": the integration test runs the same rules as a Role (`agent.watch.scope=namespace`, `okteto.yaml:37`). The cluster-wide `Api::all` list runs against a mocked API only (`watch/list_tests.rs:123`). | medium: the default install path has no real-cluster test | DW-67 (Correct Course) |
| G3 | 3.3 AC 2 | P1 | "asserts that API p95 stays below 1 s": the test asserts p95 minus the idle median (`agent_reconnects.rs:226-231`). It also opens ten streams on a running plane, not after a restart. | medium | DW-129 (Daniel decides) |

### Findings across stories

- **X1, every AC-to-test table has errors (low).** Every named test exists and passed in CI. The errors are moved or
  renamed tests (3.1: `listener/certificate.rs`, the renamed chart test), rows that claim more than the test asserts
  (3.1 AC 4 renewal; 3.2 rows 1 to 4; 3.3 AC 2 "pass" for an AC not met as worded; 3.4 AC 3; 3.5 AC 3 hint test;
  3.6 AC 3 task test), rows that say met for an AC that is partial (3.2 rows 6 and 7), and strong tests that the tables
  leave out (for example `agent.spec.ts:212` under 3.2 AC 2 and 3, `locked_down/fallback.rs:146` under 3.3 AC 1,
  `home.test.ts:225` under 3.6 AC 2). The JSON file lists each error. The trace did not edit the specs of closed
  stories.
- **X2, rejected evidence.** Ten table entries assert none of their AC's clauses (for example the SNI tests under
  3.2 AC 2 and the identity-publish tests under 3.2 AC 3). They are real tests of other rules. None hides a gap that
  the list above does not show.
- **X3, the review model was rate-limited.** `anthropic/claude-fable-5-2` answered HTTP 429 in the Story 3.1 test review,
  the Story 3.6 Build review and this trace. Those reviews ran on the session model. No review on the review model read
  Story 3.6.

### Weak spots in criteria that are FULL

- **W1, 3.1 AC 4 (DW-123):** no test runs the agent's real renewal on the real agent port. Each part has a test (see
  the gate decision).
- **3.1 AC 2:** no test presents an expired client certificate of the right CA. "Invalid" is a foreign-CA and an
  earlier-generation certificate.
- **3.1 AC 3:** the search for the raw token covers the `agentgw` schema, the ledger, the history and the log, not
  every schema.
- **3.1 AC 5:** the e2e test revokes a cluster that no agent uses. The refusal of an enrolled agent is a served test.
- **3.2 AC 1:** the agent chart has no `imagePullSecrets` value, so a mirror that needs credentials cannot be used
  (the chart-wide entry DW-24, Epic 10).
- **3.2 AC 2:** pods use a `watcher` folded into the agent's own map; only the owners use reflector stores. The owner
  chain is proven against a mocked API; the real-cluster e2e has a Deployment owner only.
- **3.2 AC 5:** only the protocol shape proves "never generates SBOMs or findings". No test checks that the agent crate
  has no scanner dependency.
- **3.3 AC 1:** no test runs the real agent across a real control-plane restart over gRPC.
- **3.4 AC 1:** no test runs the real agent under `auto` falling back on the real port. The fake port that drops `h2`
  ClientHellos stands in for the proxy. DW-132 and DW-130 are open.
- **3.4 AC 2:** the proxy and the bundle run together only for renewal (`run_tests.rs:82`). No e2e test uses a proxy.
- **3.4 AC 3:** only a component test checks the transport words in Settings → Connections. The e2e tests read the API.
- **3.5 AC 1:** "relational tables only" holds by construction (links derived at query time; no graph writes), not by
  a test.
- **3.5 AC 2:** a platform-manifest or mirror digest reads `unmatched` because it never matches (DW-133).
- **3.5 AC 3:** the path is `cluster/namespace/workload` and one line per location (spec Decision "Words"). The hint on
  focus is proven by the stubbed e2e case only.
- **3.5 AC 4:** the history depends on retention that keeps ended rows (DW-126, Story 9.7).
- **3.6 AC 1:** with a quiet cluster the strip reads "R of N clusters reporting" (spec Decision "Words"). A reporting
  cluster shows no heartbeat time in Settings → Connections.
- **3.6 AC 2:** the target of the runtime gap-row links is asserted through the link kind and label, not the `href`.
  "As of 14:02" names no day (DW-137). The unmatched copy waits for UX confirmation.
- **3.6 AC 3:** the "helm install" step is `okteto deploy --var ARMOURY_AGENT_TOKEN` with the chart's
  `agent.enrollment.token`, not the one-liner `helm install` (spec Decision "Minute 29"). The browser checks run only in
  `perf:minute-29`, not in CI. The run of this trace is the first one with the committed `runtime` check (review patch
  R16: the strip must not be stale).

## Recommendations

1. **Decide DW-129:** accept the floor-subtracted p95 for Story 3.3 AC 2, or move the 1 s check to the in-cluster
   scale-anchor driver (`perf/scale-anchor/`). Either answer closes G3.
2. **Run the Correct Course of DW-67 and DW-107:** the AC text of Story 3.2 AC 6 (the registry one-liner) and AC 7
   (the Role form in an Okteto namespace) does not match what an Okteto namespace and a registry allow (G1, G2).
3. **Decide DW-123:** a CI renewal with a short certificate lifetime would remove the judgement call on Story 3.1 AC 4.
4. **Take the low test gaps into DW-140** (new): an expired client certificate, a guard that the agent crate has no
   scanner dependency, the runtime gap-row `href`, and the transport words in an e2e test.

## For Daniel

Source: `_bmad-output/implementation-artifacts/epic-3-unattended-decisions.md` (67 unattended decisions, 18 open
deferred entries), with the findings of this trace. Each line is one item that needs you.

### Decide before `main` moves

- **Trace gate CONCERNS.** P0 is 100 % and overall 88 %; P1 is 83 % (G1, G3). `main` can move on CONCERNS; the gaps
  stay open with their owners.
- **Story 3.1 AC 4, the gate-deciding call:** the trace counts the agent's renewal as FULL from tests of each part.
  If you need one run on the real port, the gate is FAIL until DW-123 has a CI renewal test.
- **DW-124 (high):** VAL-7 timed out in the `cluster` job at the Story 3.1 and 3.4 pushes. Each time the loop reran all
  jobs (`gh run rerun`) and the second attempt was green. The fix waits for the gate-on-Okteto build (DW-116).
- **DW-129 (medium):** accept the floor-subtracted p95 of Story 3.3 AC 2, or measure it in-cluster (G3).
- **DW-67 and DW-107 (medium):** a Correct Course for the wording of Story 3.2 AC 6 and AC 7 (G1, G2).
- **DW-120 (medium):** a leaked agent key of the current generation renews without end. The fix changes architecture
  point 12, through a Correct Course.
- **DW-123 (medium):** decide how a test gets an agent renewal in CI time (a short certificate lifetime).
- **DW-116 (medium):** approve the Correct Course proposal for `docs/agent-readiness.md` (heavy Rust gate steps on
  Okteto) before any build.
- **DW-136 (medium):** `check:workflows` fails on a host with a stray `shellcheck` shim. A pin change in `mise.toml` is
  your decision.

### Confirm decisions that stood in for your approval

- **Story 3.1, history:** other sessions wrote in the same jj working copy during ATDD. The ATDD files are in
  `rpknuxuv` and `nrvztqtr`, and three `Cargo` files went into `twzvmtsy` (`fix(chart)`). Decide if the history needs a
  split.
- **Story 3.1, deferrals:** the agent Role's `create` right went to Story 3.2 (DW-121, now resolved), and renewal by a
  leaked current key went to DW-120.
- **Story 3.2, plan:** the six open questions took the recommended option (agent address, one-liner, watch scope, trust
  text, empty Home, identity Secret). The trust text on screen differs from the AC words; the meaning is kept.
- **Story 3.2, risk and review:** `risk: 'high'` for the report stream; the decision-needed review finding (trust text
  before a token, the reach of each rule) took the recommended fix.
- **Story 3.3:** an enrolled cluster without a heartbeat reads `disconnected`; `risk: 'normal'`.
- **Story 3.4:** `risk: 'high'`; three registry H1 rows (fixed waits in served tests) were triaged low for the
  test-review verdict. The registry rule alone gives Request Changes for them.
- **Stories 3.1 and 3.4, CI reruns:** the loop reran all jobs of a red run two times (runs 48286826083 and 48510365440)
  after a VAL-7 timeout. Before Epic 3, a rerun was only on your request.
- **Story 3.6:** the unmatched gap-row copy "running fingerprints we can't match to any connected source" is the epics
  text as is; it waits for UX confirmation.
- **Review model:** the Story 3.1 test review, the Story 3.6 Build review and this trace ran on the session model,
  because `anthropic/claude-fable-5-2` answered HTTP 429.

### Other open items that you own

- **DW-132 (low):** under `auto`, an early status from the port moves a healthy agent to long-poll, and a stream that
  the network drops never falls back. The rule is the frozen Selection decision of Story 3.4.
- **DW-133 (medium):** a running platform-manifest or mirror digest never matches the indexed digest, so it reads
  `unmatched`.
- **DW-134 (medium, unverified):** no load test has running rows. A debug-build check by hand gave posture p95 975 ms
  against the 1 s rule.
- **DW-130 (medium):** the agent port's connection cap is one budget for all peers and has no served test.

### No action needed

- The other unattended decisions are routine: mode choices, plan approvals at CHECKPOINT 1, review triage, "apply every
  patch", and status moves. The decision report lists each one.
- The other open deferred entries have a story or a path as owner: DW-119, DW-125 (Story 10.1), DW-126 (Story 9.7),
  DW-128, DW-131, DW-137, DW-138, DW-139, and the new DW-140.
- Linear: the 59 task issues of Stories 3.1 to 3.6 are not published (`pending`, the free issue limit of the
  workspace). Reconcile retries them when the limit allows.

## Unattended decisions of this stage

- Unattended: Create mode taken at the trace menu (the first option).
- Unattended: the review model answered HTTP 429 for all four reviewers and for the advisor; the reviewers ran on the
  session model (the policy fallback).
- Unattended: Story 3.1 AC 4 is FULL by the workflow's definition, against the reviewer's PARTIAL. The conflict and its
  effect on the gate are stated above for Daniel.
- Unattended: the gate decision is CONCERNS by the deterministic rules. No waiver is applied; a waiver is Daniel's.
- Unattended: `mise run perf:minute-29` ran one more time on the code under trace, because the committed `runtime`
  check (review patch R16) had never run.
- Unattended: the new low test gaps went to the ledger as DW-140, with progress lines on DW-24 and DW-123. The trace
  changed no code, no test and no spec table.
- Unattended: the first `jj push --bookmark develop` stopped at `check:workflows` on the host's stray `shellcheck`
  shim (DW-136). The second push set `MISE_SHELLCHECK_VERSION=0.12.0`, as the Story 3.6 stages did; no check was
  skipped (task tests 107 of 107).
- Epic end push (recorded after it): `develop` moved forward from `5a2b75e4b1b8` to `17739992f35f`. CI run 48618273724
  is green: `fast`, `cluster`, `codeql`, `e2e` and `ci-gate`
  (https://github.com/Infantry-Cloud/Armoury/actions/runs/48618273724); the `build` run 48618273512 is green too.
  Linear: INF-15 is In Review (note `in-review:5a2b75e4`).

## Next Actions

1. Daniel reads "For Daniel", confirms the Story 3.1 AC 4 call, and decides DW-129 and the DW-67 Correct Course.
2. When the epic end push has a green `ci-gate`, Daniel moves `main` and tags `epic-3` (commands at the end of the
   stage report).
3. The Epic 3 retrospective is optional and does not block `main`.

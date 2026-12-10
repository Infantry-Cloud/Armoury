---
stepsCompleted:
  - step-01-preflight-and-context
  - step-02-generation-mode
  - step-03-test-strategy
  - step-04-generate-tests
  - step-04c-aggregate
  - step-05-validate-and-complete
lastStep: step-05-validate-and-complete
lastSaved: '2026-12-10'
storyId: '3.4'
storyKey: 3-4-https-long-poll-fallback-for-locked-down-networks
storyFile: _bmad-output/implementation-artifacts/spec-3-4-https-long-poll-fallback-for-locked-down-networks.md
atddChecklistPath: _bmad-output/test-artifacts/atdd-checklist-3-4-https-long-poll-fallback-for-locked-down-networks.md
change: llpwvkxk (test(story-3.4): add acceptance tests; the tests, this checklist and the spec records)
detectedStack: fullstack (Rust control plane and agent, PostgreSQL, Helm chart, mise task tests, SvelteKit)
generationMode: AI generation from the spec ACs, the I/O matrix and the Decisions (unattended)
executionMode: sequential (one writer; no subagent)
tddPhase: RED (real failing tests, no test.skip or #[ignore]; team override in _bmad/custom/bmad-testarch-atdd.toml)
generatedTestFiles:
  - agent/tests/locked_down/fallback.rs
  - agent/tests/locked_down/egress.rs
  - agent/tests/locked_down/bundle.rs
  - agent/tests/locked_down/settings.rs
  - control-plane/tests/agent_long_poll.rs
  - control-plane/tests/agent_long_poll_refusals.rs
  - control-plane/tests/agent_transports.rs
  - control-plane/tests/agent_operator_certificate.rs
  - mise-tasks/check/chart-agent.test.mjs (four new tests)
  - web/src/routes/(app)/settings/connections/clusters.test.ts (one new test)
  - web/src/lib/clusters/install.test.ts (one new test)
  - web/e2e/agent.spec.ts (one new test; the first test also asserts `transport`)
supportFiles:
  - agent/tests/locked_down/main.rs (the root of the test program, the setting names)
  - agent/tests/locked_down/agent.rs (runs the `armoury-agent` binary with a cleared environment; its log)
  - agent/tests/locked_down/kube.rs (a fake Kubernetes API: version, the identity Secret, lists and watches of pods and owners)
  - agent/tests/locked_down/port.rs, port/calls.rs (a fake agent port: ClientHello ALPN, HTTP/1.1 only, enrolment, long-poll reports)
  - agent/tests/locked_down/proxy.rs (a fake `CONNECT` proxy that records each request)
  - agent/tests/locked_down/pki.rs (test CAs, an operator chain, a token, PEM)
  - agent/Cargo.toml, Cargo.lock (dev-dependencies `axum`, `prost-reflect`, `protox`, `rcgen` with `x509-parser`, `tokio` with `io-util`; no new crate in the lock)
  - control-plane/tests/blackbox/agent_poll.rs (the long-poll client: ALPN `http/1.1` only, `ReportRequest` from `agent.proto` at run time)
  - control-plane/tests/blackbox/agent_operator.rs (an operator root, intermediate and leaf as the files of a `kubernetes.io/tls` Secret)
  - control-plane/tests/blackbox/running.rs (`deployment_pod`, `many_pods` moved here, `Plane::pods`, `Plane::last_heartbeat`)
  - control-plane/tests/blackbox/agent_identity.rs (`identity_signed_by`), blackbox/mod.rs and tests/database.rs (new modules)
  - control-plane/tests/agent_report_refusals.rs (imports the moved `many_pods`; no test changed)
inputDocuments:
  - _bmad-output/implementation-artifacts/spec-3-4-https-long-poll-fallback-for-locked-down-networks.md
  - _bmad-output/implementation-artifacts/deferred-work.md (DW-115, DW-123, DW-127, DW-130)
  - project-context.md, _bmad/custom/story-lifecycle.md, _bmad/custom/jj-vcs.md, _bmad/custom/linear-workflow.md
  - _bmad-output/test-artifacts/atdd-checklist-3-2-read-only-agent-reports-running-workloads.md (the earlier convention)
  - resources/knowledge (headings only): test-quality.md, test-levels-framework.md, timing-debugging.md
acceptanceCriteria:
  - { id: AC-1, idSource: generated, text: 'Where gRPC streaming fails (a proxy that blocks HTTP/2), the agent falls back to HTTPS long-poll over the same mTLS identity, on the same agent port, and delivers the same deltas and snapshots' }
  - { id: AC-2, idSource: generated, text: 'With an egress proxy in the agent values (including a custom CA bundle), the agent uses the proxy and trusts the supplied CA' }
  - { id: AC-3, idSource: generated, text: 'On either transport the control plane records which transport is in use, visible in Settings → Connections for that cluster' }
---

# ATDD checklist: Story 3.4, HTTPS long-poll fallback for locked-down networks

The tests use the cheapest level that can fail. The agent is a binary crate, so a unit test against a
module that does not exist stops the workspace from compiling. The agent tests therefore run the built
`armoury-agent` binary as a black box (`agent/tests/locked_down`, in the `test-rust` step): a fake
Kubernetes API, a fake agent port and a fake proxy, all in the test process. They use only the settings
and the wire protocol of the frozen Decisions. The control-plane tests are served tests (`test-db`
step). Chart renders, two Vitest server renders and one Playwright spec complete the set. No test uses
`#[ignore]` or `test.skip`. One test waits a fixed 95 s, because the limit under test is 90 s of silence.

## Acceptance criteria and tests

| AC | Tests | Level |
| --- | --- | --- |
| AC-1 fallback (agent) | `agent/tests/locked_down/fallback.rs`: `with_h2_blocked_auto_sends_the_snapshot_and_deltas_over_long_poll` (the port drops each ClientHello that offers `h2`; gRPC first, then a ClientHello with ALPN `http/1.1` only; the snapshot with an empty session and the stored client certificate; the heartbeat and a delta in the answered session), `a_lost_session_starts_again_from_a_new_list` (412: a new session, a snapshot of a new pod list, the refused delta is not sent again), `forced_transports_never_switch` (`long-poll`: no `h2` ClientHello; `grpc` with HTTP/2 blocked: `h2` again after the backoff, nothing else); `settings.rs` `settings_refuse_an_unreadable_bundle_and_a_bad_transport` (`websocket`, `long_poll`) | binary |
| AC-1 route (control plane) | `agent_long_poll.rs`: `a_long_poll_session_stores_snapshot_deltas_and_heartbeats` (a UUID session, 200 means stored, the same delta twice changes nothing, the cluster from the certificate), `a_delta_without_a_live_session_is_412` (unknown session, another cluster's session, after a restart), `a_long_poll_session_silent_for_90_s_is_no_longer_live`, `the_long_poll_connection_offers_http_1_1_only`; `agent_transports.rs` `a_newer_stream_on_either_transport_ends_the_older` (`ABORTED` and 409, three orders); `agent_long_poll_refusals.rs`: `a_long_poll_report_without_a_valid_client_certificate_is_refused` (none: 401; another CA, an earlier generation, a revoked cluster), `a_revoked_cluster_is_refused_over_long_poll` (403 mid-session, also for a second enrolment), `a_malformed_or_oversized_long_poll_request_writes_nothing` (400; above 16 MiB not stored; 5 MiB stored) | served |
| AC-1 chart, e2e | `chart-agent.test.mjs` `the agent gets its transport, proxy and CA bundle` (`auto`, `grpc`, `long-poll`; another value refuses the render); `web/e2e/agent.spec.ts` `the agent forced to long-poll reports its workloads` | chart, e2e |
| AC-2 proxy | `egress.rs`: `every_call_goes_through_the_proxy_with_basic_auth` (an address that only the proxy resolves; enrolment, the gRPC try and long-poll each `CONNECT` with Basic credentials), `without_a_proxy_value_the_environment_proxy_is_ignored`; the chart test (the URL in a Secret only, no proxy variable by default) | binary, chart |
| AC-2 CA bundle (DW-115) | `bundle.rs`: `a_bundle_trusts_the_operator_chain_for_the_dialled_host`, `a_bundle_with_another_host_is_a_wrong_server` (the token is not sent), `enrol_refuses_a_ca_without_the_token_fingerprint` (no identity stored, no report); `settings.rs` (a missing, empty or wrong bundle file); `agent_operator_certificate.rs`: `the_port_presents_the_operator_chain_and_admits_built_in_clients` (leaf and intermediate presented; enrol, renew and both transports with a built-in client certificate; a client certificate of the operator's CA is refused; the built-in chain is gone), `an_invalid_pair_refuses_the_start` (seven cases); chart tests `the control plane mounts the agent TLS Secret`, the ConfigMap part of the agent test, `README documents the fallback, the proxy and the operator certificate` | binary, served, chart |
| AC-3 transport | `agent_transports.rs` `each_transport_is_recorded_on_the_cluster` (none before a heartbeat, `grpc`, `long_poll`, back to `grpc`; the column refuses other text); `clusters.test.ts` `an enrolled cluster shows the transport of its last heartbeat`; both e2e tests assert `transport` | served, component, e2e |
| DW-127 | `chart-agent.test.mjs` `an ingress host is the default address`; `install.test.ts` `a .svc address says that it works only inside the control plane’s cluster` | chart, component |

Not covered here, and why (Build writes them with the code):

- `agent/src/report/tests.rs` `auto_falls_back_after_an_unhealthy_grpc_try` (a gRPC stream that fails
  inside `HEALTHY`) and the 409 wait of `LONGEST_RETRY`: both need paused time, so they are unit tests.
  The black-box tests cover a gRPC connect that fails.
- Renewal through the proxy and with the bundle: renewal is due at half the certificate lifetime. The
  renewal half of DW-123 stays open, as the spec says.
- The 503 answer at shutdown: only a request in flight at SIGTERM can see it.
- The migration `0020` default for existing rows: one `DEFAULT`; `migrate.rs` runs every migration.
- DW-130 (the connection cap): not in these ACs.

## Red-phase evidence (2026-12-10, before any implementation)

- `cargo nextest run -p armoury-agent -p agent-proto`: 47 run, 38 pass, 9 fail (the 9 new black-box
  tests). The agent tries only `h2` (`the snapshot over long-poll: not within 30s; the port saw
  [Hello { alpn: ["h2"], dropped: true }, ...]`), refuses the operator chain (`the control enrolment:
  not within 30s`), cannot resolve the proxied name, uses `ALL_PROXY` (`enrolment ignores ALL_PROXY`:
  one `CONNECT localhost:<port>`), and still runs after 10 s with `ARMOURY_AGENT_TRANSPORT=websocket`.
- Served tests (the steps of `check:test-db`, a run-unique AGE Pod, filter on the new tests and the
  one changed file): 12 run, 11 fail, 1 pass (`a_malformed_or_oversized_report_writes_nothing`, which
  only imports the moved helper). Eight fail on `proto/agent/v1/agent.proto has no message
  ReportRequest`; `each_transport_is_recorded_on_the_cluster` on `grpc: not within 30s`; the operator
  test on `the port presents 2 certificates, not the operator's leaf and intermediate`; the invalid
  pair test on `armoury serve did not exit within 30s`.
- `node --test 'mise-tasks/**/!(*.cluster).test.mjs'`: 106 run, 4 fail (the four new chart tests: no
  `ARMOURY_AGENT_TRANSPORT`, no TLS volume, the `.svc` address with an Ingress host, the README).
- `vitest run`: 545 run, 2 fail (the two new tests).
- `web/e2e/agent.spec.ts` did not run: it is destructive and refuses the dev namespace. Playwright
  lists its two tests with `ARMOURY_E2E_DESTRUCTIVE=true`; it runs in `ci:e2e`.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `check:rust` (with `cargo deny`),
  `check:pins`, `check:lob`, `check:secrets`, `check:chart`, ESLint, Prettier and `svelte-check`: clean.
- Dev deployment (`/readyz` 200, signed in as the bootstrap admin): `GET /api/v1/clusters` shows 37
  clusters (3 enrolled), none with `transport`; the agent Deployment has no `ARMOURY_AGENT_TRANSPORT`.

## Checks that the tests can pass and can fail

- A throwaway probe (never committed) added the two planned messages to a temporary copy of
  `agent.proto` and ran two tests in the agent harness. A `reqwest` client with the stored identity and
  ALPN `http/1.1` opened a session at the fake port, got `session-1` back for a snapshot and a
  heartbeat, got 412 after `fail_next_report`, and an `h2` ClientHello was dropped. A `kube` watcher
  against the fake API got a pod that started right after the list and one that started later, from one
  list. Both passed.
- With the same temporary messages, three served tests ran past the encoding and failed on the missing
  route (`Answer { status: 404, session: "", http1: true }`). So the message names and fields encode,
  and the client reaches the port over HTTP/1.1.
- The black-box harness already reaches the real binary: the agent reads its stored identity from the
  fake Secret, lists the pods, dials the port, and enrols through the fake proxy and port (the
  `ALL_PROXY` test fails only on its assertion).
- Each refusal follows a control that must succeed on the same server or with the same harness: a
  session before each 4xx, an enrolment with the right host before the wrong one, an honest CA before
  the false one. So a closed port or a broken harness cannot pass as a refusal.
- No prototype of the long-poll route or of the agent's driver ran. They are unproven until Build.

## Notes for Build

- The tests fix these interfaces. Correct a test with a Change Log reason.
  - `ReportRequest { session, report }`, `ReportResponse { session }`, `POST /agent/v1/reports`, body
    type `application/x-protobuf`. A 200 means that the report is stored. A session is a UUID.
  - A report in another cluster's session is 412 or 403. A body above 16 MiB is never a 200; a valid
    5 MiB body is stored (axum's default limit is 2 MiB).
  - `transport` is absent before the first heartbeat, and only a heartbeat sets it.
  - The control plane checks the TLS pair before it needs the database. The error names
    `ARMOURY_AGENT_TLS_CERT_FILE` or `ARMOURY_AGENT_TLS_KEY_FILE`, also when only one is set.
  - The agent exits with an error that names the variable for a bad transport or bundle. It logs at
    ERROR when it gives up on a wrong server or a CA without the token's fingerprint.
  - The long-poll ClientHello offers exactly `http/1.1`. The first heartbeat follows the snapshot at
    once, as `report::session` sends it today.
  - `agent.transport=` (empty) refuses the render, as `agent.watch.scope=` does. The migration Job and
    the agent do not mount `agentPort.tls.secretName`.
  - Copy: "Transport: gRPC stream", "Transport: HTTPS long-poll", and a note that matches
    `works only inside the control plane’s cluster`.
- The fake agent port offers no `h2`, so a gRPC try ends with the TLS alert `NoApplicationProtocol`.
  `auto` must treat that as "gRPC cannot connect".
- In `egress.rs` the ambient variables are `ALL_PROXY` and `HTTP_PROXY`. `kube` reads `HTTPS_PROXY`
  from a kubeconfig (never in a cluster) and refuses the start without its `http-proxy` feature.
- `web/e2e/agent.spec.ts` now shares one helper (`withReportingAgent`) between its two tests. The helper
  puts `ARMOURY_AGENT_TRANSPORT` back to the deployed value at the end.
- T10: add `agent/tests/locked_down/` to the agent line of the AGENTS.md layout.
- File sizes: `agent/tests/locked_down/kube.rs` 278 lines, `port.rs` 275, `agent_long_poll.rs` 259,
  `chart-agent.test.mjs` 262, `blackbox/mod.rs` 462 (DW-80).
- Linear: INF-47 is In Progress and the manifest has no ATDD item for Story 3.4, so this stage made no
  Linear write. The drift gate (`plan --check`) answered exit 0.

---
title: 'Story 3.4: HTTPS long-poll fallback for locked-down networks'
type: 'feature'
created: '2026-12-10'
status: 'ready-for-dev'
route: 'dispatch'
risk: 'high'
review_loop_iteration: 0
story_key: '3-4-https-long-poll-fallback-for-locked-down-networks'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-3-context.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** The agent reports only over a gRPC stream (HTTP/2), dials the agent port directly, and trusts only the built-in CA. A network whose proxy blocks HTTP/2 or allows egress only through a proxy gets no runtime inventory, and an operator whose policy needs a server certificate from the corporate CA cannot install the agent (DW-115).

**Approach:** Add an HTTPS long-poll fallback on the same port with the same mTLS identity: each report that the gRPC session sends goes as one HTTP/1.1 `POST` in a session. Add a CONNECT proxy and a CA bundle to the agent values, a server certificate from a Secret to the control plane, and record the transport of each cluster's last heartbeat for Settings → Connections.

## Boundaries & Constraints

**Always:**
- One producer: the long-poll session sends the reports of `report::session` (snapshot of a new pod list first, then deltas, heartbeat every 30 s); the server stores them with `Gateway::store`, so admission, the row lock, the 2-slot snapshot bound and the newest-stream rule are the same for both transports.
- The cluster comes from the client certificate only; a session ID belongs to its cluster, and a request that names another cluster's session is refused.
- Client certificates always come from the built-in CA. The fallback offers ALPN `http/1.1` only.
- Newest wins across transports: a new gRPC stream or long-poll session of a cluster ends the older one (`ABORTED` / HTTP 409).
- No resend: a failed long-poll request ends the session, and the next session starts from a new list. A report stored twice changes nothing (snapshot, delta and heartbeat writes are idempotent).

**Never:**
- No change to enrolment admission, the token, the generation rule or DW-120. No agent-side buffer. No posture coverage or Software split (3.5, 3.6). No TLS-inspecting proxy support (the agent port must be exempt; README says so).
- No `https://` proxy, no `NO_PROXY` list, no ambient `HTTPS_PROXY`: the agent's clients use only `agent.proxy.url`.

**Decisions (unattended, 2026-12-10; Daniel can reverse each):**
- **Protocol:** `POST /agent/v1/reports` (`agent_proto::port::REPORTS`), body `ReportRequest { session, report }`, answer 200 `ReportResponse { session }`. A snapshot with an empty session opens a new session (random UUID). Errors: 400 invalid, 401 no certificate, 403 refused, 409 replaced, 412 a delta or heartbeat without a live session (unknown, ended, or silent above 90 s), 503 shutting down, 500. Body limit `REPORT_LIMIT`; request deadline 90 s. "Long-poll" keeps the architecture's name: the server has nothing to push except the end of a session, which the next answer carries within one heartbeat, as on the gRPC stream; short requests also pass proxies that cut long-held ones.
- **Selection:** Helm `agent.transport` (env `ARMOURY_AGENT_TRANSPORT`): `auto` (default), `grpc`, `long-poll`; another value refuses the render and the start. `auto`: each reconnect tries gRPC first; when gRPC cannot connect or its stream fails within `HEALTHY` (60 s), the long-poll try follows at once (with the same list when the gRPC connect failed); when that fails too, the jittered backoff applies. `ponytail:` a working long-poll session stays until it fails; upgrade path: end it after a period to try gRPC again.
- **Proxy:** `agent.proxy.url` (`http://[user:password@]host:port`), kept in the chart's agent Secret, env `ARMOURY_PROXY_URL`. gRPC, long-poll, enrol and renew all tunnel with `CONNECT` (Basic proxy auth from the user info); without it they dial directly and ignore the environment's proxy variables.
- **CA bundle and server certificate (DW-115):** control-plane `agentPort.tls.secretName` (a `kubernetes.io/tls` Secret, mounted; env `ARMOURY_AGENT_TLS_CERT_FILE`, `ARMOURY_AGENT_TLS_KEY_FILE`): the port presents that chain instead of the built-in one; an unreadable or invalid pair refuses the start. `ponytail:` read at start; a renewed Secret needs a restart. Agent `agent.controlPlane.caBundle` (PEM, a ConfigMap, env `ARMOURY_CONTROL_PLANE_CA_FILE`): when set, the agent verifies the server chain against the bundle and the dialled host name (not `agents.armoury.internal`), and at enrolment checks that the returned `ca_der` has the token's fingerprint (else `WrongServer`). An unreadable or empty bundle refuses the start.
- **Recording (AC 3):** migration `0020`: `agentgw.heartbeats.transport` (`grpc` or `long_poll`, existing rows `grpc`), set by each heartbeat. API `Cluster.transport` (`AgentTransport`: `grpc`, `long_poll`), present with `last_seen_at`. Settings → Connections shows "Transport: gRPC stream" or "Transport: HTTPS long-poll" under an enrolled cluster's state.
- **DW-127:** with `agentPort.ingress.enabled` and a `host` and no `address`, the default address is `<host>:443`; the install block notes that a `.svc` address works only inside the control plane's cluster.
- **Risk:** `high`: the story adds an mTLS-authenticated route and changes how the agent authenticates the server (story-lifecycle "High-risk stories").

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| HTTP/2 blocked | `auto`; a proxy drops each ClientHello that offers `h2` | Long-poll at once; snapshot, deltas, heartbeats stored; `transport` `long_poll` | Backoff when both fail |
| Forced | `long-poll` / `grpc` | Only that transport | Backoff |
| Session lost | Control plane restarted, session replaced, or 90 s silent | 412 (or 409): agent relists, new session | 409 waits `LONGEST_RETRY` |
| Revoked | Cluster revoked mid-session | 403; nothing stored | Agent backoff |
| Proxy | `agent.proxy.url` set | Every call goes through `CONNECT host:port` | Proxy refusal: backoff, logged |
| Operator CA | Server cert from Secret; agent bundle | Enrol, renew, both transports verify bundle + host | No bundle: `WrongServer` at enrol |

</frozen-after-approval>

## Code Map

- `proto/agent/v1/agent.proto`, `agent-proto/src/lib.rs` (`port`) -- add `ReportRequest`, `ReportResponse`, `REPORTS`.
- `agent/src/identity/{settings.rs,client.rs,mod.rs}` -- `Settings::from_env` (becomes fallible: transport, proxy, bundle), `Gateway`/`Anchor` (add a bundle anchor that checks the dialled `server_name`), `mutual`, `post` (reqwest: `.no_proxy()` or `.proxy(..)`), `enrol` (fingerprint of the returned CA). `REQUEST_TIMEOUT` 30 s.
- `agent/src/report/{mod.rs,channel.rs}` -- `run`, `stream`, `until_ended` (maps `tonic::Status`; reuse it by mapping HTTP answers to `Ended`), `relisted`, `session`; `channel::connect`/`dial`: add the CONNECT tunnel to the `service_fn` connector. New `report/poll.rs`: the long-poll driver (reqwest, HTTP/1.1 only, `pool_idle_timeout` below the server's 30 s header timeout).
- `agent/src/main.rs` -- wiring; `report::run` gets the settings.
- `control-plane/src/agentgw/report.rs` -- `Streams`/`Ticket`/`Registry`, `Gateway::store`, `SILENCE_LIMIT`; 266 lines, so the long-poll route goes in a new `agentgw/poll.rs` and the registry may move to `report/streams.rs`. `running::heartbeat` (running.rs:181) takes the transport.
- `control-plane/src/agentgw/listener/mod.rs` (313 lines) -- `routes` (add the poll route beside `enrol::routes`, own body limit and deadline), `server_config` (operator chain when configured); `listener/certificate.rs` -- the built-in resolver stays the default.
- `control-plane/src/agentgw/{mod.rs (Config::from_env),store.rs (COLUMNS),api.rs}` -- TLS files, `transport`.
- `control-plane/migrations/0020_agent_transport.sql` -- new.
- `api/openapi.yaml:2382-2425` (`ConnectionState`, `Cluster`) + `mise run gen:api`.
- `charts/armoury/charts/agent/{values.yaml,templates/deployment.yaml,templates/enrollment-secret.yaml}` (+ a CA ConfigMap), `charts/armoury/charts/control-plane/{values.yaml,templates/deployment.yaml,templates/_helpers.tpl:34-40}`, `charts/armoury/README.md`, `mise-tasks/check/chart-agent.test.mjs`.
- `web/src/lib/messages/connections.ts`, `web/src/routes/(app)/settings/connections/{clusters.ts,Clusters.svelte,clusters.test.ts}`, `web/src/lib/clusters/{AgentInstall.svelte,install.ts,install.test.ts}`.
- Tests: `control-plane/tests/blackbox/{agent_port.rs (own client),mod.rs (Plane env)}`, declare new files in `tests/database.rs`; `agent/src/report/renewal_tests.rs` (in-process rustls acceptor and test CA: reuse); `web/e2e/agent.spec.ts` (`kubectl set env`).

## Tasks & Acceptance

**Execution:**
- [ ] T1 `proto/agent/v1/agent.proto`, `agent-proto/src/lib.rs` -- the two messages and the path -- AC 1
- [ ] T2 `control-plane/src/agentgw/{poll.rs,report.rs,running.rs,listener/mod.rs}` -- the route, sessions in the shared newest registry, silence, shutdown answer, transport on heartbeats -- AC 1, AC 3
- [ ] T3 `control-plane/migrations/0020_agent_transport.sql`, `agentgw/{store.rs,api.rs}`, `api/openapi.yaml` + `mise run gen:api` -- `transport` -- AC 3
- [ ] T4 `control-plane/src/agentgw/{mod.rs,listener/mod.rs}` -- the operator chain from files -- AC 2, DW-115
- [ ] T5 `agent/src/identity/{settings.rs,client.rs,mod.rs}` -- settings, proxy for enrol/renew, the bundle anchor, enrol fingerprint check -- AC 2
- [ ] T6 `agent/src/report/{mod.rs,channel.rs,poll.rs}`, `agent/src/main.rs` -- the CONNECT tunnel, the long-poll driver, `auto` selection -- AC 1, AC 2
- [ ] T7 charts (agent: transport, proxy, CA bundle; control plane: TLS Secret, DW-127 default), `charts/armoury/README.md`, `chart-agent.test.mjs` -- AC 1, AC 2, DW-127
- [ ] T8 `web/src/lib/messages/connections.ts`, `settings/connections/{clusters.ts,Clusters.svelte}`, `lib/clusters/AgentInstall.svelte` -- the transport line; the `.svc` note -- AC 3, DW-127
- [ ] T9 the tests of the AC-to-test table, with the code
- [ ] T10 `_bmad-output/planning-artifacts/architecture.md` (points 10 and 13), `AGENTS.md` (agentgw and agent layout lines), `deferred-work.md` -- documents and ledger

**Deferred work this story owns or touches:** DW-115 (medium, owner 3.4: T4, T5 settle it), DW-127 (medium, owner 3.4: T7, T8 settle it), DW-123 (medium, owner 3.4: the e2e long-poll run adds the agent's real client on the real port for reports; the renewal half is not in these ACs and the close re-owns it), DW-130 (medium, owner 3.4: the cap budget and its tests are not in these ACs; the close re-owns it), DW-126 (Story 3.5; `running.rs` changes only `heartbeat`), DW-69 (low, `check/lob`), DW-80 (low, `tests/blackbox/mod.rs`).

**Acceptance tests (ATDD, 2026-12-10, change `llpwvkxk`; red before the code):** checklist `_bmad-output/test-artifacts/atdd-checklist-3-4-https-long-poll-fallback-for-locked-down-networks.md`.
- `agent/tests/locked_down/` (the `armoury-agent` binary as a black box; fake Kubernetes API, agent port and proxy) -- `fallback.rs` 3 tests (AC 1), `egress.rs` 2 tests (AC 2), `bundle.rs` 3 tests (AC 2, DW-115), `settings.rs` 1 test (AC 1, AC 2)
- `control-plane/tests/agent_long_poll.rs` 4 tests, `agent_long_poll_refusals.rs` 3 tests (AC 1); `agent_transports.rs` 2 tests (AC 1, AC 3); `agent_operator_certificate.rs` 2 tests (AC 2, DW-115)
- `mise-tasks/check/chart-agent.test.mjs` 4 tests (AC 1, AC 2, DW-115, DW-127)
- `web/src/routes/(app)/settings/connections/clusters.test.ts` 1 test (AC 3); `web/src/lib/clusters/install.test.ts` 1 test (DW-127); `web/e2e/agent.spec.ts` 1 new test and `transport` in the first (AC 1, AC 3)

**Acceptance Criteria:**

**Given** an environment where gRPC streaming fails (simulated by a proxy that blocks HTTP/2 upgrades)
**When** the agent connects
**Then** it falls back to HTTPS long-poll over the same mTLS identity, on the same agent port, and delivers the same deltas and snapshots (ARCH8, R4).

**Given** an egress proxy configured in agent values (including a custom CA bundle)
**When** the agent connects
**Then** it uses the proxy and trusts the supplied CA.

**Given** either transport
**When** the agent reports
**Then** the control plane records which transport is in use, visible in Settings → Connections for that cluster.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|----|------------------------------|-------|--------|
| 1 | ATDD: `agent/tests/locked_down/fallback.rs::{with_h2_blocked_auto_sends_the_snapshot_and_deltas_over_long_poll, a_lost_session_starts_again_from_a_new_list, forced_transports_never_switch}` (the binary; a fake port that drops `h2` ClientHellos and speaks HTTP/1.1); `control-plane/tests/agent_long_poll.rs::{a_long_poll_session_stores_snapshot_deltas_and_heartbeats, a_delta_without_a_live_session_is_412, a_long_poll_session_silent_for_90_s_is_no_longer_live, the_long_poll_connection_offers_http_1_1_only}`; `agent_transports.rs::a_newer_stream_on_either_transport_ends_the_older`; `agent_long_poll_refusals.rs::{a_long_poll_report_without_a_valid_client_certificate_is_refused, a_revoked_cluster_is_refused_over_long_poll, a_malformed_or_oversized_long_poll_request_writes_nothing}`; `web/e2e/agent.spec.ts::the agent forced to long-poll reports its workloads`. Build: `agent/src/report/tests.rs::auto_falls_back_after_an_unhealthy_grpc_try` and the 409 wait | binary + served + e2e + unit | |
| 2 | ATDD: `agent/tests/locked_down/egress.rs::{every_call_goes_through_the_proxy_with_basic_auth, without_a_proxy_value_the_environment_proxy_is_ignored}`; `bundle.rs::{a_bundle_trusts_the_operator_chain_for_the_dialled_host, a_bundle_with_another_host_is_a_wrong_server, enrol_refuses_a_ca_without_the_token_fingerprint}`; `settings.rs::settings_refuse_an_unreadable_bundle_and_a_bad_transport`; `control-plane/tests/agent_operator_certificate.rs::{the_port_presents_the_operator_chain_and_admits_built_in_clients, an_invalid_pair_refuses_the_start}`; `mise-tasks/check/chart-agent.test.mjs::{the agent gets its transport, proxy and CA bundle, the control plane mounts the agent TLS Secret, an ingress host is the default address, README documents the fallback, the proxy and the operator certificate}`. Build: renewal through the proxy and with the bundle (`agent/src/identity/tests.rs`) | binary + served + chart + unit | |
| 3 | ATDD: `control-plane/tests/agent_transports.rs::each_transport_is_recorded_on_the_cluster`; `web/src/routes/(app)/settings/connections/clusters.test.ts::an enrolled cluster shows the transport of its last heartbeat`; both tests of `web/e2e/agent.spec.ts` assert `transport` | served + component + e2e | |

## Design Notes

The long-poll driver consumes the same channel that the gRPC call consumes, so both transports send the same messages:

```rust
let (sender, receiver) = mpsc::channel(4);
let call = poll::reports(client, address, receiver); // POST each Report; session from each answer
until_ended(call, session(sender, running, listed), identity).await
```

A proxy cannot see inside the mTLS tunnel; the test proxy blocks HTTP/2 by the ALPN `h2` in the plain ClientHello, which is what DPI proxies do.

## Verification

**Commands:**
- `mise run check` -- exit 0
- `mise run check:test-db` -- the new served tests pass
- `cargo test -p armoury-agent` -- pass

**Manual checks:**
- Dev (`/readyz` 200, after `mise run dev:migrate`): enrol a cluster to the dev agent with `ARMOURY_AGENT_TRANSPORT=long-poll`; `GET /api/v1/clusters` shows `transport` `long_poll`, rows and heartbeats; Settings → Connections shows "Transport: HTTPS long-poll"; back to `auto` shows `grpc`.

## Spec Change Log

- 2026-12-10 -- Plan (unattended run, BMAD loop stage `build`, planning change `puxruyyz` `docs(story-3.4): plan HTTPS long-poll fallback for locked-down networks`). The Epic 3 context was compiled again (`architecture.md` was newer than it); the jj snapshot put the new `epic-3-context.md` into the Story 3.3 closure change `nuptpzvu`, because it was written before this planning change started.
- 2026-12-10 -- Unattended: no open question stays. The plan takes the recommended option for each choice in the frozen Decisions (protocol, selection, proxy, CA bundle and server certificate, recording, DW-127).
- 2026-12-10 -- Unattended: `risk: 'high'` (the recommended answer to the CHECKPOINT 1 risk question): the story adds an mTLS-authenticated route and changes how the agent authenticates the server (operator CA, host name check). So Build stops after the plan; the next step is `bmad-testarch-atdd`.
- 2026-12-10 -- Spec size about 3,700 tokens (14,600 characters): inside the 4,000-token target, no split.
- 2026-12-10 -- Unattended: plan approved (CHECKPOINT 1, "Approve and stop": high risk). Status `ready-for-dev`.
- 2026-12-10 -- Sprint status `ready-for-dev`. Linear: drift gate `plan --check` exit 0; INF-47 moved to In Progress. The 10 task issues are not published: `save_issue` answered HTTP 400 (the free issue limit of the workspace), so they are `pending` in the manifest and Reconcile tries again.
- 2026-12-10 -- Next step: `bmad-testarch-atdd` with this spec path; Build resumes at implementation after it.
- 2026-12-10 -- ATDD (unattended run, BMAD loop stage `atdd`, change `llpwvkxk` `test(story-3.4): add acceptance tests`). Unattended: mode Create, AI generation, one writer, real failing tests without `test.skip` or `#[ignore]`. 27 new tests and `transport` in one existing e2e test; all fail before the code (the e2e spec did not run: destructive). Evidence and the checks that the tests can pass: the ATDD checklist.
- 2026-12-10 -- ATDD: the agent tests run the built binary as a black box (`agent/tests/locked_down`), not `agent/src` unit tests: a unit test against a module that does not exist stops the workspace from compiling. The AC-to-test table names the ATDD tests and the unit tests that Build still writes. New agent dev-dependencies: `axum`, `prost-reflect`, `protox`, `rcgen` with `x509-parser`, `tokio` with `io-util` (no new crate in `Cargo.lock`).
- 2026-12-10 -- ATDD: interfaces that the tests fix where the Decisions leave a choice (correct a test with a reason here): a 200 means stored; another cluster's session is 412 or 403; a body above 16 MiB is never a 200 and a valid 5 MiB body is stored; `transport` is absent before the first heartbeat; the control plane checks the TLS pair before it needs the database and names the variable; the agent exits non-zero and names the variable for a bad transport or bundle, and logs at ERROR for a wrong server or a CA without the token's fingerprint; `agent.transport=` (empty) refuses the render; the migration Job does not mount the TLS Secret; the `.svc` note matches `works only inside the control plane’s cluster`.
- 2026-12-10 -- ATDD: `web/e2e/agent.spec.ts` shares one helper between its two tests; `many_pods` moved to `tests/blackbox/running.rs`. Harness note: `kube` reads `HTTPS_PROXY` from a kubeconfig only, so `egress.rs` sets `ALL_PROXY`.
- 2026-12-10 -- ATDD, dev deployment (`/readyz` 200): `GET /api/v1/clusters` shows no `transport` (37 clusters, 3 enrolled); the agent Deployment has no `ARMOURY_AGENT_TRANSPORT`. Linear: drift gate exit 0; INF-47 stays In Progress; no ATDD item in the manifest, so no Linear write.
- 2026-12-10 -- Next step: resume `bmad-build` with this spec path (implementation).

## Implementation Notes

## Review Triage Log

---
title: 'Story 3.4: HTTPS long-poll fallback for locked-down networks'
type: 'feature'
created: '2026-12-10'
status: 'done'
baseline_commit: 'bc588900ddda61920b7eb6e43ddbe0b9188d5a53'
route: 'dispatch'
risk: 'high'
code_review: 'passed'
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
- [x] T1 `proto/agent/v1/agent.proto`, `agent-proto/src/lib.rs` -- the two messages and the path -- AC 1
- [x] T2 `control-plane/src/agentgw/{poll.rs,report.rs,running.rs,listener/mod.rs}` -- the route, sessions in the shared newest registry, silence, shutdown answer, transport on heartbeats -- AC 1, AC 3
- [x] T3 `control-plane/migrations/0020_agent_transport.sql`, `agentgw/{store.rs,api.rs}`, `api/openapi.yaml` + `mise run gen:api` -- `transport` -- AC 3
- [x] T4 `control-plane/src/agentgw/{mod.rs,listener/mod.rs}` -- the operator chain from files -- AC 2, DW-115
- [x] T5 `agent/src/identity/{settings.rs,client.rs,mod.rs}` -- settings, proxy for enrol/renew, the bundle anchor, enrol fingerprint check -- AC 2
- [x] T6 `agent/src/report/{mod.rs,channel.rs,poll.rs}`, `agent/src/main.rs` -- the CONNECT tunnel, the long-poll driver, `auto` selection -- AC 1, AC 2
- [x] T7 charts (agent: transport, proxy, CA bundle; control plane: TLS Secret, DW-127 default), `charts/armoury/README.md`, `chart-agent.test.mjs` -- AC 1, AC 2, DW-127
- [x] T8 `web/src/lib/messages/connections.ts`, `settings/connections/{clusters.ts,Clusters.svelte}`, `lib/clusters/AgentInstall.svelte` -- the transport line; the `.svc` note -- AC 3, DW-127
- [x] T9 the tests of the AC-to-test table, with the code
- [x] T10 `_bmad-output/planning-artifacts/architecture.md` (points 10 and 13), `AGENTS.md` (agentgw and agent layout lines), `deferred-work.md` -- documents and ledger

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

### Review Findings

Code review (2026-12-10, fresh session, layers on `anthropic/claude-fable-5-2`: Blind Hunter BH, Edge Case Hunter EC, Verification Gap VG, Acceptance Auditor AA). Range `79ece8c135cc..ca6cdf81ea44` (plan `puxruyyz`, ATDD `llpwvkxk`, implementation `wzrukzly`; 86 files). The 7610-line diff ran in three file groups (control plane, agent, chart and web), each through BH, EC and VG; AA read all three. No acceptance criterion and no `Always`, `Never` or `Decisions` row is violated.

- [x] [Review][Patch] CR1 (medium; BH, EC, AA) Renewal with a CA bundle stores any CA that the server returns, so a server that the bundle trusts can replace the stored agent CA [agent/src/identity/client.rs:85]
- [x] [Review][Patch] CR2 (medium; BH, EC) The README names the new agent values only with the `agent.` prefix; the one-liner's agent chart ignores `agent.proxy.url`, `agent.controlPlane.caBundle` and `agent.transport` without an error [charts/armoury/README.md:112]
- [x] [Review][Patch] CR3 (low; BH) Long-poll admission runs after the body is read: a certificate revoked on an open connection still makes the port buffer 16 MiB for each request [control-plane/src/agentgw/poll.rs:56]
- [x] [Review][Patch] CR4 (low; BH) A returned CA without the token's fingerprint and a wrong server share one error and one log line, so the log does not say that the token was sent [agent/src/identity/client.rs:76]
- [x] [Review][Patch] CR5 (low; BH, EC, VG) A private key that cannot be used is reported as a certificate that is not for the key; no test loads a SEC1 key [control-plane/src/agentgw/listener/certificate.rs:71]
- [x] [Review][Patch] CR6 (low; BH) The long-poll 400 drops the validation reason that the gRPC status carries [control-plane/src/agentgw/poll.rs:132]
- [x] [Review][Patch] CR7 (low; BH, VG) Two assertions accept more than the rule: `412 || 403` for another cluster's session, and "not 200" for a body above the limit [control-plane/tests/agent_long_poll.rs:159]
- [x] [Review][Patch] CR8 (low; VG, BH) No test sends a delta or heartbeat with an empty session, resumes a session on a new connection, or holds the refresh of the silence clock at each request [control-plane/src/agentgw/report/streams.rs:128]
- [x] [Review][Patch] CR9 (low; BH, VG) No test holds the `DEFAULT 'grpc'` that migration `0021` restores for the previous binary [control-plane/tests/agent_transports.rs:80]
- [x] [Review][Patch] CR10 (low; VG, AA) No test sees a long-poll try count as healthy, the same list after a failed gRPC connect, the word `auto`, or two of the three CA bundle refusals [agent/src/report/fallback_tests.rs:139]
- [x] [Review][Patch] CR11 (low; AA) Enrolment never runs against the network that drops `h2` [agent/tests/locked_down/fallback.rs:26]
- [x] [Review][Patch] CR12 (low; BH) The proxy credential assertion compares a lowercased base64 value, and the renewal test without a bundle accepts any error [agent/src/identity/egress_tests.rs:93]
- [x] [Review][Patch] CR13 (low; BH, AA) `agent_port_limits.rs` has 322 lines after the Build review tests; the one-pod snapshot helper has three copies and the agent crate has three test CAs [control-plane/tests/agent_port_limits.rs:284]
- [x] [Review][Patch] CR14 (low; BH, EC, AA) Text that is stale or says too much: the `serve` and test `Poller` comments, "every call of the agent" for the proxy, the README Enrolment bullet with a bundle, `Instance.agent_address`; the README does not say that a long-poll session stays, how to pass a comma in the proxy password, or that a refused proxy URL stops the start; the `ponytail:` in `streams.rs` names no upgrade path [charts/armoury/README.md:143]
- [x] [Review][Patch] CR15 (low; BH) The agent's long-poll request timeout (90 s, from the connect) ends before the port's 90 s deadline, so the agent never reads the port's 408 [agent/src/report/poll.rs:17]
- [x] [Review][Patch] CR16 (low; BH) Chart test: the refusal pattern matches any error with "transport", and the maintenance CronJob is not in the "serving Pod only" checks [mise-tasks/check/chart-agent.test.mjs:139]
- [x] [Review][Patch] CR17 (low; EC) Two agents of the black-box tests that start in the same clock tick share one log file [agent/tests/locked_down/agent.rs:22]
- [x] [Review][Defer] CD1 (low; BH, EC) Under `auto`, a status that the port sends over a working HTTP/2 stream (shutdown, an internal error, a refusal) within 60 s moves the agent to long-poll, where it stays; and a stream that the network drops without a reset ends after 80 s, above `HEALTHY`, so it never falls back [agent/src/report/transport.rs:35] — deferred: the frozen Selection decision gives this rule ("fails within `HEALTHY`"), so Daniel decides a change (DW-132)
- [x] [Review][Defer] CD2 (low; BH, VG) The snapshot bound has no served test on long-poll, where the wait for a slot counts against the 90 s request deadline (408, then a new list and a new upload); the 503 answers at shutdown have no test [control-plane/src/agentgw/poll.rs:33] — deferred: DW-130 owns the port's budgets and the SIGTERM tests (extended)

**Rejected**

- BH (control plane): `open_session` scans all sessions under the lock. `low`: the count is bounded by the snapshot rate of certified agents; the comment now names the ceiling (CR14).
- BH: silence is measured from the arrival of the request, not from the answer. `low`: only a store that waits nearly the whole 90 s deadline leaves a short rest; the fix adds a registry call.
- BH: the status codes are not in `agent.proto`, and `http_status` keeps an `InvalidArgument` arm. `low`: both sides' tests hold the literals (agent `transport_tests.rs`, served `agent_long_poll*.rs`), `architecture.md` point 13 lists the answers, and the arm does no harm.
- EC: a revocation between the admission check and `open_session` lets a refused certificate replace the newest stream. `low`: the gRPC path has the same order since Story 3.3 and the window is a few statements; CR3 keeps a check at the open.
- EC, BH (Build BH11): a request cut at its deadline leaves its session registered. `false`: the agent never resumes a session after a failed request, and the next snapshot replaces it.
- EC: with a bundle, a handshake that fails the chain or name check ends enrolment for good. `low`: a wrong server is final since Story 3.1 and the ATDD tests fix the ERROR line; a retry adds a branch.
- BH: heartbeats queue behind a slow long-poll request. `low`: at most 4 queued reports, each write idempotent; the gRPC stream buffers in the same way.
- EC: a report above 16 MiB is uploaded before its 413. `low`: no cluster of that size is shown; such a cluster reports on neither transport.
- BH: the fake port of `agent/tests/locked_down` reads `agent.proto` by reflection and has its own `REPORTS`. `low`: the black-box tests of both binaries do this on purpose (Stories 3.1, 3.2), so a contract change fails a test.
- BH: no binary test of a refused `ARMOURY_PROXY_URL`. `false`: the unit test in `settings.rs` covers each refusal, and `Error::SecretSetting` carries no value to leak.
- BH: module comments of 3 to 5 lines. `false`: no harm named; earlier files have the same form.
- BH, EC: the proxy password can only be given in the values. `low`: the frozen Proxy decision keeps the URL in the chart's agent Secret; `proxy.existingSecret` is new surface (the comma note is in CR14).
- BH: a missing TLS Secret is not in the README. `false`: Kubernetes reports it in the Pod events and the old Pod keeps serving.
- BH, EC: `inClusterOnly` matches `.svc` and `.svc.cluster.local` only. `low`: the chart's default address always matches; an operator who sets an address knows where it resolves.
- EC: a proxy URL of spaces renders. `low`: not a value that an operator sets.
- EC: `add_pod` of the fake Kubernetes API raises the version before it takes the pods lock. `low`: no test lists while it adds a pod.
- BH, EC: the first e2e test asserts `grpc` without setting `auto`; the row check lists the Pods again. `maybe-false`, `low`: the run would need a Deployment left on `long-poll` by an aborted run; `ci:e2e` settles it.
- AA: two Implementation Notes are stale. Rejected by rule (the fix edits this spec); the Change Log entry of this review corrects them.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|----|------------------------------|-------|--------|
| 1 | ATDD: `agent/tests/locked_down/fallback.rs::{with_h2_blocked_auto_sends_the_snapshot_and_deltas_over_long_poll, a_lost_session_starts_again_from_a_new_list, forced_transports_never_switch}` (the binary; a fake port that drops `h2` ClientHellos and speaks HTTP/1.1); `control-plane/tests/agent_long_poll.rs::{a_long_poll_session_stores_snapshot_deltas_and_heartbeats, a_delta_without_a_live_session_is_412, a_long_poll_session_silent_for_90_s_is_no_longer_live, the_long_poll_connection_offers_http_1_1_only}`; `agent_transports.rs::a_newer_stream_on_either_transport_ends_the_older`; `agent_long_poll_refusals.rs::{a_long_poll_report_without_a_valid_client_certificate_is_refused, a_revoked_cluster_is_refused_over_long_poll, a_malformed_or_oversized_long_poll_request_writes_nothing}`; `web/e2e/agent.spec.ts::the agent forced to long-poll reports its workloads`. Build: `agent/src/report/transport_tests.rs::{auto_falls_back_after_an_unhealthy_grpc_try, a_long_poll_409_is_replaced_and_every_other_answer_fails_the_session}`, `agent/src/report/fallback_tests.rs::auto_follows_an_early_grpc_failure_with_long_poll_from_a_new_list`, `control-plane/src/agentgw/report/streams.rs::{the_newest_stream_wins_across_transports_and_a_silent_session_is_gone, a_new_session_forgets_the_silent_ones}`, `agentgw/poll.rs::each_refusal_of_a_store_has_its_http_status`; review: `control-plane/tests/agent_long_poll_limits.rs::{a_trickled_long_poll_report_ends_at_its_deadline, a_long_poll_report_without_a_certificate_is_refused_before_its_body}` (moved there by the code review). Code review: `agent_long_poll_limits.rs::a_certificate_revoked_on_an_open_connection_is_refused_before_its_body`, `agentgw/report/streams.rs::each_request_of_a_session_starts_its_silence_again`, `agent/tests/locked_down/fallback.rs::with_h2_blocked_a_new_agent_enrols_and_reports_over_long_poll`, `agent/src/report/fallback_tests.rs::auto_follows_a_failed_grpc_connect_with_long_poll_from_the_same_list` | binary + served + e2e + unit | Pass (2026-12-10): binary 3/3 and settings 1/1, served 8/8 (`check:test-db` 181/181), unit 4/4, dev manual check (long-poll rows and heartbeats). After the review patches: served 10/10 (`check:test-db` 183/183), unit 6/6, dev check again (forced long-poll stored `long_poll` heartbeats; a POST without a certificate that announces 16 MiB got 401 at once). The e2e test did not run here (destructive; `ci:e2e` only). After the code review patches: `check:test-db` 184/184 (served long-poll tests 11/11), `cargo nextest run -p armoury-agent` 58/58, dev check again (forced long-poll: `long_poll` heartbeats 30 s apart, 4 rows; back to `auto`: `grpc`). |
| 2 | ATDD: `agent/tests/locked_down/egress.rs::{every_call_goes_through_the_proxy_with_basic_auth, without_a_proxy_value_the_environment_proxy_is_ignored}`; `bundle.rs::{a_bundle_trusts_the_operator_chain_for_the_dialled_host, a_bundle_with_another_host_is_a_wrong_server, enrol_refuses_a_ca_without_the_token_fingerprint}`; `settings.rs::settings_refuse_an_unreadable_bundle_and_a_bad_transport`; `control-plane/tests/agent_operator_certificate.rs::{the_port_presents_the_operator_chain_and_admits_built_in_clients, an_invalid_pair_refuses_the_start}`; `mise-tasks/check/chart-agent.test.mjs::{the agent gets its transport, proxy and CA bundle, the control plane mounts the agent TLS Secret, an ingress host is the default address, README documents the fallback, the proxy and the operator certificate}`. Build: `agent/src/identity/egress_tests.rs::{a_bundle_anchors_the_chain_for_the_dialled_host_only, renewal_tunnels_through_the_proxy_with_its_credentials, renewal_trusts_the_operator_chain_only_with_the_bundle}`, `agent/src/report/channel/tests.rs::{a_proxy_that_refuses_connect_is_an_error_that_names_its_answer, the_grpc_channel_trusts_the_operator_chain_only_with_the_bundle}`, `agent/src/identity/settings.rs` (2 unit tests). Code review: `agent/src/identity/egress_tests.rs::renewal_with_a_bundle_keeps_the_stored_ca`, `control-plane/src/agentgw/listener/certificate.rs::the_operator_pair_takes_a_sec1_key_and_names_the_file_at_fault`, `mise-tasks/check/chart-agent-rbac.test.mjs::the agent chart alone takes the Story 3.4 values without the agent. prefix and refuses one with it` | binary + served + chart + unit | Pass (2026-12-10): binary 5/5 and settings 1/1, served 2/2, chart 4/4, unit 5/5. After the review patches: unit 7/7 (the two bundle tests fail when their path drops the bundle), chart 9/9 in `chart-agent.test.mjs`. After the code review patches: binary 10/10 in `locked_down`, unit 9/9 (the renewal test fails when `renew` takes the answer without the CA check), chart 16/16 in the two agent chart test files. |
| 3 | ATDD: `control-plane/tests/agent_transports.rs::each_transport_is_recorded_on_the_cluster`; `web/src/routes/(app)/settings/connections/clusters.test.ts::an enrolled cluster shows the transport of its last heartbeat`; both tests of `web/e2e/agent.spec.ts` assert `transport` | served + component + e2e | Pass (2026-12-10): served 1/1, component 1/1, dev manual check (`grpc` → `long_poll` → `grpc`). The e2e tests did not run here (`ci:e2e` only). After the code review patches: served 1/1 (it now also runs the previous binary's `INSERT` without a transport and reads `grpc`, migration `0021`), dev check again (`grpc` → `long_poll` → `grpc`). |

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
- 2026-12-10 -- Build (implementation, change `wzrukzly`): T1 to T10 done; the ATDD tests pass unchanged. Decisions inside the plan: a long-poll request past its 90 s deadline answers 408 (as enrol's deadline does; the Decisions list no code for it); the body limit is `REPORT_LIMIT` + 1 KiB (the session field); the proxy URL lives in the chart's existing agent Secret `<release>-agent-enrollment` under `proxyUrl`; enrolment checks the returned CA's fingerprint also without a bundle (no weaker than before); silent sessions are forgotten when a new one opens (`ponytail:` in `streams.rs`). New direct dependency `percent-encoding =2.3.2` (already in `Cargo.lock`) for the proxy user info.
- 2026-12-10 -- Build: corrected a non-ATDD guard test: `agent-proto/tests/report_fields.rs` (Story 3.2) lists every message of the package and fails on any new one by design; it now lists `ReportRequest` and `ReportResponse` with their fields.
- 2026-12-10 -- Build, verification: `mise run check` exit 0; `mise run check:test-db` 181/181 (the p95 reconnect test failed one time in a filtered run while the agent compiled on the same machine, idle-network baseline 949 ms, and passed alone and in the full run); `cargo nextest run -p armoury-agent -p agent-proto` 54/54; `cargo clippy --workspace --all-targets --locked -D warnings` clean. Dev (`mise run dev:migrate` applied `0020`, `/readyz` 200): the enrolled dev agent under `auto` showed `transport` `grpc`; with `ARMOURY_AGENT_TRANSPORT=long-poll` it showed `long_poll`, 4 rows from the long-poll snapshot and a heartbeat every 30 s; back to `auto`, `grpc`. The served `web/build` holds "Transport: HTTPS long-poll". `mise run e2e` 54/54. Not run: `web/e2e/agent.spec.ts` (destructive, `ci:e2e`), `mise run check:codeql` (close stage), the Build review layers.
- 2026-12-10 -- Build review (iteration 1; four layers on `anthropic/claude-fable-5-2`): 31 triage rows: 20 patched (one of them also deferred in part), 10 rejected, 1 deferred (`## Review Triage Log`). No `intent_gap` or `bad_spec`, so no loopback. Patches: the long-poll route refuses a caller without a certificate (and every caller at shutdown, also after a dropped stop sender) before it reads the body; new migration `0021` restores `DEFAULT 'grpc'` for the previous binary (`0020` was already applied on dev, so it stays unchanged); a reconnect try counts as healthy only from the gRPC try's start or the first stored long-poll report, and the long-poll client has a 30 s connect timeout; README and `agent/values.yaml` say the switch order for the operator certificate, that the bundle holds only the issuing CA, and to percent-encode the proxy user info; `architecture.md` point 13 lists 413; the settings errors joined `identity::Error`; the `ponytail:` of the sticky long-poll session is in `transport.rs`. New tests are in the AC-to-test table. The test `a_long_poll_409_waits_the_longest_retry_and_other_answers_relist` is renamed `a_long_poll_409_is_replaced_and_every_other_answer_fails_the_session` (it asserts the mapping only). Row 2 now names the renewal and gRPC bundle tests that the plan asked for ("renewal ... with the bundle").
- 2026-12-10 -- Build review: one patch was reverted. Running the admission pre-check only when a session opens failed the ATDD test `a_revoked_cluster_is_refused_over_long_poll` (a second request after a revocation got 412, not 403), so the pre-check stays for every request. Deferred: the long-poll 503 at shutdown has no served test (DW-130), and no test runs a migration against older rows (new DW-131).
- 2026-12-10 -- Build verification after the review patches: `mise run check` exit 0 (Rust 294/294, web 545/545); `mise run check:test-db` 183/183; `cargo nextest run -p armoury-agent` 55/55. `cargo fmt --all` also reformats the generated server crate, so `mise run gen:api` wrote it again (the `api` step then passed). Dev: `mise run dev:migrate` applied `0021` (migration version 21; `agentgw.heartbeats.transport` default `'grpc'`), `/readyz` 200; the dev agent's last heartbeat was `grpc` under `auto`, then `long_poll` with `ARMOURY_AGENT_TRANSPORT=long-poll` (a heartbeat 21 s old), and it is back on `auto`; a POST to `/agent/v1/reports` without a client certificate that announced 16 MiB got `HTTP/1.1 401` at once (through `kubectl port-forward` of `svc/armoury-agent-port`; the Okteto endpoint buffers request bodies, so it cannot show this).
- 2026-12-10 -- Linear: drift gate `plan --check` exit 0; INF-47 moved to In Review with its activity note (marker `story:3:3.4:in-review:wzrukzly`). The 10 task issues stay `pending`: `save_issue` again answered HTTP 400 (the free issue limit of the workspace); Reconcile tries again.
- 2026-12-10 -- Build: spec status `done`, sprint status `review`. Next: `bmad-code-review` in a fresh session (high-risk story; the loop runs it next).
- 2026-12-10 -- Code review (unattended run, BMAD loop stage `review`, fresh session; review change `ovunrptx` `fix(story-3.4): address code review findings`). Range `79ece8c135cc..ca6cdf81ea44` (plan, ATDD, implementation). 17 patch entries, 2 deferred (DW-132 new, DW-130 extended; DW-131 noted), 18 rejected, no `decision-needed` (`### Review Findings`).
- 2026-12-10 -- Unattended: the diff has 7610 lines, above the 3000-line limit; the review ran in three file groups in this one run (each group through BH, EC and VG, the Acceptance Auditor over all three) and left no group for a later run. Unattended: review this story (Tier 1, the spec path of the kickoff); continue after the Step 1 summary; "Apply every patch" (the first option) for the 17 patch entries.
- 2026-12-10 -- Code review patches, behaviour: the long-poll route checks admission for each request before it reads the body (403; `poll.rs` `gate`) and again when a session opens; a renewal with a CA bundle is taken only when its answer keeps the stored CA, and a CA that the agent does not trust is `Error::WrongCa` with its own ERROR line at enrolment ("the token was sent"); the agent's long-poll request timeout is 100 s, above the port's 90 s deadline; a private key that cannot be used names `ARMOURY_AGENT_TLS_KEY_FILE`; the 400 of an invalid long-poll report logs its reason; the agent chart alone refuses a value with the `agent.` prefix (README "Value names"). Documents: README (Enrolment with a bundle, the long-poll session that stays, a comma in the proxy password, a refused proxy URL, the proxy and the Kubernetes API), `architecture.md` point 13, `Instance.agent_address` with `mise run gen:api`.
- 2026-12-10 -- Code review patches, tests: corrected three ATDD assertions that left a choice open before the code existed (story-lifecycle "Tests"): another cluster's session is 412 only (`agent_long_poll.rs`), a body above the limit is 413 or a closed connection (`agent_long_poll_refusals.rs`), and the two `bundle.rs` refusals assert the log text (token sent or not). New and moved tests are in the AC-to-test table; `agent_port_limits.rs` is 229 lines again (the long-poll limits moved to `agent_long_poll_limits.rs`, the raw connections to `blackbox/agent_raw.rs`). Checked by a change of the code: the renewal test fails without the CA check, the two `fallback_tests.rs` tests fail without `stored` or with `(ended, None)`, the `streams.rs` test fails without `session.last = now`. Not checked that way: the served 403-before-the-body test (it needs a second 14-minute database run); it sends no body byte, so only an answer before the body can pass.
- 2026-12-10 -- Code review: two Implementation Notes are out of date and stay as history: the default of `agentgw.heartbeats.transport` is `'grpc'` again (`0021`), and admission runs in the route's `gate` for each request, not only before a session opens.
- 2026-12-10 -- Code review verification, after the last patch: `mise run check` exit 0 (Rust 299/299, web 545/545, chart and `api` steps passed); `mise run check:test-db` 184/184; `cargo nextest run -p armoury-agent` 58/58; `cargo clippy` with `-D warnings` clean for both binaries. Dev (`/readyz` 200; the dev Pod's `poll.rs` holds the patched `gate`, and `armoury` started after the last control-plane edit): the dev agent reported `grpc` under `auto`; with `ARMOURY_AGENT_TRANSPORT=long-poll` the last heartbeat was `long_poll` (20 s old, then 2 s old on the next read 30 s later, so a session resumed on a new connection), 4 open rows, no WARN or ERROR line in the agent log; back to `auto`, `grpc`. `mise run e2e` 54/54. The dev agent runs the image of the Build stage, so the agent-side review patches ran in the tests only. Not run: `web/e2e/agent.spec.ts` (destructive, `ci:e2e`), `mise run check:codeql` (close stage). CI: no commit of this story is pushed (`develop` is at `3d89d5876563`, Story 3.3), so there is no CI result to read.
- 2026-12-10 -- Linear: no status change in this stage, so no write and no note: INF-47 stays In Review until the close stage.
- 2026-12-10 -- Code review verdict: `code_review: 'passed'` (no required finding is open). Sprint status stays `review`; no push. Next: the TEA test review (`bmad-testarch-test-review`).

## Implementation Notes

- **Control plane.** `agentgw/report/streams.rs` holds the newest stream of each cluster and the long-poll sessions (one registry, so a gRPC stream and a session replace each other). `agentgw/poll.rs` serves `POST /agent/v1/reports`: decode and validate (400), admission before a session opens (403), open or resume the session (412 / 409), then `Gateway::store` (the same path as gRPC; a refused store ends the session). `running::heartbeat` writes `Transport`; migration `0020` adds `agentgw.heartbeats.transport` (CHECK `grpc`/`long_poll`, default dropped after the backfill). `listener/certificate.rs` loads the operator pair (`operator_chain`) in `Config::from_env`, before the pool, and `server_config` presents it through `SingleCertAndKey`.
- **Agent.** `identity/settings.rs`: `Settings::from_env` is fallible and runs before the kube client; `Transport`, `Proxy` (Basic header built once, hidden in `Debug`), `Egress { proxy, bundle }`. `identity/client.rs`: `Anchor::Bundle` verifies against the bundle and the dialled name; `enrol` takes an identity only when the returned CA has the token's fingerprint (with or without a bundle); `http_client` uses only `agent.proxy.url` (`custom_http_auth`) or `no_proxy()`. `report/channel.rs`: the `CONNECT` tunnel for gRPC. `report/poll.rs`: the long-poll client (ALPN `http/1.1`, `http1_only`, idle 20 s, request 90 s). `report/transport.rs`: `Dial` and the `auto` rule (`falls_back`).
- **Chart.** Agent: `agent.transport` (helper `agent.transport` refuses other values), `agent.proxy.url` in the existing `<release>-agent-enrollment` Secret (key `proxyUrl`; the Secret renders with a token or a proxy), `agent.controlPlane.caBundle` in a ConfigMap at `/etc/armoury/ca/ca.pem`; the checksum annotation covers all three. Control plane: `agentPort.tls.secretName` mounted at `/etc/armoury/agent-tls` in the serving Pod only; `<ingress.host>:443` as the default address (DW-127).
- **Web.** `TRANSPORTS` in the catalogue, `clusterTransport` (enrolled clusters with a transport only), and `inClusterOnly` for the `.svc` note in `AgentInstall.svelte`.

## Review Triage Log

Build review, iteration 1 (2026-12-10; layers on `anthropic/claude-fable-5-2`: Blind Hunter BH, Edge Case Hunter EC, Verification Gap VG, Acceptance Auditor AA). Diff `bc588900..@` (55 files).

| ID | Finding | Verdict | Route | Evidence / action |
|----|---------|---------|-------|-------------------|
| BH1, EC1 | `POST /agent/v1/reports` reads a 16 MiB body before the 401 for a caller without a certificate | medium | patch | `reports` extracted `Bytes` before it checked `Peer`; enrol caps such callers at 64 KiB. Fixed: `poll.rs` `gate` route layer answers 401 (and 503 at shutdown) before the body; served test `agent_port_limits.rs::a_long_poll_report_without_a_certificate_is_refused_before_its_body`. |
| BH2, EC2 | `0020` drops the default, so the previous binary's heartbeat `INSERT` fails during the `pre-upgrade` window and after a rollback | medium | patch | The hook is `pre-upgrade` (`migrate-job.yaml:12`); the old `INSERT` names no transport. `0020` is applied on dev, so a checksum change would stop `dev:migrate`: new `0021_agent_transport_default.sql` sets `DEFAULT 'grpc'` again (as `0014` keeps its default). |
| BH3, EC3 | The reconnect backoff no longer grows: a long-poll try that waits 90 s (no connect timeout, or a 408) counts as healthy | medium | patch | `run` measured `HEALTHY` from before the list; `Poller` had only the 90 s total timeout, and `auto` adds 30 s of gRPC connect. Fixed: `transport::stream` returns the time from which a try counts as healthy (the gRPC try's start, or the long-poll session's first stored report), and `Poller` has a 30 s connect timeout; `fallback_tests.rs` asserts a try without a stored report is not healthy. |
| BH4a, EC5 | `auto` falls back after a server status (`PERMISSION_DENIED`, `UNAVAILABLE`) that proves HTTP/2 works | low | reject | Only a stream that fails within 60 s falls back, as the frozen Selection decision says ("its stream fails within `HEALTHY`"); a revoked cluster then gets one more list and one more refused request per backoff step. Distinguishing a server status from a middlebox reset in `tonic::Status` is not a direct correction. |
| BH4b | The spec's `ponytail:` for a sticky long-poll session is not in the code | low | patch | Added to the `transport.rs` module comment with its upgrade path. |
| BH5a | Every long-poll request runs `store::admitted` again before `store` checks under the row lock | false | reject | The patch that ran it only when a session opens failed the ATDD test `a_revoked_cluster_is_refused_over_long_poll`: after the first refused request `store` ends the session, so the next request got 412, not the matrix's 403. The check is needed in a session too; reverted, and its comment now says why. |
| BH5b | `IDLE_TIMEOUT` 20 s is below the 30 s heartbeat, so each heartbeat opens a new mTLS connection | low | reject | Real but bounded (one handshake per 30 s per long-poll agent); the alternative raises the port's 30 s header bound (Story 3.3 decision) for all connections. |
| BH6 | Turning on the operator certificate has no order without an outage, and the README does not say so | medium | patch | `server_config` presents only the operator chain; `mutual` trusts only the bundle. README "A server certificate from your own CA" now states the switch and its order. |
| BH7 | A broad CA bundle lets any server it trusts for the host receive and use up the enrolment token | medium | patch | `enrol` verifies with `Anchor::Bundle` and checks the fingerprint only on the answer, as the frozen CA-bundle decision says. README and `agent/values.yaml` now say the bundle holds only the issuing CA, and why. |
| BH8, EC9 | A renewed operator certificate is not picked up; an expired leaf does not refuse the start | low | reject | "read at start; a renewed Secret needs a restart" is the frozen `ponytail:` and the README says it; an expiry check adds a guard for an unshown case. |
| BH9 | The install one-liner cannot set the CA bundle or proxy | low | reject | An operator who sets `agentPort.tls.secretName` follows the README, which names `agent.controlPlane.caBundle`; a note needs new API surface (`/api/v1/instance`). |
| BH10a, VG3, AA4 | No test of the long-poll 408 deadline or the 503 at shutdown | medium | patch + defer | 408: served test `agent_port_limits.rs::a_trickled_long_poll_report_ends_at_its_deadline`. 503: a request after the stop signal is a timing race; recorded in DW-130 with the SIGTERM tests. |
| BH10b, AA1 | The CA bundle is never exercised on renew or on the gRPC channel | medium | patch | Unit tests `identity/egress_tests.rs::renewal_trusts_the_operator_chain_only_with_the_bundle` and `report/channel/tests.rs::the_grpc_channel_trusts_the_operator_chain_only_with_the_bundle`; each fails when its path passes a default `Egress` to `mutual` (checked). |
| BH10c, AA3 | `a_long_poll_409_waits_the_longest_retry_and_other_answers_relist` asserts only the answer mapping | low | patch | Renamed `a_long_poll_409_is_replaced_and_every_other_answer_fails_the_session`; the wait after `Replaced` is Story 3.3's `run` rule. |
| BH10d, AA5 | 413 for an oversized body is not in the answer list | low | patch | Added 413 (and "before the body" for 401 and 503) to `architecture.md` point 13. |
| BH11, EC8 | A cancelled request (408, client gone) leaves its session registered | low | reject | The agent never resumes a session after a failed request (`poll.rs` starts each session empty), so the next snapshot opens a new session that replaces it. |
| BH12a, AA8 | `settings.rs` adds a second `thiserror` enum to the identity capability | low | patch | Folded into `identity::Error` (`Setting`, `SecretSetting`, `SettingFile`). |
| BH12b | `WrongServer` text names only the token's CA | low | patch | The message now also names the bundle and a returned CA. |
| BH12c, AA7 | `checksum/enrollment` hashes the proxy URL with its password into the Pod template | low | reject | The usual Helm checksum idiom; it is an offline guessing oracle only for a weak password and only to a reader of Deployments without Secret access. |
| BH12d | The README does not say to percent-encode reserved characters in the proxy user info | low | patch | README and `agent/values.yaml` say it. |
| EC4 | A gRPC stream that always breaks after 60 s or more never falls back | low | reject | The frozen Selection decision falls back only within `HEALTHY`. |
| EC6 | One transient gRPC failure pins the agent on long-poll | low | reject | The frozen decision's `ponytail:` (BH4b). |
| EC7 | A dropped `stopping` sender reads `false`, so long-poll still stores during that drain | low | patch | `gate` treats `has_changed().is_err()` as shutdown, as `listener::stopped` does for gRPC. |
| VG1, AA2 | The `auto` rule after a gRPC stream that connects and fails early is tested only through `falls_back` | medium | patch | `report/fallback_tests.rs::auto_follows_an_early_grpc_failure_with_long_poll_from_a_new_list`: an in-process port fails the gRPC call, then gets a long-poll snapshot in a new session after exactly one more list. |
| VG2 | Nothing notices if the long-poll admission pre-check goes | medium | patch | `agent_long_poll_refusals.rs::a_revoked_cluster_is_refused_over_long_poll` now opens a session of the earlier generation on its open connection (403) and shows the current session stays live. |
| VG4 | Forgetting silent sessions in `open_session` is never observed | low | patch | Unit test `streams.rs::a_new_session_forgets_the_silent_ones`. |
| VG5 | `0020` runs only against an empty table in every test | low | defer | No harness stops at a migration version: DW-131. |
| VG6 | A changed proxy URL or CA bundle rolling the agent Pod is not tested | low | patch | `chart-agent.test.mjs` "a new enrollment token rolls the agent Pod" now varies the proxy and the bundle, without a token. |
| VG7 | The chart test does not tie `ARMOURY_PROXY_URL` to the Secret key that holds it | low | patch | The test reads `secretKeyRef.key` and asserts that key holds the URL. |
| VG8 | The "enrolled only" rule of the transport line is not exercised | low | patch | The revoked fixture in `clusters.test.ts` now carries `last_seen_at` and `transport`. |
| AA6 | Rows 1 and 3 say Pass while the e2e tests have not run | low | reject | The fix edits this spec; the rows already say the e2e tests run in `ci:e2e` only, and the close stage runs them. |

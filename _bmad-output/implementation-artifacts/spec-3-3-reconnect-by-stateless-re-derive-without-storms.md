---
title: 'Story 3.3: Reconnect by stateless re-derive, without storms'
type: 'feature'
created: '2026-12-09'
status: 'ready-for-dev'
route: 'dispatch'
risk: 'normal'
review_loop_iteration: 0
story_key: '3-3-reconnect-by-stateless-re-derive-without-storms'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-3-context.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** After a network break or a control-plane restart, an agent sends the set that it already holds, all agents retry on the same plain backoff, every snapshot takes a pool connection at once, and nothing says that a cluster has gone quiet.

**Approach:** Each new report stream starts from a new Kubernetes list. Reconnect waits get jitter, and the control plane bounds concurrent snapshot reconciliations and agent-port connections and streams. Each cluster gets a derived connection state (`reporting`, `stale`, `disconnected`) and a last-seen time from its heartbeat, against two Helm thresholds; its rows stay and read stale as of that time.

## Boundaries & Constraints

**Always:**
- No agent-side buffer: the agent keeps no unsent delta; a new stream always opens with a snapshot from a new pod list.
- Running rows are never deleted; a snapshot after a reconnect adds, updates and ends rows (`running::apply`, `Scope::Cluster`).
- The connection state is derived at query time from `agentgw.heartbeats.last_heartbeat_at` and the database clock; nothing stores it.
- The stored `ClusterState` (`pending`, `enrolled`, `revoked`) and its rules stay as they are. A revoked cluster's `stale_as_of` stays its `revoked_at`.
- `last_heartbeat_at` keeps its Story 3.2 meaning: a snapshot or an enrolment is no heartbeat.

**Never:**
- No long-poll, proxy or CA bundle (Story 3.4). No posture coverage, freshness strip or Software split (Story 3.6). No metric (Story 8.3).
- No change to enrolment or renewal admission, certificates or the generation rule (architecture "Agent enrollment" points 7, 8, 12). DW-120 is not settled here.
- No new migration.

**Decisions (unattended, 2026-12-09; Daniel can reverse each):**
- **Thresholds:** Helm values `control-plane.agentPort.staleAfter` (`5m`, from `1m` to `24h`) and `disconnectedAfter` (`60m`, above `staleAfter`, at most `720h`), env `ARMOURY_AGENT_STALE_AFTER` and `ARMOURY_AGENT_DISCONNECTED_AFTER`; an invalid pair refuses the start.
- **API:** `Cluster` gains `connection` (`ConnectionState`: `reporting`, `stale`, `disconnected`; only while `enrolled`) and `last_seen_at` (the last heartbeat; absent before the first). An enrolled cluster without any heartbeat is `disconnected`. `RunningContainerList.stale_as_of` is also the last heartbeat time while the cluster is `stale` or `disconnected`.
- **Settings → Connections:** an enrolled cluster's state reads "Reporting", "Stale since <time>", "Disconnected since <time>" or "Disconnected: no heartbeat yet"; stale and disconnected use amber with a clock icon (never colour alone).
- **Jitter:** "equal jitter": each wait is half the plain backoff plus a random part of up to the other half (5 s doubled, at most 5 min); a renewed identity reconnects at once.
- **Rate bound:** at most 2 snapshot reconciliations at a time (`ponytail:` a fixed constant, not a Helm value); deltas and heartbeats are not bounded. The agent port accepts at most 256 connections and 8 HTTP/2 streams per connection; a newer report stream of a cluster ends the older one with `ABORTED`.
- **Shutdown (DW-118):** at SIGTERM the agent port stops accepting, ends each report stream with `UNAVAILABLE`, lets enrol and renew requests finish, and closes after at most 10 s. The agent logs a likely lost enrolment answer when `TOKEN_USED` follows a failed try of the same run.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Reconnect | Stream breaks; pods changed meanwhile | New stream: new pod list, then its snapshot; stored rows added, updated, ended | Jittered backoff between tries |
| Renewal | New identity | New stream at once, after a new list | N/A |
| Ten agents reconnect | Control plane restarted | Snapshots wait for one of 2 slots; the REST API stays below 1 s at p95 | N/A |
| Two streams, one cluster | Old stream still open | The newer one serves; the older ends with `ABORTED` at its next message | N/A |
| Quiet cluster | Last heartbeat older than `staleAfter`, then `disconnectedAfter` | `connection` `stale`, then `disconnected`; `last_seen_at`; rows kept, `stale_as_of` = last heartbeat | N/A |
| Heartbeat again | Stale cluster heartbeats | `reporting`; no `stale_as_of` | N/A |
| Silent clients | No handshake 10 s; no request 30 s (with or without a certificate); trickled enrol body 30 s; report stream silent 90 s | Connection or stream ends | N/A |
| Shutdown | SIGTERM with an open stream | Stream ends `UNAVAILABLE`; the agent reconnects with jitter | Port closed within 10 s |

</frozen-after-approval>

## Code Map

- `agent/src/watch/mod.rs` -- `run` creates the pod `watcher` once; `apply` handles `Init`/`InitDone`. Add a relist request (`mpsc::Receiver<oneshot::Sender<()>>`): drop the watcher stream, start a new one, answer at its `InitDone` after `send_replace`. Owner stores stay. 280 lines: the relist loop may go in a new `watch/relist.rs`.
- `agent/src/report/mod.rs` -- `run` (loop, `Ended`), `stream`, `session` (snapshot from `borrow_and_update`), `backoff`, `HEALTHY`. Ask for a relist before `session` sends its snapshot; add jitter to `backoff` (`getrandom` is a workspace dependency). 198 lines.
- `agent/src/identity/mod.rs:121-171` `enrol_until_done` -- the `TOKEN_USED` log (DW-118).
- `agent/src/main.rs` -- wires the channels between `watch::run` and `report::run`.
- `control-plane/src/agentgw/report.rs` -- the stream loop, `SILENCE_LIMIT`, `Gateway::store`; add the snapshot permit (a `tokio::sync::Semaphore` in `Gateway`, taken before the transaction), the per-cluster newest-stream check, and the shutdown end.
- `control-plane/src/agentgw/listener.rs` -- 300 lines; split first (for example `ServerCertificate` and `issue` into `listener/certificate.rs`). `serve` (accept loop), `connection` (handshake, `auto::Builder`, certificate expiry). Add the connection cap, `http2().max_concurrent_streams(8)`, a time limit to the first request for every connection (DW-122: the auto builder reads the version without a timer), and the drain.
- `control-plane/src/agentgw/mod.rs` -- `Config::from_env`, `lifetime`; add the two thresholds. `Gateway::new` holds the semaphore and the stream registry.
- `control-plane/src/agentgw/store.rs` (`COLUMNS`, `list`, `find`) and `api.rs` -- the cluster answer; add `connection` and `last_seen_at` from a join with `agentgw.heartbeats` and the thresholds. `running/page.rs` -- `stale_as_of`.
- `control-plane/src/main.rs` (346 lines) -- `tokio::spawn(agent_listener.serve(..))` and `shutdown_signal()`; pass one shutdown signal to both servers and await the agent port drain. Keep it wiring only.
- `api/openapi.yaml:2373-2405` (`ClusterState`, `Cluster`), `:2453-2475` (`RunningContainerList`) + `mise run gen:api`.
- `charts/armoury/charts/control-plane/{values.yaml:12-20,templates/deployment.yaml:41-48}`, `charts/armoury/README.md:~101`, `mise-tasks/check/chart-agent.test.mjs:108-125` -- the two values and env.
- `web/src/routes/(app)/settings/connections/{clusters.ts (clusterState),Clusters.svelte,clusters.test.ts}`, `web/src/lib/messages/connections.ts:97-104` -- the words.
- Tests: `control-plane/tests/blackbox/{clusters.rs (Plane::start env, restart),agent_stream.rs (open_reports, Ended),running.rs (pod, snapshot, heartbeat, eventually),mod.rs (Server; Drop sends SIGKILL)}`. Declare new files in `tests/database.rs`. Agent tests: `agent/src/watch/list_tests.rs` (mocked kube with `tower::service_fn`), `agent/src/report/tests.rs`.

## Tasks & Acceptance

**Execution:**
- [ ] T1 `agent/src/watch/`, `agent/src/report/mod.rs`, `agent/src/main.rs` -- relist on each new stream; snapshot after the new list -- AC 1
- [ ] T2 `agent/src/report/mod.rs` -- jittered backoff; `HEALTHY` reset kept -- AC 2
- [ ] T3 `control-plane/src/agentgw/{report.rs,mod.rs}` -- snapshot semaphore (2); newest stream per cluster; `ABORTED` for the older -- AC 2
- [ ] T4 `control-plane/src/agentgw/listener*` -- split; 256-connection cap; 8 streams per connection; first-request limit (30 s) for every connection -- AC 2, DW-122
- [ ] T5 `control-plane/src/agentgw/{mod.rs,store.rs,api.rs,running/page.rs}`, `api/openapi.yaml` + `mise run gen:api` -- thresholds, `connection`, `last_seen_at`, `stale_as_of` -- AC 3
- [ ] T6 `charts/armoury/charts/control-plane/`, `charts/armoury/README.md`, `mise-tasks/check/chart-agent.test.mjs` -- the two values -- AC 3
- [ ] T7 `web/src/lib/messages/connections.ts`, `settings/connections/{clusters.ts,Clusters.svelte}` -- the state words, amber and clock -- AC 3
- [ ] T8 `control-plane/src/main.rs`, `agentgw/{listener*,report.rs}`, `agent/src/identity/mod.rs` -- shutdown drain; `TOKEN_USED` log -- DW-118
- [ ] T9 the tests of the AC-to-test table, with the code
- [ ] T10 `AGENTS.md` (layout line of `agentgw`), `_bmad-output/planning-artifacts/architecture.md` (point 13: reconnect, bound, states), `deferred-work.md` -- documents and ledger

**Deferred work this story owns or touches:** DW-118 (medium, owner 3.3: T8 settles both parts by the drain and the agent log; a repeat window for the token is not added), DW-120 (medium, owner 3.3: not settled, because it changes the frozen identity design; the close moves it to Correct Course, owner `_bmad-output/planning-artifacts/architecture.md` "Agent enrollment" point 12, Daniel decides), DW-122 (medium, owner 3.3: T3, T4 and the limit tests settle it; the one-statement `apply` stays as a note), DW-123 (medium, owner 3.3: the renewal half is not in these ACs; the close moves it to Story 3.4, which changes the agent's client for the proxy and CA), DW-126 (Story 3.5: `running.rs` is read, not changed), DW-69 (low, `check/lob`), DW-80 (low, `tests/blackbox/mod.rs`), DW-93 (low, `main.rs`).

**Acceptance Criteria:**

**Given** an agent that loses its connection
**When** it reconnects
**Then** it relists from the Kubernetes API and sends a full snapshot, and the control plane reconciles it against stored state — adding, updating and ending running records — with no agent-side buffer (ARCH9, R3).

**Given** ten agents reconnecting after a control-plane restart
**When** they reconnect
**Then** reconnects are jittered and the control plane bounds the reconciliation rate, so the recovered control plane stays responsive; a test simulates ten clusters reconnecting at once and asserts that API p95 stays below 1 s.

**Given** an agent whose heartbeat is older than the warn threshold (default 5 min), then the disconnect threshold (default 60 min), both Helm values (PROC2)
**When** the state is queried
**Then** the cluster is reported `stale` then `disconnected` with its last-seen time, and its runtime data is kept and marked stale-as-of that time, not removed (NFR8, UX-DR30).

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
| --- | --- | --- | --- |
| 1 | `agent/src/watch/relist_tests.rs::a_relist_publishes_a_new_list_that_no_watch_event_announced` (mocked kube); `agent/src/report/tests.rs::a_new_stream_asks_for_a_relist_before_its_snapshot_and_replays_no_delta`; `control-plane/tests/agent_reconnects.rs::a_snapshot_after_a_restart_adds_updates_and_ends_rows` (`Plane::restart`) | unit + served | |
| 2 | `control-plane/tests/agent_reconnects.rs::ten_clusters_reconnecting_at_once_keep_the_api_p95_below_1_s` (10 enrolled clusters, about 500 containers each, sent at once; 4 readers time `GET /api/v1/clusters` and `.../containers`); `agent/src/report/tests.rs::{reconnect_waits_are_jittered_within_their_backoff, a_healthy_stream_resets_the_backoff}`; `control-plane/tests/agent_port_limits.rs::a_newer_stream_of_a_cluster_ends_the_older` | served + unit | |
| 3 | `control-plane/tests/agent_connection_states.rs::{a_quiet_cluster_is_stale_then_disconnected_and_keeps_its_rows, the_thresholds_are_settings}` (heartbeat time moved in the test database); `control-plane/src/agentgw/mod.rs` tests (threshold ranges); `mise-tasks/check/chart-agent.test.mjs` (values to env); `web/src/routes/(app)/settings/connections/clusters.test.ts` (the words) | served + unit + chart + component | |
| DW-122 | `control-plane/tests/agent_port_limits.rs::{a_silent_client_is_dropped_at_the_handshake_limit, a_connection_without_a_request_is_dropped, a_trickled_enrolment_ends_at_its_deadline, a_silent_report_stream_ends_after_90_s}` | served | |
| DW-118 | `control-plane/tests/agent_reconnects.rs::sigterm_ends_report_streams_as_unavailable` (a `Server::terminate` helper sends SIGTERM) | served | |

## Design Notes

The relist is a request and an answer, so the reporter never sends the old set as a new snapshot:

```rust
let (answer, listed) = oneshot::channel();
relists.send(answer).await?;   // watch task restarts its pod watcher
listed.await?;                 // answered after InitDone's send_replace
let snapshot = running.borrow_and_update().clone();
```

The p95 test takes its timings from the REST client only; it fails when snapshots hold every shared pool connection (8 shared, `postgres::SHARED_CONNECTIONS`), which the 2-slot bound prevents.

## Verification

**Commands:**
- `mise run check` -- exit 0
- `mise run check:test-db` -- the new served tests pass
- `cargo test -p armoury-agent` -- pass

**Manual checks:**
- Dev (`/readyz` 200): enrol a cluster to the dev agent; `GET /api/v1/clusters` shows `reporting` and `last_seen_at`; delete the control-plane Pod; the agent log shows a jittered retry and a relist, then a new snapshot. Scale the agent to 0; after 5 min the cluster reads `stale` with its rows and `stale_as_of`.

## Spec Change Log

- 2026-12-09 -- Plan (unattended run, BMAD loop stage `build`, planning change `uqvkslmu`). The Epic 3 context was compiled again (`architecture.md` was newer). Note: the jj snapshot put the new `epic-3-context.md` into the Story 3.2 closure change `sqkkpnrn`, because it was written before this planning change started.
- 2026-12-09 -- Unattended: no open question stays; the plan takes the recommended option for each choice in the frozen Decisions (thresholds, API fields, Settings words, jitter, rate bound, shutdown). An enrolled cluster without any heartbeat is `disconnected`, so no migration is needed (an `enrolled_at` column would touch the history table `agentgw.clusters`).
- 2026-12-09 -- Unattended: `risk: 'normal'`. The ACs implement no authentication, authorisation, identity or tamper evidence; DW-120 (renewal admission) stays out, because its fix changes the frozen identity design. So the plan does not stop for ATDD.
- 2026-12-09 -- Spec size about 3,600 tokens (14,200 characters): inside the 4,000-token target, no split.
- 2026-12-09 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue": normal risk). Status `ready-for-dev`.
- 2026-12-09 -- Sprint status `ready-for-dev`. Linear: drift gate `plan --check` exit 0; INF-46 moved to In Progress. The 10 task issues are not published: `save_issue` answered HTTP 400 (the free issue limit of the workspace), so they are `pending` in the manifest and Reconcile tries again.

## Review Triage Log

## Implementation Notes

---
title: 'Story 3.2: Read-only agent reports running workloads'
type: 'feature'
created: '2026-12-09'
status: 'done'
baseline_commit: '51cb1fdd4714e0e686e21ad3226f8b6f45f553c6'
route: 'dispatch'
risk: 'high'
review_loop_iteration: 0
story_key: '3-2-read-only-agent-reports-running-workloads'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-3-context.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** An enrolled agent (Story 3.1) reports nothing. Armoury cannot say what runs in a cluster, and the agent install has no one-liner, no trust text and no RBAC rules on screen.

**Approach:** The agent watches pods and their owners with `kube-runtime` reflectors and streams a snapshot, deltas and a 30 s heartbeat over mTLS gRPC to the agent port. `agentgw` stores each cluster's running containers and heartbeat. Settings → Connections and the empty Home show the `helm install` one-liner with the address, the token, the trust text and the exact rules.

## Boundaries & Constraints

**Always:**
- The agent reads with `list` and `watch` only, on pods, `apps/replicasets` and `batch/jobs`. Its only write is `get` and `patch` on its one identity Secret, which the chart makes. No other verb, resource or Secret.
- The cluster of a report comes from the client certificate, never from the message. A stream without an admitted certificate (none, revoked, earlier generation) gets no write.
- The agent sends running digests and workload locations only: no SBOM, package, finding or scan field in `proto/agent/v1`.
- A container without a resolvable digest is stored with its image reference and `unresolved`, never dropped.
- Running rows are never deleted. A row that stops running gets an end time; a revoked cluster's rows stay.
- The agent crate depends on nothing in `control-plane`; shared types live in `agent-proto`.

**Never:**
- No reconnect jitter, rate bound or `stale`/`disconnected` states (Story 3.3). No long-poll, proxy or CA bundle (Story 3.4, DW-115).
- No artifact links, Deployed/Not deployed split or posture coverage (Stories 3.5, 3.6). No metric (Story 8.3).
- No chart publication (Story 10.1).

**Decisions (unattended, 2026-12-09; Daniel can reverse each):**
- **Agent address:** new value `control-plane.agentPort.address` (`host:port`). Empty: the chart sets the in-cluster Service address `<release>-agent-port.<namespace>.svc:8443`, which works for an agent in the same cluster. `GET /api/v1/instance` returns it as `agent_address`.
- **One-liner:** `helm install armoury-agent oci://ghcr.io/infantry-cloud/charts/armoury-agent --namespace armoury-agent --create-namespace --set controlPlane.address=<address> --set enrollment.token=<token>`. Story 10.1 publishes that chart with its image digest.
- **Watch scope:** value `agent.watch.scope`: `cluster` (default; ClusterRole and ClusterRoleBinding) or `namespace` (a Role with the same rules; the agent watches only its namespace). An Okteto namespace cannot create cluster-scoped objects (server dry run on 2026-12-09: `clusterroles ... is forbidden`), so `okteto.yaml` and `ci:e2e` use `namespace`. The integration test therefore runs the agent's own rules as a Role; the chart test proves the ClusterRole form.
- **Trust text:** "Read-only on your workloads: list and watch only, never cluster-admin. It writes one Secret of its own."
- **Empty Home:** "Connect a registry" stays a link to Settings → Connections: no non-browser connection path exists. "Install a cluster agent" names a cluster in place and then shows its one-liner in a code block. DW-107 moves to Correct Course for the registry one-liner.
- **Identity Secret (DW-121):** the chart makes it empty under a new name `<release>-agent-credentials` (`helm.sh/resource-policy: keep`, no `data` in the template), so it never collides with the agent-made Secret of Story 3.1. The agent patches only its `data`.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| First report | Enrolled agent opens the stream | Snapshot stored: one row per running container with namespace, workload kind and name, pod, container, image, digest | N/A |
| Owner chain | Pod ← ReplicaSet ← Deployment; Pod ← Job ← CronJob; bare Pod | Workload `Deployment/x`, `CronJob/y`, `Pod/z`; an owner not yet seen gives the direct owner | N/A |
| No digest | `imageID` empty or without `@sha256:` | Row with the image reference, `unresolved` true, no digest | N/A |
| Pod change / deletion | Delta | The pod's rows replaced; a gone pod's rows get `ended_at` | N/A |
| Snapshot again | New stream | Rows absent from the snapshot get `ended_at`; present ones keep `first_seen_at` | N/A |
| Heartbeat | Every 30 s | `last_heartbeat_at` of the cluster updated | N/A |
| No or bad certificate | Stream without, with a revoked or an earlier-generation certificate | No row written | gRPC `UNAUTHENTICATED`/`PERMISSION_DENIED` or the connection ends |
| Revoked mid-stream | Admin revokes | The stream ends at the next heartbeat check; rows stay, `stale_as_of` = `revoked_at` | The agent logs it and retries later |
| Inventory query | `GET /api/v1/clusters/{id}/containers` | Running rows, `last_heartbeat_at`, `stale_as_of` | Unknown ID: 404; below auditor: 403 |

</frozen-after-approval>

## Code Map

- `proto/agent/v1/agent.proto` -- enrol/renew messages; `Heartbeat {agent_id}` is unused, replace it. `agent-proto/build.rs` already uses `tonic_prost_build::compile_fds`; a `service` makes it generate client and server code, so `agent-proto` needs `tonic` and `tonic-prost`. `agent-proto/src/lib.rs` `port` holds the shared paths and `SERVER_NAME`.
- `Cargo.toml:11-58` -- exact pins. Add `tonic`, `tonic-prost`; `hyper` needs `http2`, `hyper-util` needs `server-auto` (or `http2`). No `tower-test`: mock kube with `tower::service_fn` (`util` is on) and `kube::Client::new`.
- `control-plane/src/agentgw/listener.rs:96-131,135-146` -- one connection: handshake, `admitted`, then HTTP/1.1 only (`alpn_protocols = http/1.1`). Add `h2`, serve with the hyper-util auto builder, route `/armoury.agent.v1.*` to the tonic service and the rest to `enrol::routes`; both read the `Peer` extension.
- `control-plane/src/agentgw/enrol.rs:35,58-104` -- `Peer`, `admit` (checks each request again), `REQUEST_DEADLINE` (enrol and renew only; it must not cut a stream).
- `control-plane/src/agentgw/store.rs` -- `admitted(sql, cluster, generation)`, `lock`, `COLUMNS`; `revoke` keeps the row.
- `control-plane/src/agentgw/api.rs`, `api/openapi.yaml:877-1000,2312-2370` -- the cluster operations and `x-armoury-role`; add `listClusterContainers`. `Instance` at `openapi.yaml:1181`, handler `control-plane/src/instance/mod.rs:34`.
- `control-plane/migrations/0018_agent_clusters.sql`, `src/postgres/migrate.rs` (`grant()`) -- the "not evidence" comment pattern and grants; next migration `0019`. `tests/evidence_coverage.rs:25-80` checks each new table.
- `control-plane/tests/blackbox/{agent_port.rs,agent_identity.rs,clusters.rs}` -- `Plane::start`, `AgentKey`, `foreign_identity`, `Trust`; the port client is `reqwest` HTTP/1.1. A gRPC test client goes in a new `blackbox/agent_stream.rs`. Declare new test files in `tests/database.rs`.
- `agent/src/main.rs`, `agent/src/identity/mod.rs:46-127` -- `Identity` is a local of `run`; publish it on a `tokio::sync::watch` channel for the reporter. `identity/client.rs` holds the `Gateway` verifier (CA anchor, `SERVER_NAME`, client certificate); reuse it for the gRPC channel. `identity/secret.rs:39-65` creates or replaces the Secret; change it to a merge patch of `data`.
- `charts/armoury/charts/agent/templates/{role.yaml,deployment.yaml,_helpers.tpl}`, `values.yaml` -- `create` on Secrets goes; `agent.identitySecret` gets the new name. `charts/armoury/charts/control-plane/templates/{deployment.yaml:41-46,agent-service.yaml:7}`, `values.yaml:12` -- add `ARMOURY_AGENT_ADDRESS`.
- `mise-tasks/check/chart-agent.test.mjs`, `chart-render.mjs` -- already asserts that no ClusterRole names Secrets; extend it.
- `okteto.yaml` (deploy) -- sets no agent address today; add the address and `agent.watch.scope=namespace`.
- `web/src/routes/(app)/settings/connections/{Clusters.svelte,EnrollmentToken.svelte,clusters.ts}`, `web/src/lib/messages/connections.ts` -- the token block shows the bare token; it becomes the one-liner block. `web/src/lib/design/CopyButton.svelte` keeps "Copied" until the value changes; it needs the 2 s reset.
- `web/src/routes/(app)/+page.svelte` (`showConnect`), `home.test.ts`, `surfaces.test.ts` -- the empty Home has one lime link today.
- `web/e2e/cluster.ts` (`kubectl` helper), `web/playwright.config.ts:18` (destructive list, `ci:e2e` only), `mise-tasks/ci/e2e` -- the pattern for a spec that changes its own namespace.

## Tasks & Acceptance

**Execution:**
- [x] T1 `proto/agent/v1/agent.proto`, `agent-proto/`, `Cargo.toml` -- service `AgentReports { rpc Report(stream Report) returns (ReportReceipt) }`; `Report` is one of `Snapshot`, `Delta`, `Heartbeat`; `PodContainers {pod_uid, namespace, pod, workload_kind, workload_name, repeated Container}`, `Container {name, image, digest, unresolved}`; `Delta {repeated PodContainers upserted, repeated string removed_pod_uids}`; a unit test pins the report fields to locations and digests -- AC 2, 5
- [x] T2 `control-plane/migrations/0019_running_inventory.sql`, `src/postgres/migrate.rs` -- `agentgw.containers` (cluster, pod UID, namespace, workload, pod, container, image, digest, unresolved, `first_seen_at`, `ended_at`; one open row per cluster, pod UID and container) and `agentgw.heartbeats` (cluster, `last_heartbeat_at`), both "not evidence"; grants -- AC 3, 4
- [x] T3 `control-plane/src/agentgw/{report.rs,running.rs}` -- the tonic service: the peer from the connection, `admitted` at the start and at each heartbeat; a snapshot upserts and ends missing rows in one transaction; a delta upserts and ends; a heartbeat updates the time; an explicit message size limit -- AC 2, 3, 4
- [x] T4 `control-plane/src/agentgw/listener.rs` -- ALPN `h2` and `http/1.1`, one connection serves both; the handshake check stays -- AC 2
- [x] T5 `api/openapi.yaml` + `mise run gen:api`, `control-plane/src/agentgw/api.rs`, `src/instance/mod.rs` -- `GET /api/v1/clusters/{id}/containers` (auditor; optional `namespace`; keyset pages like `/api/v1/findings`; `last_heartbeat_at`, `stale_as_of` = `revoked_at` when revoked); `Instance.agent_address` from `ARMOURY_AGENT_ADDRESS` -- AC 3, 4, 6
- [x] T6 `agent/src/watch/` (new) -- reflectors on ReplicaSets and Jobs first, then Pods (all namespaces, or `ARMOURY_WATCH_NAMESPACE`); owner resolution; running containers from `containerStatuses` (`imageID` digest, else `unresolved`); snapshot at `InitDone`, deltas after -- AC 2
- [x] T7 `agent/src/report/` (new), `agent/src/identity/mod.rs`, `agent/src/main.rs` -- the identity on a `watch` channel; a tonic channel with the stored certificate, the CA anchor and `SERVER_NAME`; a new stream sends a snapshot first, then deltas and a heartbeat every 30 s; a renewed identity opens a new stream; plain backoff on failure -- AC 2, 3
- [x] T8 `agent/src/identity/secret.rs` -- merge patch of `data` on the chart-made Secret; no create; a missing Secret is a logged error and a retry -- AC 1 (DW-121)
- [x] T9 `charts/armoury/charts/agent/` (`rbac.yaml` for both scopes, `identity-secret.yaml`, `role.yaml`, `deployment.yaml`, `values.yaml`), `charts/armoury/charts/control-plane/` (`agentPort.address`), `charts/armoury/README.md`, `okteto.yaml`, `mise-tasks/check/chart-agent.test.mjs` -- rules as in Always; the test fails on any other verb, resource or Secret; a mirror `image.ref` renders; the rendered rules equal `web/src/lib/clusters/agent-rbac.json` -- AC 1, 6
- [x] T10 `web/src/lib/clusters/` (new: `AgentInstall.svelte`, `agent-rbac.json`, `install.ts`), `web/src/lib/design/CopyButton.svelte`, `settings/connections/{Clusters.svelte,EnrollmentToken.svelte,clusters.ts}`, `(app)/+page.svelte`, `web/src/lib/messages/{connections.ts,home.ts}` -- the one-liner code block with Copy, the trust text and the rules; Copy says "Copied" for 2 s; the empty Home's two actions -- AC 6
- [x] T11 `control-plane/tests/{agent_reports.rs,roles.rs,evidence_coverage.rs}`, `tests/blackbox/agent_stream.rs`, `agent/src/{watch,report}/tests.rs`, `web/**/*.test.ts`, `web/e2e/agent.spec.ts` (destructive list), `web/e2e/connections.spec.ts` -- the tests of the AC-to-test table -- AC 1 to 7
- [x] T12 `AGENTS.md` (layout: `agent/src/{watch,report}/`, `web/src/lib/clusters/`), `_bmad-output/planning-artifacts/architecture.md` (scope value, report stream), `deferred-work.md` -- documents and ledger

**Acceptance tests (ATDD, change `ztrvmrvq`; checklist `_bmad-output/test-artifacts/atdd-checklist-3-2-read-only-agent-reports-running-workloads.md`):**
- `mise-tasks/check/chart-agent-rbac.test.mjs` -- `the agent reads only pods and their owners with list and watch` (both scopes, exact rules, a bad scope refuses the render), `the agent writes only its own identity Secret, which the chart makes empty and keeps`, `a mirror image ref renders for an air-gapped install`, `the rules on screen are the rendered rules of the one-liner install` -- AC 1
- `control-plane/tests/agent_report_refusals.rs` -- `a_report_without_a_valid_client_certificate_is_refused` (none, another CA, an earlier generation, a revoked cluster; a control stream first) -- AC 2; `a_revoked_cluster_keeps_its_rows_stale_as_of_the_revocation` (the open stream ends, rows stay, `stale_as_of` = `revoked_at`, 404) -- AC 4; `a_malformed_or_oversized_report_writes_nothing` -- AC 2, risk
- `control-plane/tests/agent_reports.rs` -- `a_snapshot_and_deltas_update_the_running_inventory` (owner kinds, cluster from the certificate, namespace filter, pages, ended rows, `first_seen_at` kept, a reappearing pod) -- AC 2, AC 3; `an_unresolved_container_is_kept` -- AC 2
- `control-plane/tests/agent_heartbeats.rs` -- `a_heartbeat_records_its_time` -- AC 3
- `control-plane/tests/roles.rs` (`listClusterContainers`, auditor) -- AC 4; `control-plane/tests/evidence_coverage.rs` (`agentgw.containers`, `agentgw.heartbeats` marked) -- T2; `control-plane/tests/instance.rs::the_instance_names_the_agent_address_of_the_one_liner` -- AC 6
- `agent-proto/tests/report_fields.rs::the_report_carries_only_locations_and_digests` -- AC 5
- `web/src/lib/clusters/install.test.ts` (one-liner; trust text and rules before the command, Copy) -- AC 6; `web/src/routes/(app)/home.test.ts`, `surfaces.test.ts` (two setup actions) -- AC 6; `web/e2e/connections.spec.ts` (one-liner with the instance address, Copy, "Copied" for 2 s, clipboard) -- AC 6
- `web/e2e/agent.spec.ts` (destructive, `ci:e2e` only: the deployed agent in Role form gets a token, enrols and reports its own namespace with digests and a heartbeat) -- AC 7, AC 2, AC 3, DW-123
- Build writes with the code (they cannot compile before it): `agent/src/watch/tests.rs` (owners, no digest, mocked kube API) -- AC 2, AC 7; `agent/src/report/tests.rs::heartbeats_are_due_every_30_seconds` -- AC 3

**Deferred work this story owns or touches:** DW-107 (medium, owner 3.2: the agent action is settled here; the registry one-liner moves to Correct Course), DW-121 (medium, owner 3.2: settled by T8 and T9), DW-123 (medium, owner 3.2: settled by `web/e2e/agent.spec.ts`), DW-118, DW-120, DW-122 (Story 3.3: the agent port changes, the rules do not), DW-115 (Story 3.4), DW-93 (low, `main.rs`), DW-80 (low, `tests/blackbox/mod.rs`), DW-69 (low, `check/lob` R8: the agent gains `tonic`), DW-26 (medium: the identity Secret holds no generated value, so it does not grow), DW-67 (medium, retro AI-5: the AC 6 and AC 7 wording, new at this plan), DW-125 (medium, Story 10.1: the agent chart in the one-liner is not published; new at this plan).

**Acceptance Criteria:**

**Given** the agent subchart
**When** it is rendered
**Then** its ClusterRole grants only `get`/`list`/`watch` on the workload resources it reads (pods and their owners), and a chart test fails if any other verb or resource is added (NFR9)
**And** the agent image and its registry are configurable so air-gapped installs pull from an internal mirror (NFR4).

**Given** an enrolled agent
**When** it runs
**Then** `kube-runtime` reflectors maintain the set of running containers with cluster, namespace, workload (owner kind/name), container name and resolved image digest, and stream deltas to the control plane over outbound mTLS gRPC defined in `proto/agent/v1` (FR3, ARCH8)
**And** the control plane serves agents on its separate agent port and ends mTLS itself with `rustls`, so it reads the client certificate; a test proves that a reporting connection without a valid client certificate is refused (enrollment in Story 3.1 is the only call that needs no client certificate, and it needs a valid enrollment token instead)
**And** containers whose image digest cannot be resolved are reported with their image reference and an `unresolved` flag, never dropped.

**Given** the control plane's `agentgw`
**When** deltas arrive
**Then** the cluster's running inventory is updated, and the agent's heartbeat time is recorded; the agent sends a heartbeat every 30 s.

**Given** a cluster revoked in Story 3.1
**When** its running inventory is queried
**Then** its runtime data is marked stale-as-of the revocation time, not deleted.

**Given** the agent
**When** it reports
**Then** it sends only running digests and workload locations; it never generates SBOMs or findings (ARCH31, NFR12).

**Given** Settings → Connections (agent install)
**When** an admin opens it
**Then** it shows the copy-paste `helm install` one-liner with the control-plane address and token filled in, states the trust posture ("read-only — watch/list only, never cluster-admin") and shows the exact RBAC rules before install (UX-DR28)
**And** the one-liner sits in a code block with Copy ("Copied" for 2 s, announced politely) (UX-DR42)
**And** the empty Home now offers exactly two setup actions — connect a registry and install a cluster agent — each with its one-liner in a code block (UX-DR29).

**Given** the agent
**When** it is tested
**Then** unit tests run against a mocked kube client and an integration test runs in a temporary Okteto namespace of the dev cluster, run from an ARC runner in CI, with the agent's own read-only ClusterRole, asserting only on workloads in its namespace (ARCH27).

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
| --- | --- | --- | --- |
| 1 | `mise-tasks/check/chart-agent-rbac.test.mjs::{the agent reads only pods and their owners with list and watch, the agent writes only its own identity Secret, which the chart makes empty and keeps, a mirror image ref renders for an air-gapped install, the rules on screen are the rendered rules of the one-liner install}` | chart | chart: 4 of 4 pass (`node --test mise-tasks/check/chart*.test.mjs`: 41 of 41) |
| 2 | `control-plane/tests/agent_report_refusals.rs::{a_report_without_a_valid_client_certificate_is_refused, a_malformed_or_oversized_report_writes_nothing, a_bad_page_of_running_containers_is_refused}`; `control-plane/tests/agent_reports.rs::{a_snapshot_and_deltas_update_the_running_inventory, an_unresolved_container_is_kept}`; `agent/src/watch/tests.rs::{owners_resolve_to_their_workload, a_container_without_a_digest_is_unresolved, a_mocked_api_lists_the_running_containers}`; `agent/src/watch/change_tests.rs::{a_change_after_the_first_list_updates_the_running_set, a_running_sidecar_or_debug_container_is_reported}` | served (gRPC client) + unit (mocked kube) | after the review patches: `check:test-db` 156 of 156; `cargo test -p armoury-agent` 18 of 18 |
| 3 | `control-plane/tests/agent_reports.rs::a_snapshot_and_deltas_update_the_running_inventory`; `control-plane/tests/agent_heartbeats.rs::a_heartbeat_records_its_time`; `agent/src/report/tests.rs::{heartbeats_are_due_every_30_seconds, a_change_is_sent_as_a_delta_and_a_closed_stream_ends_the_session, a_new_identity_ends_the_stream_and_a_stopped_identity_task_fails_it, a_stopped_identity_task_opens_no_stream}` | served + unit | pass (`check:test-db`, `cargo test -p armoury-agent`) |
| 4 | `control-plane/tests/agent_report_refusals.rs::a_revoked_cluster_keeps_its_rows_stale_as_of_the_revocation`; `tests/roles.rs` (`listClusterContainers` admits auditor and above) | served | pass (`check:test-db`) |
| 5 | `agent-proto/tests/report_fields.rs::the_report_carries_only_locations_and_digests` | unit (descriptor) | pass (`cargo test -p agent-proto`) |
| 6 | `web/src/lib/clusters/install.test.ts::{the one-liner holds the address and the token, the trust text and the rules show before install, with the one-liner in a code block with Copy, an unknown address shows a placeholder and how to fill it, never a blank value}`; `home.test.ts`, `surfaces.test.ts` (two actions); `web/e2e/home.spec.ts::the empty Home names a cluster in place and shows its agent one-liner`; `control-plane/tests/instance.rs::the_instance_names_the_agent_address_of_the_one_liner`; `web/e2e/connections.spec.ts` (one-liner block, Copy, "Copied" for 2 s) | component + standalone + e2e | `mise run check` (Vitest included) passed; `mise run e2e` 54 of 54 against dev |
| 7 | `web/e2e/agent.spec.ts::an agent in its own namespace enrols and reports its workloads` (`ci:e2e`, disposable namespace, Role form of the agent's rules; also settles DW-123); the AC 2 mocked-kube unit tests | e2e (cluster) + unit | unit tests pass; `agent.spec.ts` not run yet (destructive, `ci:e2e` only, at the close push); the same flow passed by hand on dev after the review patches |

## Design Notes

Owner resolution reads ReplicaSet and Job owner references from their reflector stores: `Pod → ReplicaSet → Deployment` gives `Deployment/<name>`; an owner that is not in the store gives the direct owner. The store syncs ReplicaSets and Jobs before the Pod watcher starts, so the first snapshot has the full chain. Only one open row per `(cluster, pod UID, container)` exists (partial unique index on `ended_at IS NULL`); a reappearing container opens a new row, so ended rows keep their interval.

`ponytail:` one snapshot is one gRPC message (server limit 16 MiB, about 50 000 containers); split snapshots when a cluster exceeds that.

## Verification

**Commands:**
- `mise run check` -- exit 0
- `mise run check:test-db` -- the new served tests pass
- `mise run check:codeql` -- no results (high risk)

**Manual checks:**
- Dev (`mise run dev:migrate`, `/readyz` 200): add a cluster in Settings → Connections; the one-liner shows the in-cluster address and the token; give the token to the dev agent; `GET /api/v1/clusters/{id}/containers` lists the namespace's containers with digests and a recent `last_heartbeat_at`; revoke; the rows stay with `stale_as_of`.

## Spec Change Log

- 2026-12-09 -- Plan (unattended run, BMAD loop stage `build`). The Epic 3 context was compiled again: a planning artifact was newer than it. Note: the jj snapshot put the new `epic-3-context.md` into the Story 3.1 closure change `zylmpsvt`, because it was written before this planning change `lnyoqlxx` started.
- 2026-12-09 -- Unattended: the six open questions take the recommended option; each is a decision in the frozen block (agent address, one-liner, watch scope, trust text, empty Home, identity Secret).
- 2026-12-09 -- Unattended: `risk: 'high'`. The story implements the authentication of the report stream on the agent port and the agent's authorisation in the customer's cluster (story-lifecycle.md "High-risk stories"). So this session stops after the plan; the next step is `bmad-testarch-atdd` with this spec.
- 2026-12-09 -- Unattended: keep the full spec (about 4,700 tokens by characters, above the 4,000 target). It is one story; the copied ACs take about 900 tokens, and a split would separate the agent from the install surface that shows its rules.
- 2026-12-09 -- Unattended: AC 6 (registry one-liner) and AC 7 (ClusterRole in an Okteto namespace) cannot hold as worded; the plan meets their purpose (see Decisions) and DW-67 carries the wording to Correct Course. New DW-125 (Story 10.1). DW-107 has a progress line.
- 2026-12-09 -- Unattended: plan approved (CHECKPOINT 1, "Approve and stop": high risk). Status `ready-for-dev`.
- 2026-12-09 -- Sprint status `ready-for-dev`. Linear: drift gate `plan --check` exit 0; INF-45 moved to In Progress. The 12 task issues are not published: `save_issue` answered HTTP 400 (the free issue limit of the workspace), so they are `pending` in the manifest and Reconcile tries again.

- 2026-12-09 -- ATDD (unattended run, BMAD loop stage `atdd`, change `ztrvmrvq` `test(story-3.2): add acceptance tests`). The failing acceptance tests are listed under the tasks; the checklist is `_bmad-output/test-artifacts/atdd-checklist-3-2-read-only-agent-reports-running-workloads.md`.
- 2026-12-09 -- Unattended: ATDD mode Create, AI generation, sequential (one writer). The tests fix these interfaces (Build may correct a test with a Change Log reason): `Report` oneof fields `snapshot`, `delta`, `heartbeat` (`Heartbeat {}`), `Snapshot.pods`, `Delta {upserted, removed_pod_uids}`, `PodContainers.containers`, `ReportReceipt {}`; `GET /api/v1/clusters/{id}/containers` answers `{items, page: {next_cursor}, last_heartbeat_at, stale_as_of}` with `limit`, `cursor` and `namespace`, rows `{namespace, workload_kind, workload_name, pod, container, image, digest (absent when unresolved), unresolved}`; columns `agentgw.containers.{pod_uid, first_seen_at, ended_at}`; `ARMOURY_AGENT_ADDRESS`, `ARMOURY_WATCH_NAMESPACE`; the identity Secret `armoury-agent-credentials`; `web/src/lib/clusters/{install.ts (oneLiner(address, token)), AgentInstall.svelte (props address, token; Copy label "Copy the install command"), agent-rbac.json (a list of PolicyRules)}`; the empty Home action "Install a cluster agent".
- 2026-12-09 -- Unattended: the AC 5 test reads `agent.proto` with protox in `agent-proto/tests/`, not a unit test in `agent-proto/src/lib.rs`: a test on generated types does not compile before T1. The agent's watch and report unit tests stay with Build for the same reason (Story 3.1 precedent). `web/e2e/agent.spec.ts` is added to the destructive list and to the `okteto.yaml` e2e command now, so `ci:e2e` runs it.
- 2026-12-09 -- ATDD dev check (`/readyz` 200): `GET /api/v1/instance` has no `agent_address`; `GET /api/v1/clusters/{id}/containers` answers 404 `not_found`; the agent port (port-forward of `svc/armoury-agent-port`) ends an `h2`-only TLS client with alert 120 (no application protocol). `web/e2e/connections.spec.ts` fails there at the agent address. So the deployment has none of the story yet.

- 2026-12-09 -- Build (child implementation run). T1 to T12 implemented; tests corrected with a reason:
  `chart-agent-rbac.test.mjs` compared the ClusterRole rules with the unsorted `READS` while `flatten` sorts (now `[...READS].sort()`);
  `chart.test.mjs` allows `agent.controlPlane.address` and `agent.watch.scope` in the okteto deploy (spec Decisions);
  `chart-evidence.test.mjs` leaves the agent's own ClusterRole out of "no cluster-wide right" (the control plane still has none);
  `chart-agent.test.mjs` reads the new trust text (DW-121), the `control-plane.agentPort.address` default and the README with collapsed white space;
  `clusters.test.ts` finds the token inside the one-liner; `val_2_roundtrip.rs` round-trips a `Report` (the old `Heartbeat {agent_id}` is gone).
- 2026-12-09 -- Build decision: the server keeps a digest only in the `sha256:<64 lower hex>` form; any other digest, or one with `unresolved`, is stored as unresolved with its image reference (never dropped; `running/tests.rs`). A pod without a UID or a text with NUL refuses the report (`INVALID_ARGUMENT`, nothing written).
- 2026-12-09 -- Build decision: each write locks the cluster row and checks the state and generation (not only at heartbeats), so no row is stored after a revocation; a stream with no message for 90 s ends (`SILENCE_LIMIT`).
- 2026-12-09 -- Build decision: `agent.fullname` is the release name when it holds "agent", so the one-liner release `armoury-agent` gets `armoury-agent-credentials` (the name in `agent-rbac.json`); the umbrella release `armoury` keeps `armoury-agent`. The cluster-scope ClusterRole name carries the namespace.
- 2026-12-09 -- Dev check (`/readyz` 200 after `dev:migrate`): the first deploy failed because the live `armoury-agent` Deployment still had `RollingUpdate` (server-side apply cannot drop `rollingUpdate`); one `kubectl patch` of that Deployment to `Recreate` in `danielboothcloud`, then the deploy passed. `GET /api/v1/instance` names `armoury-agent-port.danielboothcloud.svc:8443`; a new cluster's token given to the dev agent enrolled it; `GET .../containers` listed 4 containers (Deployment and StatefulSet workloads, all with digests) and a heartbeat; after a revocation the agent logged PERMISSION_DENIED, the 4 rows stayed and `stale_as_of` equalled `revoked_at`. The identity Secret shows `helm:Apply` and the agent's `Update` with its four keys. Token env and Secret removed afterwards. `mise run e2e`: 53 passed.
- 2026-12-09 -- Build review (unattended). The review model answered HTTP 429 twice, so the four layers ran on the session model. 28 findings: 18 patched, 3 deferred (DW-122 stream limits, DW-125 a re-runnable one-liner, new DW-126 retention of ended rows), 7 rejected; see the Review Triage Log. The step-03 child could not be re-engaged, so this session applied the patches.
- 2026-12-09 -- Review patches inside the ACs: the agent also reports running init (native sidecar) and ephemeral containers (AC 2 "running containers"; T6 named `containerStatuses` only); a connection without a client certificate is HTTP/1.1 only; a connection ends at its certificate's expiry; `REPORT_LIMIT` moved to `agent_proto::port`; `running/page.rs` split off; the enrollment Secret is named from `agent.fullname`; the README has an upgrade note for the renamed identity Secret.
- 2026-12-09 -- Verification after the review patches: `mise run check` exit 0 (all steps); `mise run check:test-db` 156 of 156; `cargo test -p armoury-agent` 18 of 18; `mise run e2e` 54 of 54 (the new Home flow included).
- 2026-12-09 -- Dev check after `mise run dev:migrate` (`/readyz` 200): an HTTP/2 client without a certificate is refused on the agent port (curl exit 16) while HTTP/1.1 enrol answers, so the deployment serves the patch. A new cluster's token on the dev agent (`kubectl set env`): enrolled, 4 rows (Deployment and StatefulSet workloads, all with digests) and a heartbeat. After the revocation: 4 rows stay, `stale_as_of` equals `revoked_at`, and the agent retries with backoff. The token env was removed afterwards; the cluster `build-check-3-2` stays revoked.
- 2026-12-09 -- Unattended: spec status `done` (Build complete); the high-risk loop runs `bmad-code-review` next. Linear: see the Implementation Notes.

## Review Triage Log

Build review layers (2026-12-09): Blind Hunter (B), Edge Case Hunter (E), Verification Gap (V), Acceptance Auditor (A). The review model `anthropic/claude-fable-5-2` answered HTTP 429 twice, so the layers ran on the session model.

| # | Finding (layers) | Verdict | Evidence | Route |
| --- | --- | --- | --- | --- |
| 1 | The reporter redials for ever after the identity task stopped (B, E, V) | medium | tokio 1.54.1 `wait_for_inner` tests the stale `Some` value before the closed flag, so `run` dials every 5 s to 5 min with a refused certificate. | patch: `has_changed().is_err()` waits; `report/tests.rs::a_stopped_identity_task_opens_no_stream` (fails without the fix) |
| 2 | An HTTP/2 connection without a certificate has no idle limit (B, E) | medium | `HEADER_TIMEOUT` is set on `http1()` only and ALPN offered `h2` to every client. | patch: no certificate means `http1_only`; HTTP/2 pings 60 s / 20 s (DW-122) |
| 3 | No limit on streams per connection or per cluster (B) | medium | hyper allows 200 streams per connection; each message locks the cluster row on the shared pool. Needs one stream per cluster, a rate rule of Story 3.3. | defer: DW-122 |
| 4 | Native sidecars and ephemeral containers are not reported (B, E) | medium | `running()` read `container_statuses` only; a `restartPolicy: Always` init container runs for the pod's life. Inside AC 2 ("the set of running containers"). | patch: init and ephemeral statuses; `watch/change_tests.rs::a_running_sidecar_or_debug_container_is_reported` |
| 5 | Owner stores keep whole ReplicaSets and Jobs under 256 Mi (B) | medium | `reflect` stored full objects (pod template, managed fields); only `ownerReferences` is read. | patch: `.modify` keeps name, namespace, UID, version and owners |
| 6 | The one-liner cannot run a second time; the address is not quoted (B) | medium | `helm install` with a fixed release is the frozen plan decision; an address with a space is not a `host:port` (quoting part: false). | defer: DW-125 |
| 7 | The one-liner shows `controlPlane.address=` with nothing while the address loads, fails or is unset (B, E, V, A) | medium | Both callers pass `address.data ?? ''`; the token shows one time. | patch: `<agent-port-address>` placeholder and a hint; `install.test.ts::an unknown address shows a placeholder ...` |
| 8 | The Secret rename has no upgrade path from Story 3.1 (B, E, A) | low | An upgraded agent reads the empty `-credentials` Secret and its spent token gets `TOKEN_USED`. No release carries Story 3.1 yet. | patch: README upgrade note |
| 9 | `agent.fullname` uses `contains "agent"`; the enrollment Secret uses the release name (B, A) | low | `contains` is the `helm create` convention (rejected); `armoury-agent-agent-enrollment` is real. | patch: enrollment Secret from `agent.fullname` (same name in the umbrella) |
| 10 | The 16 MiB limit is written in two binaries (B) | low | Two `16 << 20` constants; `agent_proto::port` holds the shared values. | patch: `port::REPORT_LIMIT` |
| 11 | Ended running rows grow without a limit (B) | medium | No `DELETE` grant and rows are never deleted (frozen); a minutely CronJob adds about 1,440 rows a day. | defer: DW-126 (Story 3.5) |
| 12 | A silent agent's rows are never stale (B) | false | Out of scope by intent: the spec's Never excludes `stale` states (Story 3.3). | reject |
| 13 | The removed proto field is not reserved (B) | low | `Heartbeat` lost `agent_id = 1` without `reserved`. | patch: `reserved 1; reserved "agent_id";` |
| 14 | The ClusterRole name is cut to 63 characters (B) | low | `trunc 63` on `<namespace>-<fullname>-workloads`; RBAC names allow 253. | patch: no `trunc` |
| 15 | `running.rs` is 304 lines (B, A) | low | Above the 300-line warning of AGENTS.md. | patch: `running/page.rs` |
| 16 | `okteto.yaml` repeats the agent port address (B) | low | Dev-only value; a rename shows at once in dev; the fix needs a new global value. | reject |
| 17 | The agent lives on if `watch::run` returns (E) | false | The owner and pod watchers use `default_backoff` and never end; `wait_until_ready` fails only when the writer drops. | reject |
| 18 | The backoff never resets after a healthy stream (E) | low | `failures` reset only on `Renewed`; after some failures every reconnect waited 5 min. | patch: reset after 60 s up |
| 19 | One oversized snapshot fails for ever (E) | false | The documented `ponytail:` ceiling of the Design Notes. | reject |
| 20 | A pod seen before its ReplicaSet flips workload later (E) | false | The matrix row "an owner not yet seen gives the direct owner" specifies it. | reject |
| 21 | `ended_at = now()` can precede `first_seen_at` across overlapping transactions (E) | low | The second transaction's `now()` is its start time, which can be before the first's commit; the CHECK then fails. | patch: `GREATEST(now(), c.first_seen_at)` |
| 22 | Pod changes after the first list are untested (V, A) | medium | No test drives `apply()` with `Apply` or `Delete`. | patch: `watch/change_tests.rs::a_change_after_the_first_list_updates_the_running_set` |
| 23 | A renewal reopening the stream is untested (V) | medium | No test reached `Ended::Renewed`. | patch: `until_ended`; `report/tests.rs::a_new_identity_ends_the_stream_and_a_stopped_identity_task_fails_it` |
| 24 | The Home "Install a cluster agent" flow is untested (V, A) | medium | `home.test.ts` and `surfaces.test.ts` check the button label only. | patch: `web/e2e/home.spec.ts::the empty Home names a cluster in place and shows its agent one-liner` |
| 25 | The 400 for a bad cursor or limit is untested over HTTP (V) | medium | Only `decode()` had a unit test. | patch: `agent_report_refusals.rs::a_bad_page_of_running_containers_is_refused` |
| 26 | An open stream outlives its certificate (V) | medium | The handshake checks expiry once; an HTTP/2 connection with pings could report after `not_after`, against architecture item 12. | patch: the connection ends at `not_after` (`listener.rs`) |
| 27 | The AC-to-test table maps AC 4, AC 6 and AC 7 loosely (A) | low | The fix edits this spec. | reject (the table results are written again below) |
| 28 | `install.test.ts` checks words, not rules (A) | low | Shared verbs pass a wrong rule. | patch: exact `<li>` lines |

## Implementation Notes

- Control plane: `agentgw/report.rs` (tonic service, peer from the connection, 16 MiB limit), `agentgw/running.rs` (+ `running/tests.rs`: SQL for snapshot/delta/heartbeat, keyset pages), `listener.rs` (ALPN `h2` + `http/1.1`, hyper-util auto builder, `/armoury.agent.v1.AgentReports/*` routed with `route_service` so `REQUEST_DEADLINE` never cuts a stream), `api.rs` (`listClusterContainers`), `instance/mod.rs` (`agent_address`), migration `0019_running_inventory.sql` and grants (no DELETE).
- Agent: `watch/` (ReplicaSet and Job reflectors first, then the Pod watcher; the running set on a `watch` channel), `report/` (`channel.rs`: tonic `Endpoint::connect_with_connector` over our own `tokio-rustls` with `identity::mutual`; `session` diffs the running set into deltas, heartbeat every 30 s; plain 5 s to 5 min backoff), `identity/secret.rs` merge patch.
- New pins: `tonic`, `tonic-prost` `=0.14.9` (codegen only; the agent adds `channel`), `tokio-stream =0.1.19`, `futures =0.3.34`; `hyper` gains `http2`, `hyper-util` gains `server-auto`. `agent-proto/build.rs` sets `build_transport(false)`.
- Verified: `mise run check` (all steps), `check:test-db` (155 of 155), `check:test-tasks` (100 of 100), `cargo test -p armoury-agent` (14), `mise run e2e` (53), `check:codeql` (no results). Not run: `web/e2e/agent.spec.ts` (`ci:e2e`); the Build review layers.
- Linear (2026-12-09): drift gate `plan --check` exit 0; INF-45 moved to In Review with an activity note (comment `a5b8f845`). The 12 task issues stay `pending`: `save_issue` answered HTTP 400 again (the workspace's free issue limit); Reconcile retries.

---
title: 'Story 3.2: Read-only agent reports running workloads'
type: 'feature'
created: '2026-12-09'
status: 'done'
baseline_commit: '84e5c1c1290700c026bb7790aef54be1bae31473'
route: 'dispatch'
risk: 'high'
code_review: 'passed'
test_review: 'changes-requested'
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
| 1 | `mise-tasks/check/chart-agent-rbac.test.mjs::{the agent reads only pods and their owners with list and watch, two cluster-scope installs never share a ClusterRole name, the agent writes only its own identity Secret, which the chart makes empty and keeps, a mirror image ref renders for an air-gapped install, the rules on screen are the rendered rules of the one-liner install, the one-liner on screen sets the values that the agent chart reads}`; `agent/src/identity/secret/tests.rs::{a_save_is_one_merge_patch_of_the_data, a_save_into_a_missing_secret_fails_and_creates_nothing}` | chart + unit (mocked kube) | after the test review fixes: `mise run check` exit 0 (chart tests included); `cargo test -p armoury-agent` 29 of 29 |
| 2 | `control-plane/tests/agent_report_refusals.rs::{a_report_without_a_valid_client_certificate_is_refused, a_malformed_or_oversized_report_writes_nothing}`; `control-plane/tests/agent_report_validity.rs::an_invalid_report_ends_its_stream_and_changes_no_row`; `control-plane/tests/agent_reports.rs::a_snapshot_and_deltas_update_the_running_inventory`; `control-plane/tests/agent_unresolved.rs::an_unresolved_container_is_kept`; `agent/src/watch/tests.rs::{owners_resolve_to_their_workload, a_container_without_a_digest_is_unresolved}`; `agent/src/watch/list_tests.rs::{a_mocked_api_lists_the_running_containers, cluster_scope_resolves_each_pod_to_the_workload_of_its_own_namespace}`; `agent/src/watch/change_tests.rs::{a_change_after_the_first_list_updates_the_running_set, a_running_sidecar_or_debug_container_is_reported}`; `agent/src/report/channel/tests.rs::{the_sni_is_the_dialled_host_and_a_missing_port_is_443, the_client_hello_names_the_dialled_host}` | served (gRPC client) + unit (mocked kube) | after the test review fixes: `mise run check:test-db` 157 of 157; `cargo test -p armoury-agent` 29 of 29 |
| 3 | `control-plane/tests/agent_reports.rs::a_snapshot_and_deltas_update_the_running_inventory`; `control-plane/tests/agent_heartbeats.rs::a_heartbeat_records_its_time`; `agent/src/report/tests.rs::{heartbeats_are_due_every_30_seconds, a_change_is_sent_as_a_delta_and_a_closed_stream_ends_the_session, a_new_identity_ends_the_stream_and_a_stopped_identity_task_fails_it, a_stopped_identity_task_opens_no_stream}`; `agent/src/report/renewal_tests.rs::a_renewed_identity_opens_a_new_stream_with_its_certificate`; `agent/src/identity/renewal/tests.rs::{a_renewed_identity_is_published_while_its_save_never_completes, each_new_identity_is_saved_after_it_is_published_and_a_stored_one_is_not_saved_again}` | served + unit | after the test review fixes: `check:test-db` 157 of 157, `cargo test -p armoury-agent` 29 of 29 |
| 4 | `control-plane/tests/agent_report_refusals.rs::{a_revoked_cluster_keeps_its_rows_stale_as_of_the_revocation, a_bad_page_of_running_containers_is_refused}`; `tests/roles.rs` (`listClusterContainers` admits auditor and above) | served | pass (`check:test-db` 157 of 157) |
| 5 | `agent-proto/tests/report_fields.rs::the_report_carries_only_locations_and_digests` | unit (descriptor) | pass (`cargo test -p agent-proto`) |
| 6 | `web/src/lib/clusters/install.test.ts` (the one-liner; the trust text and the rules with their reach before the command; the placeholder for an unknown address); `web/src/routes/(app)/settings/connections/clusters.test.ts` (the trust text and the rules show one time without a token, for each role); `home.test.ts`, `surfaces.test.ts` (two actions); `web/e2e/home.spec.ts::the empty Home names a cluster in place and shows its agent one-liner` (also the refused create and the focus); `control-plane/tests/instance.rs::the_instance_names_the_agent_address_of_the_one_liner`; `web/e2e/connections.spec.ts` (one-liner block, Copy, "Copied" for 2 s) | component + standalone + e2e | after the code review patches: `mise run check` exit 0 (Vitest 541 of 541); `mise run e2e` 54 of 54 against dev |
| 7 | `web/e2e/agent.spec.ts::an agent in its own namespace enrols and reports its workloads` (`ci:e2e`, disposable namespace, Role form of the agent's rules; the enrol half of DW-123, not renewal); the AC 2 mocked-kube unit tests | e2e (cluster) + unit | unit tests pass; `agent.spec.ts` refuses the dev namespace, so it runs first in `ci:e2e` at the close push; the same flow passed by hand on dev after the code review patches (Change Log) |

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

- 2026-12-09 -- Code review (unattended run, BMAD loop stage `review`, fresh session, review change `lrxstkwr` `fix(story-3.2): address code review findings`). Range `bebd479d..63d6d521`; see `### Review Findings`: 1 decision, 31 patches, 5 deferred (new DW-127, DW-128; more in DW-122 and DW-125), 10 rejected lines (16 findings).
- 2026-12-09 -- Unattended: the review target is the story range of the kickoff spec (CHECKPOINT of step 1). The diff has 7,380 lines, so the layers reviewed three file groups in this one run, without generated code, in place of follow-up runs.
- 2026-12-09 -- Unattended: the decision-needed finding (trust text before a token, the reach of each rule) took the recommended fix. "Apply every patch" was taken for the 31 patches. The `agent_address` exposure and the cluster-local default address are frozen plan decisions, so they went to the ledger (DW-128, DW-127).
- 2026-12-09 -- Review patches inside the ACs: the report stream sends the dialled host as SNI and dials port 443 for an address without a port; an absent identity Secret is a read error that is tried again (no token is spent), and each identity is published before its save (`identity/renewal.rs`); reported texts have length limits (253 bytes, 4,096 for an image) and a delta before the snapshot ends the stream with FAILED_PRECONDITION; report validation runs before the cluster row lock; `listClusterContainers` reads in one repeatable-read transaction; `Cluster::admits` holds the admission rule; owner resolution checks the API group; the agent watches only when an address is set; an empty `agent.watch.scope` refuses the render and the ClusterRole name is `<namespace>:<fullname>-workloads`; the trust text and the rules (each with its reach, new `scope` in `agent-rbac.json`) show before a token exists; the one-liner is built from `agent-install.json`, which the chart test renders; the command block has the paper fill and scrolls.
- 2026-12-09 -- Tests corrected with a reason: `an_unresolved_container_is_kept` moved unchanged to `tests/agent_unresolved.rs` (the 300-line rule); `a_mocked_api_lists_the_running_containers` moved to `agent/src/watch/list_tests.rs`; the oversized report is now 4,300 valid pods (one 17 MiB image would fail the new length limit first); the heartbeat test reads the database clock; `chart-agent.test.mjs` accepts only `get` and `patch` on the one Secret; `install.test.ts` rule lines end with their reach; `connections.spec.ts` polls the Copy label every 50 ms.
- 2026-12-09 -- Review note: a bare `cargo fmt` in a review patch run formatted `control-plane/src/httpapi/server/generated/`; `mise run gen:api` wrote it again and the `api` step of `mise run check` confirms that it matches `api/openapi.yaml`.
- 2026-12-09 -- Verification after the review patches: `mise run check` exit 0 (Rust 262 of 262, Vitest 541 of 541, `api` matches); `mise run check:test-db` 157 of 157; `mise run check:test-tasks` 102 of 102; `cargo test -p armoury-agent` 28 of 28; `mise run e2e` 54 of 54 against dev (the served build held the patch). Not run: `mise run check:codeql` and `web/e2e/agent.spec.ts` (both belong to the close stage). No CI run exists for this change: nothing is pushed.
- 2026-12-09 -- Dev check after `mise run dev:migrate` (exit 0, `/readyz` 200): `GET .../containers?namespace=%00` answers 400 with the new text, so the control plane serves the patch; the agent log shows `armoury_agent::identity::renewal`, so the agent image holds it. A new cluster `review-check-3-2` and its token on the dev agent (`kubectl set env`): "the agent enrolled", 4 rows (Deployment and StatefulSet workloads, all with digests, one `first_seen_at`) and a heartbeat 30 s later. After the revocation: 4 rows stay, `stale_as_of` equals `revoked_at` (`17:54:48.303149Z`), the heartbeat time stays, and the agent retries with backoff ("connection reset": the handshake refuses it). A refused connect during the control-plane restart logged its cause ("Connection refused (os error 111)"). Cleanup: the token env removed, the session deleted; the cluster stays revoked. The pending cluster `home-e2e-1796829470142` of an earlier Home e2e run was revoked too.
- 2026-12-09 -- Unattended: `code_review: 'passed'`: no required finding is open. Sprint status stays `review`; the loop runs the TEA test review next. Linear: no status change (INF-45 stays In Review; the 12 task issues stay pending for Reconcile). No push.

- 2026-12-09 -- TEA test review (fresh session, unattended run, BMAD loop stage `test-review`) in the new change `xqrqysyk` (`docs(story-3.2): record the TEA test review`). Seven read-only reviewers: four registry workers (determinism, isolation, maintainability, performance) and three AC auditors (control plane; agent, chart and protocol; web and e2e). Result: 76/100 (C, Request Changes), 1 registry HIGH, 10 MEDIUM, 4 LOW. The AC-to-test rows are true (each named test exists, runs and exercises its AC), but eight findings are open at medium or above; see `### Test Review Findings`. Report: `_bmad-output/test-artifacts/test-reviews/test-review-3-2-read-only-agent-reports-running-workloads.md`.
- 2026-12-09 -- Test review runs: `cargo test -p armoury-agent` 28 of 28; `cargo test -p agent-proto` 2 of 2; `node --test mise-tasks/check/chart*.test.mjs` 43 of 43; Vitest on the four story files 69 of 69. Mutation runs in a copy of the repository outside the synced folder (`/tmp/armoury-mut`, removed afterwards): six product changes that the ACs forbid leave the agent, protocol and chart tests green; two controls fail their test (report section "Mutation runs"). Not run in this stage: `mise run check:test-db` and the full `mise run check` (the Code Review runs of record are on the same product code, `cb9d92d5`); `web/e2e/agent.spec.ts` (it refuses the dev namespace).
- 2026-12-09 -- Dev check (`/readyz` and `/api/v1/readyz` 200): the control-plane Pod holds the same 242 source files as the workstation (`control-plane/src`, migrations, `agent-proto/src`, `proto`, `web/build`, `Cargo.lock`; equal SHA-256 sum), and `GET /api/v1/instance` names `armoury-agent-port.danielboothcloud.svc:8443`. `mise run e2e` 54 of 54 passed against `localhost:8080` (12.4 min), with `connections.spec.ts` (27.6 s) and the new Home test (5.1 s).
- 2026-12-09 -- Unattended: mode Create (the first option of the workflow menu); execution mode subagent. All seven reviewers ran on `anthropic/claude-fable-5-2`; no launch failed.
- 2026-12-09 -- Unattended: triage for the verdict. The registry HIGH (H2, the "Copied" time) counts as medium or above. The registry MEDIUM structure rows (M1, M2, M3, M4) count as low: they do not change whether a test can fail. Three auditor findings were lowered to low: the page size (pages are not an AC or matrix rule), the heartbeat call site (the constant is pinned) and the order of the rules on the real pages (the AC rule "before install" is covered by the test that shows them before a token exists). One was raised to medium: the agent's own row in `agent.spec.ts` (a random failure stops the close push). The worker's L1 row for a regex in `install.test.ts:63` has no deduction (it is not a DOM locator).
- 2026-12-09 -- Unattended: verdict `test_review: 'changes-requested'`; spec status `in-progress` so that Build fixes the tests. Sprint status stays `review`. No finding needs a product decision, so no new deferred entry; DW-123 has a progress line (its renewal half is not in `agent.spec.ts`). No push.
- 2026-12-09 -- Linear: drift gate `plan --check` exit 0; INF-45 moved from In Review to In Progress (open test findings) with its activity note (comment `85df877f`, marker `in-progress:test-review-xqrqysyk`), saved in the manifest. The 12 task issues stay pending for Reconcile.

- 2026-12-09 -- Build resumes for the test review (unattended run, BMAD loop stage `build`, new change `nymvntnl` `test(story-3.2): address test review findings`). `baseline_commit` is now the parent of this stage, `84e5c1c1` (the TEA test review change); the implementation stage's baseline was `51cb1fdd`. Sprint status stays `review` (later than `in-progress`).
- 2026-12-09 -- Unattended: Build fixes every open item of `### Test Review Findings`, the eight medium ones and the low ones, as ordinary test changes. A product change is allowed only where a test shows a defect; then fix the code, never the expectation. Check each item off and record the runs.
- 2026-12-09 -- Build (test review fixes): every item of `### Test Review Findings` is checked off with its change. No test showed a product defect, so no product code changed except the `every` parameter of `report::session` (low finding: the session reads `HEARTBEAT`). New test: `agent/src/report/renewal_tests.rs::a_renewed_identity_opens_a_new_stream_with_its_certificate`.
- 2026-12-09 -- Mutation runs after the fixes (each product change reverted; `jj diff` shows the product files unchanged): `if set.contains_key(&uid) == found.is_some()` and `owners.first()` in `agent/src/watch/mod.rs` fail `a_change_after_the_first_list_updates_the_running_set` and `owners_resolve_to_their_workload`; `Ended::Renewed => return` fails the new renewal test; `repeated string packages` on `RenewRequest` and a second `rpc` fail `the_report_carries_only_locations_and_digests`; a Role with `get`, `list`, `delete` on `secrets` under `{{- if .Values.enrollment.token }}` fails three chart tests; `SHOWN_MS = 1_600` in `CopyButton.svelte` fails `connections.spec.ts` against dev ("Copied" read "Copy" after 1,999 ms); `i.digest = c.digest` fails `a_snapshot_and_deltas_update_the_running_inventory` (`uid-debug` `(1, 1)`), and no digest comparison fails it too (the delta's new digest never shows).
- 2026-12-09 -- Test corrected with a reason: `a_malformed_or_oversized_report_writes_nothing` waits up to 120 s (`LARGE_WRITE`, new `Reports::finish_within`) for the stream of its valid 5 MiB report. Its 1,300 rows (about 10 MB of bound text, sent once for the UPDATE and once for the INSERT) reach the test database through `kubectl port-forward`; that step took about 30 s, the whole 30 s wait, so the unchanged test failed in the full run and once alone, and passed once alone. The 17 MiB refusal before it took under 1 s. Every assertion is unchanged.
- 2026-12-09 -- Verification after the test review fixes: `mise run check` exit 0 (Rust 263 of 263, Vitest 541 of 541, `api` matches); `mise run check:test-tasks` 102 of 102; `cargo test -p armoury-agent` 29 of 29; `cargo test -p agent-proto` pass; `node --test mise-tasks/check/chart*.test.mjs` 43 of 43. `mise run check:test-db`: 156 of 157, the one failure the 30 s wait of the oversize test above; after its fix, a filtered run of the same `test-db` script (`agent_report*`, `agent_heartbeats`, `agent_unresolved`, `roles`, `evidence_coverage`, `instance`) passed 12 of 13 with the oversize test green (122 s). Its one failure, `a_heartbeat_records_its_time` (one GET without an answer within the 30 s socket timeout while 13 served tests shared one port-forward), passed alone four times (31.8 s to 33.3 s) and in the full runs; no lock spans messages (each report is its own transaction, the list a READ ONLY repeatable-read read). The final tree: `mise run check:test-db` 157 of 157 (669.6 s). Dev (`/readyz` 200): `web/e2e/connections.spec.ts` passed against `localhost:8080` (23.2 s), on the served build before and after the `SHOWN_MS` mutation run. Not run: `web/e2e/agent.spec.ts` (it refuses the dev namespace; `ci:e2e` runs it at the close push), the full `mise run e2e` and `mise run check:codeql` (close stage).
- 2026-12-09 -- Build review layers on the test review fixes (all four on `anthropic/claude-fable-5-2`, no launch failed): 20 findings, 12 patched in this session (the step-03 child cannot be re-engaged), 8 rejected, none deferred; see the Review Triage Log rows 29 to 48. DW-122 has a corrected line.
- 2026-12-09 -- Test corrected with a reason (replaces the 120 s wait above): the valid 5 MiB report of `a_malformed_or_oversized_report_writes_nothing` now sends one pod UID 1,300 times, so the server decodes and checks the whole message but stores one row (`sightings` keeps the last). The test still shows that a report above tonic's 4 MiB default is accepted and stored; the 1,300-row write loaded the shared test database for about 30 s. `LARGE_WRITE` and `finish_within` are gone. Mutation runs: `owners.last()` and `controller != Some(false)` in `controller()` fail `owners_resolve_to_their_workload`; `identity-secret.yaml` under `if .Values.enrollment.token` fails the identity Secret chart test (each reverted).
- 2026-12-09 -- Verification after the review patches: `mise run check` exit 0 (Rust 263 of 263, Vitest 541 of 541, `api` matches); `mise run check:test-db` 157 of 157 (800 s; the oversize test 32.8 s, `a_heartbeat_records_its_time` passed); `cargo test -p armoury-agent` 29 of 29; `cargo test -p agent-proto` pass. Dev (`/readyz` 200): `web/e2e/connections.spec.ts` passed against `localhost:8080` (26.5 s) with the 10 s pause margin. The served product is unchanged by this stage (test files and the `session` signature only). Not run: `web/e2e/agent.spec.ts` (`ci:e2e` at the close push), the full `mise run e2e` and `mise run check:codeql` (close stage).
- 2026-12-09 -- Unattended: spec status `done` (Build complete); `code_review` stays `passed` and `test_review` stays `changes-requested`, so the loop runs the TEA test review again. Sprint status stays `review`. No push.
- 2026-12-09 -- Linear: drift gate `plan --check` exit 0; INF-45 moved from In Progress to In Review with its activity note (comment `5f4b81e9`, marker `in-review:nymvntnl`), saved in the manifest. The 12 task issues stay pending for Reconcile.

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

Build review layers after the test review fixes (2026-12-09), on `anthropic/claude-fable-5-2`; diff `84e5c1c1..@` (test changes, one product line). The step-03 child cannot be re-engaged, so this session applied the patches.

| # | Finding (layers) | Verdict | Evidence | Route |
| --- | --- | --- | --- | --- |
| 29 | The 5 MiB report writes 1,300 rows through the shared port-forward: a 120 s wait with little headroom, and a likely cause of the one heartbeat timeout (B, A) | medium | The Change Log records 30 s for that step and one `a_heartbeat_records_its_time` GET timeout in the same run. `sightings` keeps one row for each pod UID and container. | patch: the 5 MiB report repeats one pod UID (one row); `LARGE_WRITE` and `finish_within` removed; DW-122 line names the timeout |
| 30 | The NOTE states the port-forward as the measured cause (B) | low | No timing split exists. | patch: the NOTE went with #29; the DW-122 line says "not measured" |
| 31 | The new DW-122 line is labelled "Progress" though it is a new observation (B) | low | DW-122 uses "Also" for new observations. | patch: "Also" |
| 32 | The renewal test accepts a reconnect after the 5 s backoff (B, E) | low | `WITHIN` 10 s > `FIRST_RETRY` 5 s. | patch: the second connection within 3 s (`AT_ONCE < FIRST_RETRY`) |
| 33 | The TLS accept has no timeout, and the old connection is not shown to close (B, E) | low | `acceptor.accept(tcp)` outside `timeout`; `_open` never read. | patch: timeout on the accept; the first connection is open before the renewal (control) and closes after it |
| 34 | A new message, field or enum value outside the report passes if its name avoids the banned words (B, E) | low | `report_fields.rs` pinned only the report fields exactly. | patch: the exact `Message.field` set and the enum list of `armoury.agent.v1`; banned words over enum values too |
| 35 | The identity Secret is no longer checked in a render without a token (B, E, V) | medium | V's mutant (`identity-secret.yaml` under `if .Values.enrollment.token`) passed; the parent test failed it. | patch: the Secret test runs for no values and the one-liner values; the mutant now fails it |
| 36 | A leftover `install` alias; two loop messages without the value set (B) | low | `chart-agent-rbac.test.mjs`. | patch |
| 37 | `pauseAt(now + 1_000)` throws when more than 1 s passes before it (B, E) | low | Playwright refuses a pause time behind the page clock. | patch: 10 s margin; `connections.spec.ts` passed against dev |
| 38 | The removed `toBeVisible` lets a hidden filled block pass (E) | low | `toContainText` also matches hidden text. | patch: both checks |
| 39 | The `not_controller` doc contradicts its use; the fallback to the first owner is half pinned (B, E) | low | `owners.last()` and `controller != Some(false)` passed the table. | patch: `flagged(kind, name, Option<bool>)`; two cases; both mutants fail |
| 40 | The page size 2 is written three times (B) | low | `blackbox/running.rs`. | patch: `PAGE` |
| 41 | The spec frontmatter and the last Change Log line disagree on the status (B, V, A) | low | The fix edits this spec. | reject (the Change Log is corrected at step 5) |
| 42 | The AC-to-test results of rows 1 to 3 are from before this change; Tasks line DW-123 "settled" (B, V, A, E) | low | The fix edits this spec. | reject (the results are written again at step 5) |
| 43 | The privilege check belongs in `tests/grants.rs` (B) | low | The check fails when the right exists; placement only. | reject |
| 44 | `agent.spec.ts` has not run in its new form (B, A) | low | It refuses the dev namespace by design; `ci:e2e` runs it at the close push. | reject (known; close stage) |
| 45 | The sign-in request is still before the `try`; the sign-out result is not read (B, A) | low | Nothing exists to clean before the sign-in; a sign-out with no session is harmless. | reject |
| 46 | No test shrinks a pod (B) | low | The change test compares whole pods; a new digest and a new container already fail the equality mutant. | reject |
| 47 | A delta with an unchanged container is not pinned (E) | low | Snapshot and delta share `running::apply`; `uid-debug` `(1, 0)` pins an unchanged row. | reject |
| 48 | The protocol test opens only `agent.proto` (V) | low | One proto file exists and `build.rs` names it. | reject |

## Implementation Notes

- Control plane: `agentgw/report.rs` (tonic service, peer from the connection, 16 MiB limit), `agentgw/running.rs` (+ `running/tests.rs`: SQL for snapshot/delta/heartbeat, keyset pages), `listener.rs` (ALPN `h2` + `http/1.1`, hyper-util auto builder, `/armoury.agent.v1.AgentReports/*` routed with `route_service` so `REQUEST_DEADLINE` never cuts a stream), `api.rs` (`listClusterContainers`), `instance/mod.rs` (`agent_address`), migration `0019_running_inventory.sql` and grants (no DELETE).
- Agent: `watch/` (ReplicaSet and Job reflectors first, then the Pod watcher; the running set on a `watch` channel), `report/` (`channel.rs`: tonic `Endpoint::connect_with_connector` over our own `tokio-rustls` with `identity::mutual`; `session` diffs the running set into deltas, heartbeat every 30 s; plain 5 s to 5 min backoff), `identity/secret.rs` merge patch.
- New pins: `tonic`, `tonic-prost` `=0.14.9` (codegen only; the agent adds `channel`), `tokio-stream =0.1.19`, `futures =0.3.34`; `hyper` gains `http2`, `hyper-util` gains `server-auto`. `agent-proto/build.rs` sets `build_transport(false)`.
- Verified: `mise run check` (all steps), `check:test-db` (155 of 155), `check:test-tasks` (100 of 100), `cargo test -p armoury-agent` (14), `mise run e2e` (53), `check:codeql` (no results). Not run: `web/e2e/agent.spec.ts` (`ci:e2e`); the Build review layers.
- Linear (2026-12-09): drift gate `plan --check` exit 0; INF-45 moved to In Review with an activity note (comment `a5b8f845`). The 12 task issues stay `pending`: `save_issue` answered HTTP 400 again (the workspace's free issue limit); Reconcile retries.

### Review Findings

Code review (`bmad-code-review`, fresh session, 2026-12-09). Range: `bebd479d..63d6d521` (plan `lnyoqlxx`, ATDD `ztrvmrvq`, implementation `xusvlqys`), 96 files. The four layers ran on three file groups (control plane and protocol; agent and chart; web), without generated code: Blind Hunter (B), Edge Case Hunter (E), Verification Gap (V), Acceptance Auditor (A). No layer failed. Fixes are in the review change `lrxstkwr`. Unattended: the decision took the recommended fix and every patch was applied; all 32 are checked off.

Decision-needed:

- [x] [Review][Decision] The trust posture shows only after a token exists, and the rule lines do not say their reach (B, A; medium) — the diff removed the read-only sentence from the Cluster agents summary, so an admin who opens Settings → Connections reads no trust text until a cluster and a single-use token exist (AC 6, UX-DR28). "list, watch on pods" does not say that the read is cluster-wide. Unattended: take the recommended fix (the trust line always shows in the panel; each rule line names its reach). [web/src/routes/(app)/settings/connections/Clusters.svelte:71, web/src/lib/clusters/agent-rbac.json]

Patch:

- [x] [Review][Patch] The report stream sends the fixed server name as SNI, so the chart's TLS-passthrough Ingress cannot route it; an address without a port enrols but never reports (B, E; medium) [agent/src/report/channel.rs:32-41]
- [x] [Review][Patch] A missing identity Secret spends the single-use token, and an identity is published only after its save (B, E; medium) [agent/src/identity/secret.rs:36, agent/src/identity/mod.rs:92-128]
- [x] [Review][Patch] Reported texts have no length limit, and a pod without containers skips the NUL check (B, E; medium) [control-plane/src/agentgw/running.rs:36-53]
- [x] [Review][Patch] A delta before the snapshot is accepted, against the protocol rule (B, E; medium) [control-plane/src/agentgw/report.rs:81-93]
- [x] [Review][Patch] The refusal tests pass on any closed connection; the handler's UNAUTHENTICATED and PERMISSION_DENIED are never asserted; a report without a kind, a pod without a UID and a NUL text have no served test (B, V; medium) [control-plane/tests/agent_report_refusals.rs:64-77,180,194]
- [x] [Review][Patch] No test reads the first cluster's rows after a second cluster writes (V; medium) [control-plane/tests/agent_reports.rs:142]
- [x] [Review][Patch] No open stream of an earlier generation reaches the write-time check (V; medium) [control-plane/src/agentgw/report.rs:114]
- [x] [Review][Patch] The 16 MiB limit is tested only from above (V, A; medium) [control-plane/tests/agent_report_refusals.rs:183]
- [x] [Review][Patch] The heartbeat test compares the local clock with the database clock (B, E, V; medium) [control-plane/tests/agent_heartbeats.rs:26-40]
- [x] [Review][Patch] The default cluster scope (`Api::all`) runs in no test, and the ClusterRoleBinding subject namespace is not asserted (B, V; medium) [agent/src/watch/tests.rs:195, mise-tasks/check/chart-agent-rbac.test.mjs:32]
- [x] [Review][Patch] No test shows that the identity write is a merge patch and never a create (B, A; medium) [agent/src/identity/secret.rs:43]
- [x] [Review][Patch] No test observes a renewed identity on the reporter's channel (V; medium) [agent/src/identity/mod.rs:116]
- [x] [Review][Patch] A second full list after a watch failure is not exercised (V; medium) [agent/src/watch/change_tests.rs:75]
- [x] [Review][Patch] The one-liner's `--set` keys are never rendered against the agent chart (V; medium) [web/src/lib/clusters/install.ts:13, mise-tasks/check/chart-agent-rbac.test.mjs:97]
- [x] [Review][Patch] `home.spec.ts` leaves a pending cluster with a live token on each run, and the refused create has no test (B, E, V, A; medium) [web/e2e/home.spec.ts:161-184]
- [x] [Review][Patch] `listClusterContainers` reads without one snapshot; a NUL namespace blames the cursor; NUL cursor texts, `id` 0 and `first_seen_at` of the answer are not tested (B, E, V; low) [control-plane/src/agentgw/running/page.rs:57-70]
- [x] [Review][Patch] Report validation runs under the cluster row lock, and a failed report logs no cluster (B; low) [control-plane/src/agentgw/report.rs:44,104-130]
- [x] [Review][Patch] The admission rule is written in three places (B; low) [control-plane/src/agentgw/report.rs:115, control-plane/src/agentgw/enrol.rs:197]
- [x] [Review][Patch] `agentgw/api.rs` has 316 lines (B, A; low) [control-plane/src/agentgw/api.rs]
- [x] [Review][Patch] A failed connect logs "transport error" without its cause (B; low) [agent/src/report/channel.rs:21]
- [x] [Review][Patch] The agent watches the cluster when no address is set, and `main.rs` parses the watch setting (B, E; low) [agent/src/main.rs:37-48]
- [x] [Review][Patch] Owner resolution matches the kind without the API group (B; low) [agent/src/watch/mod.rs:45-53]
- [x] [Review][Patch] The `slim` comment is wrong, and each pod change copies the running set without a named ceiling (B; low) [agent/src/watch/mod.rs:227,247]
- [x] [Review][Patch] An empty `agent.watch.scope` renders the ClusterRole, and two installs can share one ClusterRole name (B, E; low) [charts/armoury/charts/agent/templates/_helpers.tpl:41,52]
- [x] [Review][Patch] A Story 3.1 chart test still accepts `create` and `update` on Secrets (B; low) [mise-tasks/check/chart-agent.test.mjs:66-73]
- [x] [Review][Patch] The README does not name the cluster-scoped objects of the default install or the kept identity Secret after an uninstall (B; low) [charts/armoury/README.md:52]
- [x] [Review][Patch] The architecture list runs 9, 13, 14, 10, 11, 12 (B; low) [_bmad-output/planning-artifacts/architecture.md:258-262]
- [x] [Review][Patch] The Home install flow drops the focus to the body two times (B; low) [web/src/routes/(app)/InstallAgent.svelte:36-83]
- [x] [Review][Patch] The command block has no `paper` fill and wraps; UX-DR42 asks for a horizontal scroll (B; low) [web/src/lib/clusters/AgentInstall.svelte:38]
- [x] [Review][Patch] `agent.spec.ts` reads the heartbeat one time, does not assert the session and copies API shapes by hand (B, E; low) [web/e2e/agent.spec.ts:26-39,53,136]
- [x] [Review][Patch] The "Copied for 2 s" check ends about 0.1 s below its 3 s ceiling (B; low) [web/e2e/connections.spec.ts:95-100]

Defer:

- [x] [Review][Defer] The default agent address is cluster-local, ignores the Ingress host, and the screen does not say so (B, E; medium) [charts/armoury/charts/control-plane/templates/_helpers.tpl:34] — deferred: the empty default is a frozen plan decision; DW-127
- [x] [Review][Defer] `GET /api/v1/instance` needs no session and now names the agent address (B, A; low) [api/openapi.yaml:91] — deferred: the endpoint is a frozen plan decision; DW-128
- [x] [Review][Defer] The token alone cannot be copied, which the bundled agent and "New token" need (B, E; medium) [web/src/routes/(app)/settings/connections/EnrollmentToken.svelte:14] — deferred: T10 replaced the token block by plan; DW-125
- [x] [Review][Defer] A silent connection with a certificate has no header timeout before its first request (E; low) [control-plane/src/agentgw/listener.rs:139-153] — deferred: DW-122 (Story 3.3 connection rules)
- [x] [Review][Defer] The backoff reset after a healthy stream has no test (V; low) [agent/src/report/mod.rs:64-71] — deferred: Story 3.3 reworks the backoff; DW-122

Already in the ledger, no new entry: the registry one-liner on the empty Home (A; DW-107, DW-67); the Role form of the AC 7 test (A; DW-67); the `SILENCE_LIMIT`, HTTP/1.1-only and certificate-expiry limits have no served test (V, A; DW-122). `web/e2e/agent.spec.ts` refuses every namespace except `armoury-ci-*` and `pr-<n>`, so it runs first in `ci:e2e` at the close push (A, E); DW-123 stays open until that run is green.

Rejected:

- low — a workload-only change ends the row and opens a new one (B): a row is one sighting as reported, and the matrix specifies the direct owner for an owner not yet seen.
- low — a client without a certificate that offers `h2` first gets a protocol error (E): the agent's enrol client offers `http/1.1` only (`reqwest` without `http2`); no other client is supported.
- low — the default page size of 100 is not pinned (V): pages are correct at any default; the fix needs 101 seeded rows.
- low — static pods report the workload `Node/<name>` (B): the direct-owner rule of the matrix.
- false — the reporter loops for ever if the watch task ends (V): `watcher().default_backoff()` never ends and the owner writers are never dropped (Build review #17).
- low — the cursor code and the instance loader each have a third copy (B): no caller diverges today; the fix changes two other capabilities.
- low — `agent_address` may be empty and is not validated at the start (B): the chart always sets it and the install block shows a placeholder for an empty value.
- low — the `noAddress` text names a wrong cause while the address loads or fails (B): the text still tells the admin what to put in the command; the fix adds a state to two callers.
- low — a cleanup error in `agent.spec.ts` replaces the first failure (E); the Home form gives no link to "New token" after a 409 (E); the copy label can name a new value during a pending clipboard write (E); a second click inside the 2 s has no test (V).
- spec edit — the Implementation Notes and the AC-to-test rows are stale (A): the fix edits this spec; the table results are written again after the review patches.

### Test Review Findings

TEA test review (fresh session, unattended, 2026-12-09) of the story's tests in the range `bebd479d` to `lrxstkwr` (`cb9d92d5`); report `_bmad-output/test-artifacts/test-reviews/test-review-3-2-read-only-agent-reports-running-workloads.md` (76/100, C, Request Changes). Every test that the `## AC-to-test` table names exists, the runner reaches it, and it exercises its AC. Every rule of the Always list has a test that can fail. Eight findings are open at medium or above, so Build fixes them as ordinary test changes. "Proven" means a mutation run in a copy of the repository: the named tests stay green with the product change.

Medium (required):

- [x] [TestReview][Fix] A digest-only change of a container has no test: the delta changes the image and the digest of `app` together, so `AND i.digest IS NOT DISTINCT FROM c.digest` (`running.rs:140`) can go and the inventory keeps a digest that does not run. Fix: in `changed`, keep the `app` image and change only its digest; give `proxy` a new image with its old digest; update `after_delta` (medium, AC 2 and AC 3, matrix "Pod change") [control-plane/tests/agent_reports.rs:175] — Build: `app` keeps `web:1.4` on a new digest, `proxy` gets `proxy:2.1` on its old digest; the test asserts `uid-web` `(2, 2)` after the delta.
- [x] [TestReview][Fix] No unresolved container is reported two times, so `IS NOT DISTINCT FROM` can become `=` (`running.rs:140`): each snapshot then ends and opens every unresolved row again. Fix: make the `shell` container of `debug_pod` unresolved, or add an unresolved container to `kept` in `agent_report_validity.rs:37` (medium, AC 2, matrix "Snapshot again") [control-plane/tests/agent_reports.rs:73] — Build: the `shell` container of `debug_pod` is unresolved; the second snapshot keeps its one open row (`(1, 0)`) and its `first_seen_at`.
- [x] [TestReview][Fix] No test applies a listed pod with other containers. Proven: `if set.contains_key(&uid) == found.is_some()` (`watch/mod.rs:230`) passes 28 of 28, so a container on a new digest sends no delta. Fix: after the `Apply(b)` step, apply `b` with another `imageID` or a second container and assert the published containers (medium, AC 2, matrix "Pod change") [agent/src/watch/change_tests.rs:85] — Build: after `Apply(b)` the test applies `b` on a new digest, then with a second container, and asserts the published containers with their digests; the mutation now fails it.
- [x] [TestReview][Fix] No test shows that a renewed identity opens a new stream. Proven: `Ended::Renewed => return` (`report/mod.rs:60`) passes 28 of 28, so the agent can stop its reports at the first renewal. Fix: one `run`-level test that sends a second identity and sees a second connection with the second certificate (an in-process acceptor, or a connect function passed into `run`) (medium, AC 3, T7) [agent/src/report/tests.rs:112] — Build: `agent/src/report/renewal_tests.rs::a_renewed_identity_opens_a_new_stream_with_its_certificate` (an in-process TLS acceptor reads the client certificate of each connection); `Ended::Renewed => return` now fails it.
- [x] [TestReview][Fix] The protocol test reads only the messages of `AgentReports.Report`. Proven: `repeated string packages` on `RenewRequest`, and a second call `rpc Sboms` with an `Sbom` message, both pass. Fix: assert the services `[AgentReports]` and the methods `[Report]` exactly, and run the banned-word loop over every message of `armoury.agent.v1` (medium, AC 5) [agent-proto/tests/report_fields.rs:36] — Build: the package has exactly the service `AgentReports` with the one method `Report`, and the banned words run over every message and field of `armoury.agent.v1`; both mutations now fail it.
- [x] [TestReview][Fix] The exact-rule checks never render the values that the one-liner sets. Proven: a Role and RoleBinding with `get`, `list`, `delete` on `secrets` under `{{- if .Values.enrollment.token }}` passes 43 of 43. Fix: pass `install.values.address` and `install.values.token` to `agentAlone` at line 122, and run the two scope checks with `agent.enrollment.token` and `agent.controlPlane.address` set (medium, AC 1, NFR9) [mise-tasks/check/chart-agent-rbac.test.mjs:122] — Build: the scope checks run with no values and with the one-liner values (from `agent-install.json`), and the Secret and on-screen checks render the one-liner values; the conditional Role mutant now fails three tests.
- [x] [TestReview][Fix] The 2 s of "Copied" is measured with `Date.now()` and accepted from 1.5 s to 3.0 s: a loaded runner fails it at random, and a reset at 1.6 s passes. Fix: `page.clock.install()` before the click, `fastForward(1_999)` keeps "Copied", `fastForward(1)` gives "Copy" (medium, AC 6; registry H2) [web/e2e/connections.spec.ts:96] — Build: `page.clock.install()` before the page loads, `pauseAt` before the click, `runFor(1_999)` keeps "Copied", `runFor(1)` gives "Copy", then `resume()`; a 1.6 s reset in `CopyButton.svelte` failed it against dev.
- [x] [TestReview][Fix] The agent's own row is asserted on an answer whose poll waited only for the control-plane row and a heartbeat; the first heartbeat is sent at once, and the agent's own Pod can arrive in a later delta. The spec runs first at the close push. Fix: add the own row to the polled value (medium, AC 7) [web/e2e/agent.spec.ts:157] — Build: the poll waits for the control-plane row, the heartbeat and the agent's own row together.

Low (optional, each is one small change):

- [x] [TestReview][Fix] `Server::running` asks for `limit=2` and never checks the page size, so a dropped `LIMIT` passes. Fix: an error when `items.len() > 2` (low, T5) [control-plane/tests/blackbox/running.rs:138] — Build: an error when a page holds more than 2 rows.
- [x] [TestReview][Fix] Proven: `HEARTBEAT * 10` at the one production call site passes (`report/mod.rs:91`); the constant is pinned. Fix: remove the `every` parameter of `session` (low, AC 3) [agent/src/report/tests.rs:46] — Build: `session` has no `every` parameter; it reads `HEARTBEAT`.
- [x] [TestReview][Fix] Proven: `owners.first()` in `controller()` passes. Fix: two table cases (a non-controller owner first; one owner without the flag) (low, AC 2) [agent/src/watch/tests.rs:24] — Build: two cases: a non-controller owner before the controller, and one owner without the flag; `owners.first()` now fails it.
- [x] [TestReview][Fix] "No heartbeat yet" does not wait for the snapshot, so it cannot fail. Fix: wait for one row first, or delete it (low, AC 3) [control-plane/tests/agent_heartbeats.rs:28] — Build: the snapshot holds one pod, and the test waits for its row before it asserts no heartbeat.
- [x] [TestReview][Fix] The ended count of `uid-web` after the second snapshot is not asserted (`(0, 3)`); no test pins the absent `DELETE` right on `agentgw.containers` (low, Always "never deleted") [control-plane/tests/agent_reports.rs:236] — Build: `uid-web` is `(0, 4)` after the second snapshot; the application login holds neither `DELETE` nor `TRUNCATE` on `agentgw.containers`.
- [x] [TestReview][Fix] The test says that the last duplicate wins but asserts only the count (low) [control-plane/src/agentgw/running/tests.rs:66] — Build: the test asserts that the one row has the last digest.
- [x] [TestReview][Fix] `aggregationRule` on the agent ClusterRole is not read. Fix: `assert.equal(role.aggregationRule, undefined)` in `rulesOf` (low, AC 1) [mise-tasks/check/chart-agent-rbac.test.mjs:54] — Build: `rulesOf` asserts no `aggregationRule`.
- [x] [TestReview][Fix] The positive control has the same 500 ms real-time window as the negative case. Fix: 10 s for the control (low) [agent/src/report/tests.rs:158] — Build: the control waits 10 s, the negative case 500 ms.
- [x] [TestReview][Fix] The one-shot `textContent()` follows a `toBeVisible()` that the placeholder form also satisfies. Fix: `await expect(command).toContainText(filled)` first (low; registry M1) [web/e2e/connections.spec.ts:87] — Build: `toContainText(filled)` before the one read.
- [x] [TestReview][Fix] The sign-in is before the `try`, and the revoke and sign-out in `finally` are not guarded (low) [web/e2e/agent.spec.ts:39] — Build: the sign-in and the cluster creation are inside the `try`; the revoke runs only when a cluster exists, and the revoke and the sign-out each only warn.
- [x] [TestReview][Fix] Row 7 and the header of `agent.spec.ts` say that the test settles DW-123; the renewal half of DW-123 is not in it. Fix: say "the enrol half", or add a renewal check (low) [this spec, `## AC-to-test`] — Build: the header of `agent.spec.ts` and row 7 say "the enrol half of DW-123"; DW-123 has a progress line.
- [x] [TestReview][Note] The order "rules before the command" is asserted on a form of `AgentInstall` that no page renders (`install.test.ts:46`); `agent.spec.ts` reads the Role form from an environment variable and sees no delta. Registry structure rows, triaged low: M3 at `agent_reports.rs:34`, `agent_report_refusals.rs:60` and `:205`, `connections.spec.ts:82`; M4 at `chart-agent-rbac.test.mjs:61`, `install.test.ts:24`, `home.spec.ts:165`, `clusters.test.ts:118`; M2 at `clusters.test.ts:131`; L6 at `running/tests.rs:138`, `agent_report_refusals.rs:267`; L1 at `home.spec.ts:214`, `connections.spec.ts:85`. Optional. — Build: noted; the optional structure rows are not changed.

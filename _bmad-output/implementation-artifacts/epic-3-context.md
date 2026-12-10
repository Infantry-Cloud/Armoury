# Epic 3 Context: Running inventory from read-only cluster agents

<!-- Compiled from planning artifacts. Edit freely. Regenerate with compile-epic-context if planning docs change. -->

## Goal

A SecOps engineer installs a read-only cluster agent with a second `helm install` one-liner. The agent reports what runs in each cluster, and the control plane links running workloads to registry artifacts by digest. Software then splits into Deployed and Not deployed, so "is this running anywhere?" has an answer for every artifact. Disconnected agents and running digests that match no connected source show up as honest coverage gaps, not silent undercounts. The epic finishes the runtime side of install-to-posture (minute 29). It has to work in locked-down, proxied and air-gapped networks without cluster-admin rights. Stories 3.1 to 3.4 (enrollment, reporting, reconnect and long-poll) are done. Stories 3.5 (reconciliation) and 3.6 (runtime coverage and minute 29) remain.

## Stories

- Story 3.1: Agent enrollment and mTLS identity
- Story 3.2: Read-only agent reports running workloads
- Story 3.3: Reconnect by stateless re-derive, without storms
- Story 3.4: HTTPS long-poll fallback for locked-down networks
- Story 3.5: Shipped-vs-running reconciliation
- Story 3.6: Runtime coverage on Home and Software, and minute 29 with the agent

## Requirements & Constraints

- **Live running inventory:** the agent records running image digests by cluster, namespace, workload (owner kind and name) and container. If a digest can't be resolved, the container is reported with its image reference and an `unresolved` flag. It is never dropped.
- **Reconciliation:** artifacts and running records are linked by image digest, never by tag. Each artifact exposes its running locations with first-seen and last-seen times. Past locations stay queryable with their end times.
- **Unmatched digests:** a running digest that matches no artifact from any connected source is recorded as `unmatched` with its image reference and location. It is counted for coverage. Typical causes are an unconnected registry, a mirror digest, a mutable tag or a third-party sidecar.
- **Honest degradation:** stale or disconnected agents and unmatched digests appear in the posture API, Home and Software. Runtime data is marked "as of" a time and never removed. The fleet view must never need a caveat that the UI doesn't already show.
- **Agent footprint:** on workloads the agent may only get, list and watch, and it never has cluster-admin. A chart test fails if another verb or resource is added. Its only write is one Secret of its own. The image and registry are configurable so air-gapped installs can pull from a mirror.
- **Server-side evaluation:** the agent sends only digests and workload locations. It never generates SBOMs or findings.
- **Outbound only:** the agent opens every connection, so production clusters need no inbound access.
- **Resilience:** recovery after a restart or a network break must not cause drift or a reconnect storm. With ten clusters reconnecting at once, API p95 must stay below 1 s.
- **Time to value:** the minute-29 install-to-posture script gets an agent `helm install` step. Within the 30-minute gate, Home and Software must show deployed software and runtime coverage, and the timing is recorded.
- **Evidence:** enrollment, renewal and revocation each append a ledger entry. No entry contains a token, token hash or key.
- **Settings:** thresholds and modes are Helm values with working defaults.

## Technical Decisions

- **Agent port and contract:** agents use their own control-plane port, separate from UI/API port 8080.
  - The control plane ends mTLS itself with `rustls` and serves `h2` and `http/1.1` on that one port.
  - An ingress that ends TLS is not supported. A TLS-inspecting proxy must exempt the agent port.
  - `proto/agent/v1` is the only agent↔control-plane contract. The agent crate depends on nothing in `control-plane`.
- **Identity:**
  - A built-in ECDSA P-256 CA is sealed under the master key.
  - Enrollment uses a single-use token. Only its hash is stored, and the token pins the CA fingerprint.
  - The agent receives a client certificate whose URI SAN is `urn:armoury:cluster:<uuid>:<generation>`. It lasts 30 days by default and renews at half its lifetime.
  - Revocation or re-enrollment raises the generation. The listener checks the cluster row on every request, so no CRL is needed.
  - The cluster always comes from the client certificate, never from a message body.
- **Reporting:** each `AgentReports.Report` stream sends a snapshot first, then deltas, then a heartbeat every 30 s.
  - `agentgw.containers` keeps one open row per cluster, pod UID and container. A row that stops running gets `ended_at` and is never deleted.
  - `agentgw.heartbeats` holds the last heartbeat and its transport (`grpc` or `long_poll`).
  - Every write locks the cluster row and checks its state and generation.
- **Watch scope:** the agent watches `pods`, `apps/replicasets` and `batch/jobs`. Owner chains run Deployment → ReplicaSet and CronJob → Job. `agent.watch.scope` is `cluster` (ClusterRole, the default) or `namespace` (Role).
- **Recovery:**
  - **Stateless re-derive:** each new stream or session opens with a snapshot from a fresh pod list. The agent keeps no buffer.
  - **Reconnect timing:** equal jitter from 5 s, doubling up to 5 min.
  - **Bounds:** at most 2 snapshot reconciliations at once, 256 connections and 8 HTTP/2 streams per connection.
  - **Newest wins:** a cluster's newest stream or session wins.
  - **Shutdown:** the port drains within 10 s.
- **Cluster state:** each cluster is `reporting`, `stale` (after `staleAfter`, default 5 min) or `disconnected` (after `disconnectedAfter`, default 60 min, or before its first heartbeat).
  - State is derived at query time from heartbeats and the database clock. It is never stored.
  - Rows read stale as of the last heartbeat, or as of the revocation time for a revoked cluster.
- **Transports:**
  - **Long-poll fallback:** `POST /agent/v1/reports` on the same port and identity carries the same messages in sessions. Both transports store through one path.
  - **Selection:** `agent.transport` is `auto` (the default: gRPC first, long-poll when gRPC fails), `grpc` or `long-poll`.
  - **Proxy:** `agent.proxy.url` tunnels all traffic with `CONNECT`.
  - **Operator CA:** the control plane may present an operator CA chain (`control-plane.agentPort.tls.secretName`), and the agent then trusts it through `agent.controlPlane.caBundle`.
- **Reconciliation storage:** links and unmatched records live only in relational tables. Story 6.1 later projects them into the AGE graph.
- **API contract:** every answer-bearing response carries `provenance`.
  - `provenance.coverage` includes the unmatched and runtime counts.
  - `caveats[]` is added when runtime data is partial.
  - API shapes come from `api/openapi.yaml` (`mise run gen:api`).
- **Testing:** agent unit tests use a mocked kube client. An integration test runs in a temporary Okteto namespace with the agent's own read-only role and asserts only on workloads in that namespace.

## UX & Interaction Patterns

- **Software list:**
  - **Summary:** "N deployed, M not deployed".
  - **Groups:** **Deployed N** (line 2: "prod-eu-west · 4 copies") and **Not deployed N** (line 2: "Last deployed 12 days ago" or "Never deployed"). A dashed rule sits above the Not deployed band.
  - **Hint:** the Not deployed hint "Not seen running in any connected cluster." shows on hover and on focus.
  - **Wording:** never use "Undeployed" or "running / shipped".
- **Software detail:** the Info panel shows Runs in and Copies. **Where it runs** lists each copy as a path such as "prod-eu-west/payments". It replaces the "No cluster agent connected" message.
- **Freshness strip:** shows "N clusters reporting". A disconnected cluster's data reads "as of 14:02" in amber with a clock, never by colour alone. Each cluster's last heartbeat and transport are in Settings → Connections.
- **Gap rows:** gap rows for disconnected agents and unmatched digests are plain, untinted and not dismissible, and each links to its cause. The proposed copy, "37 running fingerprints we can't match to any connected source", is still to be confirmed with UX.
- **Agent install:** Settings → Connections is admin only and is already built. It shows the one-liner, the trust posture and the exact RBAC rules. The empty Home offers exactly two setup actions.
- **Copy:** UI copy is in British English.

## Cross-Story Dependencies

- **Done:** Stories 3.1 to 3.4 provide the identity, `agentgw.containers`, the heartbeats, the derived cluster states and both transports.
- **3.5 needs two inputs:** the running records from 3.2 and 3.3, and the registry artifacts and Software list and detail from Epic 2 (Stories 2.2 and 2.11).
- **3.6 depends on 3.3 and 3.5:** it uses the states from 3.3 and the links and unmatched counts from 3.5. It extends the Epic 2 posture API and gap rows (Stories 2.9 and 2.10) and the Story 2.12 minute-29 script in `perf/minute-29/`.
- **Later epics:** Epic 6 projects the links into the AGE graph and uses Deployed / Not deployed in Exposure. Epic 8 alerts on agent health.

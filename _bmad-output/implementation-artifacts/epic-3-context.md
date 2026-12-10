# Epic 3 Context: Running inventory from read-only cluster agents

<!-- Compiled from planning artifacts. Edit freely. Regenerate with compile-epic-context if planning docs change. -->

## Goal

A SecOps engineer installs a read-only cluster agent with a second `helm install` one-liner. The agent reports what runs in each cluster, and the control plane links running workloads to registry artifacts by digest. Software then splits into Deployed and Not deployed, so "is this running anywhere?" has an answer for every artifact. Disconnected agents and running digests that match no connected source show up as honest coverage gaps, never as silent undercounts. The epic completes the runtime side of install-to-posture (minute 29). It must work in locked-down, proxied and air-gapped networks without cluster-admin. Stories 3.1 to 3.5 are done. Story 3.6 (runtime coverage on Home and Software, and minute 29 with the agent) remains.

## Stories

- Story 3.1: Agent enrollment and mTLS identity
- Story 3.2: Read-only agent reports running workloads
- Story 3.3: Reconnect by stateless re-derive, without storms
- Story 3.4: HTTPS long-poll fallback for locked-down networks
- Story 3.5: Shipped-vs-running reconciliation
- Story 3.6: Runtime coverage on Home and Software, and minute 29 with the agent

## Requirements & Constraints

- **Live running inventory:** running image digests are recorded by cluster, namespace, workload (owner kind and name) and container. A container whose digest can't be resolved is reported with its image reference and an `unresolved` flag, never dropped.
- **Reconciliation:** running records link to artifacts by image digest, never by tag. Each artifact exposes its running locations with first-seen and last-seen times, and past locations stay queryable with their end times.
- **Unmatched digests:** a running digest that matches no artifact from any connected source (unconnected registry, mirror digest, mutable tag, third-party sidecar) is `unmatched` with its image reference and location, and must be counted for coverage reporting.
- **Honest degradation:** stale or disconnected agents and unmatched digests must appear in the posture API, Home and Software. Runtime data is marked "as of" a time and never removed. The fleet view must never need a caveat that the UI doesn't already show.
- **Agent footprint:** on workloads, only get, list and watch, never cluster-admin. A chart test fails if any other verb or resource is added. Its one write is its own identity Secret. The image and registry are configurable for air-gapped mirrors.
- **Server-side evaluation:** the agent sends only digests and workload locations. It never generates SBOMs or findings.
- **Outbound only:** the agent opens every connection, so production clusters need no inbound access.
- **Resilience:** a restart or network break must cause neither drift nor a reconnect storm. With ten clusters reconnecting at once, API p95 stays below 1 s.
- **Time to value:** the minute-29 install-to-posture run gains an agent `helm install` step. Within the 30-minute gate, Home and Software must show deployed software and runtime coverage, and the timing is recorded.
- **Scale:** up to ten connected clusters.
- **Evidence:** enrollment, renewal and revocation each append a ledger entry that contains no token, token hash or key.
- **Settings:** thresholds and modes are Helm values with working defaults.

## Technical Decisions

- **Agent port:** the agent uses its own control-plane port, separate from the UI/API on 8080. The control plane ends mTLS itself (`rustls`) and serves `h2` and `http/1.1` there. An ingress that ends TLS is not supported, and a TLS-inspecting proxy must exempt the port.
- **Contract:** `proto/agent/v1` is the only agent↔control-plane contract. REST shapes come from `api/openapi.yaml` (`mise run gen:api`).
- **Identity:**
  - A built-in ECDSA P-256 CA is sealed under the master key.
  - The single-use enrollment token pins the CA fingerprint. Only its hash is stored.
  - The client certificate's URI SAN is `urn:armoury:cluster:<uuid>:<generation>`. It lasts 30 days by default and renews at half its lifetime.
  - Revocation or re-enrollment raises the generation, and every request is checked against the cluster row, so there is no CRL.
  - The cluster always comes from the certificate, never from a message body.
- **Reporting:**
  - Each stream or session sends a snapshot from a fresh pod list first, then deltas, then a heartbeat every 30 s. The agent keeps no buffer.
  - `agentgw.containers` keeps one open row per cluster, pod UID and container. A row that stops gets `ended_at` and is never deleted.
  - `agentgw.heartbeats` holds the last heartbeat and its transport.
- **Recovery bounds:** reconnect waits use equal jitter (5 s doubling to 5 min). At most 2 snapshot reconciliations run at once. The port allows 256 connections and 8 HTTP/2 streams per connection. A cluster's newest stream or session wins.
- **Transports:** gRPC, or the HTTPS long-poll fallback (`POST /agent/v1/reports`) on the same port and identity, both stored through one path. `agent.transport` is `auto`, `grpc` or `long-poll`. `agent.proxy.url` tunnels with `CONNECT`. An operator CA chain is supported (`control-plane.agentPort.tls.secretName` together with `agent.controlPlane.caBundle`).
- **Cluster state:** `reporting`, `stale` (after `staleAfter`, default 5 min) or `disconnected` (after `disconnectedAfter`, default 60 min, or before the first heartbeat).
  - State is derived at query time from heartbeats and the database clock, never stored.
  - A stale or disconnected cluster's rows read "as of" its last heartbeat, and a revoked cluster's as of its revocation.
- **Reconciliation at query time:**
  - There is no stored link table and no job. A running row matches when its digest equals that of an in-scope `image` artifact (not removed, with a live connection). Otherwise it is `unmatched` (it has a digest) or `unresolved` (no digest).
  - The match rule has one home, shared by the Software reads and the cluster containers API.
  - A copy is an open row in a cluster that isn't revoked. Stale and disconnected clusters still count.
  - A location is (cluster, namespace, workload kind, workload name).
  - Runtime data shows only after some agent has reported.
  - Grouping running rows on every read is a known performance trade-off. The upgrade path is a stored per-digest summary, used if a load test with running rows misses p95.
  - Story 6.1 later projects the links into the AGE graph.
- **Honest-degradation contract:** every answer-bearing response carries `provenance`. Its `coverage` includes the in-scope, scanned and unmatched counts. `caveats[]` is added when runtime data is partial.
- **Testing:** agent unit tests use a mocked kube client. Integration runs in a temporary Okteto namespace with the agent's own read-only role (`agent.watch.scope: namespace`) and asserts only on that namespace's workloads.

## UX & Interaction Patterns

- **Software list:** summary "N pieces of software. N deployed, M not deployed."
  - **Groups:** **Deployed N** (line 2 "prod-eu-west · 4 copies") and **Not deployed N** (line 2 "Last deployed 12 days ago" or "Never deployed"). A dashed rule sits above the Not deployed band.
  - **Hint:** "Not seen running in any connected cluster.", shown on hover and on focus.
  - **Wording:** never "Undeployed" or "running / shipped".
- **Software detail:** Info shows Runs in and Copies. **Where it runs** lists each copy as a path ("prod-eu-west/payments"), and the status at the end of the tab bar reads "Deployed".
- **Freshness strip** (bottom of Home): includes "N clusters reporting". A disconnected cluster's runtime data reads "as of 14:02" in amber with a clock icon, never by colour alone. Each cluster's last heartbeat and transport are in Settings → Connections.
- **Coverage-gap rows:**
  - **Placement:** in place, where the missing data would be: Software, Home's "Across all software" band, and later Exposure.
  - **Content:** the count and where.
  - **Style:** no tint, no dashes; not dismissible or collapsible. A row disappears only when its gap closes.
  - **Click-through:** to the cause, such as a disconnected agent or unmatched digests.
  - **Unmatched copy:** "37 running fingerprints we can't match to any connected source" is still to be confirmed with UX.
- **Agent install** (already built): admin-only Settings → Connections with the one-liner in a code block, the trust posture and the exact RBAC rules. The empty Home offers exactly two setup actions.
- **Copy:** British English, and plain labels from the glossary (Deployed / Not deployed).

## Cross-Story Dependencies

- **Story 3.6 depends on Stories 3.3 to 3.5:** it uses the derived cluster states and heartbeats (3.3, 3.4) and the query-time match rule with its `unmatched` / `unresolved` results (3.5).
  - It extends the Epic 2 posture API, gap rows and Home band (Stories 2.9 and 2.10) and the Story 2.11 Software views.
  - It extends the Story 2.12 minute-29 run (`perf/minute-29/`). The scale-anchor driver (`perf/scale-anchor/`, Story 2.13) seeds no running rows yet.
- **Later epics:**
  - Epic 6 projects the links into the AGE graph and uses Deployed / Not deployed in Exposure.
  - Epic 8 adds agent-health metrics and alerts.
  - Epic 9 retention must keep the ended running rows that Software reads.

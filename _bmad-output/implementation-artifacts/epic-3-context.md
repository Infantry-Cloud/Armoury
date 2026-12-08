# Epic 3 Context: Running inventory from read-only cluster agents

<!-- Compiled from planning artifacts. Edit freely. Regenerate with compile-epic-context if planning docs change. -->

## Goal

The SecOps engineer installs a cluster agent with a second one-line `helm install`. The agent reports what runs in its cluster. Armoury links each running image to a registry artifact by digest, so Software splits into Deployed and Not deployed, and "is this running anywhere?" has an answer per artifact. Disconnected agents and running digests that match no connected source show as coverage gaps, never as silence.

## Stories

- Story 3.1: Agent enrollment and mTLS identity
- Story 3.2: Read-only agent reports running workloads
- Story 3.3: Reconnect by stateless re-derive, without storms
- Story 3.4: HTTPS long-poll fallback for locked-down networks
- Story 3.5: Shipped-vs-running reconciliation
- Story 3.6: Runtime coverage on Home and Software, and minute 29 with the agent

## Requirements & Constraints

- **Live inventory:** each agent reports its running containers: cluster, namespace, workload (owner kind and name), container name and resolved image digest. A container with an unresolved digest is reported with its image reference and an `unresolved` flag, never dropped.
- **Read-only footprint:** the agent's ClusterRole grants only `get`, `list` and `watch` on pods and their owners, never cluster-admin. A chart test fails on any other verb or resource. The agent image and registry are configurable for air-gapped mirrors.
- **Outbound only:** the agent opens every connection; nothing connects into a prod cluster. Transport must work with operator-supplied CAs, egress proxies and proxies that block gRPC streaming.
- **Digests only:** the agent sends running digests and workload locations. It never produces SBOMs or findings; all scanning stays on the server.
- **Reconciliation:** running records link to artifacts by digest, not tag. Each artifact exposes its running locations with first-seen and last-seen times. Past locations stay queryable with their end times.
- **Honest degradation:**
  - A running digest that matches no artifact is recorded as `unmatched` with its image reference and location, and counted in coverage.
  - A cluster is `stale` after 5 min without a heartbeat and `disconnected` after 60 min (Helm values, these defaults). Its runtime data is kept and marked stale-as-of the last-seen time.
  - A revoked cluster's data is marked stale-as-of the revocation time, never deleted.
- **Recovery:** with ten clusters (the scale ceiling) reconnecting at once, API p95 stays below 1 s.
- **Evidence:** each enrollment, renewal and revocation writes a ledger entry with no secret material.
- **Gate:** with the agent step added, install to deployed software and runtime coverage on Home and Software stays within 30 minutes.

## Technical Decisions

- **Enrollment (decided 2026-12-08):** the control plane has a built-in CA, sealed in the database. The token is single use, valid for 1 hour, stored only as a hash, and carries the CA fingerprint, so the agent checks the server first. The agent makes its own key and gets a client certificate that names its cluster and a generation (30 days by default; renewal at half the lifetime). It keeps its identity in one Secret in its own namespace. A revocation or a new enrollment raises the generation and ends every earlier certificate. Enrol and renew are HTTPS `POST` calls with protobuf bodies, not gRPC. A proxy that opens TLS must exempt the agent port.
- **Transport:** agent-initiated mTLS gRPC streaming of deltas, with an HTTPS long-poll fallback on the same identity that delivers the same deltas and snapshots. Both use the control plane's separate agent port. The control plane ends TLS itself with `rustls`, so it reads the client certificate; an ingress that ends TLS is not supported for this port. Enrollment is the only call without a client certificate. A revoked or invalid certificate is refused.
- **Agent:** `kube` with `kube-runtime` reflectors, no CRDs, split into `watch` (cluster reads) and `report` (outbound client). It holds no buffer, and its image carries no scanner tools. `proto/agent/v1` is its only contract with the control plane.
- **Recovery model:** stateless re-derive. On reconnect the agent relists from the Kubernetes API and sends a full snapshot. The control plane reconciles it against stored state: it adds, updates and ends running records. Reconnects are jittered, and the control plane bounds the reconciliation rate.
- **Control plane:** a new `agentgw` capability serves agents, updates each cluster's running inventory and records heartbeats (sent every 30 s). The shipped-vs-running links belong to `inventory`, in relational tables only; the graph projection comes later.
- **Provenance:** the posture response's `coverage` gains unmatched running digests and disconnected clusters, with a caveat when runtime data is partial.

## UX & Interaction Patterns

- **Words:** Deployed / Not deployed, Copies (running replicas), Where it runs (a path such as "prod-eu-west/payments"), Fingerprint (image digest). "Running", "Shipped not running" and "Undeployed" are banned as group or status labels.
- **Agent install (Settings → Connections, admin only):** the one-liner sits in a code block with the address and token filled in. The trust posture ("read-only — watch/list only, never cluster-admin") and the exact RBAC rules show before install. Copy takes the whole command; its label reads "Copied" for 2 s, announced politely.
- **Empty Home:** exactly two setup actions, connect a registry and install a cluster agent, each with its one-liner in a code block.
- **Software:** the list summary reads "N deployed, M not deployed". Deployed rows read "prod-eu-west · 4 copies" on line 2. Not deployed rows read "Last deployed 12 days ago" or "Never deployed", with the hint "Not seen running in any connected cluster." on hover and focus. In the detail, Where it runs lists each copy as a path.
- **Freshness strip:** "N clusters reporting". Each cluster's last heartbeat and transport are in Settings → Connections.
- **Gaps:** a disconnected cluster's data is marked "as of 14:02", and nothing is removed. Each gap is a plain coverage-gap row where the data would be, not dismissible, linking to its cause. The unmatched-digest row copy is not final; confirm it with UX.

## Cross-Story Dependencies

- **Order:** 3.1 comes first; its design is approved. 3.3 and 3.4 build on the 3.2 reporting stream. 3.6 needs the cluster states from 3.3 and the links from 3.5.
- **From earlier epics:** the chart already has the agent port and its Service; the listener arrives in 3.1. 3.5 replaces the Software "No cluster agent connected" placeholder and the unsplit list. 3.6 extends the posture response and the minute-29 script.
- **Deferred work (DW-107, owned by 3.2):** the empty Home has no connect-a-registry one-liner, because a registry cannot yet be connected without a browser session.
- **Later epics:** Epic 6 projects the running links into the graph and reports unmatched digests and disconnected clusters in Exposure. Epic 8 adds agent-health metrics.

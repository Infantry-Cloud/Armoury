# Epic 3 Context: Running inventory from read-only cluster agents

<!-- Compiled from planning artifacts. Edit freely. Regenerate with compile-epic-context if planning docs change. -->

## Goal

The SecOps engineer installs a cluster agent with a second one-line `helm install`. The agent reports what runs in its cluster. Armoury links each running image to a registry artifact by digest, so Software splits into Deployed and Not deployed, and "is this running anywhere?" has an answer for each artifact. Disconnected agents and running digests that match no connected source show as coverage gaps, never as silence. This completes the install-to-posture journey within the 30-minute gate.

## Stories

- Story 3.1: Agent enrollment and mTLS identity (done)
- Story 3.2: Read-only agent reports running workloads
- Story 3.3: Reconnect by stateless re-derive, without storms
- Story 3.4: HTTPS long-poll fallback for locked-down networks
- Story 3.5: Shipped-vs-running reconciliation
- Story 3.6: Runtime coverage on Home and Software, and minute 29 with the agent

## Requirements & Constraints

- **Live inventory:** the agent reports each running container: cluster, namespace, workload (owner kind and name), container name and resolved image digest. A container whose digest cannot be resolved is reported with its image reference and an `unresolved` flag, never dropped.
- **Read-only footprint:** the ClusterRole grants only `get`, `list` and `watch` on pods and their owners, never cluster-admin. A chart test fails on any other verb or resource. The only write is the agent's own identity Secret in its namespace. The agent image and registry are configurable for air-gapped mirrors.
- **Outbound only:** the agent opens every connection; nothing connects into a prod cluster. Transport must work with operator-supplied CAs, egress proxies and proxies that block gRPC streaming.
- **Digests only:** the agent sends running digests and workload locations. It never produces SBOMs or findings; all scanning stays on the server.
- **Reconciliation:** running records link to artifacts by digest, never by tag. Each artifact exposes its running locations with first-seen and last-seen times. Past locations stay queryable with their end times.
- **Honest degradation:**
  - A running digest that matches no artifact is recorded as `unmatched` with its image reference and location, and counted in coverage.
  - Heartbeat every 30 s. A cluster is `stale` after 5 min and `disconnected` after 60 min (Helm values with these defaults). Its runtime data is kept and marked stale-as-of the last-seen time.
  - A revoked cluster's data is marked stale-as-of the revocation time, never deleted.
- **Recovery at scale:** with ten clusters (the scale ceiling) reconnecting at once, API p95 stays below 1 s.
- **Evidence:** each enrollment, renewal and revocation writes a ledger entry with no secret material.
- **Gate:** with the agent install step added, install to deployed software and runtime coverage on Home and Software stays within 30 minutes, and the timing is recorded.

## Technical Decisions

- **Enrollment and identity (built in 3.1):** a built-in CA, sealed under the master key in the database. The token is single use, valid for 1 hour by default, stored only as a hash, and carries the CA fingerprint, so the agent checks the server before it sends the token. The agent makes its own key and gets a client certificate that names its cluster and a generation (30 days by default; renewal at half the lifetime). It keeps its identity in one Secret in its own namespace. A revocation or a new enrollment raises the generation, so every earlier certificate stops working at once. Enrol and renew are HTTPS `POST` calls with protobuf bodies, not gRPC.
- **Transport:** agent-initiated mTLS gRPC streaming of deltas, with an HTTPS long-poll fallback on the same identity and the same agent port. The fallback delivers the same deltas and snapshots. The control plane ends TLS itself with `rustls` so that it can read the client certificate; an ingress that ends TLS, or a proxy that inspects TLS, is not supported for this port. Enrollment is the only call without a client certificate. A revoked or invalid certificate is refused.
- **Agent:** `kube` with `kube-runtime` reflectors, no CRDs, split into `watch` (cluster reads) and `report` (the outbound client). It holds no buffer and its image carries no scanner tools. `proto/agent/v1` is its only contract with the control plane; the agent crate depends on nothing in `control-plane`.
- **Recovery model:** stateless re-derive. On reconnect the agent relists from the Kubernetes API and sends a full snapshot. The control plane reconciles the snapshot against stored state: it adds, updates and ends running records. Reconnects are jittered, and the control plane bounds the reconciliation rate.
- **Ownership:** `agentgw` serves agents, updates each cluster's running inventory, and records heartbeats and the transport in use. The shipped-vs-running links belong to `inventory`, in relational tables only; the graph projection comes in Epic 6.
- **Provenance:** the posture response's `coverage` gains the unmatched running digests and disconnected clusters, with a caveat when runtime data is partial.
- **Testing:** unit tests run against a mocked kube client. An integration test runs in a temporary Okteto namespace from CI with the agent's own read-only ClusterRole, and asserts only on workloads in its namespace.

## UX & Interaction Patterns

- **Words:** Deployed / Not deployed, Copies (running replicas), Where it runs (a path such as "prod-eu-west/payments"), Fingerprint (image digest). "Running" as a group or status label, "Shipped not running" and "Undeployed" are banned. The hint "Not seen running…" is allowed.
- **Agent install (Settings → Connections, admin only):** the one-liner sits in a code block with the address and token filled in. The trust posture and the exact RBAC rules show before install. The current trust text is "read-only on your workloads; it writes one Secret of its own". Copy copies the whole command, and its label reads "Copied" for 2 s, announced politely.
- **Empty Home:** exactly two setup actions, connect a registry and install a cluster agent, each with its one-liner in a code block.
- **Software:** the summary reads "N deployed, M not deployed". Deployed rows read "prod-eu-west · 4 copies" on line 2. Not deployed rows read "Last deployed 12 days ago" or "Never deployed", with the hint "Not seen running in any connected cluster." on hover and focus. In the detail, Where it runs lists each copy as a path. This replaces the "No cluster agent connected" message and the unsplit list.
- **Freshness strip:** "N clusters reporting". Settings → Connections shows each cluster's last heartbeat and transport.
- **Gaps:** a disconnected cluster's data is marked "as of 14:02", and nothing is removed. Each gap is a plain coverage-gap row where the missing data would be. It cannot be dismissed and links to its cause. The unmatched-digest row copy ("37 running fingerprints we can't match to any connected source") is not final; confirm it with UX. Follow the pattern decided for the unreachable-registry row, "Can't be updated right now".

## Cross-Story Dependencies

- **Order:** 3.1 is done. 3.3 and 3.4 build on the reporting stream from 3.2. 3.6 needs the cluster states from 3.3 and the links from 3.5.
- **From earlier epics:** 3.6 extends the posture response (`provenance.coverage`) and the minute-29 install-to-posture script. Gap rows and the freshness strip already exist from Epic 2.
- **Open deferred items owned by this epic:**
  - 3.2: add the registry one-liner to empty Home (DW-107). Drop `create` on Secrets from the agent Role, because the chart should create the identity Secret, and correct the trust text (DW-121). Run the real agent client against the real agent port in e2e (DW-123).
  - 3.3: a lost enrollment answer spends the token, and the agent port does not drain at shutdown (DW-118). A leaked current-generation key can renew without end (DW-120). The agent port timeouts have no test and the port has no connection cap (DW-122).
  - 3.4: support a server certificate from the operator's own CA, with host name verification when a CA bundle is set (DW-115).
- **Later epics:** Epic 6 projects the running links into the graph and shows unmatched digests and disconnected clusters in Exposure. Epic 8 adds agent-health metrics.

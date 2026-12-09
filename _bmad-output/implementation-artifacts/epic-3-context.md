# Epic 3 Context: Running inventory from read-only cluster agents

<!-- Compiled from planning artifacts. Edit freely. Regenerate with compile-epic-context if planning docs change. -->

## Goal

The SecOps engineer installs a cluster agent with a second one-line `helm install`. The agent reports what runs in its cluster. Armoury links each running image to a registry artifact by digest, so Software splits into Deployed and Not deployed, and "is this running anywhere?" has an answer for each artifact. Disconnected agents and running digests that match no connected source show as coverage gaps, never as silence. This completes the install-to-posture journey within the 30-minute gate.

## Stories

- Story 3.1: Agent enrollment and mTLS identity (done)
- Story 3.2: Read-only agent reports running workloads (done)
- Story 3.3: Reconnect by stateless re-derive, without storms
- Story 3.4: HTTPS long-poll fallback for locked-down networks
- Story 3.5: Shipped-vs-running reconciliation
- Story 3.6: Runtime coverage on Home and Software, and minute 29 with the agent

## Requirements & Constraints

- **Live inventory:** the agent reports each running container: cluster, namespace, workload (owner kind and name), container name and resolved image digest. A container whose digest cannot be resolved is reported with its image reference and an `unresolved` flag, never dropped.
- **Read-only footprint:** the agent only gets, lists and watches pods and their owners, never cluster-admin; its only write is a patch of its own identity Secret. Chart tests fail on any other verb, resource or Secret. The agent image and registry are configurable for air-gapped mirrors.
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

- **Enrollment and identity (built):** a built-in CA, sealed under the master key in the database. The single-use token (1 hour by default, stored only as a hash) carries the CA fingerprint, so the agent checks the server before it sends the token. The agent makes its own key; its client certificate names the cluster and a generation (30 days by default, renewed at half the lifetime). A revocation or a new enrollment raises the generation, so every earlier certificate stops at once. Enrol and renew are HTTPS `POST` calls with protobuf bodies, not gRPC. The chart creates the empty identity Secret (kept at uninstall); the agent only patches it.
- **Transport:** one agent port, TLS ended by the control plane with `rustls` so it reads the client certificate; it offers `h2` and `http/1.1`. Reporting is a client-streaming gRPC call: a snapshot first on each stream, then deltas, and a heartbeat every 30 s. The cluster always comes from the certificate, never from a message, and each write rechecks revocation and generation. An ingress that ends TLS, or a TLS-inspecting proxy, is not supported for this port. The HTTPS long-poll fallback (3.4) uses the same identity and port and carries the same snapshots and deltas. Client certificates always come from the built-in CA.
- **Running rows:** one open row per cluster, pod and container. A row that stops gets an end time and is never deleted.
- **Agent:** `kube` with `kube-runtime` reflectors on pods, ReplicaSets and Jobs (owner chains up to Deployment and CronJob), no CRDs. Watch scope is cluster-wide by default, or one namespace through a Role. It holds no buffer and its image carries no scanner tools. `proto/agent/v1` is its only contract with the control plane; the agent crate depends on nothing in `control-plane`.
- **Recovery model:** stateless re-derive. On reconnect the agent relists from the Kubernetes API and sends a full snapshot. The control plane reconciles the snapshot against stored state: it adds, updates and ends running records. Reconnects are jittered, and the control plane bounds the reconciliation rate.
- **Ownership:** `agentgw` serves agents, keeps each cluster's running inventory, and records heartbeats and the transport in use. The shipped-vs-running links belong to `inventory`, in relational tables only; the graph projection comes in Epic 6.
- **Provenance:** the posture response's `coverage` gains the unmatched running digests and disconnected clusters, with a caveat when runtime data is partial.
- **Testing:** unit tests run against a mocked kube client. A destructive e2e test, run only by `ci:e2e`, installs the agent in a temporary namespace with its own read-only rules and asserts only on that namespace's workloads.

## UX & Interaction Patterns

- **Words:** Deployed / Not deployed, Copies (running replicas), Where it runs (a path such as "prod-eu-west/payments"), Fingerprint (image digest). "Running" as a group or status label, "Shipped not running" and "Undeployed" are banned. The hint "Not seen running…" is allowed.
- **Agent install (Settings → Connections, admin only; also empty Home):** the one-liner sits in a code block with the address and token filled in. The trust text and the exact RBAC rules show before install. The trust text reads "Read-only on your workloads: list and watch only, never cluster-admin. It writes one Secret of its own." Copy copies the whole command, and its label reads "Copied" for 2 s, announced politely.
- **Software:** the summary reads "N deployed, M not deployed". Deployed rows read "prod-eu-west · 4 copies" on line 2. Not deployed rows read "Last deployed 12 days ago" or "Never deployed", with the hint "Not seen running in any connected cluster." on hover and focus. In the detail, Where it runs lists each copy as a path. This replaces the "No cluster agent connected" message and the unsplit list.
- **Freshness strip:** "N clusters reporting". Settings → Connections shows each cluster's last heartbeat and transport.
- **Gaps:** a disconnected cluster's data is marked "as of 14:02", and nothing is removed. Each gap is a plain coverage-gap row where the missing data would be. It cannot be dismissed and links to its cause. The unmatched-digest row copy ("37 running fingerprints we can't match to any connected source") is not final; confirm it with UX. Follow the pattern of the unreachable-registry row, "Can't be updated right now".

## Cross-Story Dependencies

- **Order:** 3.1 and 3.2 are done. 3.3 and 3.4 build on the report stream from 3.2. 3.6 needs the cluster states from 3.3 and the links from 3.5.
- **From earlier epics:** 3.6 extends the posture response (`provenance.coverage`) and the minute-29 install-to-posture script. Gap rows and the freshness strip already exist from Epic 2.
- **Open deferred items owned by this epic:**
  - 3.3:
    - A lost enrollment answer spends the token, and the agent port does not drain at shutdown (DW-118).
    - A leaked current-generation key can renew without end (DW-120).
    - The agent port has untested timeouts and no limit on connections or on report streams per connection or cluster (one active stream per cluster is the proposed fix). An idle certified connection has no header timer, and the agent's backoff reset is untested. Large snapshots bind their row data twice (DW-122).
    - Nothing runs the agent's real `client::renew` against the real agent port with a short certificate lifetime. The enrol half is settled (DW-123).
  - 3.4:
    - Support a server certificate from the operator's own CA, with host name verification when a CA bundle is set (DW-115).
    - The default agent address is a `.svc` name that only works inside the control plane's own cluster, even when the agent-port Ingress is on. Daniel decides the new default (DW-127).
  - 3.5: ended running rows grow without a limit and need a retention rule decided alongside the history 3.5 needs (DW-126).
  - Moved out of this epic: the registry one-liner on empty Home now belongs to retro AI-5 (DW-107).
- **Later epics:** Epic 6 projects the running links into the graph and shows unmatched digests and disconnected clusters in Exposure. Epic 8 adds agent-health metrics.

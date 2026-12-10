# Epic 3 Context: Running inventory from read-only cluster agents

<!-- Compiled from planning artifacts. Edit freely. Regenerate with compile-epic-context if planning docs change. -->

## Goal

A SecOps engineer installs a read-only cluster agent with a second `helm install` one-liner. The agent reports what runs in each cluster, and the control plane links running workloads to registry artifacts by digest. Software then splits into Deployed and Not deployed, and "is this running anywhere?" has an answer for each artifact. Disconnected agents and running digests that match no connected source appear as honest coverage gaps instead of silent undercounts. This completes the install-to-posture journey (minute 29) on the runtime side, and it must work in locked-down, proxied and air-gapped production networks without cluster-admin rights.

## Stories

- Story 3.1: Agent enrollment and mTLS identity
- Story 3.2: Read-only agent reports running workloads
- Story 3.3: Reconnect by stateless re-derive, without storms
- Story 3.4: HTTPS long-poll fallback for locked-down networks
- Story 3.5: Shipped-vs-running reconciliation
- Story 3.6: Runtime coverage on Home and Software, and minute 29 with the agent

## Requirements & Constraints

- **Live cluster inventory:** the agent watches the Kubernetes API and keeps a live record of running image digests by cluster, namespace, workload (owner kind and name) and container. A container whose digest cannot be resolved is reported with its image reference and an `unresolved` flag. It is never dropped.
- **Reconciliation:** artifacts and running records are linked by image digest, never by tag. Each artifact exposes its running locations with first-seen and last-seen times. Past locations stay queryable with their end times.
- **Honest degradation:** disconnected or stale agents and unmatched running digests appear in posture, Home and Software. Runtime data is marked "as of" a time and never removed. The posture never needs a caveat that the UI doesn't already show.
- **Agent footprint:** on workloads, the agent may only get, list and watch, and never has cluster-admin. A chart test fails if any other verb or resource is added. Its image and registry are configurable so air-gapped installs can use a mirror.
- **Server-side evaluation:** the agent sends only running digests and workload locations. It never generates SBOMs or findings, and the server never uses anything an agent computes.
- **Outbound only:** the agent opens every connection, so production clusters need no inbound access. It must work through egress proxies and with operator-supplied CA bundles.
- **Resilience:** after a restart or network break, recovery must not cause drift or a storm. A test with ten clusters reconnecting at once must keep API p95 below 1 s.
- **Time to value:** the install-to-posture script, extended with the agent step, must show deployed software and runtime coverage within the 30-minute gate, and the timing is recorded.
- **Evidence:** enrollment, renewal and revocation each append a ledger entry with no secret material: no token, token hash or key.
- **Options with defaults:** thresholds and modes are Helm values with defaults that need no setup. Stories record the default and the alternatives.

## Technical Decisions

- **Agent port:** the agent has its own control-plane port, separate from UI/API port 8080. The control plane ends mTLS itself with `rustls` and serves `h2` and `http/1.1` on that one port. The chart exposes it through a `LoadBalancer`, a `NodePort` or an ingress with TLS passthrough. An ingress that ends TLS is not supported.
- **Contract:** `proto/agent/v1` is the only agent↔control-plane contract. The agent crate depends on nothing in `control-plane`.
- **Enrollment and identity (decided):**
  - **CA:** a built-in ECDSA P-256 CA is sealed under the master key in a "not evidence" table.
  - **Token:** `armoury-enroll-v1.<random>.<CA pubkey SHA-256>` belongs to one cluster and works once. It is valid for 1 h by default, with a maximum of 24 h. Only the hash of the random part is stored.
  - **First contact:** the agent checks the server chain against the fingerprint in the token, so there is no trust-on-first-use step.
  - **Certificate:** the agent sends a CSR made from its own key. It receives a client certificate with a URI SAN `urn:armoury:cluster:<uuid>:<generation>`, valid for 30 days by default.
  - **Agent storage:** the identity lives in one chart-created Secret, `<release>-agent-credentials`. The agent's only write is get/patch on that Secret.
  - **Renewal:** the agent renews at half the lifetime.
  - **Revocation:** a revocation or a re-enrollment raises the cluster's generation. The listener checks the cluster row and the generation on each request, so no CRL is needed.
  - **Protocol:** enrol and renew are HTTPS `POST` calls with protobuf bodies, not gRPC.
- **Report stream:** `AgentReports.Report` is a client-streaming gRPC call: a snapshot first, then deltas, then a heartbeat every 30 s.
  - The cluster comes from the client certificate, never from a message body.
  - Each write locks the cluster row and checks its state and generation.
  - A message is at most 16 MiB.
  - `agentgw.containers` keeps one open row per cluster, pod UID and container. A row that stops gets `ended_at` and is never deleted.
  - `agentgw.heartbeats` holds the last heartbeat.
- **Watch scope:** the agent watches `pods`, `apps/replicasets` and `batch/jobs` with `kube-runtime` reflectors. Owner chains are Deployment above a ReplicaSet and CronJob above a Job. `agent.watch.scope` is `cluster` (the default, a ClusterRole) or `namespace` (a Role).
- **Recovery:**
  - **Stateless re-derive:** each new stream sends a snapshot from a fresh pod list. The agent keeps no buffer, and the control plane adds, updates and ends rows.
  - **Reconnect timing:** reconnects use equal jitter from 5 s, doubling up to 5 min.
  - **Bounds:** at most 2 snapshot reconciliations run at a time. The port allows at most 256 connections and 8 HTTP/2 streams per connection, and each connection must send its first request within 30 s.
  - **Newest stream wins:** when a cluster opens a new report stream, the older one ends with `ABORTED`.
  - **Shutdown:** a graceful drain finishes within 10 s of SIGTERM.
- **Cluster state:** each cluster is `reporting`, `stale` (after 5 min) or `disconnected` (after 60 min, or before its first heartbeat).
  - The state is derived at query time from heartbeats and the database clock. It is never stored.
  - The thresholds are Helm values `staleAfter` and `disconnectedAfter`.
  - A revoked cluster's rows read stale as of the revocation time.
- **Long-poll fallback:** the fallback runs on the same port with the same mTLS identity and delivers the same snapshots and deltas. The control plane records which transport each cluster uses.
  - **Proxies:** a CONNECT proxy carries mTLS. A TLS-inspecting proxy must exempt the agent port.
  - **Operator CA:** a server certificate from the operator's own CA, with a CA bundle in the agent values, arrives with this fallback story. Client certificates always come from the built-in CA.
- **Links and provenance:** reconciliation links are stored only in relational tables. Story 6.1 later projects them into the AGE graph. Unmatched running digests are a first-class coverage row. Every answer-bearing response carries `provenance`, and `coverage` includes the unmatched and runtime counts, with `caveats[]` when runtime data is partial.
- **Testing:** the agent has unit tests against a mocked kube client. An integration test runs in a temporary Okteto namespace from an ARC runner, uses the agent's own read-only role and asserts only on workloads in its namespace.

## UX & Interaction Patterns

- **Agent install:** Settings → Connections is admin only. It shows a copy-paste `helm install` one-liner with the address and token filled in, the read-only trust posture and the exact RBAC rules before install.
  - **Code block:** the one-liner sits in a code block with a **Copy** button. The label reads "Copied" for 2 s and is announced politely. The full command is always copied, never truncated.
  - **Per cluster:** the panel also shows each cluster's last heartbeat, its transport, and enrollment and revocation.
- **Empty Home:** it offers exactly two setup actions, connect a registry and install a cluster agent, each with its one-liner in a code block.
- **Software list:**
  - **Summary:** "N deployed, M not deployed".
  - **Deployed N:** line 2 reads "prod-eu-west · 4 copies".
  - **Not deployed N:** line 2 reads "Last deployed 12 days ago" or "Never deployed". The hint "Not seen running in any connected cluster." shows on hover and on focus.
  - **Banned label:** never use "Undeployed".
- **Software detail:** **Where it runs** lists each copy as a path, such as "prod-eu-west/payments". It replaces "No cluster agent connected".
- **Freshness strip:** it shows "N clusters reporting". A disconnected cluster's data is marked "as of 14:02", in amber with a clock and never by colour alone.
- **Gap rows:** gap rows for disconnected agents and unmatched digests are plain, untinted and not dismissible, and each links to its cause. The unmatched-digest copy, "37 running fingerprints we can't match to any connected source", still needs confirmation with UX.
- **Copy rules:** UI copy is in British English. Use "Deployed / Not deployed", not "running / shipped".

## Cross-Story Dependencies

- **3.1 is first:** it decided the enrollment design (now approved) and builds the agent port. Every later story uses its identity and revocation.
- **3.2 builds on 3.1:** it adds the report stream, the running-container storage and the install UI. Story 3.3 extends that stream with reconnect, bounds and states, and Story 3.4 adds a second transport for the same messages.
- **3.5 needs two inputs:** running records from Stories 3.2 and 3.3, and registry artifacts and Software detail from Epic 2 (Stories 2.2 and 2.11).
- **3.6 depends on 3.3 and 3.5:** it uses the states from 3.3 and the links and unmatched counts from 3.5. It extends the Epic 2 posture API and gap rows (Stories 2.9 and 2.10), and the Story 2.12 minute-29 script under `perf/minute-29/`.
- **Later epics:** Epic 6 projects the links into the AGE graph and uses Deployed / Not deployed in Exposure. Epic 8 alerts on agent health.

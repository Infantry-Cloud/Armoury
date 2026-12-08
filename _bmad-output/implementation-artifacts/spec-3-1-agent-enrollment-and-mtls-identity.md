---
title: 'Story 3.1: Agent enrollment and mTLS identity'
type: 'feature'
created: '2026-12-08'
status: 'ready-for-dev'
route: 'dispatch'
risk: 'high'
review_loop_iteration: 0
story_key: '3-1-agent-enrollment-and-mtls-identity'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-3-context.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** The cluster agent has no identity. Port 8443 exists in the chart, but nothing listens on it, and the architecture leaves open how an agent gets a trusted identity from one install command (ARCH10).

**Approach:** Record the enrollment design in `architecture.md`. Then an admin creates an enrollment for a named cluster and gets a single-use token. The agent presents the token, receives a short-lived client certificate for its own key, renews it by itself, and is refused after the admin revokes the cluster.

## Boundaries & Constraints

**Always:**
- The agent opens every connection. The control plane never connects to an agent.
- The control plane ends TLS on the agent port itself with `rustls`. Enrollment is the only call on that port without a client certificate.
- The token is single use and time limited, is shown one time, and only its SHA-256 hash is stored.
- The agent makes its own private key. That key never leaves the agent's cluster.
- No token, token hash, private key or CA key reaches the ledger, a history table, a log line or an API response. The one exception is the token in the response that creates it.
- The agent crate depends on nothing in the control-plane crate. `proto/agent/v1` is the only contract.
- A revoked cluster keeps its row and its data.
- Only an admin creates, re-issues or revokes. Other roles see the clusters read-only, with no control.

**Never:**
- No workload reporting, heartbeat or gRPC stream (Story 3.2). No reconnect rules (Story 3.3). No long-poll, proxy or CA bundle wiring (Story 3.4).
- No install one-liner with the RBAC text (Story 3.2). No metric (Story 8.3).
- No cert-manager, SPIFFE runtime or other PKI that the operator must run.

**Decisions (Daniel, 2026-12-08):**
- **Who signs:** the control plane makes its own certificate authority (CA) at first start. The token carries the CA fingerprint, so the agent checks the server before it sends the token. A server certificate from the operator's own CA follows with Story 3.4 (DW-115).
- **Agent storage:** the agent keeps its key and certificate in one Secret in its own namespace. The trust text says "read-only on your workloads; it writes one Secret of its own".
- **Certificate lifetime:** 30 days by default, one Helm value (1 hour to 90 days). The agent renews at half the lifetime.
- **Enrollment again:** the admin can issue a new token for an existing cluster, also after a revocation. The cluster keeps its ID and history, and every earlier certificate stops at once.
- **Accepted limits:** a proxy that opens TLS (TLS inspection) must exempt the agent port. A stolen agent key works until its certificate expires or an admin revokes the cluster.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Create | Admin adds a cluster name | Cluster `pending`; token in the response one time; ledger entry | Name in use: 409. Below admin: 403 |
| Enrol | Valid token and a CSR | Certificate for the cluster; token consumed; cluster `enrolled`; ledger entry | N/A |
| Token used or expired | Second enrol, or enrol after the lifetime | No certificate | Clear error code (`token_used`, `token_expired`); the agent logs it and waits |
| Unknown or malformed token | Any other text | No certificate | One error code for both, so a caller learns nothing |
| Wrong server | The server's CA differs from the token fingerprint | The agent stops before it sends the token | The agent logs the cause and does not retry with that token |
| Renew | Valid client certificate and a new CSR | New certificate, same cluster and generation; ledger entry | Failure: retry with backoff; the old certificate still works |
| No certificate on renew | A call other than enrol without a client certificate | Refused | 401 on that route |
| Revoke | Admin revokes an enrolled cluster | Cluster `revoked` with its time; the next connection and request are refused; the row stays; ledger entry | N/A |
| Enrol again | New token for an enrolled or revoked cluster | New certificate; a certificate of an earlier generation is refused | N/A |
| Agent without settings | No address and no stored identity | The agent runs and waits, with one log line | N/A |

</frozen-after-approval>

## Code Map

- `control-plane/src/main.rs:113-116,220-233` -- the one listener (`ARMOURY_LISTEN_ADDR`, plain HTTP). Add the agent listener beside it; the file has 328 lines, so the new wiring is one call into `agentgw`.
- `control-plane/src/agentgw/` (new; the name is in `architecture.md`) -- the capability: CA, tokens, clusters store, TLS listener, enrol and renew handlers, REST handlers.
- `control-plane/src/auth/session.rs:20-39,99-114` -- reuse the pattern: 32 random bytes, SHA-256 hash as key, one atomic `UPDATE ... RETURNING` to consume.
- `control-plane/src/keyring/mod.rs:114-183` -- `seal`/`open` fit a CA key (record UUID as AAD). `rewrap_previous` names only `inventory.connection_credentials`; extend it for the CA key.
- `control-plane/src/evidence/mod.rs:30-42`, `inventory/store/mod.rs:205-226,268-295` -- `Fact` and `append` in the caller's transaction; the payload pattern without secrets.
- `control-plane/migrations/0009_inventory.sql:23-34`, `src/postgres/migrate.rs:181-235` -- `enable_history`, the "not evidence" comment, the grants. Next migration: `0018`.
- `api/openapi.yaml:385-549`, `inventory/api.rs:53`, `httpapi/mod.rs:39-53` -- operation pattern (`x-armoury-role`, error envelope); a new tag makes a new trait for `Api`.
- `mise-tasks/check/api.test.mjs:13,50-64`, `auth/rbac.rs:165-210` -- the public REST list is fixed and a Bearer header is refused there. Enrollment is not a REST operation; it lives on the agent port.
- `control-plane/tests/blackbox/mod.rs:91-206` -- served-test harness: no TLS client and one port. It needs the agent address in `serve_env`, a second readiness wait and a `rustls` client.
- `control-plane/tests/evidence_coverage.rs:21-39,136-165` -- the history rule for new tables; `evidence_holding` searches the ledger and history for a secret.
- `proto/agent/v1/agent.proto` (9 lines, `Heartbeat` only), `agent-proto/build.rs` -- add the enrol and renew messages; no service yet, so no `tonic` runtime.
- `agent/src/main.rs` (31 lines, no config), `agent/Cargo.toml` -- the agent gets `agent-proto`, `rustls`, `reqwest`, and an `identity/` module.
- `charts/armoury/charts/agent/` -- Deployment and ServiceAccount only, read-only root file system, no values for an address or token, no Role.
- `charts/armoury/charts/control-plane/templates/{deployment.yaml:52-53,agent-service.yaml}`, `values.yaml:11-25` -- port 8443 and its Service exist.
- `web/src/routes/(app)/settings/connections/` (`+page.svelte`, `connections.ts`, each near 250 lines), `web/src/lib/messages/connections.ts`, `web/src/lib/design/CopyButton.svelte` -- clusters get their own component, words and tests; `canManage(role)` hides admin controls.
- `Cargo.toml:11-52` -- exact pins. New: `rcgen` (issue from a CSR), `x509-parser` (read the client certificate), `tokio-rustls`, `hyper-util`. `agent/Dockerfile` and `control-plane/Dockerfile` copy lists need no change (no new crate).

## Tasks & Acceptance

**Execution:**
- [x] T1 `_bmad-output/planning-artifacts/architecture.md`, `epics.md` (ARCH10 line) -- record the approved enrollment design and close the open gap (done at the plan, 2026-12-08) -- AC 1
- [ ] T2 `proto/agent/v1/agent.proto` -- `EnrollRequest {token, csr_der}`, `RenewRequest {csr_der}`, `IdentityResponse {certificate_der, ca_der, not_after}` and an error code enum -- AC 4
- [ ] T3 `control-plane/migrations/0018_agent_clusters.sql`, `src/postgres/migrate.rs` -- schema `agentgw`: `clusters` (name, state, generation, revoked_at; with history), `enrollment_tokens` (hash, expiry, consumed_at; not evidence), `authority` (CA certificate and sealed key; not evidence); grants -- AC 3, 4, 5
- [ ] T4 `control-plane/src/agentgw/{mod.rs,authority.rs,token.rs,store.rs}`, `Cargo.toml` -- CA made one time under an advisory lock and sealed with the keyring; token format, hash and atomic consume; certificate issue from a CSR with the cluster ID and generation; one ledger entry per event -- AC 3, 4, 5, 6
- [ ] T5 `control-plane/src/agentgw/{listener.rs,enrol.rs}`, `src/main.rs` -- `ARMOURY_AGENT_LISTEN_ADDR` (`0.0.0.0:8443`); `rustls` server that asks for a client certificate; `POST` enrol (token, no certificate) and renew (certificate) with protobuf bodies over HTTPS; refuse a revoked cluster or an old generation at accept and on each request -- AC 2, 4, 5
- [ ] T6 `control-plane/src/keyring/mod.rs` -- re-wrap the CA key at a master-key rotation -- AC 3
- [ ] T7 `api/openapi.yaml` + `mise run gen:api`, `control-plane/src/agentgw/api.rs`, `httpapi/mod.rs` -- tag `clusters`: list (auditor), create with a token (admin), new token (admin), revoke (admin) -- AC 3, 5
- [ ] T8 `agent/src/{main.rs,identity/}`, `agent/Cargo.toml` -- settings from the environment; make the key; check the server against the token's CA fingerprint; enrol; store the identity; renew at half the lifetime with backoff; wait without an error when no address is set -- AC 4
- [ ] T9 `charts/armoury/charts/agent/`, `charts/armoury/charts/control-plane/`, `charts/armoury/README.md` -- agent values for the address and the token (in a Secret), the identity Secret right, the lifetimes as control-plane values; new `mise-tasks/check/chart-agent.test.mjs` -- AC 4
- [ ] T10 `web/src/routes/(app)/settings/connections/` (new `Clusters.svelte`, `clusters.ts`, `clusters.test.ts`), `web/src/lib/messages/connections.ts` -- cluster list with state, add a cluster, the token in a code block with Copy and "shown one time", revoke with a confirmation; controls absent below admin -- AC 3, 5
- [ ] T11 `control-plane/tests/{agent_gateway.rs,clusters.rs}`, `tests/blackbox/` (agent port, TLS client), `tests/roles.rs`, `tests/evidence_coverage.rs`, `agent/src/identity/tests.rs` -- the tests of the AC-to-test table -- AC 2 to 6
- [ ] T12 `AGENTS.md` (layout: `agentgw/`, `agent/src/identity/`), `deferred-work.md` -- documents and ledger entries

**Deferred work this story owns or touches:** DW-93 (low, `main.rs`: touched, not settled here), DW-80 (low, `tests/blackbox/mod.rs`: touched), DW-69 (low, `check/lob` R8: the agent gains dependencies), DW-26 (medium: no chart-made secret is added, so it does not grow), DW-40 (medium, Story 10.3: private CA trust; the design must not block it), DW-115 (medium, Story 3.4: a server certificate from the operator's CA; new at this plan).

**Acceptance Criteria:**

**Given** the open architecture gap ARCH10
**When** this story is planned
**Then** the enrollment design (token format and lifetime, identity issuance, rotation, revocation) is recorded as an amendment to `architecture.md` and approved by the user before implementation (ARCH10)
**And** the design keeps the agent outbound-only and works with operator-supplied CAs and egress proxies (R4).

**Given** the agent port from Story 1.2
**When** this story lands
**Then** the control plane serves enrollment, certificate renewal and the revocation check on that port and ends TLS itself with `rustls` (ARCH8); a connection with a revoked or invalid client certificate is refused, proven by a test.

**Given** Settings → Connections (agent install, admin only)
**When** the admin creates an enrollment for a named cluster
**Then** a single-use, time-limited enrollment token is issued and shown once, and only its hash is stored.

**Given** an agent started with the control-plane address and a valid token
**When** it enrols
**Then** it generates its own key, receives a short-lived client certificate bound to that cluster identity, and the token is consumed; a reused or expired token is rejected with a clear error
**And** the agent renews its certificate before expiry without re-enrolment.

**Given** an enrolled cluster
**When** the admin revokes it in Settings
**Then** subsequent agent connections are refused and the cluster is marked revoked with the revocation time; its data is never deleted (Story 3.2 marks its runtime data stale).

**Given** each enrollment, renewal and revocation
**When** it happens
**Then** an evidence entry records it without any secret material.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
| --- | --- | --- | --- |
| 1 | Manual: `architecture.md` holds the amendment with Daniel's choices of 2026-12-08, and the ARCH10 gap line is closed | document | recorded at the plan |
| 2 | `control-plane/tests/agent_gateway.rs::{a_revoked_or_invalid_client_certificate_is_refused, enrolment_is_the_only_call_without_a_client_certificate}` | served, `rustls` client | |
| 3 | `control-plane/tests/clusters.rs::a_token_is_shown_one_time_and_only_its_hash_is_stored`; `tests/roles.rs` (4 new IDs); `web/.../connections/clusters.test.ts` | served + component | |
| 4 | `control-plane/tests/agent_gateway.rs::{an_agent_enrols_with_its_own_key_and_the_token_is_consumed, a_reused_or_expired_token_is_refused, a_certificate_renews_without_a_token}`; `agent/src/identity/tests.rs::{renewal_is_due_at_half_the_lifetime, a_server_outside_the_token_ca_is_refused}`; `mise-tasks/check/chart-agent.test.mjs` | served + unit + chart | |
| 5 | `control-plane/tests/clusters.rs::a_revoked_cluster_is_refused_and_keeps_its_row`; `clusters.test.ts` (revoke absent below admin) | served + component | |
| 6 | `control-plane/tests/evidence_coverage.rs::no_cluster_secret_reaches_ledger_or_history`; `tests/clusters.rs::each_enrollment_renewal_and_revocation_has_one_entry` | served | |

## Implementation Notes

## Spec Change Log

- 2026-12-08 -- Plan, with Daniel present (not an unattended run). The Epic 3 context was compiled new. Daniel answered four open questions: built-in CA with the fingerprint in the token; one Secret for the agent's identity; 30 days as the default certificate lifetime, configurable; enrollment again for the same cluster. The answers are in the frozen block and in `architecture.md` ("Agent enrollment and identity"); the ARCH10 line in `epics.md` is closed. New deferred entry DW-115 (Story 3.4).
- 2026-12-08 -- Daniel approved the plan (CHECKPOINT 1, "Approve and stop"). Status `ready-for-dev`. High risk: the next step is `bmad-testarch-atdd` with this spec path; Build resumes after it.
- 2026-12-08 -- Linear: INF-44 is In Progress. The 12 task issues are not published: `save_issue` answered HTTP 400 (the free issue limit of the workspace), so they are `pending` in the manifest and Reconcile tries again.
- 2026-12-08 -- Note: `epic-3-context.md` was first written before this planning change started, so the jj snapshot put its first version into the earlier change `wxmzzkms`; this change holds the update after the decisions.

## Review Triage Log

## Design Notes

The design is in `architecture.md`, Authentication & Security → "Agent enrollment and identity" (12 points, decided 2026-12-08). Points that the implementation must not lose:

- The control plane takes only the public key from a CSR. It writes the cluster name itself: `urn:armoury:cluster:<uuid>:<generation>`.
- The TLS layer accepts a connection without a client certificate, because enrol has none. Each other route requires one.
- The revocation check reads the cluster row after the handshake and on each request: not revoked, and the generation of the certificate.
- The agent's Role is namespaced. The chart test fails on a ClusterRole that names Secrets.

## Verification

**Commands:**
- `mise run check` -- expected: exit 0
- `mise run check:test-db` -- expected: the new served tests pass with the others
- `mise run check:codeql` -- expected: no result (high-risk story)

**Manual checks:**
- On the `mise run dev` deployment: create a cluster in Settings → Connections, start the agent with the token, see the cluster as enrolled, revoke it, and see the agent refused in its log.

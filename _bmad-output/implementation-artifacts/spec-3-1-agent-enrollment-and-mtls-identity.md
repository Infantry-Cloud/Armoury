---
title: 'Story 3.1: Agent enrollment and mTLS identity'
type: 'feature'
created: '2026-12-08'
status: 'done'
baseline_commit: 'f0ca5c0b4c50c5a613e8611611afb9a9f52a6ba2'
route: 'dispatch'
risk: 'high'
code_review: 'passed'
test_review: 'passed'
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
- [x] T2 `proto/agent/v1/agent.proto` -- `EnrollRequest {token, csr_der}`, `RenewRequest {csr_der}`, `IdentityResponse {certificate_der, ca_der, not_after}` and an error code enum -- AC 4
- [x] T3 `control-plane/migrations/0018_agent_clusters.sql`, `src/postgres/migrate.rs` -- schema `agentgw`: `clusters` (name, state, generation, revoked_at; with history), `enrollment_tokens` (hash, expiry, consumed_at; not evidence), `authority` (CA certificate and sealed key; not evidence); grants -- AC 3, 4, 5
- [x] T4 `control-plane/src/agentgw/{mod.rs,authority.rs,token.rs,store.rs}`, `Cargo.toml` -- CA made one time under an advisory lock and sealed with the keyring; token format, hash and atomic consume; certificate issue from a CSR with the cluster ID and generation; one ledger entry per event -- AC 3, 4, 5, 6
- [x] T5 `control-plane/src/agentgw/{listener.rs,enrol.rs}`, `src/main.rs` -- `ARMOURY_AGENT_LISTEN_ADDR` (`0.0.0.0:8443`); `rustls` server that asks for a client certificate; `POST` enrol (token, no certificate) and renew (certificate) with protobuf bodies over HTTPS; refuse a revoked cluster or an old generation at accept and on each request -- AC 2, 4, 5
- [x] T6 `control-plane/src/keyring/mod.rs` -- re-wrap the CA key at a master-key rotation -- AC 3
- [x] T7 `api/openapi.yaml` + `mise run gen:api`, `control-plane/src/agentgw/api.rs`, `httpapi/mod.rs` -- tag `clusters`: list (auditor), create with a token (admin), new token (admin), revoke (admin) -- AC 3, 5
- [x] T8 `agent/src/{main.rs,identity/}`, `agent/Cargo.toml` -- settings from the environment; make the key; check the server against the token's CA fingerprint; enrol; store the identity; renew at half the lifetime with backoff; wait without an error when no address is set -- AC 4
- [x] T9 `charts/armoury/charts/agent/`, `charts/armoury/charts/control-plane/`, `charts/armoury/README.md` -- agent values for the address and the token (in a Secret), the identity Secret right, the lifetimes as control-plane values; new `mise-tasks/check/chart-agent.test.mjs` -- AC 4
- [x] T10 `web/src/routes/(app)/settings/connections/` (new `Clusters.svelte`, `clusters.ts`, `clusters.test.ts`), `web/src/lib/messages/connections.ts` -- cluster list with state, add a cluster, the token in a code block with Copy and "shown one time", revoke with a confirmation; controls absent below admin -- AC 3, 5
- [x] T11 `control-plane/tests/{agent_gateway.rs,clusters.rs}`, `tests/blackbox/` (agent port, TLS client), `tests/roles.rs`, `tests/evidence_coverage.rs`, `agent/src/identity/tests.rs` -- the tests of the AC-to-test table -- AC 2 to 6
- [x] T12 `AGENTS.md` (layout: `agentgw/`, `agent/src/identity/`), `deferred-work.md` -- documents and ledger entries

**Deferred work this story owns or touches:** DW-93 (low, `main.rs`: touched, not settled here), DW-80 (low, `tests/blackbox/mod.rs`: touched), DW-69 (low, `check/lob` R8: the agent gains dependencies), DW-26 (medium: no chart-made secret is added, so it does not grow), DW-40 (medium, Story 10.3: private CA trust; the design must not block it), DW-115 (medium, Story 3.4: a server certificate from the operator's CA; new at this plan).

**Acceptance tests (ATDD, 2026-12-08; red before the code; `_bmad-output/test-artifacts/atdd-checklist-3-1-agent-enrollment-and-mtls-identity.md`):**
- `control-plane/tests/agent_gateway.rs` -- `enrolment_is_the_only_call_without_a_client_certificate`, `a_revoked_or_invalid_client_certificate_is_refused` (AC 2); `the_ca_survives_a_restart_and_a_master_key_rotation`, `a_lifetime_outside_its_range_refuses_the_start` (AC 4; T4, T5, T6)
- `control-plane/tests/agent_enrollment.rs` -- `an_agent_enrols_with_its_own_key_and_the_token_is_consumed`, `a_reused_or_expired_token_is_refused`, `a_certificate_renews_without_a_token` (AC 4)
- `control-plane/tests/clusters.rs` -- `a_token_is_shown_one_time_and_only_its_hash_is_stored` (AC 3), `a_revoked_cluster_is_refused_and_keeps_its_row` (AC 5), `each_enrollment_renewal_and_revocation_has_one_entry` (AC 6)
- `control-plane/tests/evidence_coverage.rs` -- `no_cluster_secret_reaches_ledger_or_history`; the marker list has `agentgw.enrollment_tokens` and `agentgw.authority` (AC 6)
- `control-plane/tests/roles.rs` -- the route test has the four cluster operations and their roles (AC 3, AC 5)
- `mise-tasks/check/chart-agent.test.mjs` -- the address and the token Secret, the one Secret right, the listener and lifetime values, the README (AC 4)
- `web/src/routes/(app)/settings/connections/clusters.test.ts` -- state words, the list, the admin-only controls, the token block (AC 3, AC 5)
- Support: `control-plane/tests/blackbox/{agent_port,tls_capture,agent_messages,agent_identity,clusters}.rs`, `blackbox/mod.rs`; test dependencies `rcgen`, `x509-parser`, `prost-reflect` in `Cargo.toml`
- Left to Build: `agent/src/identity/tests.rs` (a test of a module that does not exist stops the agent crate from compiling)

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

### Review Findings

Code Review (fresh session, unattended, 2026-12-09). Range `jj diff --git --from b73de866 --to @` (ATDD `rpknuxuv`, `nrvztqtr`; build `rnzrxsnn`; merge `kxroyony`; `lxwtmprx`; `zokunrwu`; review fixes `ppnqxvsm`). Layers: Blind Hunter and Edge Case Hunter and Verification Gap, each on group A (control plane, proto, API) and group B (agent, chart, web, tasks); Acceptance Auditor on the whole diff. Generated code was left out. 19 patch, 5 defer, 17 rejected; no decision is open.

- [x] [Review][Patch] The agent port has no request deadline: a client without a certificate sends its headers and then trickles the body for ever (medium) [control-plane/src/agentgw/enrol.rs:58]
- [x] [Review][Patch] `cluster.enrolled` and `cluster.certificate_renewed` write `not_after` as Unix seconds, the other cluster entries write RFC 3339 (low) [control-plane/src/agentgw/store.rs:193]
- [x] [Review][Patch] The CA rotation test restarts without the previous key before the spawned re-wrap commits, and never checks the re-wrap (low) [control-plane/tests/agent_gateway.rs:180]
- [x] [Review][Patch] The grant comment says "the CA is written once", but the re-wrap needs `UPDATE` (low) [control-plane/src/postgres/migrate.rs:227]
- [x] [Review][Patch] The `httpapi` unit test reads `ARMOURY_AGENT_*` from the process environment and panics on a bad value (low) [control-plane/src/httpapi/tests.rs:90]
- [x] [Review][Patch] The README tells the operator to delete the identity Secret to enrol again; with the spent token still in the values the agent then stops at `TOKEN_USED` (medium) [charts/armoury/README.md:141]
- [x] [Review][Patch] The agent values comment says the token is "valid 1 hour"; the lifetime is `control-plane.agentPort.tokenLifetime` (low) [charts/armoury/charts/agent/values.yaml:19]
- [x] [Review][Patch] `agent/src/identity/mod.rs` has 331 lines, above the 300-line rule (low) [agent/src/identity/mod.rs]
- [x] [Review][Patch] No test maps an identity to the Secret data and back; a key-name typo loses the identity at the first restart (medium) [agent/src/identity/secret.rs:40]
- [x] [Review][Patch] `clusters.test.ts` keeps the ATDD glob scaffolding and copies the `Cluster` contract type (low) [web/src/routes/(app)/settings/connections/clusters.test.ts:11]
- [x] [Review][Patch] No test clicks "New token" and sees the token block (medium) [web/e2e/connections.spec.ts:79]
- [x] [Review][Patch] A rolling update runs two agent Pods that both write the one identity Secret (low) [charts/armoury/charts/agent/templates/deployment.yaml:9]
- [x] [Review][Patch] Nothing tests that the port's server certificate is issued again when it is due (medium) [control-plane/src/agentgw/listener.rs:187]
- [x] [Review][Patch] The "CSR that does not verify" tests send bytes that do not parse; no test sends a CSR with a bad signature (medium) [control-plane/src/agentgw/authority.rs:250]
- [x] [Review][Patch] No served test posts a padded cluster name and sees it trimmed, or a padded duplicate get 409 (low) [control-plane/tests/clusters.rs:21]
- [x] [Review][Patch] No test shows that a taken or malformed agent port address refuses the start (low) [control-plane/tests/agent_gateway.rs:198]
- [x] [Review][Patch] No test sends an enrol body over 64 KiB (low) [control-plane/src/agentgw/enrol.rs:63]
- [x] [Review][Patch] The agent and the control plane each copy the port paths, the token prefix and the server name (low) [agent/src/identity/client.rs:28]
- [x] [Review][Patch] No test fails when the handshake-time revocation check goes: every case accepts any refusal (low) [control-plane/tests/agent_gateway.rs:129]
- [x] [Review][Defer] A leaked key of the current generation renews without end; only a revocation or a new enrolment stops it [control-plane/src/agentgw/enrol.rs:172] — deferred: DW-120, owner Story 3.3 (the frozen matrix keeps the old certificate valid after a renewal; the fix changes the design)
- [x] [Review][Defer] The agent Role's `create` on Secrets cannot name its object, so the agent can make a service-account-token Secret under its identity name and read another account's token [charts/armoury/charts/agent/templates/role.yaml:10] — deferred: DW-121, owner Story 3.2 (its install and RBAC text; the chart-made Secret needs an adoption path for agent-made Secrets)
- [x] [Review][Defer] A lost enrolment answer spends the token; each retry makes a new key [agent/src/identity/mod.rs:176] — deferred: DW-118 extended (Story 3.3)
- [x] [Review][Defer] The handshake and header timeouts of the agent port have no test [control-plane/src/agentgw/listener.rs:33] — deferred: DW-122, owner Story 3.3 (a test waits 10 to 30 s)
- [x] [Review][Defer] No automated check runs the agent's own client against the real port, and nothing ties the agent's environment names to the chart [agent/src/identity/client.rs:105] — deferred: DW-123, owner Story 3.2 (it deploys a reporting agent in e2e)

**Rejected:**
- low: Enrol and revoke/new token lock the token and cluster rows in opposite order. Rare, Postgres aborts one side, and both outcomes are safe (Build triage 4).
- low: No cap on agent-port connections. The handshake, header and new request deadlines bound each connection; the REST port has no cap either.
- low: An agent port whose CA never opens is not in `/readyz`. A keyring failure already shows in the connection credentials (Build triage 12).
- low: A token withdrawn by a second revocation has no ledger entry. The UI shows no Revoke on a revoked row; the fix adds an entry type.
- false: Cluster state as bare strings maps an unknown value to `pending`. The `state` CHECK constraint admits only the three values.
- low: `create` and `new_token` repeat ten lines. A refactor, no user harm.
- low: The name's `maxLength` is checked before the trim, and uniqueness is case-sensitive. Rare; a contract change.
- low: A revoked or expired agent retries hourly at `warn`. The log names both causes (Build triage 7); Story 3.3 owns the retry rules.
- low: The README describes proxies, but the agent chart has no proxy value. Proxy wiring is Story 3.4 (frozen "Never").
- low: The chart does not validate the address or a token without an address (Build triage 11).
- low: `control-plane/tests/clusters.rs` has 310 lines. Fifteen test files are above 300; a split moves AC-to-test rows.
- low: "New token" on one cluster replaces another cluster's token on screen. The admin asked for it; the other token stays valid and can be issued again.
- low: "enrolment" and "enrollment" both appear in prose. Cosmetic.
- low: Each e2e run adds a revoked cluster row. Only the shared dev namespace keeps them; the `clustersKey` comment names the scale anchor, not a limit.
- low: An expired certificate renews on a held keep-alive connection. It gains nothing that a renewal before the expiry does not give.
- low: A renewal that meets a wrong server logs the generic retry text. Rare (a new CA); the fix adds a branch.
- low: The list test renders a time in the runner's zone. It fails only at UTC+14 or UTC−11; CI runs in UTC.

### Test Review Findings

TEA test review (fresh session, unattended, 2026-12-09) of the story's tests in the range `b73de866` to `ppnqxvsm`; report `_bmad-output/test-artifacts/test-reviews/test-review-3-1-agent-enrollment-and-mtls-identity.md` (79/100, C, Request Changes). Every test that the `## AC-to-test` table names exists and exercises its AC; the rows are true. Two findings are open at medium or above, so Build fixes them as ordinary test changes.

- [x] [TestReview][Fix] The expired-token case waits on the local clock, but the token expires on the database clock (another host); a test host that runs ahead gets a certificate and fails at `TOKEN_EXPIRED`. Fix: before the late enrolment, poll `SELECT now() > $1` (bound to `short.expires_at`) on the database (medium; registry H2) [control-plane/tests/agent_enrollment.rs:197]
- [x] [TestReview][Fix] No test fails when the generation check goes from `store::admitted` (the handshake and the `admit` layer): the earlier-generation certificate is checked with `is_refusal()`, and the renew handler's own check still answers 403. Fix: require `Answer::Closed` for that certificate, as the revoked loop at line 131 does; the same at `clusters.rs:224` (medium, AC 2) [control-plane/tests/agent_gateway.rs:108]
- [x] [TestReview][Fix] Each e2e run leaves a live token for a revoked cluster in the shared dev namespace ("New token" after the revocation); an enrolment with it clears the revocation. Fix: revoke the cluster again in `finally` (low) [web/e2e/connections.spec.ts:85]
- [x] [TestReview][Fix] The AC 3 row names no test of "single-use, time-limited". Fix: add `agent_enrollment.rs::a_reused_or_expired_token_is_refused` to that row (low) [this spec, `## AC-to-test`]
- [x] [TestReview][Fix] The one-entry check reads only the `cluster:<id>` subject, so a second entry under another subject passes. Fix: also count `entry_type LIKE 'cluster.%'` (low, AC 6) [control-plane/tests/clusters.rs:258]
- [x] [TestReview][Fix] The port client maps a client timeout to `Answer::Closed`, so a hung server reads as a refusal at the last call of a test. Fix: return an error on `error.is_timeout()` (low) [control-plane/tests/blackbox/agent_port.rs:257]
- [x] [TestReview][Note] Registry structure rows, triaged low (they do not change whether a test can fail): M3 at `clusters.rs:21`, `agent_gateway.rs:21`, `connections.spec.ts:15`; M2 at `clusters.rs:46`; M4 at `clusters.test.ts:54`, `chart-agent.test.mjs:16` (the repository's `node:test` files use no `describe`); M1 at `connections.spec.ts:90` (web-first assertion retries); six L6 unnamed values. Optional.

Second run (fresh session, unattended, 2026-12-09) on the fix change `znvzovsm`; the same report, now 85/100 (B, Approve with Comments). All six fixes are in the code, and each test can fail:
- The expired-token wait polls `SELECT now() > $1::timestamptz` on an autocommit connection, the clock that `consume` checks (`store.rs:133`) [control-plane/tests/agent_enrollment.rs:197]
- Without the handshake check (`listener.rs:118`), the `admit` layer answers 403 `CERTIFICATE_REFUSED` (`Answer::Refused`), so the new `Answer::Closed` checks fail; the open-connection case still covers `admit` [control-plane/tests/agent_gateway.rs:108, control-plane/tests/clusters.rs:224]
- `ELSEWHERE` counts `cluster.%` entries under any other subject; each `#[sqlx::test]` has its own database and the test makes one cluster, so 0 is exact [control-plane/tests/clusters.rs:15]
- A client timeout is a test error on the send and on the body read [control-plane/tests/blackbox/agent_port.rs:260]
- The e2e `finally` revokes the run's cluster and never hides the first failure; the AC 3 row names the single-use and lifetime test.
No high or medium finding is open. Only the registry structure rows above stay (low for the verdict, optional).

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
| --- | --- | --- | --- |
| 1 | Manual: `architecture.md` holds the amendment with Daniel's choices of 2026-12-08, and the ARCH10 gap line is closed | document | recorded at the plan |
| 2 | `control-plane/tests/agent_gateway.rs::{a_revoked_or_invalid_client_certificate_is_refused, enrolment_is_the_only_call_without_a_client_certificate}` | served, `rustls` client | pass (`check:test-db`, 2026-12-08) |
| 3 | `control-plane/tests/clusters.rs::a_token_is_shown_one_time_and_only_its_hash_is_stored`; `tests/agent_enrollment.rs::a_reused_or_expired_token_is_refused` (single use, time limited); `tests/roles.rs::every_route_admits_its_role_and_above_and_refuses_every_other_caller` (4 new IDs and their roles); `web/.../connections/clusters.test.ts::{the token block shows the token one time…, analysts and auditors see no cluster control…}`; `web/e2e/connections.spec.ts::an admin tests an unreachable registry, then adds and revokes a cluster` | served + component + e2e | pass (`check:test-db`, `check:web`, e2e on dev, 2026-12-08) |
| 4 | `control-plane/tests/agent_enrollment.rs::{an_agent_enrols_with_its_own_key_and_the_token_is_consumed, a_reused_or_expired_token_is_refused, a_certificate_renews_without_a_token}`; `tests/agent_gateway.rs::{the_ca_survives_a_restart_and_a_master_key_rotation, a_lifetime_outside_its_range_refuses_the_start}`; `agent/src/identity/tests.rs::{renewal_is_due_at_half_the_lifetime, a_server_outside_the_token_ca_is_refused, only_another_ca_or_name_is_a_wrong_server, the_start_enrols_only_with_a_token_that_did_not_make_the_stored_identity, a_refusal_is_final_and_a_server_error_is_tried_again, the_identity_secret_reads_back_what_it_stores}`; `control-plane/src/agentgw/{listener.rs::a_due_server_certificate_is_replaced_and_a_current_one_is_kept, authority.rs::a_client_certificate_names_only_its_cluster_and_generation}` (a forged CSR signature); `mise-tasks/check/chart-agent.test.mjs::{agent gets the control-plane address…, a new enrollment token rolls the agent Pod…, control plane gets the agent listener address and the lifetimes}` | served + unit + chart | pass (`check:test-db`, `check:test-rust`, `check:test-tasks`, 2026-12-08) |
| 5 | `control-plane/tests/clusters.rs::a_revoked_cluster_is_refused_and_keeps_its_row`; `tests/agent_gateway.rs::a_revoked_or_invalid_client_certificate_is_refused` (an open connection); `clusters.test.ts::analysts and auditors see no cluster control…` (revoke absent below admin); `web/e2e/connections.spec.ts` (revoke through the confirmation) | served + component + e2e | pass (`check:test-db`, `check:web`, e2e on dev, 2026-12-08) |
| 6 | `control-plane/tests/evidence_coverage.rs::no_cluster_secret_reaches_ledger_or_history` (secrets and the exact payload keys); `tests/clusters.rs::each_enrollment_renewal_and_revocation_has_one_entry` | served | pass (`check:test-db`, 2026-12-08) |

Matrix row "Agent without settings" is a one-line branch of `identity::run` (no test); the dev check of 2026-12-08 saw its one log line.

## Implementation Notes

- Token text: `armoury-enroll-v1.<32 random bytes>.<SHA-256 of the CA SubjectPublicKeyInfo>`, both parts base64url without padding. A token whose fingerprint is not this CA's counts as `TOKEN_INVALID`.
- The CA opens lazily (`OnceCell`) so the start does not wait for the database; the agent port binds at the start (a taken port refuses it) and accepts once the CA is open.
- The server certificate (`agents.armoury.internal`, 7 days) is issued in memory and again at half its lifetime; the agent checks that name, not the dialled address.
- The agent keeps its stored identity when a new token is refused (used, expired, wrong server); the next renewal shows a revocation. Story 3.2's stream will show it at once.
- The agent port drops a connection that sends no request headers in 30 s. A second revocation keeps the first `revoked_at` and withdraws an unused token. The agent reads its Secret again until it can, waits at least 1 min between renewals, and treats a certificate validity error as one to try again (only another CA or name is final).

## Spec Change Log

- 2026-12-08 -- Plan, with Daniel present (not an unattended run). The Epic 3 context was compiled new. Daniel answered four open questions: built-in CA with the fingerprint in the token; one Secret for the agent's identity; 30 days as the default certificate lifetime, configurable; enrollment again for the same cluster. The answers are in the frozen block and in `architecture.md` ("Agent enrollment and identity"); the ARCH10 line in `epics.md` is closed. New deferred entry DW-115 (Story 3.4).
- 2026-12-08 -- Daniel approved the plan (CHECKPOINT 1, "Approve and stop"). Status `ready-for-dev`. High risk: the next step is `bmad-testarch-atdd` with this spec path; Build resumes after it.
- 2026-12-08 -- Linear: INF-44 is In Progress. The 12 task issues are not published: `save_issue` answered HTTP 400 (the free issue limit of the workspace), so they are `pending` in the manifest and Reconcile tries again.
- 2026-12-08 -- Note: `epic-3-context.md` was first written before this planning change started, so the jj snapshot put its first version into the earlier change `wxmzzkms`; this change holds the update after the decisions.
- 2026-12-08 -- ATDD (unattended run, `bmad-testarch-atdd`). The failing acceptance tests are written: 13 served tests fail (10 on "the agent port does not listen", the lifetime test, the route test and the marker test) and the 2 unchanged tests of those files pass; 4 chart tests fail; 4 Vitest tests fail. Every test compiles. `cargo fmt`, clippy, `cargo deny`, ESLint, Prettier and `svelte-check` are clean. The checklist has the evidence. Dev deployment (`/api/v1/readyz` 200): `GET /api/v1/clusters` answers 404 and port 8443 of the control-plane Pod refuses the connection, so it serves none of the story yet.
- 2026-12-08 -- ATDD: the tests fix these interfaces; Build can change one with a reason in this log.
  - Agent port: `POST /agent/v1/enroll` and `POST /agent/v1/renew`, bodies `application/x-protobuf`. Answer 200 with `IdentityResponse` (`not_after` is an int64 of Unix seconds). Any other answer holds `armoury.agent.v1.IdentityError` with an enum field `code`, whose value names end with `TOKEN_INVALID` (unknown and malformed), `TOKEN_USED`, `TOKEN_EXPIRED` and `CERTIFICATE_REQUIRED` (HTTP 401). Token errors are 4xx. A refused certificate ends the connection or gets 401 or 403.
  - Server chain: the listener presents its certificate and the CA certificate. The token fingerprint is the SHA-256 of the CA's DER SubjectPublicKeyInfo, base64url without padding. The server certificate has one DNS name; the agent verifies that name.
  - Token: both parts are base64url without padding, 32 bytes each. The stored hash is the SHA-256 of the 32 random bytes (bytea or hex), in `agentgw.enrollment_tokens` only. A new token removes the row of an unused one.
  - Settings: `ARMOURY_AGENT_LISTEN_ADDR`, `ARMOURY_AGENT_CERTIFICATE_LIFETIME` (`720h`; `1h` to `2160h`), `ARMOURY_AGENT_TOKEN_LIFETIME` (`1h`; above zero, at most `24h`; `1s` is valid). A value outside its range refuses the start, and the message names the variable.
  - REST: `GET /api/v1/clusters` (`listClusters`, auditor; `{items}`), `POST /api/v1/clusters` (`createCluster`, admin; body `{name}`; 201 `ClusterEnrollment {cluster, token, expires_at}`; 409 `name_in_use`; 400 `invalid_request` for a blank name), `POST /api/v1/clusters/{id}/enrollments` (`createClusterEnrollment`, admin; 201 `ClusterEnrollment`), `POST /api/v1/clusters/{id}/revocations` (`revokeCluster`, admin; 200 `Cluster`). `Cluster` has `id`, `name`, `state` (`pending`, `enrolled`, `revoked`) and `revoked_at` only while revoked. An unknown ID gives 404 `not_found`.
  - Ledger: subject `cluster:<id>`; the payload of `cluster.enrolled` and `cluster.certificate_renewed` holds the SHA-256 of the certificate DER in hex and `generation`. A new token writes `cluster.enrollment_created` again.
  - Database: `agentgw.clusters` (`id` uuid, `name`) with `agentgw.clusters_history`; `agentgw.enrollment_tokens` and `agentgw.authority` are marked "not evidence".
  - Chart: `agent.controlPlane.address` (one `ARMOURY_*` variable of the agent), `agent.enrollment.token` (in a Secret that only the agent reads), `control-plane.agentPort.certificateLifetime` and `.tokenLifetime`. Each rule of the agent's Role with a verb other than `create` names one Secret, and that Secret is none of the control plane's.
  - Web: `clusters.ts` exports `clustersKey` (the list query key; no pages) and `clusterState(cluster, timeZone?)`. The token block is its own component, `EnrollmentToken.svelte` (props `token`, `expiresAt`), because the Vitest setup renders on the server and cannot click.
- 2026-12-08 -- ATDD: differences from the plan. `agent_gateway.rs` is split: the AC 4 tests are in `agent_enrollment.rs` (the file limit). `agent/src/identity/tests.rs` is not written: a test of a missing module stops the agent crate from compiling, so Build writes it with T8. The test bodies come from `agent.proto` at run time (`prost-reflect`, `protox`), so the tests compile before T2. `rcgen` and `x509-parser` are in `Cargo.toml` now, as test dependencies; T4 uses them in the product.
- 2026-12-08 -- Unattended: mode Create (the first option of the workflow menu); AI generation, sequential, no subagent.
- 2026-12-08 -- Unattended: other agent sessions wrote in the same jj working copy during this stage (changes for DW-111, DW-112 and DW-113). The first ATDD change `nsmkkytl` stayed empty, and the three `Cargo` files of this stage went into `twzvmtsy` (`fix(chart)`, DW-111). To keep the red tests out of the other sessions' changes, the stage worked in a copy under `target/atdd31/` and put its files into the new change `rpknuxuv` in one step; `nrvztqtr` holds the closing notes and one test correction. The copy stays as a backup until Build starts. Daniel decides if the history needs a split.
- 2026-12-08 -- Linear: no write. INF-44 is In Progress and the manifest has no ATDD item.
- 2026-12-08 -- Merge (Epic 2 end session, Daniel present): change `chore(story-3.1): join the Story 3.1 work with the Epic 2 line` has two parents, the Epic 2 line (`develop` plus the BMAD hand-off feature) and `rnzrxsnn` (this story's build, stopped by `ENOSPC` at 17:07Z). One conflict, in `tests/evidence_coverage.rs`, was resolved (the Epic 2 line moved `CONNECTIONS_HISTORY` to `blackbox/evidence_search.rs`). The control plane now has two test programs (`autotests = false`): `agent_enrollment.rs`, `agent_gateway.rs` and `clusters.rs` lost their own `mod blackbox;` and are declared in `tests/database.rs`. After the merge: `check:rust` exit 0; `check:test-rust` 228 passed; `check:test-db` not run (149 tests listed). `check:fast` fails at `web` with one test that this story must update: `web/src/routes/(app)/surfaces.test.ts:236` expects the Settings → Connections controls of an admin without the new `button:Add a cluster`. The dev database is at schema 17 and this story adds migration 0018, so run `mise run dev:migrate` before a dev check. The build stage resumes from here.
- 2026-12-08 -- Build resumed (unattended run) in the new change `zokunrwu` (`feat(story-3.1): finish agent enrollment and mTLS identity`); its parent `lxwtmprx` is the Epic 2 note on top of the merge. `baseline_commit` stays `f0ca5c0b` (the ATDD tip). Because of the merge, the story diff is `jj diff --git --from b73de8665bed860e87d5c4e21688d3019ce62fb6 --to @` (the Epic 2 parent of the merge to the tip): ATDD, the implementation in `rnzrxsnn` and this change. State at resume: the code for T2 to T11 exists in `rnzrxsnn`; check each task against the code before you mark it. `check:rust` exit 0. `check:fast` fails only at `web/src/routes/(app)/surfaces.test.ts:236` (the admin controls now include `button:Add a cluster`, which AC 3 adds). T12 (`AGENTS.md`) is not done. `check:test-db` has not run on this code. The dev deployment serves the story code but answers 503 on `/api/v1/readyz` (schema 17, needs 18): run `mise run dev:migrate` before a dev check.
- 2026-12-08 -- Unattended: resume the build in a new change on top of the merge and keep `baseline_commit`; review the range from the Epic 2 parent of the merge.
- 2026-12-08 -- Build finished (unattended run, child worker in `zokunrwu`). T2 to T11 checked against the code from `rnzrxsnn`; T12 done (`AGENTS.md` layout: `agentgw/`, `agent/src/identity/`, the `agentgw` schema; progress lines on DW-69, DW-80, DW-93). Changes: `web/.../surfaces.test.ts` expects `button:Add a cluster` among the admin's Connections controls (AC 3 adds it). `tests/blackbox/evidence_search.rs` searches with `strpos` instead of `LIKE`: the Epic 2 helper refused a value with `_`, and a base64url token part can hold one; `strpos` matches literally, so the search is as strict as before for every value (the test was correct; the helper was too narrow). The agent saves its identity with retries after enrolment (the token is spent, so a failed save must not lose the key), and keeps its stored identity when a new token is refused.
- 2026-12-08 -- Verification: `mise run check` exit 0 (test-rust 228 passed, web 534 passed). `mise run check:test-db` 149 of 149 passed (the first run failed only at `no_cluster_secret_reaches_ledger_or_history` on the `LIKE` helper above). Dev (`mise run dev:migrate`, `/api/v1/readyz` 200 at schema 18): `POST /api/v1/clusters` 201 with the token, the same name 409; the in-cluster agent (`kubectl set env` on `armoury-agent`: address `armoury-agent-port:8443` and the token) enrolled under the chart's Role and wrote `armoury-agent-identity` (`ca`, `certificate`, `key`, `token-sha256`), renewal due in 15 days; a restart kept the identity without a new enrolment; with the agent's stored certificate, renew answered 200, without a certificate 401 `CERTIFICATE_REQUIRED`; after the revocation the connection ended with no answer and the row stayed with `revoked_at`; a new token enrolled again (generation 3) and the generation-1 certificate stayed refused; the used first token logged `IDENTITY_ERROR_CODE_TOKEN_USED`. Ledger of the cluster: `cluster.enrollment_created`, `cluster.enrolled`, `cluster.certificate_renewed`, `cluster.revoked` with no token, hash or key. Playwright (temporary spec, deleted): admin adds a cluster in Settings → Connections and sees the token block with Copy. The agent Deployment's env was set back to the chart values; the clusters `dev-check-31` (revoked) and `dev-ui-*` (pending) and the agent's identity Secret stay in the dev namespace.
- 2026-12-08 -- `mise run check:codeql`: the first run gave 8 `rust/cleartext-logging` results, all in assertion messages of `tests/agent_enrollment.rs` and `tests/agent_gateway.rs` that printed a certificate, its lifetime or its generation. The messages are now fixed text; no assertion condition changed. The second run: "codeql: no results", exit 0; `mise run check` exit 0 again after the change (`check:test-db` ran before it, on the same conditions). Not done in this session: the Build review layers (separate reviewers; this worker may not start subagents). Status stays `in-progress` for the parent to decide.
- 2026-12-08 -- Build review (unattended run): four layers on `anthropic/claude-fable-5-2` over the story diff (`b73de866` to `@`), 29 findings (see the triage log). 21 patched in `zokunrwu` by this session, 1 deferred (DW-118, owner Story 3.3), 7 rejected with evidence. Changes: agent port header timeout and accept back-off; a second revocation withdraws an unused token; the agent reads its Secret again until it can, waits at least 1 min between renewals, keeps a clock error retryable and logs a refused renewal plainly; the chart restarts the agent Pod for a new token; the token block names its cluster and only a revocation of that cluster hides it. New tests: three agent unit tests, `reissue_at`, served cases (open connection, token from before a revocation, second revocation, `REQUEST_INVALID`, the server name, payload keys), chart names and the rollout, literal state words, and the cluster steps in `web/e2e/connections.spec.ts`. `EnrollmentToken.svelte` gets an optional `cluster` prop (the ATDD props stay). The test count of renewals stays 3: the open-connection control replaces the separate one.
- 2026-12-08 -- Unattended: no loopback for any finding. Each spec-level finding was patched inside the ACs or deferred; a revert of the earlier stage changes would need history edits that jj-vcs.md leaves to Daniel.
- 2026-12-08 -- Verification after the review patches: `mise run check` exit 0; `mise run check:codeql` "no results"; `check:test-db` 149 of 149 (one run before failed only at `agent_gateway`, a wrong renewal count in the new test, fixed; the next run failed only at `enumeration::a_stopped_enumeration_resumes_at_its_cursor`, untouched by this story, DW-119; the third run passed all). Dev (`/api/v1/readyz` 200, schema 18): `mise exec` Playwright `e2e/connections.spec.ts` passed against `localhost:8080` (add a cluster, token block with Copy, revoke through the confirmation, reload); the API revoked cluster `dev-rev2-1796803054`, issued a new token and revoked again: the same `revoked_at`, no unused token row, one `cluster.revoked` entry. Not run on dev: the agent changes of the review (the dev agent image predates them; `okteto deploy` rebuilds it); their unit tests pass.
- 2026-12-09 -- Linear: drift gate `plan --check` exit 0; INF-44 moved to In Review with its activity note (comment `815aacd3`, marker `in-review:zokunrwu`), saved in the manifest. The 12 task issues stay `pending` (the free issue limit); Reconcile retries them.
- 2026-12-08 -- Unattended: Build complete; status `done` for the loop, sprint status `review`. Next: `bmad-code-review` in a fresh session (high risk).
- 2026-12-09 -- Code Review (fresh session, unattended run) in the new change `ppnqxvsm` (`fix(story-3.1): address code review findings`), range `b73de866` to `@`. 41 findings after triage (see "Review Findings"): 19 patched, 5 deferred (DW-118 extended; new DW-120 to DW-123), 17 rejected. Patches: a 30 s request deadline on the agent routes (408 without a code, so the agent tries again); `not_after` in RFC 3339 in the certificate ledger entries; the port paths, body type, token prefix and server name in `agent_proto::port` for both binaries; the agent's `Settings` in `identity/settings.rs` and its Store retries in `secret.rs` (`mod.rs` 268 lines) with pure Secret data mapping; `strategy: Recreate` for the agent Deployment; README and values text. New tests: `the_identity_secret_reads_back_what_it_stores`, `a_due_server_certificate_is_replaced_and_a_current_one_is_kept`, a forged CSR signature, a padded cluster name (trimmed, and 409 for a padded duplicate), a malformed and a taken agent address, a 413 for an enrol body over 64 KiB, `Answer::Closed` for a new connection after a revocation, the rotation test waits for the re-wrap, the `Recreate` chart assertion, and the "New token" step in `web/e2e/connections.spec.ts`. `clusters.test.ts` imports the module, the component and the `Cluster` type directly (no ATDD glob, no copied type); no assertion changed.
- 2026-12-09 -- Unattended: chunk the 6401-line review diff (generated code left out) into two groups for the hunter layers; the Acceptance Auditor read the whole diff.
- 2026-12-09 -- Unattended: apply every patch (option 1 of the patch menu).
- 2026-12-09 -- Unattended: the decision-needed finding on the agent Role's `create` right is deferred to Story 3.2 (DW-121), not patched: the recommended chart-made Secret collides with the agent-made `armoury-agent-identity` in the dev namespace, `helm upgrade` refuses to adopt it, and this session may not delete that Secret (AGENTS.md D3).
- 2026-12-09 -- Unattended: the decision-needed finding on renewal by a leaked key of the current generation is deferred to Story 3.3 (DW-120): every fix changes the frozen I/O matrix ("the old certificate still works").
- 2026-12-09 -- Dev check (`/readyz` 200, schema 18): `POST /api/v1/clusters` with `"  review-31-1796806872 "` answered 201 with the trimmed name; a raw protobuf enrol over the agent port (port-forward to 8443, an OpenSSL P-256 CSR) answered 200; the ledger holds `cluster.enrollment_created` and `cluster.enrolled` with `"not_after": "2027-01-08T09:01:13Z"` and no token; headers with `Content-Length: 100` and no body got `408 Request Timeout` after 30 s, so the deployment served the review patch. `web/e2e/connections.spec.ts` passed against `localhost:8080` (add, token block, revoke, New token on the revoked cluster, reload). The pending cluster `review-31-1796806872` and the e2e cluster stay in the dev namespace. Not run on dev: the agent binary (its dev image predates the review; DW-123).
- 2026-12-09 -- Verification after the last review patch: `mise run check:test-db` 149 of 149 passed (exit 0, 619 s; the new served assertions included). The first `mise run check` failed at `api`: `cargo fmt --all` had reformatted the generated server crate; `mise run gen:api` wrote it again (no generated file in the change now), and `mise run check` then passed (exit 0; Rust unit tests 234 of 234, web 534 of 534, `api` matches). `check:test-db` ran before that regeneration, on code that differed only in the formatting of generated files. `mise run check:codeql` was not run in this stage; the close stage runs it before the push. No CI run exists for this change (no push during a story).
- 2026-12-09 -- Unattended: verdict `code_review: 'passed'`: no required finding is open (19 patched, 5 deferred with owners, no high). Spec status stays `done` and sprint status `review`; next: the TEA test review (`bmad-testarch-test-review`).
- 2026-12-09 -- Linear: no write. The verdict is `passed`, so INF-44 stays In Review; the close stage publishes Done.
- 2026-12-09 -- TEA test review (fresh session, unattended run) in the new change `xzwqwslv` (`docs(story-3.1): record the TEA test review`). Six read-only reviewers: four registry workers (determinism, isolation, maintainability, performance) and two AC auditors (AC 2 and 4; AC 1, 3, 5 and 6). Result: 79/100 (C), 1 registry HIGH, 7 MEDIUM, 6 LOW; the AC-to-test rows are true. Open at medium or above: the expired-token clock comparison and the untested generation check at the handshake (see "Test Review Findings"). Dev: `/readyz` 200; `mise run e2e` 53 of 53 passed against `localhost:8080`, `connections.spec.ts` included.
- 2026-12-09 -- Unattended: mode Create (the first option of the workflow menu); execution mode subagent.
- 2026-12-09 -- Unattended: `anthropic/claude-fable-5-2` answered HTTP 429 (rate limit) for all six launches and a one-word probe, so the reviewers ran on the session model (the policy fallback).
- 2026-12-09 -- Unattended: the registry MEDIUM structure rows (M1, M2, M3, M4) are triaged low for the verdict; they do not change whether a test can fail. Verdict `test_review: 'changes-requested'` on the two medium findings; spec status `in-progress` so that Build fixes the tests. No finding needs a product decision, so no deferred entry is added.
- 2026-12-09 -- Linear: drift gate `plan --check` exit 0; INF-44 moved from In Review to In Progress (open test findings) with its activity note (comment `7a2f58ae`, marker `in-progress:test-review-xzwqwslv`), saved in the manifest. Sprint status stays `review`.
- 2026-12-09 -- Build (unattended run) fixed the six TEA test findings in the change `znvzovsm` (`test(story-3.1): address the TEA test review findings`); test changes only, no product code. `agent_enrollment.rs`: the late enrolment waits until the database clock passes `short.expires_at` (`SELECT now() > $1::timestamptz`), not the local clock. `agent_gateway.rs` and `clusters.rs`: a certificate of an earlier generation must get `Answer::Closed` (the handshake check), not any refusal. `clusters.rs`: the one-entry test also counts `cluster.%` entries under any other subject (must be 0). `blackbox/agent_port.rs`: a client timeout is a test error, not `Answer::Closed`. `web/e2e/connections.spec.ts`: `finally` revokes the run's cluster again, which withdraws the "New token" token. AC 3 row names `agent_enrollment.rs::a_reused_or_expired_token_is_refused`. `test_review` stays `changes-requested`, so the loop runs the test review again.
- 2026-12-09 -- Verification: `mise run check:rust` exit 0; `mise run check:test-db` 149 of 149 passed (exit 0, 517 s; the ten Story 3.1 served tests included); `mise run check` exit 0. Dev (`/api/v1/readyz` 200): Playwright `e2e/connections.spec.ts` passed against `localhost:8080`, and the database shows 0 unused live tokens for that run's cluster (`e2e-1796810368977`, revoked), while two earlier runs' clusters still hold one each (they expire within the token lifetime). `mise run check:codeql` not run in this stage; the close stage runs it.
- 2026-12-09 -- Unattended: the Build review layers read this stage's diff only (`jj diff --git --from 0f9edb7d209dc60d33f108de58fdc2392813b48d --to @`, code and tests): Build review and Code Review already covered the full story range. `baseline_commit` stays `f0ca5c0b`.
- 2026-12-09 -- Unattended: `anthropic/claude-fable-5-2` answered HTTP 429 (rate limit) for all four layers, so they ran on the session model (the policy fallback). 10 findings (see the triage log, rows R1 to R10): 3 patched, 7 rejected, none deferred. The worker process had ended, so this session applied the patches: the e2e cleanup in `web/e2e/connections.spec.ts` only warns and checks the list answer (it never hides the first failure), its comment is true on a failed run too, and the list type comes from `components['schemas']['ClusterList']`.
- 2026-12-09 -- Verification after the review patches: `mise run check` exit 0 (Rust unit tests 234 of 234, web 534 of 534, `api` matches). The patches changed only the e2e spec, so the `check:test-db` run above (149 of 149) holds. Dev (`/readyz` 200): Playwright `e2e/connections.spec.ts` passed against `localhost:8080` (21.8 s); the dev database shows the run's cluster `e2e-1796811454083` `revoked` with 0 unused tokens.
- 2026-12-09 -- Unattended: status `done`, `code_review` stays `passed` (the change holds test code only, reviewed by the Build layers) and `test_review` stays `changes-requested`, so the loop runs the TEA test review next. Sprint status stays `review`.
- 2026-12-09 -- Linear: drift gate `plan --check` exit 0; INF-44 moved from In Progress to In Review with its activity note (comment `b30eb65f`, marker `in-review:znvzovsm`), saved in the manifest.
- 2026-12-09 -- Close stage (unattended run) on `prmsntul` (`6df2a7189175`). `mise run check` exit 0 (Rust tests 234 of 234, web 534 of 534, `api` matches). `mise run check:codeql` "codeql: no results", exit 0. Dev: `/readyz` 200; the control-plane Pod's source files (`control-plane/src`, migrations, `agent-proto`, `proto`, `Cargo.lock`) and `web/build` have the same SHA-256 sums as the workstation, so the deployment serves the final patch; `mise run e2e` 53 of 53 passed against `localhost:8080` (8.5 min). `develop` moved forward from `c74c65e98d93` to `6df2a7189175` and was pushed with `jj push --bookmark develop` (the fast checks passed first).
- 2026-12-09 -- CI run 48286826083 on `6df2a7189175` (https://github.com/Infantry-Cloud/Armoury/actions/runs/48286826083): `fast`, `codeql` and `e2e` succeeded, `cluster` failed, so `ci-gate` is red. `cluster`: `check:test-db` 149 of 149 passed; `check:test-tasks-cluster` failed at VAL-7 (`mise-tasks/gen/api.cluster.test.mjs:111`, the second `gen:api` run timed out at 300 s). The same step passed on the workstation for this commit (exit 0, 263.2 s). New entry DW-124 (high, owner: this close stage); DW-117 resolved (the `e2e` job passed, air gap included). The story is not done: sprint status stays `review`, INF-44 stays In Review, and no Linear note is posted (no status change).
- 2026-12-09 -- Unattended: stop the close stage on the red `ci-gate`, with no rerun of the CI job. The GitHub Actions integration is read-only, an earlier rerun was Daniel's request (Story 2.7), and the task allows only "fix the defect or stop and report it"; no defect in the pushed code was found to fix.
- 2026-12-09 -- Unattended: the loop asked the stage to continue, so it took the recommended option of DW-124: a new CI result for `6df2a7189175`. It reran all jobs of run 48286826083 (`gh run rerun`, not `--failed`), so that `ci-gate` reads one complete attempt. No check changed.
- 2026-12-09 -- CI run 48286826083, attempt 2, on `6df2a7189175` (https://github.com/Infantry-Cloud/Armoury/actions/runs/48286826083/attempts/2), read through the GitHub Actions MCP: `fast`, `cluster` (`check:test-db` 149 of 149; VAL-7 passed in 211.0 s), `codeql`, `e2e` and `ci-gate` succeeded. Story closed: sprint status `done`. Deferred work owned by this story: DW-117 resolved (attempt 1 already passed `e2e`); DW-124 re-owned at low severity to the gate-on-Okteto build of DW-116 (the timeout did not come back; the cause is not proven). The other Story 3.1 entries keep their owners: DW-118 and DW-120 and DW-122 (Story 3.3), DW-121 and DW-123 (Story 3.2), DW-115 (Story 3.4).
- 2026-12-09 -- Unattended: DW-124 is re-owned, not resolved, because one green attempt does not prove the cause of the first timeout.
- 2026-12-09 -- Linear: drift gate `plan --check` exit 0; INF-44 moved from In Review to Done with its activity note (comment `743391b0`, marker `done:6df2a7189175`), saved in the manifest with `local_status: done` and the CI evidence. The 12 task issues stay `pending` (the free issue limit), so no task moved to Done; Reconcile retries them. Story 3.1 is not the last story of Epic 3, so the epic issue does not move.

## Review Triage Log

Review range: `jj diff --git --from b73de866 --to @` (ATDD, `rnzrxsnn`, `zokunrwu`). Layers: Blind Hunter (B), Edge Case Hunter (E), Verification Gap (V), Acceptance Auditor (A), all on `anthropic/claude-fable-5-2`.

| # | Finding (layers) | Verdict | Route | Evidence and action |
| --- | --- | --- | --- | --- |
| 1 | Agent port has no header-read timeout and no connection cap (B, E, A) | medium | patch | `http1::Builder` had no timer, so hyper drops its header timeout; a client needs no certificate to hold a connection. Patched: `TokioTimer` and a 30 s `header_read_timeout` (`listener.rs`). No cap: the REST port has none either; the timeout ends the idle holder. |
| 2 | Accept loop spins on a lasting `accept` error (B, E) | low | patch | A loop without a pause on `EMFILE`; the fix is one sleep (`ACCEPT_RETRY`, 500 ms). |
| 3 | Lost enrol answer spends the token; agent port has no drain (B, E) | medium | defer | Real: the commit comes before the answer, and a retry gets `TOKEN_USED`. The fix needs a design choice (drain, a repeat window or a log); DW-118, owner Story 3.3. |
| 4 | Enrol and revoke/new token lock token and cluster rows in opposite order (B, E, A) | low | reject | A deadlock is possible, but Postgres aborts one side and both outcomes are safe: an aborted enrol leaves the token unused and the revoke then deletes it; an aborted revoke answers 500 and the admin tries again. Rare, and the fix adds a query and a lock. |
| 5 | Revoke of a revoked cluster leaves a live token (B, E) | medium | patch | `api.rs` returned before `remove_unused_tokens`, and the UI hides Revoke on a revoked row. Patched: the revoked branch withdraws unused tokens and keeps `revoked_at` and the ledger as they are. |
| 6 | No floor on the renewal wait (B, E) | low | patch | `unwrap_or_default()` gives zero when the clock runs ahead by half a 1 h lifetime: a hot loop of renewals and ledger entries. Patched: `.max(FIRST_RETRY)`. |
| 7 | A revoked agent cannot tell a revocation from an outage; misleading log (B, E, A) | low | patch | The port ends the handshake, so the agent logged "the old certificate works until it expires" for ever, also for an expired certificate. Patched the log text; the refusal at the handshake stays (T5, AC 2). |
| 8 | Clock skew at enrolment reported as a wrong server, final (B, E) | low | patch | Every verifier error set the flag, including `NotValidYet`/`Expired`. Patched: only `UnknownIssuer` and the name errors are final; test `only_another_ca_or_name_is_a_wrong_server`. |
| 9 | A failed first read of the identity Secret stops the identity for the Pod's life (B, E) | medium | patch | `store.load().await?` ended `run`, and `main.rs` only logged it. Patched: `load_until_done` with back-off; `run` no longer returns an error. |
| 10 | A changed `agent.enrollment.token` does not restart the Pod (B, E) | medium | patch | No checksum annotation; the token is read at the start. Patched: `checksum/enrollment` on the Pod template; chart test `a new enrollment token rolls the agent Pod`. |
| 11 | No proxy value in the agent chart; the address is not validated (B, E) | low | reject | Proxy wiring is Story 3.4 in the frozen "Never" list. A wrong address shows as a repeated error in the agent log; validation adds a branch. |
| 12 | Agent CA that cannot open is invisible to health (B) | low | reject | Permanent keyring errors also break the connection credentials, which health already shows; a new health surface is more than a direct fix. |
| 13 | Token block does not name its cluster; another revocation clears it; Cancel keeps a stale error (B, E, A) | low | patch | `issued = null` on any revocation. Patched: the block shows `Enrolment token for <name>`; only the revoked cluster's token goes; Cancel resets the form. |
| 14 | The agent's start decision and answer mapping have no test (B, V, A) | medium | patch | Patched: pure `start()` and `client::outcome()`, tests `the_start_enrols_only_with_a_token_that_did_not_make_the_stored_identity`, `a_refusal_is_final_and_a_server_error_is_tried_again`. `Store` stays untested (it needs a fake API). |
| 15 | No test of the per-request check on an open connection (B, A) | low | patch | Patched: `a_revoked_or_invalid_client_certificate_is_refused` keeps one connection open across the revocation and expects `CERTIFICATE_REFUSED` (`renew_on`). `renew` also re-checks, so the test shows the behaviour, not the `admit` layer alone. |
| 16 | Status differs between spec, sprint status and the log (B, A) | false | reject | Step 5 sets the review status in both files; the log line was the worker's state at its end. |
| 17 | A token issued before a revocation is never tested (V) | medium | patch | Patched in `a_revoked_cluster_is_refused_and_keeps_its_row`: the early token gets `TOKEN_INVALID`. |
| 18 | The agent's `SERVER_NAME` is not tied to the control plane's (V) | medium | patch | Patched: `enrolment_is_the_only_call_without_a_client_certificate` asserts `agents.armoury.internal`, with a NOTE to the agent constant. |
| 19 | Chart variable names and the identity Secret name are not tied (V) | medium | patch | Patched: `chart-agent.test.mjs` asserts the three exact names and that `ARMOURY_IDENTITY_SECRET` is the Role's Secret. |
| 20 | No test sees the token after Add, or the revoke confirmation (V, A) | medium | patch | Patched: `web/e2e/connections.spec.ts` adds a cluster, sees the token block with Copy, revokes through the confirmation and reloads. |
| 21 | Server certificate re-issue is never exercised (V) | low | patch | Patched: `reissue_at()` and the unit test `the_server_certificate_is_issued_again_at_half_its_lifetime`. |
| 22 | A second revocation is not tested (V) | low | patch | Patched with row 5: same `revoked_at`, no second ledger entry, the late token withdrawn. |
| 23 | `REQUEST_INVALID` has no served test (V) | low | patch | Patched in `a_reused_or_expired_token_is_refused`: a CSR that does not verify gets 400 `REQUEST_INVALID`, and the token still enrols. |
| 24 | Master-key rotation test may not wait for the re-wrap (V) | maybe-false | reject | Could give a false red, not a missed defect; it passed in every run so far. Settle: poll `agentgw.authority.key_id` before the restart, as `keyring_rotation.rs` does. Only low if true. |
| 25 | README says a new token ends earlier certificates at once (A) | low | patch | The code ends them at the enrolment with that token (matrix "Enrol again"). Patched the README text. |
| 26 | AC 6 search covers tokens only, not the payload keys (A) | low | patch | Patched in `no_cluster_secret_reaches_ledger_or_history`: each `cluster.*` payload has exactly its listed keys. |
| 27 | Two tests take their expectation from the code (A) | low | patch | `clusters.test.ts` now expects the literal state words. The `lifetimes_hold_to_their_ranges` unit test stays: it checks the parser with the real bounds, and the served test checks the configured ranges. |
| 28 | AC-to-test rows name a file, not a test (A) | low | reject | Its fix edits this spec. |
| 29 | 2xx answer with an unusable certificate is saved (E) | low | reject | The answer comes over TLS from the CA that the token names; a bad body is a control-plane defect, and the check adds branches. |

Build review of the TEA test fixes (2026-12-09): range `0f9edb7d` to `@`, layers B, E, V, A on the session model (429 fallback). The Verification Gap layer found no gap.

| # | Finding (layers) | Verdict | Route | Evidence and action |
| --- | --- | --- | --- | --- |
| R1 | The new `Answer::Closed` at `clusters.rs:228` can come from a dead server (B) | low | reject | Each connection runs in its own `tokio::spawn` task (`listener.rs:82`), so a panic in one check does not stop the listener; the earlier steps of that test got answers from the same server. |
| R2 | `is_refusal()` stays at `clusters.rs:180,305` and `agent_gateway.rs:93` (B) | false | reject | `agent_gateway.rs:130-139` already requires `Answer::Closed` for a new connection to a revoked cluster, so the handshake revocation check has a test that fails without it; a foreign CA is refused by the `rustls` verifier, not by the store. |
| R3 | The e2e cleanup in `finally` can throw (`expect`, unchecked `.json()`) and hide the first failure (B, E, A) | low | patch | Real: an error thrown in `finally` replaces the test's error. Patched: the list answer is checked with `ok()`, and a failed revocation only warns. |
| R4 | The cleanup comment says "a second revocation", which is false on a failed run (B) | low | patch | Patched: "A revocation withdraws any unused token of the run." |
| R5 | The cleanup cast copies the `ClusterList` shape (B) | low | patch | AGENTS.md: a shape that crosses a process boundary comes from `api/openapi.yaml`. Patched: `import type { components } from '../src/lib/api/schema'`. |
| R6 | The cleanup scans an unpaged list that each e2e run grows (B) | low | reject | carried: Code Review rejected "Each e2e run adds a revoked cluster row" (only the shared dev namespace keeps them). |
| R7 | `clusters.rs` has 329 lines (B) | low | reject | carried: Code Review rejected the split at 310 lines; it is below the 500-line limit of `check/lob`, and a split moves AC-to-test rows. |
| R8 | A hand-written async poll loop is the third or later use (B) | low | reject | A refactor across eight test files; no test outcome changes. |
| R9 | No test runs the new timeout branches of the port client (B) | low | reject | A branch of the test harness; its test needs a listener that never answers and waits 30 s. |
| R10 | The Change Log says status `done` while the frontmatter said `in-review` (A) | low | reject | Its fix edits this spec; step 5 sets the status to `done`, and the log line now records `test_review` only. |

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
- 2026-12-09 -- TEA test review, second run (fresh session, unattended run) in the new change `prmsntul` (`docs(story-3.1): record the TEA test review again`). It checked the fix change `znvzovsm` against the six findings of the first run: all are fixed, and each changed test can fail (see "Test Review Findings", second run). Report `_bmad-output/test-artifacts/test-reviews/test-review-3-1-agent-enrollment-and-mtls-identity.md` updated: 85/100 (B, Approve with Comments), no Critical or High; the M1 to M4 and L6 structure rows stay, triaged low. Dev: `/readyz` 200; Playwright `e2e/connections.spec.ts` passed against `localhost:8080` (26.0 s), and the dev database shows its cluster `e2e-1796812461822` `revoked` with 0 unused live tokens. The product code is unchanged since `ppnqxvsm`; the test runs of record are Build's (`check:test-db` 149 of 149, `mise run check` exit 0, 2026-12-09); this session ran no Rust test.
- 2026-12-09 -- Unattended: mode Create (the first option of the workflow menu); execution mode sequential. The review set is the six fixes in five test files, so no subagent ran and `anthropic/claude-fable-5-2` was not called.
- 2026-12-09 -- Unattended: verdict `test_review: 'passed'`: no high or medium finding is open. Spec status stays `done` and sprint status `review`; next: the close stage. No finding needs a product decision, so no deferred entry is added.
- 2026-12-09 -- Linear: no write. Build already moved INF-44 to In Review after the fixes (comment `b30eb65f`), and the manifest has no test-review obligation; the close stage publishes Done.

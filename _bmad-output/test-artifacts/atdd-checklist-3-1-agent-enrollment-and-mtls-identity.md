---
stepsCompleted:
  - step-01-preflight-and-context
  - step-02-generation-mode
  - step-03-test-strategy
  - step-04-generate-tests
  - step-04c-aggregate
  - step-05-validate-and-complete
lastStep: step-05-validate-and-complete
lastSaved: '2026-12-08'
storyId: '3.1'
storyKey: 3-1-agent-enrollment-and-mtls-identity
storyFile: _bmad-output/implementation-artifacts/spec-3-1-agent-enrollment-and-mtls-identity.md
atddChecklistPath: _bmad-output/test-artifacts/atdd-checklist-3-1-agent-enrollment-and-mtls-identity.md
change: rpknuxuv (test(story-3.1): add acceptance tests; the tests and this checklist), nrvztqtr (the closing notes and one test correction)
detectedStack: fullstack (Rust control plane and agent, PostgreSQL, Helm chart, mise task tests, SvelteKit)
generationMode: AI generation from the spec ACs, the I/O matrix and the architecture section (unattended)
executionMode: sequential (one writer; no subagent)
tddPhase: RED (real failing tests, no test.skip or #[ignore]; team override in _bmad/custom/bmad-testarch-atdd.toml)
generatedTestFiles:
  - control-plane/tests/agent_gateway.rs
  - control-plane/tests/agent_enrollment.rs
  - control-plane/tests/clusters.rs
  - control-plane/tests/evidence_coverage.rs (one new test, two more marked tables)
  - control-plane/tests/roles.rs (the four cluster operations and their roles)
  - mise-tasks/check/chart-agent.test.mjs
  - web/src/routes/(app)/settings/connections/clusters.test.ts
supportFiles:
  - control-plane/tests/blackbox/agent_port.rs (the agent port, the strict `rustls` client, the enrol and renew calls)
  - control-plane/tests/blackbox/tls_capture.rs (reads the presented chain before any trust exists)
  - control-plane/tests/blackbox/agent_messages.rs (`proto/agent/v1` bodies by name, read from `agent.proto` at run time)
  - control-plane/tests/blackbox/agent_identity.rs (agent keys, CSRs, a certificate of an unknown CA, certificate fields)
  - control-plane/tests/blackbox/clusters.rs (cluster REST calls, token parts, `Plane` and `Agent` fixtures)
  - control-plane/tests/blackbox/mod.rs (the five modules; `serve` puts the agent listener on port 0)
  - Cargo.toml, control-plane/Cargo.toml, Cargo.lock (test dependencies `rcgen`, `x509-parser`, `prost-reflect`; `prost` and `protox` as dev-dependencies)
inputDocuments:
  - _bmad-output/implementation-artifacts/spec-3-1-agent-enrollment-and-mtls-identity.md
  - _bmad-output/implementation-artifacts/epic-3-context.md
  - _bmad-output/planning-artifacts/architecture.md (Agent enrollment and identity, 12 points)
  - project-context.md, _bmad/custom/story-lifecycle.md, _bmad/custom/jj-vcs.md, _bmad/custom/linear-workflow.md
  - _bmad-output/test-artifacts/atdd-checklist-2-1-tamper-evident-evidence-ledger.md (the earlier convention)
acceptanceCriteria:
  - { id: AC-1, idSource: generated, text: 'The enrollment design is an approved amendment to architecture.md; the agent stays outbound-only and works with operator CAs and egress proxies' }
  - { id: AC-2, idSource: generated, text: 'The agent port serves enrollment, renewal and the revocation check and ends TLS itself with rustls; a revoked or invalid client certificate is refused' }
  - { id: AC-3, idSource: generated, text: 'An admin creates an enrollment for a named cluster; the single-use, time-limited token is shown once and only its hash is stored' }
  - { id: AC-4, idSource: generated, text: 'The agent makes its own key, gets a short-lived client certificate bound to the cluster, and the token is consumed; a reused or expired token gets a clear error; the agent renews before expiry without a new enrollment' }
  - { id: AC-5, idSource: generated, text: 'After a revocation, agent connections are refused and the cluster is marked revoked with the time; its data is never deleted' }
  - { id: AC-6, idSource: generated, text: 'Each enrollment, renewal and revocation has an evidence entry without secret material' }
---

# ATDD checklist: Story 3.1, agent enrollment and mTLS identity

The tests use the cheapest level that can fail. Most are served tests (`test-db` step): they run
`armoury migrate` and `armoury serve`, call the REST API with a session, and call the agent port
with a `rustls` client that does what an agent does. Chart renders and Vitest server renders
complete the set. No test uses `#[ignore]`, `test.skip` or a fixed sleep.

## Acceptance criteria and tests

| AC | Tests | Level |
| --- | --- | --- |
| AC-1 design | No test. `architecture.md` holds the amendment (recorded at the plan). | document |
| AC-2 agent port, refusal | `agent_gateway.rs` `enrolment_is_the_only_call_without_a_client_certificate` (renew without a certificate: 401 `CERTIFICATE_REQUIRED`; enrol is reached; the agent port serves no REST route and the REST port no agent call; plain HTTP gets no HTTP answer), `a_revoked_or_invalid_client_certificate_is_refused` (another CA with the same cluster name; an earlier generation after a new enrolment; the current and the earlier certificate after a revocation; a control renewal before each refusal; no ledger entry for a refused call) | served, `rustls` client |
| AC-3 token | `clusters.rs` `a_token_is_shown_one_time_and_only_its_hash_is_stored` (token form, 403 below admin, 409 `name_in_use`, 400, 404, the list shows no token, only `agentgw.enrollment_tokens` holds the SHA-256 hash, a new token replaces the unused one, the log holds no token); `roles.rs` route test (four operations, their roles); `clusters.test.ts` (list with state words, token block, no control below admin) | served, component |
| AC-4 enrol and renew | `agent_enrollment.rs` `an_agent_enrols_with_its_own_key_and_the_token_is_consumed` (the CSR claims another cluster; URI name, own public key, client authentication only, 30 days, `TOKEN_USED` on the second use), `a_reused_or_expired_token_is_refused` (two enrolments at once: one wins; unknown and malformed tokens get one answer; `TOKEN_EXPIRED` after a 1 s lifetime; 1 hour default), `a_certificate_renews_without_a_token` (1 h lifetime setting, new key, same cluster and generation, the old certificate still works); `agent_gateway.rs` `the_ca_survives_a_restart_and_a_master_key_rotation`, `a_lifetime_outside_its_range_refuses_the_start`; `chart-agent.test.mjs` (address and token Secret, the one Secret right, listener and lifetime values, README) | served, chart |
| AC-5 revocation | `clusters.rs` `a_revoked_cluster_is_refused_and_keeps_its_row` (403 below admin, `revoked_at`, renewal refused, the row and its history stay, a new enrolment keeps the ID and clears the revocation, the old certificate stays refused); `clusters.test.ts` (no Revoke control below admin, none on a revoked cluster) | served, component |
| AC-6 evidence | `clusters.rs` `each_enrollment_renewal_and_revocation_has_one_entry` (the four entry types in order, certificate fingerprint and generation in the payload, no entry for a refused call); `evidence_coverage.rs` `no_cluster_secret_reaches_ledger_or_history` (random part, its hex form and its hash; control: a planted value is found), `every_table_has_history_or_a_not_evidence_marker` (the token and CA tables carry the marker) | served |

Not covered here, and why (Build writes them with the code):

- `agent/src/identity/tests.rs` (`renewal_is_due_at_half_the_lifetime`, `a_server_outside_the_token_ca_is_refused`),
  the agent without settings, and the identity Secret. A unit test against a module that does not
  exist stops the agent crate from compiling. A black-box test of `armoury-agent` needs a Kubernetes
  API for the Secret. The served tests prove the server half: the presented chain holds the CA that
  the token names, so an agent can check the server first.
- The interactive web states (the add form, the confirmation before a revocation, the 409 words).
  The Vitest setup renders on the server and has no DOM.
- An expired client certificate: the shortest lifetime is 1 hour. `rustls` refuses it at the handshake.
- A client certificate without its key: `rustls` refuses to build that client (`KeyMismatch`).

## Red-phase evidence (2026-12-08, before any implementation)

- Served tests, the steps of `check:test-db` with `--test agent_gateway --test agent_enrollment --test clusters
  --test evidence_coverage --test roles`, in this checkout against a run-unique AGE Pod: 15 run, 13 fail,
  2 pass. Every test compiles. Ten new tests fail on
  `the agent port does not listen on 127.0.0.1:<port> (ARMOURY_AGENT_LISTEN_ADDR)`. The lifetime test
  fails on `armoury serve did not exit within 20s` (the bad lifetime does not stop the start). The
  route test fails on `the policy table has listClusters`. The marker test fails on
  `agentgw.enrollment_tokens is marked`. The two passes are the earlier tests
  `every_role_reads_the_auth_config_with_secrets_redacted` and `no_credential_reaches_ledger_or_history`.
- `node --test mise-tasks/check/chart-agent.test.mjs`: 4 of 4 fail (no address variable, no
  RoleBinding of the agent, no lifetime variables, README).
- `vitest run "src/routes/(app)/settings/connections/"`: 4 new tests fail
  (`clusters.ts does not exist`, `EnrollmentToken.svelte does not exist`); the 11 earlier tests of
  `connections.test.ts` pass.
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo deny check`,
  ESLint, Prettier, `svelte-check`, `check:lob`, `check:pins` and `check:secrets`: clean.
- The full `mise run check` did not run: it is red by design until Build, and other sessions
  changed the same checkout during this stage.
- Dev deployment (`mise run dev`, `/api/v1/readyz` 200): `GET /api/v1/clusters` answers 404
  `not_found`; port 8443 of the control-plane Pod refuses the connection (port-forward of
  `svc/armoury-agent-port`, curl exit 35). So the deployment has none of the story yet.

## Checks that the tests can pass and can fail

- A throwaway probe (never committed) ran the harness against a `tokio-rustls` server with a
  throwaway CA and the planned messages in a copy of `agent.proto`. It passed: the chain capture,
  the CA found by the token fingerprint, a wrong fingerprint refused, the server name from the
  certificate, a 401 with `CERTIFICATE_REQUIRED`, an issued identity with its certificate fields,
  a certificate of another CA ending the connection, and a client that trusts another CA.
- The probe found one defect in a test: `rustls` does not build a client whose key does not match
  its certificate. That case is removed.
- Every refusal in a test follows a control call that must succeed on the same server, so a closed
  port cannot pass as a refusal.
- No prototype of the control plane ran. The REST and SQL parts of the tests are unproven until Build.

## Notes for Build

- The tests fix the interfaces in the spec Change Log (paths, messages, error codes, environment
  names, Helm values, table names, web exports). They are ordinary code: correct a test with a
  Change Log reason.
- `agent_messages.rs` reads `proto/agent/v1/agent.proto` at run time. So the tests compile before
  T2 and fail with `agent.proto has no message EnrollRequest`. Build can keep this or use `agent-proto`.
- Tests that go beyond the AC text, for the risk: the CSR's own names are ignored; two enrolments
  at once give one certificate; a replaced token leaves no hash row; the CA survives a restart and
  a master-key rotation; the lifetime bounds refuse the start; every Role rule other than `create`
  names one Secret, which is not a Secret of the control plane.
- `blackbox/mod.rs` sets `ARMOURY_AGENT_LISTEN_ADDR=127.0.0.1:0` for every served test, so
  parallel servers never share port 8443. A test that needs the port sets a known address.
- `connections.test.ts` (`analysts and auditors see no add, edit or delete control`) expects the
  exact admin controls of the page. Build updates it when the clusters arrive on the page.
- File sizes: `evidence_coverage.rs` has about 345 lines and `blackbox/mod.rs` 456 (the limit is 500;
  the readiness rule asks for a split above 300).
- Version control: other agent sessions wrote in this working copy during the stage. The stage
  worked in a copy under `target/atdd31/` (ignored by jj; it stays as a backup until Build starts)
  and put its files into `rpknuxuv` in one step. The three `Cargo` files went into `twzvmtsy`
  (`fix(chart)`, DW-111) before that was known, and `nsmkkytl` is an empty change with this subject.
- `test-db` time: each served test migrates its own database (20 to 50 s through the port-forward).
- Linear: INF-44 is In Progress and the manifest has no ATDD item, so this stage made no Linear write.

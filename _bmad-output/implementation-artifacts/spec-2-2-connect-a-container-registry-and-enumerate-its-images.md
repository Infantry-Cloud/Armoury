---
title: 'Story 2.2: Connect a container registry and enumerate its images'
type: 'feature'
created: '2026-12-05'
status: 'ready-for-dev'
route: 'dispatch'
risk: 'normal'
review_loop_iteration: 0
story_key: '2-2-connect-a-container-registry-and-enumerate-its-images'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-2-context.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Armoury cannot reach any software yet. Nothing connects a registry, holds its credentials safely or lists its images, so the fleet inventory and every later pipeline story (2.3 to 2.5) have no input.

**Approach:** A new `inventory` capability: registry connections with envelope-encrypted credentials (`keyring`), a "Test connection" check, and a River job that enumerates repositories and image digests page by page into `inventory.artifacts`, with one ledger entry per discovery. Settings → Connections shows the connections and their status; admins add, edit and delete them.

## Boundaries & Constraints

**Always:**
- The connection row, its credential row, the ledger entry and the River job of one save are written in one transaction (`riverqueue::database::begin_postgres`, `client.insert(..).tx(..)`, `evidence.append`).
- Credentials go only into `inventory.connection_credentials` as ciphertext, never into a response, a log line, the ledger, history or job args. Their types redact `Debug`.
- Envelope encryption (ARCH17): a random 32-byte data key per credential; AES-256-GCM (`aws-lc-rs`) for the credential and for the wrapped data key; AAD is the connection ID for both; each row stores the master key ID.
- Operations: `listConnections` is `auditor`; `createConnection`, `testConnection`, `updateConnection`, `deleteConnection` are `admin`. Lists use `{items, page}` (cursor, `total`).
- Failure codes are stable enums (`unreachable`, `unauthorized`, `no_catalog`, `not_found`, `provider_error`, `credentials_unreadable`, `invalid_response`); the UI maps each code to catalogue copy (DW-64).
- `inventory.connections` and `inventory.artifacts` call `evidence.enable_history` (no generated column, not partitioned: DW-77). `connection_credentials` and `enumeration_progress` carry the "not evidence" marker.

**Never:**
- No SBOM, scan, re-enumeration schedule, no-longer-present marking or backlog counts (Stories 2.3 to 2.5); no package feeds (2.6); no Software list or Home summary (2.9, 2.11); no "Try again" band (2.11).
- No Secret written by the control plane and no new Kubernetes right.
- No edit of generated code; no `unwrap`/`expect` outside tests.

**Decisions (unattended, 2026-12-05):**
- Empty Home: an admin sees a "Connect a registry" link to Settings → Connections. The code-block one-liner belongs to Story 2.9 (its AC 3).
- Master key: the chart always supplies it. A Secret `<release>-master-key` (key `master-key`, 64 random characters, `armoury.keepOrGenerate`, `helm.sh/resource-policy: keep`) or `global.credentials.existingSecret`. The optional key `previous-master-key` drives rotation: at start the control plane re-wraps every data key of the previous key ID under the current key, in one transaction. Key = SHA-256 of the Secret value (at least 32 characters); key ID = the first 16 hex digits of SHA-256 of `armoury-key-id:` and the key. A row with an unknown key ID gives the connection status `credentials_unreadable`, not a crash.
- `oci-client =0.18.0` lists tags and reads manifest digests. The `/v2/_catalog` call uses `reqwest` with its own token exchange for `registry:catalog:*`, because `oci-client` 0.18 asks for a pull scope there (upstream issue #320).
- The provider follows from the URL host: `*.dkr.ecr.<region>.amazonaws.com` (ECR, auth `aws`: access key ID and secret), `<location>-docker.pkg.dev/<project>/<repository>` (Artifact Registry, auth `google`: service-account JSON key), `docker.io/<namespace>` (Docker Hub, auth `basic`: user name and access token). The API base URLs come from `main.rs` (env overrides for tests only).
- Repository list mode: one name per entry; an entry that ends with `/` is a prefix and filters the catalog from `last=<prefix>`.
- Air-gapped mode: a connection URL is an explicit endpoint, so no default public endpoint exists; the egress policy must admit it (`networkPolicy.extraEgress`, README), else the test reports `unreachable`.
- A deleted connection keeps its artifacts (`connection_id` set to null); the ledger records `connection.deleted`.
- Risk `normal`: credential encryption is not authentication, authorisation, identity, signing or tamper evidence, and `flow.json` does not list 2.2.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Save, registry fails the test | wrong password | 422 `connection_test_failed` with the test result; nothing saved | no row, no job |
| Catalog missing | catalog mode, `/v2/_catalog` 404 or `UNSUPPORTED` | test result `no_catalog`, names the mode to use (provider for a known host, else repository list) | not saved |
| Enumeration page fails | registry down after page 2 | progress keeps page 2's cursor; status `failing`, error, `next_retry_at` | retry after 1, 2, 4 … 60 min, never discarded |
| Edit a failing connection | new credentials | saved after a passing test; the queued job runs now (`jobs().retry`) | one job per connection (unique by connection ID while not finalised) |
| Same digest under two tags | `a:1`, `a:latest` → one digest | one artifact, `tags` `{1,latest}`, one ledger entry | N/A |
| Key rotated | `master-key` B, `previous-master-key` A | all A rows re-wrapped to B at start; credentials still decrypt | unknown key ID → `credentials_unreadable` |
| Ciphertext moved | credential row copied to another connection ID | decryption fails | `credentials_unreadable` |

</frozen-after-approval>

## Code Map

- `api/openapi.yaml` -- rules at 9-11, `Error` envelope ~639-671; no list schema yet: add `Page {next_cursor, total}` once. New tag `connections` makes a new generated trait; `mise run gen:api` writes `httpapi/server/generated`, `auth/generated/operations.json`, `web/src/lib/api/schema.d.ts`.
- `control-plane/src/preferences/mod.rs` -- pattern to copy: `thiserror` enum, `Store { pool }`, row mapper, `impl <Trait> for Api` with `claims`, `Err(())` → 500, typed 4xx with `httpapi::error_body`.
- `control-plane/src/httpapi/mod.rs:45-53` -- `Api` fields (also `httpapi/tests.rs:58-65`); 33-40 path constants and the auth middlewares (`sign_out_clears_the_cookie`, `oidc_callback_clears_the_flow_cookie`, `track_peer_address`) move to `auth/` (DW-57). The generated `server::new` mounts new traits; the router does not change.
- `control-plane/src/main.rs:100-145` -- `serve` wiring; River is not started yet. Start one `riverqueue::Client` (queue `inventory`, `QueueConfig::new(2)`, the enumeration worker) and give `Api` a clone for inserts.
- `control-plane/tests/queue.rs` -- working River client, `begin_postgres`, `add_fn` example. riverqueue 0.5.0: `Worker` trait (`next_retry`, `timeout`), `WorkOutcome::Snooze`, `UniqueOpts::with_by_state`, `client.jobs().retry(id)`, `InsertResult::unique_skipped_as_duplicate`.
- `control-plane/migrations/0004_evidence_ledger.sql:80` -- `evidence.append(entry_type=>, subject=>, payload=>, payload_digest=>, tool_versions=>, actor=>, supersedes=>)`, READ COMMITTED, same transaction; call form in `tests/blackbox/evidence.rs:76-88`. `0007_evidence_hardening.sql:82-109` `enable_history`; grant reads to the app login as `blackbox/evidence.rs:239-254` does.
- `control-plane/src/postgres/migrate.rs` -- `grant()`: add `inventory` grants (app: `SELECT, INSERT, UPDATE, DELETE` on the four tables, no ownership).
- `control-plane/tests/evidence_coverage.rs:161-235` -- `no_credential_reaches_ledger_or_history` uses `fixture.connection`; switch it to the real tables (DW-74).
- `control-plane/tests/roles.rs:120-132` -- hard-coded operation list; add the five IDs; the table then proves 403 below `admin` (DW-42). `httpapi/tests.rs:222` lists 401 cases by hand.
- `control-plane/tests/blackbox/{mod.rs,s3_stub.rs}` -- served binary with `Server::log()`; copy the stub style for a registry stub (`/v2/`, Basic and Bearer challenge, `_catalog` with `n`/`last`/`Link`, `tags/list`, manifest `HEAD` with `Docker-Content-Digest`).
- `charts/armoury/templates/{_storage.tpl:73-116,bootstrap-admin-secret.yaml}` -- `armoury.secretEnv` (add `ARMOURY_MASTER_KEY` and the optional `ARMOURY_PREVIOUS_MASTER_KEY` for the control plane only), `armoury.keepOrGenerate`; copy the Secret template. `mise-tasks/check/chart-render.mjs` render helpers.
- `web/src/routes/(app)/settings/{panels.ts,Panel.svelte,access/+page.svelte,personal/+page.svelte}` -- `connections` slug exists; a static `settings/connections/` route overrides `[panel]`; `createQuery` + `Loaded`, `createMutation`; `data.user.role`. `access/config.ts` shows the `openapi-fetch` client and `apiError`.
- `web/src/lib/{envelope.ts,messages/catalogue.ts,design/InlineError.svelte}` -- error words, copy (catalogue is 269 lines: split by surface if it passes 300), inline save error. `routes/(app)/+page.svelte` -- Home.
- `Cargo.toml` -- add `oci-client = { version = "=0.18.0", default-features = false, features = ["rustls-tls"] }`, `uuid = { version = "=1.29.3", features = ["v7"] }`; move `aws-lc-rs` and `riverqueue` to `[dependencies]` of `control-plane`.

## Tasks & Acceptance

**Execution:**
- [ ] T1 `control-plane/migrations/0009_inventory.sql`, `postgres/migrate.rs` -- schema `inventory`: `connections` (id, url, auth_type, discovery_mode, provider, repositories, created_by, status `pending`/`ok`/`failing`, last_success_at, last_error_code, last_error_message, last_error_at, next_retry_at), `connection_credentials` (connection_id PK/FK cascade, key_id, wrapped_key, ciphertext), `enumeration_progress` (connection_id, cursor), `artifacts` (UUIDv7 id, connection_id FK set null, `artifact_type` `image`, repository, digest `sha256:<64 hex>`, tags, discovered_at, unique (connection_id, repository, digest)); history and markers; grants -- AC 1, 3, 4
- [ ] T2 new `control-plane/src/keyring/mod.rs` -- `MasterKeys::from_env`, `seal(id, plaintext)`, `open(id, sealed)`, `rewrap_previous(pool)`; redacted `Debug`; unit tests -- AC 1
- [ ] T3 new `control-plane/src/inventory/{mod.rs,store.rs,api.rs}` -- `thiserror` enum, connection store (one transaction: row, sealed credential, `connection.created`/`updated`/`deleted` ledger entry without secrets, unique River job), `impl Connections for Api`, validation (http/https URL, OCI repository names, at most 1,000 entries) -- AC 1, 2, 3, 5
- [ ] T4 new `control-plane/src/inventory/{registry.rs,providers/{mod.rs,ecr.rs,artifact_registry.rs,docker_hub.rs}}` -- catalog via `reqwest` (token exchange, `n`/`last`, `Link`), tags and digests via `oci-client`, provider listing (ECR `DescribeRepositories` with SigV4 and `GetAuthorizationToken`; Artifact Registry `packages.list` with a JWT grant signed by `aws-lc-rs` RSA; Docker Hub `namespaces/{ns}/repositories`), `test_connection` with the `no_catalog` advice; failure → code mapping -- AC 2, 4
- [ ] T5 new `control-plane/src/inventory/enumerate.rs` -- River `Worker`: one page per transaction (artifacts upsert, `artifact.discovered` per new artifact, cursor), `Snooze` after a 5 min budget, job timeout 15 min, `max_attempts` `i32::MAX`, `next_retry` = min(1 min × 2^(n−1), 1 h) where n counts the job's failures; on failure write status, error and `next_retry_at`; on finish `ok`, `last_success_at`, cursor cleared -- AC 3, 4
- [ ] T6 `control-plane/src/main.rs` -- keyring from env and re-wrap at start, River client and worker, provider endpoints, `Api` fields -- AC 1, 3
- [ ] T7 `api/openapi.yaml` + `mise run gen:api` -- `GET/POST /api/v1/connections`, `POST /api/v1/connections/test`, `PUT/DELETE /api/v1/connections/{id}`; `Connection` (no credential field; status, `last_success_at`, `last_error {code, message, at}`, `next_retry_at`, `images_found`), `ConnectionInput` (credentials write-only; omitted on PUT keeps the stored ones), `ConnectionTestResult {ok, code, message, catalog, suggested_mode}` -- AC 1, 2, 4, 5
- [ ] T8 `charts/armoury/` -- master key Secret template, `global.credentials.existingSecret`, `secretEnv`, README (generation, GitOps needs `existingSecret`, rotation steps) -- AC 1
- [ ] T9 `web/src/routes/(app)/settings/connections/{+page.svelte,connections.ts,ConnectionForm.svelte}`, `routes/(app)/+page.svelte`, catalogue -- list with status words, error, last success, next retry and images found (refetch every 10 s while one is `pending` or `failing`); admin only: Add, Edit, Delete (inline confirm), auth fields per type, discovery mode (catalog default), repository list, Test connection, Save; inline errors -- AC 1, 2, 4, 5
- [ ] T10 DW-57: move the auth paths and middlewares from `httpapi/mod.rs` into `auth/`, no behaviour change -- housekeeping
- [ ] T11 tests (see AC-to-test), `AGENTS.md` layout (`inventory/`, `keyring/`), `deferred-work.md`

**Deferred work this story owns or touches:** DW-42 (T11 `roles.rs`), DW-57 (T10), DW-64 (codes → catalogue, T9), DW-74 (T11), DW-77 (T1: no generated column, not partitioned).

**Acceptance Criteria:**

1. **Given** the empty Home page or Settings → Connections (registries) **When** an admin adds a registry (URL, auth type, read-only credentials) and runs "Test connection" **Then** the connection is validated before saving, and credentials are envelope-encrypted at rest with key material from the k8s Secret (FR1, ARCH17) **And** credentials never appear in API responses, logs or subprocess argv **And** encryption follows ARCH17 (AES-256-GCM via `aws-lc-rs`, one data key per credential, record ID as AAD, key ID for rotation); a test proves that a ciphertext copied to another record fails to decrypt, and that a master-key rotation re-encrypts every data key without data loss.
2. **Given** a connection (registry access through the `oci-client` crate, ARCH35) **When** the admin chooses its discovery mode (PROC2) **Then** they can pick **catalog** (default for generic registries), **provider API** (ECR, Artifact Registry, Docker Hub, with the same read-only credentials) or **repository list** (names or a prefix) **And** "Test connection" states when the registry has no catalog endpoint and which mode to use.
3. **Given** a saved connection **When** enumeration runs as a `riverqueue` job enqueued in the same transaction as the connection row (ARCH4) **Then** repositories and image digests are recorded as artifacts (UUIDv7), each discovery appended to the evidence ledger **And** enumeration is paginated and resumable so a large registry doesn't exceed the job timeout.
4. **Given** a registry that is unreachable or rejects credentials **When** enumeration runs **Then** the connection status shows the error and last success time in Settings, and the state is queryable for coverage reporting (FR5, NFR8); the job retries with exponential backoff (1 min first wait, doubled after each failure, at most 1 h, no retry limit), Settings shows the next retry time, and the job never silently drops the registry.
5. **Given** an analyst or auditor **When** they view Settings → Connections (registries) **Then** they see connection status read-only; add/edit/delete controls are absent.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|----|-----------------------------|-------|--------|
| 1 | `keyring/mod.rs::tests::{a_ciphertext_moved_to_another_record_fails_to_open, rotation_rewraps_every_data_key_without_loss}`; `tests/connections.rs::{a_failing_test_saves_nothing, credentials_never_reach_responses_logs_or_plaintext_columns}`; `tests/keyring_rotation.rs::start_rewraps_the_previous_key`; `tests/evidence_coverage.rs::no_credential_reaches_ledger_or_history` (real tables); `chart-credentials.test.mjs::master key Secret is kept and reaches only the control plane`; `web/e2e/connections.spec.ts::an admin tests an unreachable registry and nothing is saved` | unit, served binary, DB, chart render, e2e | |
| 2 | `inventory/registry.rs::tests::{catalog_pages_by_link_and_last, missing_catalog_names_the_mode_to_use}`; `inventory/providers/*::tests::lists_repositories_across_pages` (stub servers); `tests/connections.rs::each_discovery_mode_finds_its_repositories` | unit, served binary | |
| 3 | `tests/enumeration.rs::{save_enqueues_in_the_same_transaction, digests_become_artifacts_with_one_ledger_entry_each, a_stopped_enumeration_resumes_at_its_cursor}` | DB integration with the registry stub | |
| 4 | `inventory/enumerate.rs::tests::backoff_doubles_from_one_minute_to_one_hour`; `tests/enumeration.rs::{an_unreachable_registry_shows_error_last_success_and_next_retry, rejected_credentials_keep_retrying}`; `web/src/routes/(app)/settings/connections/*.test.ts::status shows the error, last success and next retry` | unit, DB, web unit | |
| 5 | `tests/roles.rs::every_route_admits_its_role_and_above_and_refuses_every_other_caller` (5 new IDs); `web/src/routes/(app)/settings/connections/*.test.ts::analysts and auditors see no add, edit or delete control` | served binary, web unit | |

## Implementation Notes

## Spec Change Log

- 2026-12-05 -- Unattended: kept all goals at the step-1 scope check (one user goal; the ACs in `epics.md` set the scope, and a split needs Correct Course).
- 2026-12-05 -- Unattended: kept the full spec (about 4,600 tokens, above the 4,000 target). Reason: the five ACs are copied verbatim and the three provider APIs need their names in the plan; a split needs Correct Course.
- 2026-12-05 -- Unattended: the intent gaps (empty Home action, master key source, catalog client, provider detection, prefix syntax, delete semantics, air-gapped endpoints, risk) took the recommended option; recorded under Decisions.
- 2026-12-05 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal`, so no ATDD stage.
- 2026-12-05 -- Linear: tasks T1-T11 published as INF-199 to INF-209 under INF-32 (Todo, Epic 2 milestone); INF-32 moved to In Progress; `plan --check` exit 0 before and after.

## Review Triage Log

## Design Notes

Enumeration loop, one transaction per page (resumable, LoB in `enumerate.rs`):

```text
work(job{connection_id}) -> load connection + progress.cursor; decrypt credentials
  loop: page = discovery.next(cursor, 100)            # catalog | provider | list
        for repo in page: tags (paged) -> HEAD digest -> group by digest
        tx: upsert artifacts; append artifact.discovered for new rows; cursor = page.last
        if page.done: status ok, last_success_at, delete progress; Complete
        if budget(5 min) spent: Snooze(1 s)
  error -> separate tx: status failing, last_error, next_retry_at = now + delay(n); Err
```

## Verification

**Commands:**
- `mise run gen:api` -- regenerates without a hand edit.
- `mise run check:test-db`, `mise run check:test-rust`, `mise run check:test-tasks`, `mise run check:web` -- all pass.
- `mise run check` -- all steps pass.

**Manual checks:**
- After `mise run dev:migrate`: `readyz` 200 at schema 9. In Settings → Connections, add a public registry in repository-list mode (for example `https://ghcr.io`, `stefanprodan/podinfo`), see `ok` and images found; add `https://registry.invalid` and see the unreachable result; check the control-plane log for the secret.

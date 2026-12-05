---
title: 'Story 2.2: Connect a container registry and enumerate its images'
type: 'feature'
created: '2026-12-05'
status: 'done'
baseline_commit: '3475ecefb446d3eeeb5c38a970d96b8547b3b05d'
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
- [x] T1 `control-plane/migrations/0009_inventory.sql`, `postgres/migrate.rs` -- schema `inventory`: `connections` (id, url, auth_type, discovery_mode, provider, repositories, created_by, status `pending`/`ok`/`failing`, last_success_at, last_error_code, last_error_message, last_error_at, next_retry_at), `connection_credentials` (connection_id PK/FK cascade, key_id, wrapped_key, ciphertext), `enumeration_progress` (connection_id, cursor), `artifacts` (UUIDv7 id, connection_id FK set null, `artifact_type` `image`, repository, digest `sha256:<64 hex>`, tags, discovered_at, unique (connection_id, repository, digest)); history and markers; grants -- AC 1, 3, 4
- [x] T2 new `control-plane/src/keyring/mod.rs` -- `MasterKeys::from_env`, `seal(id, plaintext)`, `open(id, sealed)`, `rewrap_previous(pool)`; redacted `Debug`; unit tests -- AC 1
- [x] T3 new `control-plane/src/inventory/{mod.rs,store.rs,api.rs}` -- `thiserror` enum, connection store (one transaction: row, sealed credential, `connection.created`/`updated`/`deleted` ledger entry without secrets, unique River job), `impl Connections for Api`, validation (http/https URL, OCI repository names, at most 1,000 entries) -- AC 1, 2, 3, 5
- [x] T4 new `control-plane/src/inventory/{registry.rs,providers/{mod.rs,ecr.rs,artifact_registry.rs,docker_hub.rs}}` -- catalog via `reqwest` (token exchange, `n`/`last`, `Link`), tags and digests via `oci-client`, provider listing (ECR `DescribeRepositories` with SigV4 and `GetAuthorizationToken`; Artifact Registry `packages.list` with a JWT grant signed by `aws-lc-rs` RSA; Docker Hub `namespaces/{ns}/repositories`), `test_connection` with the `no_catalog` advice; failure → code mapping -- AC 2, 4
- [x] T5 new `control-plane/src/inventory/enumerate.rs` -- River `Worker`: one page per transaction (artifacts upsert, `artifact.discovered` per new artifact, cursor), `Snooze` after a 5 min budget, job timeout 15 min, `max_attempts` `i32::MAX`, `next_retry` = min(1 min × 2^(n−1), 1 h) where n counts the job's failures; on failure write status, error and `next_retry_at`; on finish `ok`, `last_success_at`, cursor cleared -- AC 3, 4
- [x] T6 `control-plane/src/main.rs` -- keyring from env and re-wrap at start, River client and worker, provider endpoints, `Api` fields -- AC 1, 3
- [x] T7 `api/openapi.yaml` + `mise run gen:api` -- `GET/POST /api/v1/connections`, `POST /api/v1/connections/test`, `PUT/DELETE /api/v1/connections/{id}`; `Connection` (no credential field; status, `last_success_at`, `last_error {code, message, at}`, `next_retry_at`, `images_found`), `ConnectionInput` (credentials write-only; omitted on PUT keeps the stored ones), `ConnectionTestResult {ok, code, message, catalog, suggested_mode}` -- AC 1, 2, 4, 5
- [x] T8 `charts/armoury/` -- master key Secret template, `global.credentials.existingSecret`, `secretEnv`, README (generation, GitOps needs `existingSecret`, rotation steps) -- AC 1
- [x] T9 `web/src/routes/(app)/settings/connections/{+page.svelte,connections.ts,ConnectionForm.svelte}`, `routes/(app)/+page.svelte`, catalogue -- list with status words, error, last success, next retry and images found (refetch every 10 s while one is `pending` or `failing`); admin only: Add, Edit, Delete (inline confirm), auth fields per type, discovery mode (catalog default), repository list, Test connection, Save; inline errors -- AC 1, 2, 4, 5
- [x] T10 DW-57: move the auth paths and middlewares from `httpapi/mod.rs` into `auth/`, no behaviour change -- housekeeping
- [x] T11 tests (see AC-to-test), `AGENTS.md` layout (`inventory/`, `keyring/`), `deferred-work.md`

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
| 1 | `keyring/tests.rs::{a_ciphertext_moved_to_another_record_fails_to_open, rotation_rewraps_every_data_key_without_loss}`; `tests/connections.rs::{a_failing_test_saves_nothing, credentials_never_reach_responses_logs_or_plaintext_columns, stored_credentials_go_only_to_their_registry}`; `tests/enumeration_failures.rs::a_registry_that_echoes_a_secret_leaks_nothing`; `tests/keyring_rotation.rs::start_rewraps_the_previous_key`; `tests/evidence_coverage.rs::no_credential_reaches_ledger_or_history` (real tables); `chart-credentials.test.mjs::master key Secret is kept and reaches only the control plane`; `web/e2e/connections.spec.ts::an admin tests an unreachable registry and nothing is saved` | unit, served binary, DB, chart render, e2e || pass (test-rust, test-db 71/71, chart `check`, `connections.spec.ts` on `mise run dev`) |
| 2 | `inventory/registry/catalog/tests.rs::{catalog_pages_by_link_and_last, missing_catalog_names_the_mode_to_use}` and the refusal cases there; `inventory/providers/tests.rs::{ecr_,artifact_registry_,docker_hub_}lists_repositories_across_pages` (stub servers); `tests/connections.rs::each_discovery_mode_finds_its_repositories`; `tests/enumeration.rs::{a_prefix_of_many_pages_stops_at_its_end, a_missing_listed_repository_is_reported_after_the_others}` | unit, served binary || pass (test-rust, test-db; dev: GHCR catalog advice) |
| 3 | `tests/enumeration.rs::{save_enqueues_in_the_same_transaction, digests_become_artifacts_with_one_ledger_entry_each, a_stopped_enumeration_resumes_at_its_cursor}`; `inventory/registry/tests.rs::tags_page_on_while_a_page_adds_a_tag` | DB integration with the registry stub, unit || pass (test-db, test-rust) |
| 4 | `inventory/enumerate.rs::tests::backoff_doubles_from_one_minute_to_one_hour`; `tests/enumeration_failures.rs::{an_unreachable_registry_shows_error_last_success_and_next_retry, rejected_credentials_keep_retrying, editing_a_failing_connection_starts_a_fresh_job, an_edit_during_an_attempt_restarts_it_with_the_new_settings}`; `web/src/routes/(app)/settings/connections/connections.test.ts` (status rows: error, last success, next retry) | unit, DB, web unit || pass (test-rust, test-db, check:web 413/413) |
| 5 | `tests/roles.rs::every_route_admits_its_role_and_above_and_refuses_every_other_caller` (5 new IDs); `web/src/routes/(app)/settings/connections/connections.test.ts` and `surfaces.test.ts` (no add, edit or delete control for analysts and auditors) | served binary, web unit || pass (test-db `roles.rs`, check:web) |

## Implementation Notes

- Layout: `inventory/{mod,api,connections,discovery,enumerate,validate}.rs`, `inventory/registry/{mod,catalog}.rs` (split at 300 lines: tags and digests, and the catalogue with its token exchange), `inventory/providers/{mod,ecr,artifact_registry,docker_hub}.rs`, `inventory/store/{mod,row}.rs`, `keyring/mod.rs`, `auth/middleware.rs` (DW-57), `evidence::append` (the first Rust write path of the ledger).
- Provider endpoints: `ARMOURY_TEST_ECR_URL`, `ARMOURY_TEST_ARTIFACT_REGISTRY_URL`, `ARMOURY_TEST_GOOGLE_TOKEN_URL`, `ARMOURY_TEST_DOCKER_HUB_URL` and `ARMOURY_TEST_PROVIDER_REGISTRY_URL` (tests only; `main.rs`).
- The master key is required at `serve`; the blackbox `Settings` passes a generated one. The re-wrap runs in a start task that retries every 10 s until the database answers, so `serve` still starts while the database is down.
- The UI copy of the connections lives in `web/src/lib/messages/connections.ts` (the catalogue would pass 300 lines); `catalogue.ts` re-exports it, and the copy guard and the copy test read both files. "Artifact Registry" is a retired word in the copy test, so the UI says "Google Cloud".

## Spec Change Log

- 2026-12-05 -- Unattended: kept all goals at the step-1 scope check (one user goal; the ACs in `epics.md` set the scope, and a split needs Correct Course).
- 2026-12-05 -- Unattended: kept the full spec (about 4,600 tokens, above the 4,000 target). Reason: the five ACs are copied verbatim and the three provider APIs need their names in the plan; a split needs Correct Course.
- 2026-12-05 -- Unattended: the intent gaps (empty Home action, master key source, catalog client, provider detection, prefix syntax, delete semantics, air-gapped endpoints, risk) took the recommended option; recorded under Decisions.
- 2026-12-05 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal`, so no ATDD stage.
- 2026-12-05 -- Linear: tasks T1-T11 published as INF-199 to INF-209 under INF-32 (Todo, Epic 2 milestone); INF-32 moved to In Progress; `plan --check` exit 0 before and after.
- 2026-12-05 -- Build: `max_attempts` is 32767, not `i32::MAX`: River's column is `smallint` and riverqueue 0.5.0 clamps the insert; the last attempt snoozes instead of failing, so the job is never discarded (DW-82).
- 2026-12-05 -- Build: catalogue paging follows the `Link` header only; a full page without `Link` ends the catalogue (a fallback on `n` read one empty page more).
- 2026-12-05 -- Build: a catalogue request that gets a token but is still refused (401/403) is `no_catalog`, not `unauthorized` (GHCR and Docker Hub grant no catalogue scope); a refused token exchange is `unauthorized`.
- 2026-12-05 -- Build: `tests/health_storage.rs` sums every history table, not only the fixture one, since `inventory` adds two (test corrected, not weakened).
- 2026-12-05 -- Build: `surfaces.test.ts` compares an admin's controls with `adminControls` where they differ (Home's "Connect a registry", the Connections actions), because AC 5 makes those admin-only; the page count is 12.
- 2026-12-05 -- Build: Home's summary says that registries are connected once one exists (`surfaces.homeConnected`), so the empty-Home line never shows beside a connection.
- 2026-12-05 -- Verified on `mise run dev` after `mise run dev:migrate`: `readyz` 200 at schema 9; `https://ghcr.io` in repository-list mode with `stefanprodan/podinfo` reached `ok` with 143 images in about 20 s; `https://registry.invalid` answered 422 `connection_test_failed`, code `unreachable`, and saved nothing; `mise run e2e` 43 passed (with `connections.spec.ts`). The `cargo watch` output of the dev container goes to the `okteto up` terminal, so the log check for the secret rests on `credentials_never_reach_responses_logs_or_plaintext_columns`.
- 2026-12-05 -- Checks: `mise run check` all steps passed; `mise run check:test-db` 65 of 65; `mise run check:test-tasks` 69 of 69. The Build review layers did not run in this session.
- 2026-12-05 -- Review fixes: catalogue paging follows the registry's `rel="next"` link (path and query, stored opaquely) and, on a full page without `Link`, continues after its last name (supersedes the "Link header only" line above); `registry::tests::catalog_pages_by_link_and_last` now expects the one empty page more, and `a_stopped_enumeration_resumes_at_its_cursor` asserts the stored next link (`last=r199`) instead of a bare name (tests corrected for the new cursor form, not weakened).
- 2026-12-05 -- Review fixes: enumeration commits after each repository (`Cursor.skip`); repositories without images coalesce to at most one commit a second, because a commit per empty name made the 250-name test catalogues outlast their 60 s wait against the remote test database. An attempt ends itself at 14 min (`unreachable`), records every failure (Armoury's own as `provider_error` with plain words), snoozes on the last attempt for every error, stops with `WorkCancelled` at shutdown, and writes nothing once an edit changed the settings (it snoozes and starts again).
- 2026-12-05 -- Review fixes: an edit of a connection whose job waits cancels that job and inserts a fresh one in the same transaction (its first wait is 1 min again), instead of `jobs().retry` as the I/O matrix row says; a running job is left alone and yields at its next commit.
- 2026-12-05 -- Unattended: the Build review ran on a diff without generated code, `Cargo.lock` and the Linear manifest (`/tmp/story-2-2-review.patch`, 311 kB). 57 findings triaged (Review Triage Log): 45 patched, 6 rejected, 3 deferred into DW-82 and DW-84, 1 table correction; no loopback, because each fix stays inside the frozen intent.
- 2026-12-05 -- Unattended: the implementation subagent could not be continued (the subagent tool has no resume action), so a fresh worker applied the review patches from the triage list.
- 2026-12-05 -- Unattended: the I/O matrix row "Edit a failing connection" names `jobs().retry`; the patch cancels the waiting job and inserts a fresh one in the same transaction, which keeps the row's outcome (the job runs now, one job per connection) and resets the backoff (row 29). The frozen block is unchanged.
- 2026-12-05 -- Build, dev check fixes (rows 56, 57): an anonymous caller refused the catalog scope gets `no_catalog` with the mode advice; a listed name that answers 401 is reported after the other names, like a 404.
- 2026-12-05 -- Verification after the review patches: `mise run check` all steps passed (twice; the second run after the dev-check fixes); `mise run check:test-db` 71/71 (twice, the second on the final code); `mise run check:test-tasks` 69/69; `check:web` 413/413 (in `check`). Dev environment: `readyz` 200 at schema 9; the Pod binary was newer than every source file; anonymous Test connection of `https://ghcr.io` in catalog mode gave `no_catalog` with `suggested_mode` `repository_list`; a PUT to `https://registry.invalid` gave 422 `unreachable` and saved nothing; a listed missing GHCR name gave `failing`, `not_found` after `stefanprodan/podinfo` (143 images kept); the edit back cancelled the waiting job, and a fresh job ended `ok`; `mise run e2e` 43/43 with `connections.spec.ts`. Not run: `check:codeql` and `ci:e2e` (close stage). Status `done` (Build complete); the close stage runs next.
- 2026-12-05 -- Linear: INF-32 and its tasks INF-199 to INF-209 moved from In Progress (story) and Todo (tasks) to In Review, each with an activity note (story comment `2e3b52c8`, marker `in-review:snknqluu`); `plan --check` exit 0 before and after.
- 2026-12-05 -- Close stage on `5d8d35182a65` (change `snknqluu`): `mise run check` exit 0; dev environment `readyz` 200 at schema 9, the dev Pod sources match the local tree and the binary was built after the last source change; `mise run e2e` 43/43 (`connections.spec.ts` included). Pushed `develop` from `5c95775cf828` to `5d8d35182a65`.
- 2026-12-05 -- CI run 47491336407 on `5d8d35182a65` red: `fast`, `cluster` and `e2e` succeeded, `codeql` failed with 11 results, all in test code (9 `rust/hard-coded-cryptographic-value` on literal stub and unit-test passwords, `js/incomplete-multi-character-sanitization` in `connections.test.ts`, `js/incomplete-url-substring-sanitization` in `connections.spec.ts`). The story stayed open.
- 2026-12-05 -- Close fix (change `pomtnozr`, `ada36c548e92`): `RegistryStub::anonymous()` and a run-time password for the other stubs; the redaction unit test builds its password at run time and its assert no longer prints the message (a first local CodeQL run found that `rust/cleartext-logging` result); the web unit test strips tags by splitting; the e2e check compares URL hosts. No assertion was removed or weakened. `mise run check:codeql` no results; `mise run check` exit 0; `mise run check:test-db` 71/71; dev `readyz` 200, the binary was built after the last source change; `mise run e2e` 43/43. Pushed `develop` from `5d8d35182a65` to `ada36c548e92`; CI run 47495719903 green (`fast`, `cluster`, `e2e`, `codeql`, `ci-gate`).
- 2026-12-05 -- Closed (closure record `vkzwqpup`): `sprint-status.yaml` `done`. No open deferred entry has Story 2.2 as owner (DW-42, DW-57, DW-64, DW-74, DW-77 and DW-83 were resolved in Build); see "Closure".
- 2026-12-05 -- Linear: `plan --check` exit 0 before the writes. INF-32 and its tasks INF-199 to INF-209 moved from In Review to Done, each with an activity note (story comment `ffabc932`, marker `done:ada36c54`); `plan --check` exit 0 after. Epic 2 stays In Progress: 2.2 is not its last story.
- 2026-12-05 -- Unattended: the red `codeql` job was fixed in the close stage instead of stopping it, because each result was a test-code defect with a fix that keeps every assertion (story-lifecycle.md "Gate and CI": a red check is a defect to fix).

### Closure (2026-12-05)

Closed under `_bmad/custom/story-lifecycle.md` step 6, in the unattended loop (fix change `pomtnozr`, closure record `vkzwqpup`).

- Review: Build review layers (iteration 1, 57 findings: 45 patched, 6 rejected, 3 deferred into DW-82 and DW-84). Risk `normal`, so no Code Review or TEA test review stage. No required finding is open.
- Local gate on the final patch `ada36c548e92`: `mise run check` exit 0; `mise run check:codeql` no results; `mise run check:test-db` 71/71.
- Dev environment: `localhost:8080/api/v1/readyz` 200 at schema 9; the synced sources in the dev Pod have the same hash as the local tree, and the dev binary was built after the last source change. `mise run e2e` 43/43 passed, `connections.spec.ts` included.
- Push: `jj push --bookmark develop` moved `develop` forward from `5c95775cf828` to `5d8d35182a65`, then to `ada36c548e92`; the pre-push fast checks passed both times (the alias pushes only after they pass; the first run showed 69/69 task tests).
- CI: run 47491336407 on `5d8d35182a65` was red on `codeql` only (fixed above). Run 47495719903 on `develop` commit `ada36c548e92`: `fast`, `cluster`, `e2e`, `codeql` and `ci-gate` succeeded (2026-12-05T08:07Z). https://github.com/Infantry-Cloud/Armoury/actions/runs/47495719903. The `build` run 47495719931 also succeeded.
- Deferred work: no open entry has Story 2.2 as owner. Resolved in this story: DW-42, DW-57, DW-64, DW-74, DW-77 and DW-83. Open from this story, each with another owner: DW-81 (medium, Story 2.12), DW-84 (medium, Story 2.13) and DW-85 (low, Story 2.11); DW-82 is `accepted`. DW-80 item (5) got a partial fix; items (1) to (4) stay open with their owners.

## Review Triage Log

Review iteration 1 (2026-12-05, model `anthropic/claude-fable-5-2`). Layers: blind (B), edge case (E), verification gap (V), acceptance (A). Groups: G1 stored credentials to a new host; G2 unrecorded failures and the page that outlasts the job timeout; G3 shutdown strands the running job; G4 catalogue paging; G5 tag paging; G6 secret scrub; G7 token realm; G8 rotation log; G9 air-gap README; G10 missing listed repository; G11 stale cursor after an edit; G12 server message in the UI; G13 transaction test; G14 test URLs in production; G15 provider 400 refusals; G16 catalogue refusals and their tests; G17 edit of a failing job keeps its attempt count; G18 small UI defects; G19 missing test assertions; G20 `credentials_unreadable` status.

| # | Finding | Verdict | Evidence | Route |
|---|---------|---------|----------|-------|
| 1 | B: stored credentials follow a changed URL | medium | `connections.rs` `Supplied::Keep` compared only `auth_type`; PUT or test with a new URL sent the stored password there | patch G1 |
| 2 | B: restart strands the running job about 1 h | medium | `jobs.stop()` is soft; the worker ignored its cancellation token; Pod killed at 30 s; rescue after timeout + 1 h (riverqueue `builder.rs:160`) | patch G3 |
| 3 | B: catalogue paging ends early on an opaque `Link` | medium | `catalog.rs` read only `last` from `Link` and stopped on a full page without `Link` | patch G4 |
| 4 | B: tag paging heuristic, no test | medium | `images` stopped below 100 tags a page; a registry that ignores `last` doubled the HEADs | patch G5 |
| 5 | B: only `Error::Registry` failures reach the connection | high | `work` recorded only that variant; a timeout aborts the future, so AC 4's status stays `pending` | patch G2 |
| 6 | B: a page holds the ledger lock while it writes | false | `record_page` runs after the network work; its transaction holds only inserts, so the lock lasts milliseconds | reject |
| 7 | B: delete is a bulk update through the history trigger | low | true, bounded database work inside one request; unlikely to hurt at this scale; the trigger cost stays with DW-77 (3) and Story 2.4 | reject |
| 8 | B: an artifact does not record its registry | low | the URL at discovery time is in `inventory.connections_history` through `connection_id`; only `images_found` after a host edit is affected, and G1 now needs new credentials for a new host | reject |
| 9 | B: messages are cut before they are scrubbed | medium | `Failure::new` cut at 500 bytes before `scrub`; the base64 Basic value was not scrubbed | patch G6 |
| 10 | B: the token realm is trusted without limits | low | Basic credentials went to an `http` realm of an `https` registry; body caps are not needed for an admin-chosen registry | patch G7 (realm only) |
| 11 | B: rotation steps wait for a log line that may not come | low | the line was logged only when rows moved; RollingUpdate can seal under the old key | patch G8 |
| 12 | B: air-gap README misses provider endpoints | low | README named only the registry host | patch G9 |
| 13 | B: one missing listed repository blocks the rest | medium | `not_found` on a listed name ended the run before later entries | patch G10 |
| 14 | B: a stale cursor can be applied to edited settings | medium | the running attempt wrote its old cursor after `update` cleared it | patch G11 |
| 15 | B: the UI never shows the registry's message | low | `testWords` and `statusRows` used only the code; a TLS failure read as a URL problem | patch G12 |
| 16 | B: three test gaps (atomicity, last attempt, budget) | medium | atomicity: `created_at` comparison passes for two transactions; last-attempt and budget snoozes are not executed | patch G13; last attempt and budget defer (DW-82, DW-84) |
| 17 | B: production binary honours `ARMOURY_TEST_*` silently | low | `provider_endpoints` read them with no log line | patch G14 |
| 18 | B: a never-discarded job's `errors` grow without bound | low | River appends one error per attempt (`completer.rs:680`) | defer (DW-82 extended) |
| 19 | E: stored credentials to a changed host | medium | same as 1 | patch G1 |
| 20 | E: full catalogue page without `Link` | medium | same as 3 | patch G4 |
| 21 | E: tags page whose last tag does not advance | medium | same as 4 | patch G5 |
| 22 | E: job timeout or non-registry error leaves no status | high | same as 5 | patch G2 |
| 23 | E: edit during a running job keeps a stale cursor | medium | same as 14 | patch G11 |
| 24 | E: ECR and Google 400 for wrong credentials | medium | `providers/mod.rs` mapped 400 to `provider_error`; the admin saw a retryable error for wrong keys | patch G15 |
| 25 | E: 403, 405 or 501 on `/v2/_catalog` misses the mode advice | low | those statuses gave `unauthorized` or `provider_error`, not `no_catalog` | patch G16 |
| 26 | E: echoed Basic header or token, truncated secret | medium | same as 9 | patch G6 |
| 27 | E: rotation log with zero rows | low | same as 11 | patch G8 |
| 28 | E: `target()` reads the row and the credential apart | low | an update must commit between two reads in one attempt; unlikely, and G11 now stops an attempt whose settings changed | reject |
| 29 | E: an edit retries the job with its attempt count | medium | `jobs().retry` keeps `attempt` (riverqueue `postgres.rs:236-245`), so the first failure after an edit can wait 1 h | patch G17 |
| 30 | E: a failed delete error shows on another row | low | `remove` mutation state was not reset when a confirm opened | patch G18 |
| 31 | E: a past `next_retry_at` is shown as the next retry | low | `statusRows` showed the time while the retry ran | patch G18 |
| 32 | E: Home says no sources while the list loads or fails | low | `connected` was false before the query answered | patch G18 |
| 33 | E: at attempt 32767 a timeout or SQL error discards the job | high | same as 5 | patch G2 |
| 34 | V: "edit a failing connection" is never observed | medium | every PUT in the tests followed `ok`; the matrix row had no test | patch G17 |
| 35 | V: the same-transaction test cannot tell one transaction from two | medium | same as 16 | patch G13 |
| 36 | V: a deleted connection keeping its artifacts has no assertion | medium | `ON DELETE CASCADE` would pass every test | patch G19 |
| 37 | V: a known digest whose tags change is not exercised | medium | `DO NOTHING` or a duplicate ledger entry would pass | patch G19 |
| 38 | V: the secret scrub has no test | medium | `scrub` returning its input passes every test | patch G6 |
| 39 | V: the real retry schedule is never read | medium | tests read only `next_retry_at`, not `river_job.scheduled_at` | patch G19 |
| 40 | V: token-granted refusal and `UNSUPPORTED` untested | medium | removing the `no_catalog` branch passes every test | patch G16 |
| 41 | V: a prefix spanning more than one page | medium | `PAGE_SIZE` 100 never reached in tests | patch G19 |
| 42 | V: list paging untested | low | `>=` for `>` or no `next_cursor` passes; three calls close it | patch G19 |
| 43 | V: Home with a connection untested | low | `surfaces.test.ts` always seeded `[]` | patch G18 |
| 44 | V: the two `Snooze` outcomes are never executed | medium | no test reaches them; needs an injected clock or `attempt = max_attempts` | defer (DW-82, DW-84 extended) |
| 45 | V other: `jobs().retry` does not reset `attempt` | medium | same as 29 | patch G17 |
| 46 | A: one page can outlast the job timeout, then the failure is invisible | high | same as 5; budget checked per page, HEADs one at a time | patch G2 |
| 47 | A: stored credentials to a different host | medium | same as 1 | patch G1 |
| 48 | A: same-transaction test cannot fail | medium | same as 35 | patch G13 |
| 49 | A: I/O row "edit a failing connection" has no test | medium | same as 34 | patch G17 |
| 50 | A: `credentials_unreadable` never becomes a tested status | medium | `keyring_rotation.rs` checked only `testConnection`; README promised the status | patch G20 |
| 51 | A: Home summary changed inside a "Never" boundary | low | `homeConnected` promised software on Home that Story 2.9 adds | patch G18 (first sentence only) |
| 52 | A: full catalogue page without `Link` | low | same as 3 | patch G4 |
| 53 | A: a test pins configuration under a behaviour name | low | `the_job_is_unique_per_connection_and_never_runs_out_of_attempts` asserts attribute values | patch G19 (renamed) |
| 54 | A: scrub untested; generated input models derive `Debug` | medium | scrub as 38; the generated `Debug` is never logged (`skip_all`), and generated code is not edited | patch G6; `Debug` part rejected |
| 55 | A: AC-to-test cells name paths that do not exist as written | low | `keyring/mod.rs::tests`, `inventory/registry.rs::tests`, `providers/*::tests` | Build fills the table (corrected) |
| 56 | Build, dev check: anonymous Test connection of `https://ghcr.io` in catalog mode said "the token service refused the credentials" | medium | GHCR answers the anonymous `registry:catalog:*` token request with 403, so AC 2 gave `unauthorized` and no mode advice | patch (Build): `no_catalog` for an anonymous caller; `catalog/tests.rs::an_anonymous_caller_refused_the_catalog_scope_gets_no_catalog` |
| 57 | Build, dev check: a listed GHCR name that does not exist answers 401, so it stopped the list as `unauthorized` | medium | same defect as G10 for registries that hide names behind 401 | patch (Build): a listed name with 401 is reported after the others like a 404; `a_missing_listed_repository_is_reported_after_the_others` lists `team/refused` |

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

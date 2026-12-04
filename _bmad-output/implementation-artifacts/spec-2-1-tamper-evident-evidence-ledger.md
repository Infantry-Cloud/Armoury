---
title: 'Story 2.1: Tamper-evident evidence ledger'
type: 'feature'
created: '2026-12-04'
status: 'ready-for-dev'
route: 'dispatch'
risk: 'high'
review_loop_iteration: 0
story_key: '2-1-tamper-evident-evidence-ledger'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-2-context.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Armoury has no evidence store yet. Every later story (scans, feeds, triage, packs) must record facts that nobody can silently edit, and the bundled SeaweedFS that will hold the large evidence content is open to every Pod in the cluster (DW-18).

**Approach:** One `evidence` schema with a month-partitioned, hash-chained ledger that only a database function can append to, a reusable trigger-written history pattern, partition upkeep in the migration and a daily CronJob, a verification API, a storage-health API, and an ingress NetworkPolicy on SeaweedFS.

## Boundaries & Constraints

**Always:**
- The database enforces the rules, not the application: `evidence.append(...)` is the one append path (`SECURITY DEFINER`, owned by `armoury_owner`, `pg_advisory_xact_lock`); history rows come only from a `SECURITY DEFINER` trigger. `armoury_app` gets `EXECUTE` on `append`, `SELECT` on the ledger and history tables, and no `INSERT`, `UPDATE` or `DELETE` on them or their partitions.
- The hash format is written down once (migration comment and `evidence/verify.rs`); the SQL append and the Rust verification compute it independently.
- Both new operations need a session and declare `x-armoury-role: auditor` (every read surface is visible to the auditor).
- `armoury_app` still owns no schema, table or function.

**Never:**
- No ledger write path in Rust in this story (first caller: Story 2.2); no metric (Story 8.3); no archive or drop (Story 9.7); no UI.
- No default partition (it would hide a missing month). No `WITHOUT OVERLAPS`.
- No change to `/api/v1/healthz` or `/api/v1/readyz` (they are the Kubernetes probes).

**Decisions (unattended, 2026-12-04):**
- "The health endpoint" (AC 3, AC 10) is a new `GET /api/v1/health` (auditor): `status` `ok`/`warning`, `warnings[]` and the storage numbers. The public `healthz` stays the liveness probe and shows no sizes.
- An `armoury store-check` command writes one content-addressed object and reads it back. The e2e runs it with `kubectl exec` in the control-plane container to prove the S3 read and write; it is also the first caller of `put_content` and `get_content`.
- Air-gapped mode: the egress policy blocks the Kubernetes API, so the health endpoint reports "volume size not readable" and no warning. The README says how to admit the API server through `networkPolicy.extraEgress`.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
| Concurrent append | 8 workers, 25 appends each | one chain, `seq` 1..200, no fork | N/A |
| Tamper | superuser edits one entry's payload | verification `broken`, that entry's id | N/A |
| No-op write | `UPDATE` sets the same values | no history row | N/A |
| Missing month | current-month partition absent | append fails loudly | error, never silent loss |
| External, no budget | `ARMOURY_DB_BUDGET` unset | sizes only, note "no budget set — headroom unknown", no warning | N/A |
| PVC unreadable | kube API blocked (air-gapped) | sizes only, note "volume size not readable", no warning | logged |

</frozen-after-approval>

## Code Map

- `control-plane/src/postgres/migrate.rs:19,163-181` -- `migrate()` (owner login) and `grant()`; add the `evidence` grants and `SELECT evidence.ensure_partitions(3)` after the sqlx migrations. `postgres/mod.rs:131` `SchemaVersionError` becomes part of the `thiserror` enum (DW-61).
- `control-plane/migrations/0002_sessions.sql` -- the `COMMENT ON TABLE ... 'operational, not evidence'` marker convention (`tests/grants.rs:104` reads it).
- `control-plane/src/main.rs:36-44` -- builds the S3 store before the command match; build it only for `serve`, `migrate` and `store-check`, and add `maintain` (owner login, no S3).
- `control-plane/src/httpapi/mod.rs:45,53-82` -- `Api` struct, `Err(())` → 500 envelope, `error_body`; new fields also in `httpapi/tests.rs:50-62`. `route_test.rs:101` covers new operations automatically.
- `control-plane/src/health/mod.rs:21,40,73` -- `Readiness`, `check()` returns `String` (DW-61: give `health` a `thiserror` enum), `impl Health for Api`.
- `control-plane/src/blob/mod.rs:123-183,228` -- `Store` (rusty_s3 presigned + reqwest), `ensure_bucket_until` retries only `Unreachable` (DW-27), `listen(statuses)` stub for tests. 378 lines: put the content functions in `blob/content.rs`.
- `api/openapi.yaml:15-49,367-376,516` -- `healthz`/`readyz`, `Error` envelope, `x-armoury-role`; a new tag `evidence` makes a new generated trait. Regenerate with `mise run gen:api`; never edit generated code.
- `control-plane/tests/blackbox/database.rs:85-158` -- `Database::create`, `superuser()`, `application()`, settings; add `owner()`. `blackbox/mod.rs:74` runs the real binary. Tests are `#[sqlx::test(migrations = false)]` with the superuser pool; `ci-db` picks up new `tests/*.rs`.
- `Cargo.toml` -- `kube =5.2.0`, `k8s-openapi =0.29.0` are pinned (only `agent` uses them); `sha2`, `hex`, `serde_json` present; `sqlx` has `uuid` and no time feature: read times as RFC 3339 text in SQL; add no time crate.
- `charts/armoury/charts/seaweedfs/templates/statefulset.yaml:33-45` -- `weed mini` 4.56 args. Flags: `-webdav=false`, `-admin.allowInsecureBind=false`, `-admin.port.legacy=0`; master 9333, filer 8888 and volume 9340 cannot be turned off and share the one `-ip.bind` with S3, so only the policy closes them.
- `charts/armoury/templates/_helpers.tpl:11-14,64-71` -- `armoury.binaryPodLabels` (control plane and migration Job; the CronJob gets them too); `networkpolicy.yaml` is egress-only and renders only when enabled.
- `charts/armoury/templates/migrate-job.yaml:36-48` -- owner-login env and `armoury.secretEnv owner true`; copy for the CronJob without hook annotations (`chart.test.mjs` `migrationJob` matches any hook Job).
- `charts/armoury/charts/postgres-age/templates/statefulset.yaml:90-102` -- PVC `data-<release≤39>-postgres-age-0`; `charts/armoury/charts/control-plane/templates/{serviceaccount,deployment}.yaml` set `automountServiceAccountToken: false`, no Role yet.
- `mise-tasks/check/chart.test.mjs` (491 lines) and `chart-external.test.mjs` -- render helpers copied between them (DW-59), VAL-8 `:245` and VAL-16 `:302` (DW-28).
- `web/e2e/cluster.ts:53-98` -- `kubectl()` and `requireDisposableNamespace()`; `airgap.spec.ts:50-94` probe pattern; `web/playwright.config.ts` destructive list; `okteto.yaml:70-110` test containers (`ARMOURY_E2E_PROBE_IMAGE` busybox pin).

## Tasks & Acceptance

**Execution:**
- [ ] T1 `control-plane/migrations/0004_evidence_ledger.sql` -- schema `evidence`; `evidence.ledger` (`seq`, `id` UUIDv7, `recorded_at`, `entry_type`, `subject`, `payload jsonb` for facts, `payload_digest`, `tool_versions jsonb`, `actor`, `supersedes`, `prev_hash`, `hash`) partitioned by month on `recorded_at`; `evidence.clock()`, `evidence.uuidv7()`, `evidence.append(...)` -- AC 1, 8
- [ ] T2 `control-plane/migrations/0005_evidence_history.sql` -- `evidence.enable_history(regclass)` (adds `valid_from`, creates `<table>_history` partitioned by month on `valid_to`, installs the trigger; skips unchanged rows) and `evidence.ensure_partitions(months)` for every month-partitioned table the owner owns -- AC 2, 3
- [ ] T3 `control-plane/migrations/0006_not_evidence_markers.sql` -- "not evidence" comments on the River tables, `_sqlx_migrations` and the AGE label tables -- AC 4
- [ ] T4 `control-plane/src/postgres/{migrate.rs,mod.rs}` -- grants (revoke `EXECUTE` from `PUBLIC` on the definer functions), `ensure_partitions(3)` in `migrate`, `SchemaVersionError` into `thiserror` -- AC 1, 2, 3
- [ ] T5 `control-plane/src/main.rs`, new `control-plane/src/evidence/{mod.rs,verify.rs}` -- `armoury maintain`; `armoury store-check`; `impl Evidence for Api` that streams the ledger by `seq` and recomputes each hash -- AC 3, 7, 9
- [ ] T6 `api/openapi.yaml` + `mise run gen:api` -- `GET /api/v1/evidence/verification` (`status` `intact`/`broken`, `entries`, `first_broken {id, seq, reason}`) and `GET /api/v1/health` -- AC 7, 10, 3
- [ ] T7 `control-plane/src/health/{mod.rs,storage.rs}`, `control-plane/Cargo.toml` -- ledger and history size, `pg_database_size`, volume from the PVC (`kube`, `ARMOURY_DB_VOLUME_CLAIM`) or `ARMOURY_DB_BUDGET`, `ARMOURY_DB_HEADROOM_WARN_PERCENT` (80), partitions-ahead warning; unit tests for the quantity parser and the headroom rule; `health` `thiserror` enum -- AC 10, 3
- [ ] T8 `control-plane/src/blob/{mod.rs,content.rs}` -- `put_content` (key `sha256/<hex>`, HEAD then PUT, never overwrites) and `get_content` (checks the digest); retry 5xx in `ensure_bucket_until` with a stub test -- AC 1, 9
- [ ] T9 `charts/armoury/` -- SeaweedFS flags; new `templates/objectstore-networkpolicy.yaml` (always rendered with the bundled store: ingress only from `binaryPodLabels` on 8333); new `templates/maintenance-cronjob.yaml` (daily, owner login); control-plane Role (`get` on the one PVC) + RoleBinding + token mount, bundled only; settings and values (`global.postgres.external.budget`, `storage.headroomWarningPercent`); README (open ports and why, CNI note, budget, `extraEgress` for the API server) -- AC 3, 9, 10
- [ ] T10 new `mise-tasks/check/chart-render.mjs` (shared render helpers, DW-59), new `mise-tasks/check/chart-evidence.test.mjs`; fix VAL-8 and VAL-16 in `chart.test.mjs` (DW-28) -- AC 3, 9, 10
- [ ] T11 new `control-plane/tests/{evidence_ledger,evidence_history,evidence_coverage,evidence_verification,maintenance,health_storage}.rs`; `blackbox/database.rs` `owner()`; fix `migrate.rs` VAL-9 and `queue.rs` VAL-5 (DW-28) and drop `val_` names in touched files (DW-61) -- AC 1-8, 10
- [ ] T12 new `web/e2e/object-store.spec.ts` (creates and deletes its own probe Pod by name; `requireDisposableNamespace()`; runs in `ci:e2e` only), new `web/e2e/evidence.spec.ts` (runs in `mise run e2e` too); `web/playwright.config.ts`, `okteto.yaml` (probe image for the `e2e` container) -- AC 9, 7, 10
- [ ] T13 `AGENTS.md` layout (`evidence/`), `deferred-work.md` -- docs and ledger entries

**Acceptance tests (ATDD, 2026-12-04; ordinary code, red before the implementation):**
- `control-plane/tests/evidence_ledger.rs` -- append, chain, concurrent appends, correction -- AC 1, 8
- `control-plane/tests/evidence_rights.rs` -- what `armoury_app` cannot do to the ledger and to history; ownership; no back-dating -- AC 1, 2
- `control-plane/tests/evidence_history.rs` -- versions, month boundary, dropped month, unchanged write, reconstruction -- AC 2, 5
- `control-plane/tests/evidence_coverage.rs` -- history or "not evidence" marker; no credential in evidence -- AC 4, 6
- `control-plane/tests/evidence_verification.rs` -- `intact`, and 15 tamper cases -- AC 7
- `control-plane/tests/maintenance.rs` -- month partitions, missing month, `armoury maintain` -- AC 1, 3
- `control-plane/tests/health_storage.rs` -- sizes, budget, threshold, unreadable volume, partition warning -- AC 3, 10
- `control-plane/tests/store_check.rs` (no database) -- content-addressed object, no overwrite, digest check -- AC 1, 9
- `control-plane/tests/roles.rs` -- the route test expects `getEvidenceVerification` and `getHealth` -- AC 7, 10
- `mise-tasks/check/chart-evidence.test.mjs` -- ingress policy, SeaweedFS flags, CronJob, PVC right, budget, README -- AC 3, 9, 10
- `mise-tasks/check/api.test.mjs` -- the two operations in the contract -- AC 7, 10
- `web/e2e/evidence.spec.ts` -- verification and storage health of the bundled install -- AC 7, 10
- `web/e2e/object-store.spec.ts` (`ci:e2e` only) -- the probe Pod and `armoury store-check` -- AC 9
- Support: `tests/blackbox/{evidence.rs,database.rs,s3_stub.rs}`, `mise-tasks/check/chart-render.mjs`, `.config/nextest.toml`, `web/playwright.config.ts`, `okteto.yaml`. Checklist: `_bmad-output/test-artifacts/atdd-checklist-2-1-tamper-evident-evidence-ledger.md`.

**Deferred work this story owns or touches:** DW-18 (closed by AC 9), DW-27 (T8), DW-28 (T10, T11), DW-61 (T4, T7, T11; cookie names and the web file walker move to another owner at close), DW-59 and DW-60 (`blob/mod.rs`, `chart.test.mjs`, `blackbox/`: T8, T10, T11).

**Acceptance Criteria:**

1. **Given** the `evidence` schema **When** a capability appends an entry (type, subject, payload digest, tool/feed versions, actor, UUIDv7 id, RFC 3339 UTC time) **Then** the entry stores the hash of the previous entry and its own hash, in the same transaction as the data it records (NFR11, ARCH5) **And** an event that is itself the fact (for example a triage decision) keeps its full content in the entry; large content (SBOMs, scan output) is referenced by digest in the object store, content-addressed and never overwritten inside retention (ARCH32) **And** the ledger table is partitioned by month on entry time from its first migration, so later archiving drops whole partitions (ARCH30) **And** the control-plane login `armoury_app` has no UPDATE or DELETE grant on ledger tables, proven by a test that attempts both as `armoury_app` and fails **And** a test proves that `armoury_app` owns no schema and no table. **And** all ledger appends go through one append function that serializes them with a PostgreSQL advisory lock; a test runs concurrent appends from several workers and proves that the result is one linear hash chain.
2. **Given** an evidence-bearing table (the pattern every later evidence table follows) **When** a row is updated or deleted **Then** a database trigger copies the old version into its insert-only history table with `valid_from` and `valid_to`, partitioned by month on `valid_to`, so a closed version always goes into the current month; the closed version ends at the exact moment the new version starts (ARCH32) **And** a test changes rows many times across a month boundary and checks with a query that no two versions of one row overlap **And** a test drops the partition of an old month itself, then closes a version whose `valid_from` is in that month, and the insert into the history table succeeds **And** a write that does not change the row's content creates no history version (rule 1) **And** `armoury_app` has no UPDATE or DELETE grant on history tables, proven by a test that runs as `armoury_app`.
3. **Given** the monthly partitions of the ledger and history tables **When** the maintenance CronJob runs (daily, as `armoury_owner`) **Then** it creates any missing partition so that partitions always exist 3 months ahead, proven by a test that removes future partitions and runs the job **And** when less than 1 month of partitions remains, the health endpoint shows a warning (Story 8.3 adds the metric; Story 9.7 later adds archive and drop to the same CronJob).
4. **Given** every application schema **When** the history coverage test runs (in `mise run check`) **Then** it fails if any table has neither a history table nor an explicit "not evidence" marker (rule 2) **And** the operational tables that exist before this story (`sessions`, `user_preferences`, the River queue tables, the `_sqlx_migrations` table and the AGE graph tables created in Story 1.2) carry the "not evidence" marker.
5. **Given** a fixture where current rows were changed after recorded events **When** the state at an earlier time T is rebuilt from the history tables **Then** it equals the state recorded at T (reconstruction test; Story 9.1 builds on it).
6. **Given** any connection type with credentials **When** its rows, history and ledger entries are written **Then** a test proves that no credential or secret appears in the ledger or in history.
7. **Given** a ledger with entries **When** `GET /api/v1/evidence/verification` is called **Then** it recomputes the chain and reports `intact` or the first broken entry **And** a test that tampers with a row directly as a superuser makes verification report the break.
8. **Given** a correction is needed **When** a capability records it **Then** it is a new superseding entry referencing the original; the original stays readable.
9. **Given** the bundled object store (SeaweedFS `weed mini`) that holds the evidence content **When** the chart installs or upgrades it, in every mode (air-gapped or not) **Then** an ingress NetworkPolicy on the SeaweedFS Pod admits only the control-plane Pods and the migration Job, and only on the S3 port (8333) (retro S1) **And** the SeaweedFS ports that Armoury does not use (filer 8888, WebDAV 7333, master, volume, admin) are turned off or bound to loopback where `weed mini` allows it; the chart README lists each port that stays open and the reason **And** an e2e test runs a probe Pod without the control-plane labels and proves that it cannot read a stored object through ports 8333, 8888 or 7333, while the control plane still reads and writes through S3 **And** the chart README states that this policy needs a CNI that enforces NetworkPolicy.
10. **Given** ledger, history and operational data share Postgres **When** the health endpoint is called **Then** it reports ledger and history size and database volume headroom — for bundled Postgres, the size of its PersistentVolumeClaim (the control plane gets read access to that one PVC only) minus `pg_database_size`, an approximation that ignores WAL and file-system overhead (`ponytail:` note; upgrade path a sidecar in the database pod); for external Postgres, size against a configurable budget — with a warning threshold (default 80 % used) (R9) **And** external Postgres has no default budget: with no budget set, the health endpoint reports ledger and history size only, with the note "no budget set — headroom unknown" and no warning.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
| 1 | `control-plane/tests/evidence_ledger.rs::{append_chains_entries_in_the_callers_transaction, concurrent_appends_form_one_chain}`; `tests/evidence_rights.rs::{application_login_cannot_update_or_delete_ledger_rows, application_login_owns_nothing, application_login_cannot_back_date_an_entry_or_a_version}`; `tests/maintenance.rs::ledger_has_one_partition_per_month_and_a_missing_month_fails_loudly`; `tests/store_check.rs::{store_check_writes_an_object_under_its_digest_and_reads_it_back, an_existing_object_is_not_overwritten_and_other_content_is_refused}`; `blob/content.rs::tests::content_is_addressed_by_digest_and_never_overwritten` (Build) | DB integration, black box, unit | |
| 2 | `control-plane/tests/evidence_history.rs::{versions_never_overlap_across_a_month_boundary, closing_a_version_from_a_dropped_month_succeeds, unchanged_write_creates_no_version}`; `tests/evidence_rights.rs::application_login_cannot_update_or_delete_history` | DB integration | |
| 3 | `control-plane/tests/maintenance.rs::maintain_restores_partitions_three_months_ahead`; `tests/health_storage.rs::warns_when_less_than_one_month_of_partitions_remains`; `chart-evidence.test.mjs::maintenance CronJob runs daily as the owner login` | DB integration, chart render | |
| 4 | `control-plane/tests/evidence_coverage.rs::every_table_has_history_or_a_not_evidence_marker` | DB integration | |
| 5 | `control-plane/tests/evidence_history.rs::state_at_t_is_rebuilt_from_history` | DB integration | |
| 6 | `control-plane/tests/evidence_coverage.rs::no_credential_reaches_ledger_or_history` | DB integration | |
| 7 | `control-plane/tests/evidence_verification.rs::{intact_chain_reports_intact, superuser_tamper_reports_the_first_broken_entry}`; `tests/roles.rs` route test; `api.test.mjs::evidence verification and storage health are auditor reads, and the probes stay public`; `web/e2e/evidence.spec.ts` | served binary, contract, e2e | |
| 8 | `control-plane/tests/evidence_ledger.rs::correction_supersedes_and_the_original_stays_readable` | DB integration | |
| 9 | `chart-evidence.test.mjs::{object store admits only Armoury binaries on 8333, unused SeaweedFS ports are off, README lists the open SeaweedFS ports, the CNI need and the storage health values}`; `web/e2e/object-store.spec.ts::a probe without control-plane labels cannot read a stored object`; `tests/store_check.rs` | chart render, e2e (`ci:e2e`), black box | |
| 10 | `control-plane/tests/health_storage.rs::{external_without_budget_reports_sizes_only, external_budget_warns_at_the_threshold, unreadable_volume_reports_sizes_only}`; `health/storage.rs::tests::headroom_and_quantities` (Build); `chart-evidence.test.mjs::{control plane may get only the database PVC, an external database has a budget and no Kubernetes right}`; `web/e2e/evidence.spec.ts` (bundled volume reported) | DB integration, unit, chart render, e2e | |

## Implementation Notes

## Spec Change Log

- 2026-12-04 -- Unattended: kept all goals at the step-1 scope check. The SeaweedFS policy (AC 9) and the storage health (AC 10) could ship alone, but the ACs in `epics.md` set the story scope, and a split needs Correct Course.
- 2026-12-04 -- Unattended: kept the full spec (5,546 tokens, above the 4,000 target). Reason: the ten ACs are copied verbatim (about 1,700 tokens) and a split needs Correct Course. Risk: a long spec for the implementation agent; the Code Map and the task-to-AC links keep it navigable.
- 2026-12-04 -- Unattended: Open Questions 1-3 answered with the recommended option (new auditor `GET /api/v1/health`; `armoury store-check` for the e2e S3 write; "volume size not readable" in air-gapped mode). Recorded under Decisions.
- 2026-12-04 -- Unattended: plan approved (CHECKPOINT 1, "Approve and stop"). Status `ready-for-dev`. High risk: the next step is `bmad-testarch-atdd` with this spec path; Build resumes after it.
- 2026-12-04 -- Linear: tasks T1-T13 published as INF-186 to INF-198 under INF-31 (Todo, Epic 2 milestone); INF-31 moved to In Progress; `plan --check` exit 0.
- 2026-12-04 -- ATDD: failing acceptance tests written (change `pswwomly`, checklist in `_bmad-output/test-artifacts/`). Red before any implementation: 22 database tests (21 new and the `roles.rs` route test), 2 `store_check` tests, 7 task tests and 2 specs of `evidence.spec.ts` fail; 25 earlier database tests pass. `object-store.spec.ts` runs only in `ci:e2e`. No Linear write: the manifest has no ATDD item.
- 2026-12-04 -- Unattended: Create mode, AI generation and sequential execution taken at the ATDD menus (the first or recommended option each time).
- 2026-12-04 -- ATDD, interfaces that the tests fix. SQL: `evidence.append(entry_type text, subject text, payload jsonb, payload_digest text, tool_versions jsonb, actor text, supersedes uuid)` returns the entry `uuid` (the tests use named arguments); `prev_hash` and `hash` are `bytea`; `evidence.enable_history(regclass)` makes `<schema>.<table>_history` with the table's columns, `valid_from` and `valid_to`; `evidence.ensure_partitions(integer)` runs as the owner; the test clock is the setting `armoury.clock` (timestamptz text). Commands: `armoury maintain` (owner login, no `ARMOURY_S3_*`), `armoury store-check` (no database connection; a digest mismatch exits non-zero and names the digest). HTTP: `getEvidenceVerification` gives `{status, entries, first_broken: {id, seq, reason}}`; `getHealth` gives `{status, warnings: [{code, message}], storage: {ledger_bytes, history_bytes, database_bytes, capacity_bytes, used_percent, note}}`, warning codes `headroom` and `partitions`, notes "no budget set — headroom unknown" and "volume size not readable". Environment: `ARMOURY_DB_BUDGET` (bytes or a Kubernetes quantity), `ARMOURY_DB_HEADROOM_WARN_PERCENT`, `ARMOURY_DB_VOLUME_CLAIM`. Chart: `global.postgres.external.budget`, `storage.headroomWarningPercent`, CronJob `concurrencyPolicy: Forbid` with database settings only.
- 2026-12-04 -- ATDD, tests beyond the AC text (tamper risk; change one only with a reason here): an unknown `supersedes` ID is refused; `append` refuses `REPEATABLE READ` and `SERIALIZABLE`; the application login cannot back-date an entry or a `valid_from`; definer functions set `search_path` and PUBLIC has no EXECUTE; `append` is the only definer function that the application login may call; an unreadable volume claim gives the note also without an in-cluster configuration.
- 2026-12-04 -- ATDD probe of SeaweedFS 4.56 in the dev namespace: the Pod also listens on 8181 (Iceberg) and 9101 (Lance), which the Code Map does not list. Both have an off switch (`-s3.port.iceberg=0`, `-s3.port.lance=0`), so the chart test requires them under AC 9.
- 2026-12-04 -- ATDD dev environment: `/api/v1/readyz` 200 (schema 3) before and after the stage; `evidence.spec.ts` ran against it (404 for both new paths). A throwaway SQL prototype made 15 database tests pass and 4 seeded defects made 4 tests fail; the prototype is not in the change.
- 2026-12-04 -- Blocker for the gate, found in ATDD and not changed: `mise run check:secrets` is red in the plan change. gitleaks reports this story's key as a generic API key in the spec frontmatter (line 9) and in `.pi/bmad/loop-state.json` (line 5). Recommended fix: a reasoned allowlist entry in `.gitleaks.toml` for the story key lines.

## Review Triage Log

## Design Notes

- **Hash:** `hash = sha256(prev_hash ‖ fields)`, each field length-prefixed in PostgreSQL text form (`seq`, `id`, `recorded_at` as UTC RFC 3339 with microseconds, `entry_type`, `subject`, `payload::text`, `payload_digest`, `tool_versions::text`, `actor`, `supersedes`); the first `prev_hash` is 32 zero bytes. Rust reads the same text columns, so both sides hash the same bytes.
- **Order:** `append` takes `pg_advisory_xact_lock`, reads the head, and sets `seq = head + 1`; the lock holds to commit, so the next caller sees the committed head. `append` refuses a transaction that is not `READ COMMITTED` (a repeatable-read snapshot would fork the chain).
- **Clock:** the trigger and `append` read `evidence.clock()`: `clock_timestamp()`, or the `armoury.clock` setting when the session user is a superuser. Tests use it to cross a month boundary. `ponytail:` a superuser-only test clock; a superuser can rewrite everything anyway. `uuidv7()` is a SQL function because the documented minimum is PostgreSQL 15 (upgrade: the built-in at 18).
- **Coverage rule:** a table counts as covered when it has `enable_history`, its comment says "not evidence", or it is the ledger or a history table. Partitions and extension tables (`ag_catalog`) are skipped. A credential lives in a table marked "not evidence"; the secrets test seeds a fixture connection type with a known secret and searches all ledger and history text for it; Story 2.2 adds the first real type to its list.

## Verification

**Commands:**
- `mise run check:test-db` -- expected: all new DB tests pass
- `mise run check:chart` -- expected: render tests pass, no file above 500 lines
- `mise run check` -- expected: green
- `mise run check:codeql` -- expected: no results (high-risk story)

**Manual checks:**
- In the `mise run dev` deployment (`mise run dev:migrate` first): `GET /api/v1/evidence/verification` answers `intact`, `GET /api/v1/health` shows the PVC volume and no warning, and the control plane is still ready behind the new SeaweedFS policy.

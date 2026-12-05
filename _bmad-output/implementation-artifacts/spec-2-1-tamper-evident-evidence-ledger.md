---
title: 'Story 2.1: Tamper-evident evidence ledger'
type: 'feature'
created: '2026-12-04'
status: 'done'
baseline_commit: '82cc1096efe69d72035c6d1f19fad15b8395a467'
route: 'dispatch'
risk: 'high'
review_loop_iteration: 0
story_key: '2-1-tamper-evident-evidence-ledger'
code_review: 'passed'
test_review: 'passed'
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
- [x] T1 `control-plane/migrations/0004_evidence_ledger.sql` -- schema `evidence`; `evidence.ledger` (`seq`, `id` UUIDv7, `recorded_at`, `entry_type`, `subject`, `payload jsonb` for facts, `payload_digest`, `tool_versions jsonb`, `actor`, `supersedes`, `prev_hash`, `hash`) partitioned by month on `recorded_at`; `evidence.clock()`, `evidence.uuidv7()`, `evidence.append(...)` -- AC 1, 8
- [x] T2 `control-plane/migrations/0005_evidence_history.sql` -- `evidence.enable_history(regclass)` (adds `valid_from`, creates `<table>_history` partitioned by month on `valid_to`, installs the trigger; skips unchanged rows) and `evidence.ensure_partitions(months)` for every month-partitioned table the owner owns -- AC 2, 3
- [x] T3 `control-plane/migrations/0006_not_evidence_markers.sql` -- "not evidence" comments on the River tables, `_sqlx_migrations` and the AGE label tables -- AC 4
- [x] T4 `control-plane/src/postgres/{migrate.rs,mod.rs}` -- grants (revoke `EXECUTE` from `PUBLIC` on the definer functions), `ensure_partitions(3)` in `migrate`, `SchemaVersionError` into `thiserror` -- AC 1, 2, 3
- [x] T5 `control-plane/src/main.rs`, new `control-plane/src/evidence/{mod.rs,verify.rs}` -- `armoury maintain`; `armoury store-check`; `impl Evidence for Api` that streams the ledger by `seq` and recomputes each hash -- AC 3, 7, 9
- [x] T6 `api/openapi.yaml` + `mise run gen:api` -- `GET /api/v1/evidence/verification` (`status` `intact`/`broken`, `entries`, `first_broken {id, seq, reason}`) and `GET /api/v1/health` -- AC 7, 10, 3
- [x] T7 `control-plane/src/health/{mod.rs,storage.rs}`, `control-plane/Cargo.toml` -- ledger and history size, `pg_database_size`, volume from the PVC (`kube`, `ARMOURY_DB_VOLUME_CLAIM`) or `ARMOURY_DB_BUDGET`, `ARMOURY_DB_HEADROOM_WARN_PERCENT` (80), partitions-ahead warning; unit tests for the quantity parser and the headroom rule; `health` `thiserror` enum -- AC 10, 3
- [x] T8 `control-plane/src/blob/{mod.rs,content.rs}` -- `put_content` (key `sha256/<hex>`, HEAD then PUT, never overwrites) and `get_content` (checks the digest); retry 5xx in `ensure_bucket_until` with a stub test -- AC 1, 9
- [x] T9 `charts/armoury/` -- SeaweedFS flags; new `templates/objectstore-networkpolicy.yaml` (always rendered with the bundled store: ingress only from `binaryPodLabels` on 8333); new `templates/maintenance-cronjob.yaml` (daily, owner login); control-plane Role (`get` on the one PVC) + RoleBinding + token mount, bundled only; settings and values (`global.postgres.external.budget`, `storage.headroomWarningPercent`); README (open ports and why, CNI note, budget, `extraEgress` for the API server) -- AC 3, 9, 10
- [x] T10 new `mise-tasks/check/chart-render.mjs` (shared render helpers, DW-59), new `mise-tasks/check/chart-evidence.test.mjs`; fix VAL-8 and VAL-16 in `chart.test.mjs` (DW-28) -- AC 3, 9, 10
- [x] T11 new `control-plane/tests/{evidence_ledger,evidence_history,evidence_coverage,evidence_verification,maintenance,health_storage}.rs`; `blackbox/database.rs` `owner()`; fix `migrate.rs` VAL-9 and `queue.rs` VAL-5 (DW-28) and drop `val_` names in touched files (DW-61) -- AC 1-8, 10
- [x] T12 new `web/e2e/object-store.spec.ts` (creates and deletes its own probe Pod by name; `requireDisposableNamespace()`; runs in `ci:e2e` only), new `web/e2e/evidence.spec.ts` (runs in `mise run e2e` too); `web/playwright.config.ts`, `okteto.yaml` (probe image for the `e2e` container) -- AC 9, 7, 10
- [x] T13 `AGENTS.md` layout (`evidence/`), `deferred-work.md` -- docs and ledger entries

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
| 1 | `control-plane/tests/evidence_ledger.rs::{append_chains_entries_in_the_callers_transaction, concurrent_appends_form_one_chain, append_refuses_an_entry_that_records_nothing_or_a_malformed_digest}`; `tests/evidence_rights.rs::{application_login_cannot_update_or_delete_ledger_rows, application_login_cannot_back_date_an_entry_or_a_version}`; `tests/evidence_owner_guards.rs::{not_even_the_owner_changes_or_truncates_evidence, application_login_owns_nothing}`; `tests/maintenance.rs::ledger_has_one_partition_per_month_and_a_missing_month_fails_loudly`; `tests/store_check.rs::{store_check_writes_an_object_under_its_digest_and_reads_it_back, an_existing_object_is_not_overwritten_and_other_content_is_refused}`; `blob/content.rs::tests::content_is_addressed_by_digest_and_never_overwritten` | DB integration, black box, unit | pass (test-db 56/56 after the test review fixes, test-rust) |
| 2 | `control-plane/tests/evidence_history.rs::{versions_never_overlap_across_a_month_boundary, closing_a_version_from_a_dropped_month_succeeds, unchanged_write_creates_no_version}`; `tests/evidence_rights.rs::application_login_cannot_update_or_delete_history`; `tests/evidence_owner_guards.rs::{not_even_the_owner_changes_or_truncates_evidence, the_upkeep_guards_a_partition_that_it_did_not_make}`; `tests/evidence_history_table.rs::{a_closed_version_keeps_its_types_and_a_missing_column_fails_loudly, migrate_gives_the_application_login_only_reads_of_a_new_history_table}` | DB integration | pass (test-db) |
| 3 | `control-plane/tests/maintenance.rs::{maintain_restores_partitions_three_months_ahead, overlapping_partition_upkeep_runs_one_after_the_other}`; `tests/health_storage.rs::warns_when_less_than_one_month_of_partitions_remains` (ledger and a history table); `chart-evidence.test.mjs::maintenance CronJob runs daily as the owner login` | DB integration, chart render | pass (test-db, test-tasks) |
| 4 | `control-plane/tests/evidence_coverage.rs::every_table_has_history_or_a_not_evidence_marker` | DB integration (`check:test-db` and CI, SD-21) | pass (test-db) |
| 5 | `control-plane/tests/evidence_history.rs::state_at_t_is_rebuilt_from_history` | DB integration | pass (test-db) |
| 6 | `control-plane/tests/evidence_coverage.rs::no_credential_reaches_ledger_or_history` (fixture connection type until Story 2.2, DW-74) | DB integration | pass (test-db) |
| 7 | `control-plane/tests/evidence_verification.rs::{intact_chain_reports_intact, superuser_tamper_reports_the_first_broken_entry, a_ledger_longer_than_one_page_verifies_and_a_stray_seq_breaks_it, sessions_in_another_time_zone_keep_utc_hashes_and_months}`; `evidence/verify.rs::tests::{the_hash_format_has_a_known_answer, reports_a_gap_a_wrong_link_and_changed_content}`; `tests/roles.rs::every_route_admits_its_role_and_above_and_refuses_every_other_caller`; `api.test.mjs::evidence verification and storage health are auditor reads, and the probes stay public`; `web/e2e/evidence.spec.ts::an admin verifies the ledger and reads the storage health of the bundled database`, `web/e2e/evidence.spec.ts::verification and storage health need a session` | served binary, unit, contract, e2e | pass (test-db, test-rust, test-tasks, `evidence.spec.ts` against `mise run dev`) |
| 8 | `control-plane/tests/evidence_ledger.rs::correction_supersedes_and_the_original_stays_readable` | DB integration | pass (test-db) |
| 9 | `chart-evidence.test.mjs::{object store admits only Armoury binaries on 8333, unused SeaweedFS ports are off, README lists the open SeaweedFS ports, the CNI need and the storage health values}`; `web/e2e/object-store.spec.ts::a probe without control-plane labels cannot read a stored object`; `tests/store_check.rs::store_check_writes_an_object_under_its_digest_and_reads_it_back` | chart render, e2e (`ci:e2e` only), black box | chart and store_check pass; `object-store.spec.ts` passed in `mise run ci:e2e` (code review, 2026-12-05, namespace `armoury-ci-20261205002256-80570-767`: 43 specs, `durability.spec.ts` and `airgap.spec.ts` passed); probe in the dev namespace: every SeaweedFS port and the Service closed to an unlabelled Pod |
| 10 | `control-plane/tests/health_storage.rs::{external_without_budget_reports_sizes_only, external_budget_warns_at_the_threshold, unreadable_volume_reports_sizes_only, an_invalid_storage_setting_stops_the_start}`; `health/storage.rs::tests::{a_size_is_bytes_or_a_kubernetes_quantity_and_anything_else_is_refused, used_percent_is_the_database_share_of_the_capacity_and_full_without_one}`; `chart-evidence.test.mjs::{control plane may get only the database PVC, an external database has a budget and no Kubernetes right}`; `web/e2e/evidence.spec.ts::an admin verifies the ledger and reads the storage health of the bundled database` (bundled volume reported) | DB integration, unit, chart render, e2e | pass (test-db, test-rust, test-tasks, `evidence.spec.ts` against `mise run dev`) |

## Implementation Notes

- Hash: `field(v)` is a 4-byte big-endian length and the UTF-8 bytes, `ff ff ff ff` for NULL (written in `0004_evidence_ledger.sql` and `evidence/verify.rs`). Verification reads keyset pages of 1,000 in one `REPEATABLE READ, READ ONLY` snapshot and reports the first entry whose `seq`, `prev_hash` or own hash does not verify.
- Defence in depth beyond the grants: an `append_only` trigger refuses UPDATE and DELETE on the ledger and on every history table, also for the owner; an evidence-bearing table refuses TRUNCATE (it would skip history). `payload_digest` must be `sha256:<64 hex>`, and an entry needs a payload or a digest.
- History rows are copied by column name with their types (migration 0007), so column order may differ and a column that the history table lacks fails the write; an unchanged write is detected on the row text with `valid_from` reset to the old value.
- Review hardening (migration 0007): `no_truncate` on the ledger and every history table; `ensure_partitions` holds an advisory lock and a 30 s lock timeout. Verification also reports a stray `seq` (a duplicate or a value below 1), and `entries` is the row count; one verification runs at a time.
- Code review hardening (migration 0008): PostgreSQL copies only row triggers to partitions, so `ensure_partitions` gives each month partition its own `no_truncate` trigger, also the partitions made before 0008 (`armoury migrate` and `armoury maintain` run it). The owner can still drop a partition; Story 9.7 uses that for the archive.
- The object store ingress policy admits the label `armoury.infantry.cloud/object-store-client`, which only the control plane and the migration Job carry (AC 9). `durability.spec.ts` sends its S3 requests from inside the SeaweedFS Pod.
- Partitions: `evidence.month_partitioned_tables()` (range on one `timestamptz`, owned by the owner of `evidence`) drives `ensure_partitions` and `partition_runway`; bounds are read from the catalogue, not from names. `enable_history` also makes its partitions.
- The control plane installs the aws-lc-rs rustls provider at start: the binary also links ring, and the kube client needs a process default.
- `blob/mod.rs` tests moved to `blob/tests.rs` (420 lines otherwise); `health::Error` replaces the `String` of `readyz` with the same messages.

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

- 2026-12-04 -- Build: `mise run check:secrets` fixed with a reasoned `.gitleaks.toml` allowlist entry for BMAD story keys on `story_key:` and `"storyKey":` lines only (the ATDD blocker).
- 2026-12-04 -- Build: `weed mini` also listens on 18333 (S3 gRPC) and keeps its admin interface on loopback (12535, 22535) with `-admin.allowInsecureBind=false` (netstat in the dev SeaweedFS Pod); the chart README lists them. The e2e probe list already covers 18333.
- 2026-12-04 -- Build: DW-28 test fixes changed earlier Story 1.2 tests, not ATDD tests: the external egress check now asserts DNS only for host names and the two `ipBlock` rules for IPv4 addresses; the agent-port check counts Ingresses per mode; every `migrate.rs` precondition case names a word; the queue test waits for a job committed after the rollback instead of a blind 5 s. VAL names dropped from `tests/migrate.rs`, `tests/queue.rs` and `chart.test.mjs` (DW-61). No ATDD test was changed.
- 2026-12-04 -- Build, dev environment: after `mise run dev:migrate`, `readyz` 200 at schema 6; the CronJob, the object store ingress policy and the PVC Role are deployed; `playwright test e2e/evidence.spec.ts` against `localhost:8080` passed (verification `intact`, capacity equals the Postgres claim, no warning). Checks: `mise run check` green, `check:test-db` 47/47, `check:test-tasks` 66/66, `check:codeql` no results.
- 2026-12-04 -- Build review (4 layers on `anthropic/claude-fable-5-2`): 30 findings triaged (Review Triage Log). 14 patched, 2 deferred (DW-72 extended, DW-74, DW-75), 14 rejected; no loopback. Patches: migration 0007 (TRUNCATE refused on the ledger and history, typed history copy, partition upkeep lock and timeout, PUBLIC revoke), stray `seq` in verification, one verification at a time, 120 s content timeout, the object store client label (AC 9: CronJob not admitted), CronJob deadline, `durability.spec.ts` S3 inside the SeaweedFS Pod, the cause in the migrate error, and four new tests.
- 2026-12-04 -- Unattended: the review fixes go into a new migration 0007 instead of 0004 and 0005, because the dev database applied those (forward-only migrations). The ATDD chart test forbids `matchExpressions`, so AC 9 uses a dedicated label instead of excluding the CronJob.
- 2026-12-04 -- Unattended: tail removal (verification `intact` after the newest entries are removed) deferred into DW-72 (Story 9.7): the fix needs an anchor outside the ledger, which the spec does not settle.
- 2026-12-04 -- Verification after the review patches: `mise run check:test-db` 50/50; `mise run check` all steps passed; `check:test-tasks` 66/66; `check:web` 406/406; `check:codeql` no results.
- 2026-12-04 -- Dev environment after `mise run dev:migrate`: `readyz` 200 at schema 7; the control-plane dev Pod and the migration Job carry `armoury.infantry.cloud/object-store-client`; `armoury store-check` passed in the control-plane Pod (S3 write and read through the policy); a Job from the CronJob ran `armoury maintain` (created 0); an unlabelled busybox Pod found 8333 and 8888 closed; the new durability S3 helper did a PUT and GET (200, same content) through the SeaweedFS Pod; `mise run e2e` 42/42 passed, `evidence.spec.ts` included.
- 2026-12-04 -- Code Review (fresh session, review change `qxokpwrp`): range `38e55d6d25e8..625f9854f0ff`, ten reviewers on three file groups, then one reviewer on the review patches. 25 patches applied, 8 deferred (DW-76, DW-77 and DW-78 new; DW-59, DW-61, DW-67, DW-74 and DW-75 extended), 1 decision deferred, 22 rejected (`### Review Findings`). Verdict: `code_review: 'passed'`.
- 2026-12-04 -- Unattended: the diff has 8,724 lines (limit 3,000). Taken: chunk by file group, with all groups in this session, because the loop has one Code Review stage. Generated code, `Cargo.lock` and the Linear manifest were left out of the reviewed diff.
- 2026-12-04 -- Unattended: "Apply every patch" taken for the 25 patch findings. The decision-needed finding (fold 0007 and 0008 into 0004 and 0005) has no recommended fix, so it is deferred to DW-78. The partition TRUNCATE fix is a new migration 0008, because the dev database applied 0007.
- 2026-12-04 -- Code Review, tests changed and why (no test was weakened): `application_login_owns_nothing` moved to `evidence_owner_guards.rs` and now checks PUBLIC and the application login for every evidence function; the back-dating test requires each statement to run or to fail with 42501 and checks the rows; the coverage rule requires the enabled `write_history` trigger; the "warning at 95 %" case became 99.5 % (the size is read once); the SQLSTATE helper is `blackbox/database.rs::sqlstate`.
- 2026-12-05 -- Code Review verification after the last patch: `mise run check:test-db` 55/55; `mise run check` all steps passed; `mise run check:test-tasks` 66/66; `mise run ci:e2e` exit 0 in its own namespace (43 specs with `object-store.spec.ts` and `evidence.spec.ts`, `durability.spec.ts` 1, `airgap.spec.ts` 1). `ci:e2e` ran before the last two edits (the `sqlstate` return type in the tests and a `values.yaml` comment). `mise run check:codeql` did not run in this stage; the close stage runs it. No CI run exists: the story is not pushed.
- 2026-12-05 -- Code Review, dev environment after `mise run dev:migrate`: `readyz` 200 at schema 8; every ledger partition carries `no_truncate`, and `TRUNCATE` of a partition and of the parent as `armoury_owner` is refused (in a rolled-back transaction); `armoury store-check` passed in the control-plane Pod; a Job from the CronJob ran `armoury maintain` (created 0) and was deleted; an unlabelled probe Pod (image `busybox`, not the pinned one, by a mistake of the reviewer; deleted) reached the control plane and found the SeaweedFS Service and all 14 SeaweedFS ports closed; `netstat` in the SeaweedFS Pod shows 12535 and 22535 on loopback only and no listener on 7333, 8181, 9101 and 23646; `mise run e2e` 42/42 passed.
- 2026-12-05 -- TEA test review (fresh session, change `knwoxpyu`): reviewed tip `ea774012ba7f`, 24 test files. Verdict `test_review: 'changes-requested'`, status `in-progress`: 3 high and 2 medium findings are open as patches (`### Test Review Findings`); 2 medium findings in Story 1.2 tests are deferred (DW-79). Report: `_bmad-output/test-artifacts/test-reviews/test-review-2-1-tamper-evident-evidence-ledger.md` (74/100).
- 2026-12-05 -- Unattended: Create mode taken at the test review menu (the first option). The review set is the test files of the story range; the registry severities were not lowered for the month change, which the code review rejected as low.
- 2026-12-05 -- Unattended: the workers disagreed on registry row M4 (ungrouped `node:test` files). Ruled "not fired" from a measured failure output of `node --test` (the file is printed with each failure); recorded in the report.
- 2026-12-05 -- Test review verification on `ea774012ba7f`: `mise run check:test-db` 55/55 (336 s, 4 tests above 60 s); `mise run check:test-rust` 71/71; `mise run check:test-tasks` 66/66. Dev environment: `readyz` 200 at schema 8; `playwright test e2e/evidence.spec.ts` against `localhost:8080` 2/2 passed (verification `intact`, capacity equals the Postgres claim, no warning; 401 without a session). `mise run check`, `ci:e2e` and `check:codeql` did not run in this stage.
- 2026-12-05 -- Linear: INF-31 moved from In Review to In Progress for rework, with an activity note (comment `19ded4b6`, marker `reopened:test-review-ea774012ba7f`); `plan --check` exit 0 before the write. The manifest has no test-review item, so no planning issue changed.
- 2026-12-05 -- Build, test review fixes (change `vylvxnps`), test changes only: `clear_of_month_change` in `tests/blackbox/evidence.rs` waits past a UTC month change closer than 10 minutes, called first in the three `maintenance.rs` tests, `health_storage.rs::warns_when_less_than_one_month_of_partitions_remains` and `evidence_verification.rs::{intact_chain_reports_intact, sessions_in_another_time_zone_keep_utc_hashes_and_months}` (H2); `blob/tests.rs::retries_the_bucket_step_until_the_store_answers` binds first and drops the first connection, no timer (H1); `evidence_ledger.rs` worker loop in `append_in_turns` (M7) and struct update over `Entry::fact` (M2). Lows: `application_login_owns_nothing` asserts CREATE on no schema; `not_even_the_owner_changes_or_truncates_evidence` guards a partition made by hand before the upkeep (with a control); `unreadable_volume_reports_sizes_only` has a case without a Kubernetes client; the back-dating test pins the accepted write; `headroom_and_quantities` split into two behaviour names; `evidence.spec.ts` signs out in `finally`; AC-to-test rows 7 and 10 updated. No test weakened; no product change. `health_storage.rs` is 340 lines (warn above 300, kept: no natural split, as at code review).
- 2026-12-05 -- Build verification by the implementation agent: `mise run check:test-rust` 72/72; `mise run check:test-db` 55/55 (342 s); `mise run check` all steps passed; `evidence.spec.ts` 2/2 against `localhost:8080`.
- 2026-12-05 -- Process deviation: the implementation agent ran `jj restore` on the generated server code, after `cargo fmt --all` had reformatted it in `@`. `jj restore` is reserved for Daniel (`jj-vcs.md`). Effect: only that formatting was undone; the change diff holds no generated file, and the `api` step passed.
- 2026-12-05 -- Unattended: the Build review layers read only this stage's diff (`8255df272a2c..vylvxnps`, the spec left out), not the range from `baseline_commit`. Reason: Code Review and the test review already read the full story range; this stage changes 10 test files.
- 2026-12-05 -- Build review, iteration 2 (4 layers on `anthropic/claude-fable-5-2`): 20 findings (rows 31-50). 12 patched, 8 rejected, none deferred; no loopback. Patches: the no-client case asserts its start-up warning; a positive control and a narrower message for `CREATABLE`; the partition-by-hand guard runs for the ledger and a history table in its own test; the month helpers name `clear_of_month_change`; the retry test asserts the `RETRY_DELAY` wait; the back-dating write shows the database message; the e2e sign-out is checked with `expect.soft`; two test names, one comment and one helper position. The back-dating test pins the accepted write because the trigger sets the time by design; a refusal would be a product change.
- 2026-12-05 -- Verification after the review patches: `mise run check:test-rust` 72/72; `mise run check:test-db` 56/56 (323 s). A first `check:test-db` run had 9 failures, all `armoury migrate` or connection timeouts in unchanged tests (`sessions`, `roles`, `val_3_age`), while `evidence.spec.ts` ran against the same cluster; the run alone passed. `mise run check` all steps passed. Dev environment: `readyz` 200; `playwright test e2e/evidence.spec.ts` against `localhost:8080` 2/2 passed. Only test files changed, so the deployment needed no rebuild. Status `done` (Build complete); the TEA test review runs again and sets `test_review`. Not run: `check:codeql` and `ci:e2e` (close stage).
- 2026-12-05 -- Linear: INF-31 moved from In Progress to In Review, with an activity note (comment `42839680`, marker `in-review:test-review-fix-vylvxnps`); `plan --check` exit 0 before the write.
- 2026-12-05 -- TEA test review 2 (fresh session, change `kmsqwsvn`): reviewed tip `9ea8226c66bb`, 25 test files. Verdict `test_review: 'changes-requested'`, status `in-progress`: 1 medium finding of this story is open (the page test of AC 7 passes when verification stops after the first page) and 1 medium finding in an earlier test goes with it as a patch (`### Test Review Findings`, "Second test review"). All findings of the first review are fixed. Report: `_bmad-output/test-artifacts/test-reviews/test-review-2-1-tamper-evident-evidence-ledger.md` (89/100, Approve with Comments by the registry).
- 2026-12-05 -- Unattended: Create mode taken at the test review menu (the first option). The report recommendation (Approve with Comments) comes from the registry rows only. The story verdict follows the team policy: the AC 7 finding has no registry row, and its severity (medium) is the one that the Build review gave to "paging past 1,000 entries is not tested" (Review Triage Log, row 1).
- 2026-12-05 -- Unattended: the M2 finding in `control-plane/src/httpapi/tests.rs` (an earlier Story 1.3 test) is a patch for this pass and not a deferred entry: the fix is one constant. The M3 and L6 findings in Story 1.2 tests stay in DW-79.
- 2026-12-05 -- Test review 2, AC-to-test table corrected by the reviewer: row 10 named `a_budget_is_bytes_or_a_kubernetes_quantity_and_anything_else_is_refused`, which Build review row 46 renamed to `a_size_is_...`; row 7 gets the unit level and `test-rust`. No test changed in this stage.
- 2026-12-05 -- Test review 2 verification on `9ea8226c66bb`: `mise run check:test-rust` 72/72; `mise run check:test-tasks` 66/66; `mise run check:test-db` 56/56 (358 s, 10 tests above 60 s, longest 134 s). Dev environment: `readyz` 200 at schema 8; `playwright test e2e/evidence.spec.ts` against `localhost:8080` 2/2 passed. The change `vylvxnps` holds test code only, so the deployment needed no rebuild. `mise run check`, `ci:e2e` and `check:codeql` did not run in this stage.
- 2026-12-05 -- Linear: INF-31 moved from In Review to In Progress for rework, with an activity note (comment `aaea0f35`, marker `reopened:test-review-9ea8226c66bb`); `plan --check` exit 0 before the write. The manifest has no test-review item, so no planning issue changed.
- 2026-12-05 -- Build, second test review fixes (change `zswzzomw`), test changes only: `a_ledger_longer_than_one_page_verifies_and_a_stray_seq_breaks_it` changes the subject of `seq` 1003 (second page) as a replica session, expects `broken` at 1003, restores it and expects `intact` before the stray cases; a mutation that stops verification after the first page fails it (`entry:forged` reported `intact`), then reverted. `httpapi/tests.rs` has one `WRONG_SIGN_IN` constant next to `PEER`. Lows: the floor `3` in `sessions_in_another_time_zone_keep_utc_hashes_and_months` names `armoury migrate`; the e2e sign-out puts a network error in the `expect.soft` message; the unreadable-volume upper bound is 20 s (lower bound kept). No test weakened; no product change.
- 2026-12-05 -- Build verification by the implementation agent: `mise run check:test-rust` 72/72; `mise run check:test-db` 56/56 (343 s); `mise run check` all steps passed; dev environment `readyz` 200, `playwright test e2e/evidence.spec.ts` 2/2 and `mise run e2e` 42/42 against `localhost:8080` (test code only, no rebuild). Not run: the Build review layers, `check:codeql` and `ci:e2e`.
- 2026-12-05 -- Unattended: the Build review layers read only this stage's diff (`04fc9f23e8d1..zswzzomw`, the spec left out), as in iteration 2. Reason: Code Review and two test reviews already read the full story range; this stage changes 4 test files.
- 2026-12-05 -- Build review, iteration 3 (4 layers on `anthropic/claude-fable-5-2`): 10 findings (rows 51-60). 5 patched, 5 rejected, none deferred; no loopback. Patches: the e2e sign-out asserts status 204 and keeps only the first line of a network error, because the Playwright call log holds the session cookie (medium); a comment on the 20 s bound; a `NOTE:` at `PAGE` in `evidence/verify.rs` that names the page test (comment only). The implementation subagent could not be continued, so Build applied the patches.
- 2026-12-05 -- Verification after the review patches: `mise run check` all steps passed; `mise run check:test-db` 56/56 (341 s). Dev environment: `readyz` 200; `playwright test e2e/evidence.spec.ts` against `localhost:8080` 2/2 passed (the sign-out answered 204). The only product edit is a comment, so the deployment behaviour is unchanged. Status `done` (Build complete); the TEA test review runs again and sets `test_review`. Not run: `check:codeql` and `ci:e2e` (close stage).
- 2026-12-05 -- Linear: INF-31 moved from In Progress to In Review, with an activity note (comment `75a5c8e9`, marker `in-review:test-review-fix-zswzzomw`); `plan --check` exit 0 before the write.
- 2026-12-05 -- TEA test review 3 (fresh session, change `ttxssurw`): reviewed tip `a54c72c3ace6`, 25 test files. Verdict `test_review: 'passed'`: no high or medium finding is open for this story. The medium finding of the second review is fixed (the page test of AC 7 fails when verification stops after the first page). The registry fired 2 MEDIUM and 2 LOW rows, all in Story 1.2 tests (DW-79). The AC check found 5 low items (new DW-80; a note in DW-72). Report: `_bmad-output/test-artifacts/test-reviews/test-review-2-1-tamper-evident-evidence-ledger.md` (89/100, Approve with Comments). Status stays `done` (Build complete); the close stage runs next.
- 2026-12-05 -- Unattended: Create mode taken at the test review menu (the first option). Six subagents on `anthropic/claude-fable-5-2`: four dimension workers and two AC reviewers (AC 1 to 6, AC 7 to 10 with the fixes of the second review).
- 2026-12-05 -- Unattended: the five low items of the AC check stay low and go to DW-80. Reason: each one needs a product change that nobody makes by accident (a page checked alone, `endPort` on the rule, `suspend: true`), and each AC clause has an assertion that fails for the plain mistake. The second review rated a plain mistake that passed (a loop that stops after one page) as medium. No Build pass follows a `passed` verdict, so the ledger is the owner of the items.
- 2026-12-05 -- Test review 3 verification on `a54c72c3ace6`: `mise run check:test-rust` 72/72; `mise run check:test-tasks` 66/66; `mise run check:test-db` 56/56 (327 s, 3 tests above 60 s, longest 110 s). Dev environment: `readyz` 200 at schema 8; `playwright test e2e/evidence.spec.ts` against `localhost:8080` 2/2 passed (verification `intact`, no warning, sign-out 204; 401 without a session). A first start of that command was stopped by a 30 s tool limit and gave no result. The change `zswzzomw` holds test code and one product comment, so the deployment needed no rebuild. No test and no product file changed in this stage. `mise run check`, `ci:e2e` and `check:codeql` did not run in this stage.
- 2026-12-05 -- Linear: no write. INF-31 stays In Review (a `passed` verdict changes no status, so it has no activity note); the manifest has no test-review item, so no planning issue changed. The close stage moves the story to Done after a green `ci-gate`.
- 2026-12-05 -- Close stage (change `qrytsvrw`): DW-75 fixed in `AGENTS.md`. On the final patch `5c95775cf828`: `mise run check` exit 0 (twice, the second run after the `AGENTS.md` edit); `mise run check:codeql` no results; dev environment `readyz` 200 at schema 8, the dev Pod sources match the local tree and the binary is newer than the last source change; `mise run e2e` 42/42 passed.
- 2026-12-05 -- Pushed `develop` from `3eb1dfa57bdc` to `5c95775cf828`; CI run 47473526159 green (`fast`, `cluster`, `e2e`, `codeql`, `ci-gate`). Closed (closure record `vwnrvmyn`): `sprint-status.yaml` `done`; DW-18, DW-27, DW-28 and DW-75 resolved, DW-61 re-owned; see "Closure".
- 2026-12-05 -- Linear: `plan --check` exit 0 before the writes. INF-31 and its tasks INF-186 to INF-198 moved from In Review to Done, each with an activity note (story comment `525e5bd1`, marker `done:5c95775c`); `plan --check` exit 0 after. Epic 2 stays In Progress: 2.1 is not its last story.
- 2026-12-05 -- Unattended: no checkpoint or question came up in the close stage.

## Review Triage Log

Review iteration 1 (2026-12-04, model `anthropic/claude-fable-5-2`). Layers: blind (B), edge case (E), verification gap (V), acceptance (A).

| # | Layer | Finding | Verdict | Route | Evidence |
| 1 | B1, E4, E5, V3 | Verification skips a stray `seq` (a duplicate at a page boundary, or `seq` < 1); paging past 1,000 entries is not tested | medium | patch | Pages read `seq > after`; the key is `(seq, recorded_at)`, so a copy of seq 1000 or a seq 0 row was never read. Fixed: a stray query in the same snapshot, `entries` from `count(*)`; new test `a_ledger_longer_than_one_page_verifies_and_a_stray_seq_breaks_it`. |
| 2 | B2, E2, A6 | The per-schema `ALTER DEFAULT PRIVILEGES ... REVOKE` in 0004 has no effect | low | patch | PostgreSQL documents that a per-schema revoke cannot remove the global PUBLIC default; only `grant()` closed the functions. Fixed in new migration 0007 (explicit revoke, note on the convention); 0004 is applied in the dev database, so it stays unchanged (forward-only). |
| 3 | B3, E7 | Concurrent verifications can hold every pooled connection | medium | patch | Each call holds one connection for a full scan; the pool has 5. Fixed: one verification at a time (`Semaphore` in `Ledger`). |
| 4 | B4, E3, V1 | The owner can TRUNCATE the ledger and history tables; no test runs the triggers as the owner | medium | patch | `append_only` is a row trigger; `refuse_truncate` was on the base table only; every refusal test ran as the application login, which the grant stops first. Fixed in 0007 (`no_truncate` on the ledger and each history table); new test `evidence_owner_guards.rs`. |
| 5 | B5, E6, A1 | Removing the newest entries still verifies `intact` | medium | defer | Real; the fix needs an anchor outside the ledger, which the spec does not settle. Unattended: deferred into DW-72 (Story 9.7). |
| 6 | B6, E11 | `migrate` and `maintain` can run `ensure_partitions` together; no lock timeout; the CronJob has no deadline | low | patch | Both pass `partition_covers`, then one `CREATE TABLE` fails. Fixed in 0007 (advisory lock, `lock_timeout = 30s`) and `activeDeadlineSeconds: 900` on the CronJob. |
| 7 | B7 | Air-gapped health calls wait 3 s for the Kubernetes API | low | reject | An auditor-only diagnostic call with no UI; the wait is the documented timeout; a cache adds state. |
| 8 | B8 | `partition_runway` scans 121 months per table | low | reject | Cost grows only with tables and partitions; a rewrite adds complexity for an occasional call. |
| 9 | B9, E9, E10, A5 | History copy through jsonb turns JSON null into SQL NULL and drops a column that the history table lacks | medium | patch | `jsonb_populate_record` ignores missing keys and maps JSON null to NULL. Fixed in 0007: a typed copy by column name, which fails loudly on a missing column. Trigger order and the clock-step CHECK: rejected as speculative. |
| 10 | B10 | The hash has no format version | low | reject | Speculative: a later format change can start at a recorded `seq`. |
| 11 | B11, E17 | `put_content` HEAD-then-PUT race; no checksum; store-check leaves objects | low | reject | Same key means same content; `get_content` checks the digest; a few bytes per run. |
| 12 | E8 | Content uploads time out after the 5 s client timeout | low | patch | `REQUEST_TIMEOUT` applies to every request. Fixed: 120 s per content PUT and GET. |
| 13 | B12 | `kube::Client::try_default` prefers a local kubeconfig | low | reject | The product runs in a Pod; the test needs the override. |
| 14 | B13 | Bad chart values crash the control plane; contract code is a free string | low | reject | The binary fails fast and names the setting; the enum is cosmetic. |
| 15 | B14, A8 | AC-to-test table has an extra cell and test names without `::name` | low | reject | The fix edits this spec; table tidied during the record update. |
| 16 | E1 | `durability.spec.ts` sends S3 requests from the e2e Pod, which the new ingress policy blocks | high | patch | Probe in the dev namespace: a Pod without the labels gets 8333 and 8888 closed. Fixed: curl runs in the SeaweedFS Pod on loopback with the signed Host header; checked by a PUT and GET against the dev store. |
| 17 | E12 | Partition names can collide after 50 characters | low | reject | Needs two tables with the same 50-character prefix in one schema. |
| 18 | E13 | Non-ISO DateStyle breaks bound parsing | false | reject | Output and input use the same session settings, so the round trip is consistent. |
| 19 | E14 | `enable_history` in the river or graph schema would get INSERT | low | reject | Speculative: evidence tables do not go into those schemas. |
| 20 | E15, A2 | The ingress policy admits the maintenance CronJob | medium | patch | AC 9 names the control plane and the migration Job only. Fixed: new label `armoury.infantry.cloud/object-store-client` on those two; the chart test asserts that the CronJob is not admitted. |
| 21 | E16 | The owner can INSERT into the ledger directly | false | reject | The constraint is for `armoury_app`; the owner can also drop any trigger. |
| 22 | E18 | `migrate` dropped the cause of a schema-version error | low | patch | `map_err(|_|)` discarded it. Fixed: the message includes the cause. |
| 23 | V2 | No test refuses a malformed digest, an empty entry or an empty label | low | patch | New test `append_refuses_an_entry_that_records_nothing_or_a_malformed_digest`. |
| 24 | V4 | The 3 s volume timeout is tested only with a refused connection | low | patch | `unreadable_volume_reports_sizes_only` now also uses a listener that never answers and bounds the wait to 10 s. |
| 25 | V other | `content_key` gives `sha256/<hex>`, the ledger wants `sha256:<hex>` | low | reject | Two forms by design (object key and digest); the first caller (Story 2.2+) converts. |
| 26 | V other | 0006 marks only the tables present when it runs | low | reject | The marker is read only by the coverage test on a fresh database. |
| 27 | A3 | AC 9 probe spec not run | low | reject | Manual probe in the dev namespace showed 8333 and 8888 closed to an unlabelled Pod; `ci:e2e` runs the spec before close. |
| 28 | A4 | AC 6 test is fixture-only | low | defer | No product connection type exists yet. DW-74 (Story 2.2). |
| 29 | A7 | AC 4 test runs in `check:test-db`, not `mise run check` | low | reject | SD-21: database tests run in `check:test-db` and CI `ci-gate`. |
| 30 | A8 | AGENTS.md misses `object-store.spec.ts` as destructive | low | defer | Agent-context edit: DW-75. |

Review iteration 2 (2026-12-05, test review fixes, model `anthropic/claude-fable-5-2`). Diff: change `vylvxnps` against `8255df272a2c` (10 files, the spec left out). Layers: blind (B), edge case (E), verification gap (V: no gaps; it ran the binary without a kubeconfig and saw the `None` branch), acceptance (A).

| # | Layer | Finding | Verdict | Route | Evidence |
| 31 | B1, E3, A1 | The "no Kubernetes client" case cannot show that it took that branch | low | patch | It asserted the same note as the closed-port case. Fixed: each case asserts whether the start-up log holds "no Kubernetes client" (only the case without a kubeconfig). |
| 32 | B2 | The `CREATABLE` assertion has no positive control | low | patch | A wrong filter also gives an empty list. Fixed: the query must find `evidence` for the owner login. |
| 33 | B3 | The `CREATABLE` message claims that the login "cannot come to own anything" | low | patch | The query checks schemas only; database `CREATE` and `TEMP` are in `tests/migrate.rs` and `tests/grants.rs`. Fixed: the message names schemas. |
| 34 | B4, E4 | The guard on a partition made by hand is tested on the ledger only | low | patch | 0008 guards every month-partitioned table; an upkeep that skips history partitions passed. Fixed: the case runs for the ledger and `fixture.connection_history`; the offsets 6 and 7 have a comment. |
| 35 | B5 | The partition-by-hand case is a second subject in `not_even_the_owner_changes_or_truncates_evidence` | low | patch | The registry row M3 (multi-concern test) would fire on it. Fixed: its own test, `the_upkeep_guards_a_partition_that_it_did_not_make`. |
| 36 | B6 | `clear_of_month_change` is not named at the month helpers | low | patch | The next month-relative test can omit it. Fixed: the doc comments of `month_start`, `months_covered` and `drop_months` name it. The claim that `evidence_owner_guards.rs` and `evidence_history.rs` need it is false: they use months far ahead or `set_clock` (V checked). |
| 37 | B7 | The month-change wait prints nothing, and its active branch does not run in a normal gate | low | reject | At most once a month, in a 10-minute window; a print adds a branch. 600 s is above the longest guarded test (102 s). |
| 38 | B8, E5 | The retry test no longer asserts a wait | low | patch | Removing the `RETRY_DELAY` sleep passed every test. Fixed: `started.elapsed() >= RETRY_DELAY` (the stub is deterministic). The dropped connection is shown by the joined stub thread, which accepts it before it answers. |
| 39 | B9 | `Entry::fact(..., json!(null))` builds a digest-only entry | low | reject | The test review asked for struct update over the factory; an `Entry::digest` helper would have two uses (third-use rule). |
| 40 | B10 | The pinned back-dating write goes through `sqlstate`, so a failure shows only a code | low | patch | Fixed: `query(statement).execute(&mut app).await?` shows the database message. |
| 41 | A2 | The back-dating test now pins how the product prevents back-dating | low | reject | The test review asked for it: by design the trigger takes the write and sets the time. A change to a refusal is a product change that must change this test on purpose. |
| 42 | B11, E1 | The sign-out in `finally` is not checked and can hide the first failure | low | patch | Fixed: `.catch(() => null)` and `expect.soft` on `ok()`. |
| 43 | E2 | A test timeout disposes the request fixture, so the sign-out fails | low | reject | Sessions expire (code review); an `afterEach` with its own context adds setup for a rare case. |
| 44 | B12, A4 | A comment of four lines; `kubeconfig_for` between two tests | low | patch | Fixed: the comment has two lines; the helper is with the helpers at the top. |
| 45 | B12, A4 | `health_storage.rs` has 343 lines (warning above 300) | low | reject | carried: kept at code review (no natural split; the partition test shares `store_with_evidence`). `check:lob` fails only above 500. |
| 46 | B12 | `a_budget_is_...` also covers the claim size from the Kubernetes API | low | patch | Fixed: `a_size_is_bytes_or_a_kubernetes_quantity_and_anything_else_is_refused`. |
| 47 | B12 | `used_percent_...` starts with the function name and adds no edge case | low | reject | The name states the behaviour; `(1, 0)` covers the case without a capacity. |
| 48 | A3 | The control asserts that a partition made by hand can be truncated | low | reject | Without the control, the test also passes when the creation itself adds the guard, so it would not show the upkeep. A later guard at creation changes this test on purpose. |
| 49 | A5 | The Change Log says status `done`; the frontmatter says `in-review` | low | reject | The fix edits this spec; the Step 5 record replaces that line. |
| 50 | V | `evidence_ledger.rs` and `evidence_owner_guards.rs` changed after the saved database run | low | reject | Settled by the `check:test-db` run after these patches (Change Log). |

Review iteration 3 (2026-12-05, second test review fixes, model `anthropic/claude-fable-5-2`). Diff: change `zswzzomw` against `04fc9f23e8d1` (4 files, the spec left out). Layers: blind (B), edge case (E), verification gap (V: no gaps; the new page case fails when the page loop stops after 1,000 entries, and a dropped product timeout still fails because the test client waits 30 s), acceptance (A).

| # | Layer | Finding | Verdict | Route | Evidence |
| 51 | B1, E2 | The 20 s upper bound has no stated reason; a product wait below 20 s passes | low | patch | The test review asked for 20 s; the 3 s product wait was never pinned. Fixed: a one-line comment names the 3 s wait and the headroom. |
| 52 | B2, E1 | A sign-out that answers with a non-2xx status still gives no cause | low | patch | `ok()` gave only `false`. Fixed: `expect.soft` asserts the status 204 (`deleteCurrentSession`), so a status or an error names itself. |
| 53 | A1 | The sign-out message prints the session cookie | medium | patch | The auditor probed Playwright 1.65.1: the error message holds the call log with the `cookie:` header, on the path where the session stays valid. Fixed: only the first line of the error. |
| 54 | B3 | `(error: Error)` is an unchecked annotation; a rejection that is not an `Error` throws in `finally` | low | patch | Fixed in the same edit: `unknown` and `String(error)`. |
| 55 | B4 | The second-page case asserts `status` and `seq` only | low | reject | `superuser_tamper_reports_the_first_broken_entry` checks `id` and `reason`; this case shows that verification reads the second page. |
| 56 | B5 | The tamper SQL uses `format!` and repeats the fixture subject in the restore | low | reject | A changed fixture fails loudly at the `restored` assertion; the stray cases of the same test use the same pattern. |
| 57 | B6 | The test name does not name the second-page case | low | reject | "verifies" covers a check of every page; a rename changes the AC table and the logs and no behaviour. |
| 58 | B7 | rustfmt splits one case row of `httpapi/tests.rs` (289 lines) | low | reject | rustfmt output; the file is below the 300-line warning. |
| 59 | B8 | The `WRONG_SIGN_IN` comment overstates "always fails" | false | reject | Two uses expect 429, which is also a failed sign-in; the body never signs in against `api()` (random password). |
| 60 | A2 | The page case depends on the private page size 1000 | low | patch | A larger `PAGE` makes the case stop crossing a page without a failure. Fixed: a `NOTE:` at `PAGE` in `evidence/verify.rs` names the test (comment only). |

### Review Findings

Code Review (`bmad-code-review`, fresh session, 2026-12-04, model `anthropic/claude-fable-5-2`). Range: `38e55d6d25e8..625f9854f0ff` (plan, ATDD, implementation). Ten reviewers: blind (B), edge case (E) and verification gap (V) on three file groups, and two acceptance auditors (A). The ACs in this spec equal `epics.md:650-713`.

Decision:

- [x] [Review][Decision] Fold migration 0007 (and 0008) into 0004 and 0005 before `main` moves (B) — 0005 keeps four function bodies that 0007 replaces, and the 0004 NOTE on the default revoke is wrong. A fold needs a reset of each database that applied 0004 to 0007; sqlx refuses a changed applied migration. The reviewer gave no recommended fix. Unattended: deferred to DW-78 for Daniel; the forward-only decision of Build stays.

Patches (all applied; verification in the Change Log):

- [x] [Review][Patch] The owner can TRUNCATE one month partition of the ledger or of a history table (B, E, A; medium) [control-plane/migrations/0007_evidence_hardening.sql:13] — `no_truncate` is a statement trigger on the parent, and PostgreSQL copies only row triggers to partitions. Probe in the dev Postgres 18.6: `TRUNCATE` of the parent is refused, `TRUNCATE` of the partition removes the rows; the dev ledger partitions carry `append_only` only.
- [x] [Review][Patch] No test separates the typed history copy of 0007 from the jsonb copy of 0005 (B, V) [control-plane/tests/evidence_history.rs]
- [x] [Review][Patch] No test runs the grants of `armoury migrate` against a history table; the fixture grants `SELECT` by hand (B, V, A) [control-plane/tests/blackbox/evidence.rs:219]
- [x] [Review][Patch] No append with NULL `tool_versions` is verified (V) [control-plane/tests/evidence_verification.rs:184]
- [x] [Review][Patch] No known-answer test pins the hash format (B) [control-plane/src/evidence/verify.rs:166]
- [x] [Review][Patch] The back-dating check passes when its three statements fail for another reason (B) [control-plane/tests/evidence_rights.rs:217]
- [x] [Review][Patch] No test runs with a database time zone other than UTC (B) [control-plane/tests/evidence_verification.rs]
- [x] [Review][Patch] `ledger_bytes` and `history_bytes` are only asserted to be positive (V) [control-plane/tests/health_storage.rs:70]
- [x] [Review][Patch] The start-up refusal of an invalid storage setting has no test (V) [control-plane/src/health/storage.rs:68]
- [x] [Review][Patch] The partition warning is tested for the ledger only; AC 3 names the history tables too (B, A) [control-plane/tests/health_storage.rs:263]
- [x] [Review][Patch] The coverage rule of AC 4 accepts any trigger, also a disabled one (B, E, A) [control-plane/tests/evidence_coverage.rs:25]
- [x] [Review][Patch] The rights test does not check `TRIGGER` and `REFERENCES`, and checks `EXECUTE` for definer functions only (B, E) [control-plane/tests/evidence_rights.rs:17]
- [x] [Review][Patch] The concurrent test does not check that the entry time follows `seq` (B) [control-plane/tests/evidence_ledger.rs:133]
- [x] [Review][Patch] The partition upkeep lock of 0007 has no test (B, V) [control-plane/tests/maintenance.rs]
- [x] [Review][Patch] Two storage health cases can pass or fail for the wrong reason: a 5 % margin on the database size, and no proof that the Kubernetes client was used (B, E) [control-plane/tests/health_storage.rs:158]
- [x] [Review][Patch] The same SQLSTATE helper is written three times in the tests (B) [control-plane/tests/evidence_owner_guards.rs:41]
- [x] [Review][Patch] `val` database labels stay in `tests/migrate.rs` (B; T11, DW-61) [control-plane/tests/migrate.rs:65]
- [x] [Review][Patch] A numeric budget renders as `2.147483648e+11`, and no test pins that form in the chart or in the parser (B, V) [charts/armoury/templates/_helpers.tpl:50]
- [x] [Review][Patch] No test asserts the `activeDeadlineSeconds` of the CronJob (V) [mise-tasks/check/chart-evidence.test.mjs:80]
- [x] [Review][Patch] The probe list omits the admin gRPC port 22535, and the Service target reads `closed` when its name does not resolve (B, E, V, A) [web/e2e/object-store.spec.ts:21]
- [x] [Review][Patch] `evidence.spec.ts` writes the cookie name in its pattern instead of the imported constant (B) [web/e2e/evidence.spec.ts:51]
- [x] [Review][Patch] The README example admits the API server by the address of the `kubernetes` Service, which Calico and Cilium do not match (B, A) [charts/armoury/README.md:205]
- [x] [Review][Patch] The README, `values.yaml` and two comments describe the policies as they were before the CronJob and the client label; no note on the first upgrade (B, E, A) [charts/armoury/README.md:144]
- [x] [Review][Patch] `armoury.objectStoreClientLabel` is used by the control-plane subchart but lives in the umbrella-only helper file (B) [charts/armoury/templates/_helpers.tpl:19]
- [x] [Review][Patch] The `verify` comment says "one pass"; the function reads the ledger three times (B) [control-plane/src/evidence/verify.rs:110]

Deferred:

- [x] [Review][Defer] Verification reads the ledger three times with a sort, and callers queue without a limit (B; low) [control-plane/src/evidence/verify.rs:143] — deferred: DW-76 (Story 2.13 measures it at the scale anchor).
- [x] [Review][Defer] `enable_history` limits: a generated column makes every write a new version, a partitioned target fails at the first change, and the trigger plans dynamic SQL for each row (B, E; low) [control-plane/migrations/0007_evidence_hardening.sql:18] — deferred: DW-77 (Story 2.2, the first evidence-bearing table); the missing index is DW-73.
- [x] [Review][Defer] The environment reader `optional()` has a third copy (B; low) [control-plane/src/health/storage.rs:236] — deferred: DW-61 extended; its home needs a decision.
- [x] [Review][Defer] `chart-external.test.mjs` keeps its own finders and a second `egressPolicies` (B, V, A; low) [mise-tasks/check/chart-external.test.mjs:8] — deferred: DW-59 extended.
- [x] [Review][Defer] `AGENTS.md` lists two destructive specs (V, A; low) [AGENTS.md:31] — deferred: DW-75 (agent-context edit, at the story close).
- [x] [Review][Defer] The AC 6 test uses a fixture connection type only (A; low) [control-plane/tests/evidence_coverage.rs:152] — deferred: DW-74 (Story 2.2).
- [x] [Review][Defer] AC 4 says "in `mise run check`"; the test runs in `check:test-db` and CI since SD-18 (A; low) [_bmad-output/planning-artifacts/epics.md:681] — deferred: DW-67 extended (`epics.md` wording, retro AI-5).
- [x] [Review][Defer] `object-store.spec.ts` and the new S3 helper of `durability.spec.ts` run only in `ci:e2e` (A; medium until a run exists) [web/e2e/object-store.spec.ts] — settled: `mise run ci:e2e` passed in this review (Change Log, 2026-12-05); the close stage has the `ci-gate` run.

Rejected:

- Partition upkeep can make appends wait up to 30 s behind a long reader (B; low): it happens only when a new month partition is made during a verification; the CronJob retries; Build set the timeout for this case.
- `month_partitioned_tables()` selects by shape (B; low): no other range-partitioned table exists; the rule is written in the Implementation Notes.
- `readyz` prints `health::Error` (B; low): `check()` builds only the four fixed messages; a guard for a later `?` guards a state that does not exist.
- The direct `rustls` dependency may be redundant (B; maybe-false, low if true): the reviewer did not build without it; a build without the call would settle it.
- `enable_history` on a partitioned target (E; low): it fails loudly at the first change; recorded in DW-77.
- Chart values are not validated at render (E; low): the binary fails fast and names the setting; the old Pod keeps serving (Build review #14).
- Probe Pod that ends `Failed` waits 5 minutes (E; low): a slow failure of a CI-only spec, not a wrong result.
- `bytes()` in `evidence.spec.ts` reads binary suffixes only (E; low): the chart default is `Gi`.
- CronJob has no `timeZone` and shares `migration.resources` (B; low): partition upkeep does not depend on the hour; `migration.resources` is from Story 1.2.
- Titles of the object store tests (B, A; low): the spec title repeats the AC 9 wording; the chart test asserts that the CronJob is not admitted.
- No run-time check that the turned-off ports are closed (B; low): Build read `netstat` in the dev Pod; this review read it again (Change Log).
- `evidence.spec.ts` leaks a session on a failed assertion and fails in an air-gapped dev namespace (B; low): sessions expire; `mise run dev` is not air-gapped.
- `durability.spec.ts` `s3()` takes the first Pod and has no curl timeout (B; low): `kubectl` has a 120 s limit; a missing Pod fails the spec, with a less clear message.
- `.gitleaks.toml` allowlist has no path (B; low): the pattern matches only a whole `story_key` line.
- No Rust test for the 80 % default or the bundled volume read (B, A; low): the chart always sets the percent and pins `'80'`; `evidence.spec.ts` reads the claim size in the dev deployment.
- One-at-a-time verification has no test (B, V; low): the test would depend on timing; V filed it as defer.
- Refusals asserted with `is_err()` only; a JSON `null` payload is accepted (B; low): no wrong result was shown; an entry with a `null` payload still has its type, subject and actor.
- No secret check on failing command paths (B; low): the errors hold no connection string.
- The S3 stub stores an empty object for a chunked PUT (B, E; low): the client sends `Content-Length`.
- Month rollover between `migrate` and a test query (E; low): a window of seconds once a month.
- Spec 1.2 names the old test names (E; low): the Story 1.2 spec is history; nothing validates it.
- Spec status `done` against sprint status `review` (A): no defect. The loop reads the spec status `done` as "Build complete"; the sprint status stays `review` until the story closes on a green `ci-gate`.

Review of the review patches (one fresh reviewer on the patch diff; no medium or high finding):

- Fixed: `sqlstate` gave `None` for a failure that was not an answer of the database, and the messages lost the error; it now returns an error for that case. Two partition counts could differ by one at a month change; they now compare with `>=`. The `values.yaml` comment said that the object store ingress policy is always on; it depends on the bundled SeaweedFS.
- Rejected (low): 0008 guards the partitions of every month-partitioned table, as `month_partitioned_tables()` selects them (same reason as above; 0008 is applied in the dev database). A partition that another role made stops `ensure_partitions` with 42501: a loud failure after a manual step; the owner login runs the upkeep.
- Kept: `tests/health_storage.rs` has 330 lines (`check:lob` warns above 300 and fails above 500); it has no natural split.

### Test Review Findings

TEA test review (`bmad-testarch-test-review`, fresh session, 2026-12-05, subagents on `anthropic/claude-fable-5-2`). Reviewed tip: `ea774012ba7f` (change `qxokpwrp`); 24 test files of the range `38e55d6d25e8..ea774012ba7f`. Four dimension workers (determinism, isolation, maintainability, performance) scored the files with the TEA criteria registry; one reviewer tried a product change against each AC clause. Report: `_bmad-output/test-artifacts/test-reviews/test-review-2-1-tamper-evident-evidence-ledger.md` (74/100, grade C, Request Changes: 0 critical, 3 high, 4 medium, 3 low).

Verdict: `test_review: 'changes-requested'`. Open: 2 high and 2 medium findings in tests of this story, and 1 high finding in a test that this story moved. A deferred finding has a ledger entry and is not open for this story.

AC-to-test table: each clause of AC 1 to AC 10 has a test that exercises it, and each test can fail, except AC 6 (the test writes its own rows; DW-74, Story 2.2). Every test name in the table exists in the named file. The Result column is true for `ea774012ba7f`: `mise run check:test-db` 55/55, `check:test-rust` 71/71, `check:test-tasks` 66/66, and `evidence.spec.ts` 2/2 against `mise run dev` (`readyz` 200, schema 8). `object-store.spec.ts` and `durability.spec.ts` did not run in this stage (`ci:e2e` only; code review, 2026-12-05).

Patches (Build fixes these as ordinary test changes; severity from the registry row):

- [x] [TestReview][Patch] A UTC month change during a month-relative test fails it (H2; high) [control-plane/tests/maintenance.rs:49, control-plane/tests/health_storage.rs:279] — `months_covered`, `drop_months` and `month_start` read `now()`, and `armoury migrate`, `armoury maintain` and the health query read the clock later. Also exposed: `evidence_verification.rs:116` (`created >= dropped.len()`) and `:92` (`partitions == 2`). Smallest fix: one helper in `tests/blackbox/evidence.rs` that waits past a month change that is closer than 10 minutes (database clock), called first in each of these tests (sketch in the report). No product change is necessary.
- [x] [TestReview][Patch] A 1500 ms timer orders the steps of `retries_the_bucket_step_until_the_store_answers` (H1; high) [control-plane/src/blob/tests.rs:127] — Story 1.2 test, moved by this story. The late thread binds a port that `closed_address()` released. Smallest fix: bind first, let the stub close the first connection without an answer and answer 200 to the second (as `tests/migrate.rs` `migrate_retries_then_names_the_host`); assert the connection count.
- [x] [TestReview][Patch] The body of `concurrent_appends_form_one_chain` has four block levels (M7; medium) [control-plane/tests/evidence_ledger.rs:142] — move the loop of one worker into a named `async fn`.
- [x] [TestReview][Patch] Three full `Entry` literals where `Entry::fact` exists (M2; medium) [control-plane/tests/evidence_ledger.rs:52] — also `:69` and `:200`; use struct update over the factory, as `evidence_verification.rs:38-53` does.

Low (not open for the verdict; fix in the same pass where the fix is one assertion or one case):

- [x] [TestReview][Low] No test denies `CREATE` on the `evidence` schema to the application login (AC 1) [control-plane/tests/evidence_owner_guards.rs:152] — `GRANT ALL ON SCHEMA evidence` in `postgres/migrate.rs:205` passes every test; `tests/migrate.rs:110` probes `public` only. Fix: assert `has_schema_privilege(app, schema, 'CREATE')` is false for every application schema. Recommended in this pass: the application login could then come to own objects in `evidence`.
- [x] [TestReview][Low] The 0008 TRUNCATE guard is tested only on partitions that the upkeep made [control-plane/tests/evidence_owner_guards.rs:36] — an upkeep that guards only new partitions passes. Fix: make one partition by hand as the owner, run `ensure_partitions`, expect 42501 on its TRUNCATE.
- [x] [TestReview][Low] The branch without a Kubernetes client has no test (AC 10) [control-plane/tests/health_storage.rs:250] — both cases give a valid `KUBECONFIG`. Fix: one case whose `KUBECONFIG` names a file that does not exist.
- [x] [TestReview][Low] The back-dating test accepts a refusal or an accepted write [control-plane/tests/evidence_rights.rs:228] — the trigger always accepts; a later refusal passes without notice. No broken behaviour passes (the time assertions at `:241` run in both cases). Fix: pin the accepted write.
- [x] [TestReview][Low] `headroom_and_quantities` is not a behaviour name (L5) [control-plane/src/health/storage.rs:245]
- [x] [TestReview][Low] AC-to-test table: row 7 does not list `evidence/verify.rs::tests::reports_a_gap_a_wrong_link_and_changed_content` (the only test that fails when the `seq` check or the `prev_hash` check is removed); rows 7 and 10 name `evidence.spec.ts` without the test title.
- [x] [TestReview][Low] The sign-out of `evidence.spec.ts` is not in a `finally` block [web/e2e/evidence.spec.ts:84]; `closed_port` picks a port by bind and release [control-plane/tests/blackbox/mod.rs:363]; the probe of `object-store.spec.ts:42` tries 15 closed targets one after the other (up to 75 s). — fixed: the sign-out. Not changed (each needs more than one assertion or case): `closed_port` (the port is used at once, in one test process) and the sequential probe (a slow pass, not a wrong result).

Deferred:

- [x] [TestReview][Defer] Two Story 1.2 tests assert several unrelated subjects (M3; medium) [mise-tasks/check/chart.test.mjs:79, control-plane/tests/migrate.rs:53], and two floors have no name (L6; low) [mise-tasks/check/api.test.mjs:68, mise-tasks/check/chart-external.test.mjs:89] — deferred: DW-79. This story removed the `VAL-n` prefix of these tests and changed nothing else in them; a split of the `migrate.rs` test costs one more `armoury migrate` run for each new test.

Rejected:

- Ungrouped `node:test` files (M4, four files; one worker fired it, one did not): the row needs failures that "print without a subject". Measured: `node --test` prints `test at <file>:<line>:<col>` and the test name; nextest prints `armoury::<file> <test>`. The predicate is false.
- `pg_sleep(0.005)` in `evidence_ledger.rs:149` and the poll in `maintenance.rs:161` (H1 not fired): the first holds a transaction open and no step waits for it; the second is a bounded wait for a condition with an assertion after it.
- Case tables that select the expected value (`health_storage.rs:202`, H3 not fired): the value is a column of the table, not an answer of the system.
- Known and recorded before this review: the 80 % default has no Rust test (code review, rejected: the chart sets it and a chart test pins `'80'`); `>=` to `>` at the threshold has no practical effect; AC 4 runs in `check:test-db` (DW-67); AC 6 fixture (DW-74); tail removal (DW-72).

#### Second test review (2026-12-05)

TEA test review (`bmad-testarch-test-review`, fresh session, 2026-12-05, subagents on `anthropic/claude-fable-5-2`). Reviewed tip: `9ea8226c66bb` (change `vylvxnps`); 25 test files of the range `38e55d6d25e8..9ea8226c66bb` (`control-plane/src/httpapi/tests.rs` is new in the review set: the story changed three fixture lines of it). Four dimension workers scored the files with the TEA criteria registry; one reviewer checked each fix of the first review and tried a product change against each AC clause. Report: `_bmad-output/test-artifacts/test-reviews/test-review-2-1-tamper-evident-evidence-ledger.md` (89/100, grade B, Approve with Comments: 0 critical, 0 high, 3 medium, 3 low; the first report is in the history of that file).

Verdict: `test_review: 'changes-requested'`. Open: 1 medium finding in a test of this story (AC 7). It has no registry row, so the computed recommendation of the report does not show it; the team policy verdict does.

Fixes of the first review: all fixed (H2 twice, H1, M7, M2 and the low items), and no fix removed or loosened an assertion. The H2 row does not fire on the guarded month tests: `clear_of_month_change` is the first call of the six tests that compare a month with the product's clock, and no other test does that.

AC-to-test table: each clause of AC 1 to AC 10 has a test, and each test can fail, except AC 6 (DW-74) and the page clause of AC 7 below. One name in row 10 was wrong (a test renamed in Build review row 46); the reviewer corrected it, and added the unit level and `test-rust` to row 7. The Result column is true for `9ea8226c66bb`: `mise run check:test-db` 56/56, `check:test-rust` 72/72, `check:test-tasks` 66/66, and `evidence.spec.ts` 2/2 against `mise run dev` (`readyz` 200, schema 8). `object-store.spec.ts` and `durability.spec.ts` did not run in this stage (`ci:e2e` only).

Patches (Build fixes these as ordinary test changes):

- [x] [TestReview][Patch] The page test passes when verification stops after the first page (AC 7; medium, no registry row) [control-plane/tests/evidence_verification.rs:231] — `a_ledger_longer_than_one_page_verifies_and_a_stray_seq_breaks_it` asserts `status` `intact` and `entries` 1005 for a ledger of two pages. `entries` is `count(*)` (`src/evidence/verify.rs:160`), and the two stray cases are found by `STRAY_QUERY`, which reads no pages. A control plane that verifies only entries 1 to 1000 passes every test, and a changed entry after `seq` 1000 would then verify as `intact`. Found by reading; no mutation was run. Severity: the Build review rated "paging past 1,000 entries is not tested" as medium (Review Triage Log, row 1), and this test was its patch. Smallest fix: one case in the same test after line 232. In a session with `session_replication_role = replica`, change one field of the entry with `seq` 1003, expect `broken` with `first_broken.seq` 1003, then restore the field before the stray cases.
- [x] [TestReview][Patch] The same sign-in body is written three times (M2; medium; earlier Story 1.3 test) [control-plane/src/httpapi/tests.rs:200] — also `:256` and `:268`. Smallest fix: one module constant next to `PEER`. Fix it in this pass: the change is three lines, which is less than a ledger entry.

Low (not open for the verdict; fix in the same pass where the fix is one line):

- [x] [TestReview][Low] The floor `3` has no name and no comment (L6) [control-plane/tests/evidence_verification.rs:122] — it is the number of months ahead that `armoury migrate` makes. Fix: a comment or a message, as `maintenance.rs:49` has.
- [x] [TestReview][Low] The sign-out drops the cause of a network error [web/e2e/evidence.spec.ts:91] — `.catch(() => null)`; the soft assertion still fails the test. Optional fix: put the error message in the `expect.soft` message.
- [x] [TestReview][Low] A 10 s upper bound on a request with a 3 s product timeout [control-plane/tests/health_storage.rs:268] — a runner under heavy load can exceed it with correct behaviour (it passed under 56 parallel tests in this review). Optional fix: a wider upper bound, for example 20 s; keep the lower bound.
- [x] [TestReview][Low] AC-to-test row 10 named `a_budget_is_...`; the test is `a_size_is_bytes_or_a_kubernetes_quantity_and_anything_else_is_refused` — corrected by the reviewer in this record, with the level and result of row 7.

Deferred:

- [x] [TestReview][Defer] The two M3 findings and the two L6 floors in Story 1.2 tests fired again (pre-existing) — already DW-79 (open, with owners); no new entry.

Rejected or not changed:

- H3 on case-table values and M4 on ungrouped files: not fired, same rulings as the first review; no worker had new evidence.
- State that stays after a test (H4 not fired, four close calls): the marker row of `durability.spec.ts:128`, the object of `store-check`, the sign-in window that the e2e specs share, the kubeconfig file when `serve()` fails (`health_storage.rs:249`). No result depends on test order.
- `clear_of_month_change` can hold six tests for up to 601 s in the last 10 minutes of a UTC month: the cost of the fix that the first review recommended. nextest has no terminate timeout and `ci.yml` has no job timeout.
- Refusals asserted with `is_err()` only (`evidence_ledger.rs:193`, `:247`, `:293`, `maintenance.rs:129`): rejected at code review; each test also asserts the stored rows.
- Small duplicates without a registry row (`maintenance.rs:135` and `UPKEEP`, the unused `FIXTURE` constant, the header of `web/e2e/cluster.ts`): advisory, in the report.

#### Third test review (2026-12-05)

TEA test review (`bmad-testarch-test-review`, fresh session, 2026-12-05, subagents on `anthropic/claude-fable-5-2`). Reviewed tip: `a54c72c3ace6` (change `zswzzomw`); 25 test files of the range `38e55d6d25e8..a54c72c3ace6`. Four dimension workers scored the files with the TEA criteria registry. Two reviewers checked each fix of the second review and tried a product change against each AC clause (AC 1 to 6, AC 7 to 10). Report: `_bmad-output/test-artifacts/test-reviews/test-review-2-1-tamper-evident-evidence-ledger.md` (89/100, grade B, Approve with Comments: 0 critical, 0 high, 2 medium, 2 low; the earlier reports are in the history of that file).

Verdict: `test_review: 'passed'`. No high or medium finding is open for this story. The two medium rows are in Story 1.2 tests and have the ledger entry DW-79.

Fixes of the second review: all fixed, and no fix removed or loosened an assertion. The page test of AC 7 changes the subject of `seq` 1003 and expects `broken` at 1003 (`control-plane/tests/evidence_verification.rs:237-254`). A verification that stops after the first page keeps lines 234 and 235 true and fails at line 248 (traced by reading in this review; Build ran the mutation). The restore is exact, because the fixture writes `'entry:' || n` and the hash covers the subject.

AC-to-test table: each clause of AC 1 to AC 10 has a test, and each test can fail, except AC 6 (DW-74). Every test name in the table exists in the named file. The Result column is true for `a54c72c3ace6`: `mise run check:test-db` 56/56, `check:test-rust` 72/72, `check:test-tasks` 66/66, and `evidence.spec.ts` 2/2 against `mise run dev` (`readyz` 200, schema 8). `object-store.spec.ts` and `durability.spec.ts` did not run in this stage (`ci:e2e` only).

Low (not open for the verdict; found by reading, no registry row). Not fixed: each item is deferred to DW-80, and the mark shows that it has an owner:

- [x] [TestReview][Low] The link across a page boundary is shown by accident (AC 7) [control-plane/tests/evidence_verification.rs:237] — a verification that checks each page alone passes every test. A plain reset at a page start fails line 234 only because the chain must start at `seq` 1 with the genesis hash; the anchor of DW-72 changes that. Fix: remove `seq` 1001, expect `first_broken.seq` 1002, put it back. Also a note in DW-72 (Story 9.7).
- [x] [TestReview][Low] No case has a stray row and a chain break together (AC 7) [control-plane/src/evidence/verify.rs:148] — the condition `seq <= broken.seq` has no assertion; the status stays `broken` in each case. Fix: in the stray loop also change the subject of `seq` 3 and expect the lower `seq`.
- [x] [TestReview][Low] The shape of the ingress rule is not pinned (AC 9) [mise-tasks/check/chart-evidence.test.mjs:48] — `ports()` drops `endPort`, and a second source with a label that no workload carries passes. Fix: `assert.deepEqual(rule.ports, [{ protocol: 'TCP', port: 8333 }])` and `only(rule.from, ...)`.
- [x] [TestReview][Low] A CronJob with `suspend: true` passes the chart test (AC 3) [mise-tasks/check/chart-evidence.test.mjs:84] — fix: one assertion on `cron.spec.suspend`.
- [x] [TestReview][Low] `serve()` takes its port by bind and release [control-plane/tests/blackbox/mod.rs:143] — support code. The reason of the first review ("in one test process") was wrong: nextest runs each test in its own process, so another test can take the port before the child binds it. The chance is small and was not measured. Partial fix: after the connect succeeds, fail when the child has exited.

Deferred:

- [x] [TestReview][Defer] The two M3 findings and the two L6 floors in Story 1.2 tests fired again (pre-existing) — already DW-79 (open, with owners); no new entry.
- [x] [TestReview][Defer] The five low items above — deferred: DW-80 (new, low, with owners). No Build pass follows a `passed` verdict.

Rejected or not changed:

- A partition warning limit below one month passes `warns_when_less_than_one_month_of_partitions_remains` on some dates (AC 3; low) [control-plane/tests/health_storage.rs:295]: accepted in DW-80. The query reads `now()` in an application session and the test clock is for a superuser only, so a fix needs a product change. A longer limit fails on every date.
- H2 on the six guarded month tests, H3 on case-table values and M4 on ungrouped files: not fired, same rulings as the earlier reviews; no worker had new evidence. The determinism worker traced the five unguarded uses of `month_start`: a month change does not change their result.
- H4 on the sign-in window of the e2e specs: not fired. One run makes 10 of the 20 sign-ins that the address limit admits in 15 minutes, so only a third full run in that time gets 429; no test order changes a result.
- Three database tests ran longer than 60 s, and one took 110 s (the knowledge base asks for less than 90 s): no registry row; the time comes from 56 parallel tests against one database Pod.
- Advisory items without a registry row (the 20 s upper bound, `is_err()` refusals, `maintenance.rs:135` and `UPKEEP`, no sign-out in `durability.spec.ts`): in the report.

### Closure (2026-12-05)

Closed under `_bmad/custom/story-lifecycle.md` step 6, in the unattended loop (close change `qrytsvrw`, closure record `vwnrvmyn`).

- Review: Build review layers (3 iterations, 60 findings), the fresh-session Code Review (`code_review: 'passed'`) and the third TEA test review (`test_review: 'passed'`). No required finding is open.
- Local gate on the final patch `5c95775cf828`: `mise run check` exit 0 (run again after the `AGENTS.md` edit, exit 0); `mise run check:codeql` "no results" (Rust 69 files, JS/TS and Actions).
- Dev environment: `localhost:8080/readyz` 200 at schema 8; the synced sources in the dev Pod have the same hash as the local tree, and the dev binary was built after the last source change. `mise run e2e` 42/42 passed, `evidence.spec.ts` included.
- Push: `jj push --bookmark develop` moved `develop` forward from `3eb1dfa57bdc` to `5c95775cf828` (with the retro-1 record `vtsrmxmv`); the pre-push fast checks passed (66/66 task tests).
- CI: run 47473526159 on `develop` commit `5c95775cf828`: `fast`, `cluster`, `e2e`, `codeql` and `ci-gate` succeeded (2026-12-05T03:49Z). https://github.com/Infantry-Cloud/Armoury/actions/runs/47473526159. The `build` run 47473526153 also succeeded.
- Deferred work: DW-18, DW-27, DW-28 and DW-75 resolved; DW-61 re-owned to the files that hold its open items. Open entries from this story, each with another owner: DW-72 (medium, Story 9.7), DW-73, DW-74, DW-76, DW-77, DW-78 (Daniel, before `main` moves), DW-79 (medium, the Story 1.2 test files) and DW-80. DW-59 and DW-60 stay open with their path owners.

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

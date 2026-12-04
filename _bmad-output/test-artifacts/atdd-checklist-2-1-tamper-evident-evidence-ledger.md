---
stepsCompleted:
  - step-01-preflight-and-context
  - step-02-generation-mode
  - step-03-test-strategy
  - step-04-generate-tests
  - step-04c-aggregate
  - step-05-validate-and-complete
lastStep: step-05-validate-and-complete
lastSaved: '2026-12-04'
storyId: '2.1'
# The story key field is left out: gitleaks reports this story's key as a generic API key.
# The key is the file name of `storyFile` without `spec-` and `.md`.
storyFile: _bmad-output/implementation-artifacts/spec-2-1-tamper-evident-evidence-ledger.md
atddChecklistPath: _bmad-output/test-artifacts/atdd-checklist-2-1-tamper-evident-evidence-ledger.md
change: pswwomly (test(story-2.1): add acceptance tests)
detectedStack: fullstack (Rust control plane, PostgreSQL, Helm chart, mise task tests, Playwright; no UI in this story)
generationMode: AI generation from the spec ACs, the I/O matrix and the Design Notes (unattended)
executionMode: sequential (one writer; no subagent)
tddPhase: RED (real failing tests, no test.skip or #[ignore]; team override in _bmad/custom/bmad-testarch-atdd.toml)
generatedTestFiles:
  - control-plane/tests/evidence_ledger.rs
  - control-plane/tests/evidence_rights.rs
  - control-plane/tests/evidence_history.rs
  - control-plane/tests/evidence_coverage.rs
  - control-plane/tests/evidence_verification.rs
  - control-plane/tests/maintenance.rs
  - control-plane/tests/health_storage.rs
  - control-plane/tests/store_check.rs
  - mise-tasks/check/chart-evidence.test.mjs
  - mise-tasks/check/api.test.mjs (one new test)
  - web/e2e/evidence.spec.ts
  - web/e2e/object-store.spec.ts
supportFiles:
  - control-plane/tests/blackbox/evidence.rs (appends, partitions, test clock, fixture table, `maintain` and `store-check` runners)
  - control-plane/tests/blackbox/database.rs (`owner()`)
  - control-plane/tests/blackbox/s3_stub.rs (object HEAD, PUT and GET)
  - control-plane/tests/roles.rs (the route test expects the two new operations)
  - mise-tasks/check/chart-render.mjs (shared render helpers, DW-59)
  - mise-tasks/check/chart-external.test.mjs (reads the egress policies only)
  - .config/nextest.toml (`store_check` runs without a database)
  - web/playwright.config.ts (`object-store.spec.ts` is destructive), okteto.yaml (`e2e` runs both new specs, probe image)
inputDocuments:
  - _bmad-output/implementation-artifacts/spec-2-1-tamper-evident-evidence-ledger.md
  - _bmad-output/implementation-artifacts/epic-2-context.md
  - project-context.md, _bmad/custom/story-lifecycle.md, _bmad/custom/jj-vcs.md, _bmad/custom/linear-workflow.md
  - resources/knowledge/test-quality.md, test-levels-framework.md, test-priorities-matrix.md (the UI fragments do not apply: no UI)
acceptanceCriteria:
  - { id: AC-1, idSource: generated, text: 'Append: hash chain in the caller transaction; facts in full, large content by digest, content-addressed and never overwritten; month partitions; armoury_app cannot UPDATE or DELETE and owns nothing; one append function with an advisory lock, one chain under concurrent appends' }
  - { id: AC-2, idSource: generated, text: 'History pattern: trigger-written versions with valid_from and valid_to, partitioned by month on valid_to; no overlap across a month boundary; a version from a dropped month closes; no version for an unchanged write; armoury_app cannot UPDATE or DELETE history' }
  - { id: AC-3, idSource: generated, text: 'Daily maintenance CronJob as armoury_owner keeps partitions 3 months ahead; a health warning below 1 month' }
  - { id: AC-4, idSource: generated, text: 'Coverage test: every table has history or a "not evidence" marker; the earlier operational tables carry the marker' }
  - { id: AC-5, idSource: generated, text: 'The state at an earlier time T is rebuilt from the history tables' }
  - { id: AC-6, idSource: generated, text: 'No credential or secret appears in the ledger or in history' }
  - { id: AC-7, idSource: generated, text: 'GET /api/v1/evidence/verification recomputes the chain; a superuser tamper is reported as the first broken entry' }
  - { id: AC-8, idSource: generated, text: 'A correction is a new superseding entry; the original stays readable' }
  - { id: AC-9, idSource: generated, text: 'SeaweedFS ingress NetworkPolicy (control plane and migration Job, port 8333 only), unused ports off, README, e2e probe' }
  - { id: AC-10, idSource: generated, text: 'Health endpoint: ledger and history size, volume headroom (PVC or budget), warning at 80 %; no default budget for external Postgres' }
---

# ATDD checklist: Story 2.1, tamper-evident evidence ledger

The tests use the cheapest level that can fail. Most are database tests (`test-db` step): they run
`armoury migrate` as the owner login, then call the SQL functions as the application login, the owner
login or a superuser. Tests of the two APIs and the two commands run the binary as a black box.
Chart renders, one contract test and two Playwright specs complete the set. The story has no UI.

## Acceptance criteria and tests

| AC | Tests | Level |
| AC-1 append, chain, rights, partitions, content | `evidence_ledger.rs` `append_chains_entries_in_the_callers_transaction` (rollback removes the entry with its data, fact kept in full, digest reference, UUIDv7, UTC time), `concurrent_appends_form_one_chain` (8 workers x 25, held transactions, `REPEATABLE READ` and `SERIALIZABLE` refused); `evidence_rights.rs` `application_login_cannot_update_or_delete_ledger_rows` (UPDATE, DELETE, INSERT, TRUNCATE on the table and on its partition, catalogue rights), `application_login_owns_nothing` (owner of schema and functions, `search_path` and no PUBLIC EXECUTE on definer functions), `application_login_cannot_back_date_an_entry_or_a_version`; `maintenance.rs` `ledger_has_one_partition_per_month_and_a_missing_month_fails_loudly`; `store_check.rs` `store_check_writes_an_object_under_its_digest_and_reads_it_back`, `an_existing_object_is_not_overwritten_and_other_content_is_refused` | DB integration, black box |
| AC-2 history pattern | `evidence_history.rs` `versions_never_overlap_across_a_month_boundary` (3 rows x 6 changes and a delete, overlap and gap queries, two month partitions), `closing_a_version_from_a_dropped_month_succeeds`, `unchanged_write_creates_no_version`; `evidence_rights.rs` `application_login_cannot_update_or_delete_history` (also `DISABLE TRIGGER`) | DB integration |
| AC-3 maintenance and partition warning | `maintenance.rs` `maintain_restores_partitions_three_months_ahead` (owner login, no `ARMOURY_S3_*`, refused as the application login, second run changes nothing); `health_storage.rs` `warns_when_less_than_one_month_of_partitions_remains`; `chart-evidence.test.mjs` `maintenance CronJob runs daily as the owner login` | DB integration, black box, chart |
| AC-4 coverage and markers | `evidence_coverage.rs` `every_table_has_history_or_a_not_evidence_marker` (with a self-check: a new table is reported until it has a marker or history) | DB integration |
| AC-5 reconstruction | `evidence_history.rs` `state_at_t_is_rebuilt_from_history` (three recorded states, each differs from the current rows) | DB integration |
| AC-6 no credential in evidence | `evidence_coverage.rs` `no_credential_reaches_ledger_or_history` (fixture connection type; control: a planted secret is found in the ledger and in history) | DB integration |
| AC-7 verification | `evidence_verification.rs` `intact_chain_reports_intact` (401 without a session, empty ledger, 7 entries in two month partitions), `superuser_tamper_reports_the_first_broken_entry` (15 tamper cases, restore after each); `api.test.mjs` `evidence verification and storage health are auditor reads...`; `roles.rs` route test; `evidence.spec.ts` | served binary, contract, e2e |
| AC-8 correction | `evidence_ledger.rs` `correction_supersedes_and_the_original_stays_readable` (an unknown superseded ID is refused) | DB integration |
| AC-9 object store | `chart-evidence.test.mjs` `object store admits only Armoury binaries on 8333` (4 modes), `unused SeaweedFS ports are off`, `README lists the open SeaweedFS ports...`; `object-store.spec.ts` `a probe without control-plane labels cannot read a stored object` (13 ports, `armoury store-check` before and after); `store_check.rs` | chart, e2e (`ci:e2e`), black box |
| AC-10 storage health | `health_storage.rs` `external_without_budget_reports_sizes_only`, `external_budget_warns_at_the_threshold` (6 cases: Ki, bytes, Gi, thresholds 20 and 95), `unreadable_volume_reports_sizes_only`; `chart-evidence.test.mjs` `control plane may get only the database PVC`, `an external database has a budget and no Kubernetes right`; `evidence.spec.ts` (capacity equals the Postgres claim) | served binary, chart, e2e |

Not covered here, and why (Build writes them with the code):

- The unit tests `blob/content.rs::tests` and `health/storage.rs::tests` (T7, T8). A unit test against a
  module that does not exist stops the crate from compiling. The black-box tests above cover the same
  rules through `armoury store-check` and `ARMOURY_DB_BUDGET`.
- The retry of S3 5xx answers in `ensure_bucket_until` (DW-27, T8): a unit test with the `listen` stub.
- The hash format itself. No test computes the hash a third time. The verification tests prove that
  the SQL append and the Rust verification agree, and that each hashed field is covered.
- The e2e probe in air-gapped mode. The chart test renders the ingress policy in every mode.

## Red-phase evidence (2026-12-04, before any implementation)

- Database tests, `cargo nextest run --profile ci-db` against a run-unique AGE Pod in the dev namespace
  (the steps of `check:test-db`): 22 fail, 25 earlier tests pass. The 21 new tests fail on
  `schema "evidence" does not exist`, on `the check sees the ledger`, or on 404 where 401 or 200 is
  expected. The route test in `roles.rs` fails on `the policy table has getEvidenceVerification`.
- `mise run check:test-rust`: 2 fail (`store_check`: `unknown command "store-check"`), 63 pass.
- `mise run check:test-tasks`: 7 fail (6 in `chart-evidence.test.mjs`, 1 in `api.test.mjs`), 59 pass.
- `playwright test e2e/evidence.spec.ts` against `mise run dev` (`/api/v1/readyz` 200): 2 fail (404).
  `object-store.spec.ts` did not run: it is destructive and runs only in `ci:e2e`.
- `mise run check:rust`, `check:web`, `check:chart`, `check:lob`, `check:pins`, `check:workflows`: clean.
- `mise run check:secrets`: red, and not from this change. See "Notes for Build".

## Checks that the tests can pass and can fail

- A throwaway prototype (one migration, three grants and a `maintain` branch, never committed) made
  15 of the 17 database tests of `evidence_*` and `maintenance` pass. The two verification tests need
  the Rust code. `health_storage.rs` did not run against a prototype.
- Four defects in the prototype made four tests fail: no advisory lock (`concurrent_appends...`), a
  clock that any login sets (`...cannot_back_date...`), a trigger without the unchanged-row rule
  (`unchanged_write...`), and `append` without `search_path` (`...owns_nothing`).
- The 15 tamper statements and the restore step ran in `psql` against a seeded ledger: each one
  changes a row, and the restored ledger equals the copy.
- The S3 stub's object calls were probed with `reqwest` (HEAD 404, PUT, HEAD 200, GET bytes).
- Probes of the running SeaweedFS Pod: `weed mini -h` has every flag that the chart test names, and
  `netstat` shows 13 listening ports on all addresses, 8181 (Iceberg) and 9101 (Lance) included.

## Notes for Build

- The tests fix the interfaces in the spec Change Log (SQL names and types, commands, environment
  names, JSON fields, Helm values). They are ordinary code: correct a test with a Change Log reason.
- Tests that go beyond the AC text, for the tamper risk: an unknown `supersedes` ID is refused; the
  application login cannot back-date an entry or a `valid_from`; definer functions set `search_path`;
  `evidence.append` is the only definer function that the application login may call; an unreadable
  volume claim gives a note also when there is no in-cluster configuration.
- `chart-evidence.test.mjs` needs `-s3.port.iceberg=0` and `-s3.port.lance=0`. The spec Code Map does
  not list these flags; AC 9 asks for every port that `weed mini` can turn off.
- `fixture_table` (in `blackbox/evidence.rs`) calls `evidence.ensure_partitions(3)` after
  `enable_history`, as `armoury migrate` does after the migrations.
- `chart-render.mjs` holds the shared helpers. T10 moves `chart.test.mjs` (491 lines) and
  `chart-external.test.mjs` to it.
- Each database test creates its database and runs `armoury migrate` (25 to 35 s through the
  port-forward). `concurrent_appends_form_one_chain` took 69 s with the prototype.
- `mise run check:secrets` is red in the parent change: gitleaks reports the story key of this story
  as a generic API key (a false positive), in the spec frontmatter (line 9) and in
  `.pi/bmad/loop-state.json` (line 5). This stage did not change `.gitleaks.toml`, and this checklist
  leaves the key out of its frontmatter. `mise run check` stops at this step until an allowlist
  entry or another fix exists.
- Linear: INF-31 is In Progress and the manifest has no ATDD item, so this stage made no Linear write.
- Code review (2026-12-04): `application_login_owns_nothing` moved from `evidence_rights.rs` to `evidence_owner_guards.rs`; the review added `evidence_history_table.rs` and tests in the files above (spec `### Review Findings` and `AC-to-test`).

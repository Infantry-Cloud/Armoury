---
stepsCompleted: ['step-01-load-context', 'step-02-discover-tests', 'step-03-map-criteria', 'step-04-analyze-gaps', 'step-05-gate-decision']
lastStep: 'step-05-gate-decision'
lastSaved: '2026-12-08'
workflowType: 'testarch-trace'
gateType: 'epic'
gateDecision: 'FAIL'
coverageBasis: 'acceptance_criteria'
oracleConfidence: 'high'
oracleResolutionMode: 'formal_requirements'
oracleSources: ['_bmad-output/planning-artifacts/epics.md#epic-2', '_bmad-output/implementation-artifacts/spec-2-*.md']
externalPointerStatus: 'not_used'
collectionMode: 'contract_static'
inputDocuments:
  - '_bmad-output/planning-artifacts/epics.md'
  - '_bmad-output/implementation-artifacts/spec-2-1 to spec-2-13 (AC-to-test tables)'
  - '_bmad-output/implementation-artifacts/epic-2-unattended-decisions.md'
  - '_bmad-output/implementation-artifacts/deferred-work.md'
  - 'perf/minute-29/record.md'
  - 'perf/scale-anchor/record.md'
---

# Traceability Report: Epic 2 (Fleet inventory and uniform scanning)

- **Target:** Epic 2, Stories 2.1 to 2.13, 64 acceptance criteria (ACs) from `epics.md`
- **Date:** 2026-12-08
- **Evaluator:** TEA trace workflow (`bmad-testarch-trace`), unattended loop run
- **Code under trace:** `04b2cb38832d` (`develop`, the last commit that changes code or tests). The later changes hold documents only.
- **Machine-readable matrix:** `epic-2-trace.json` (every mapped test, every gap, the rejected evidence and the spec table errors)

## Gate Decision: FAIL

The decision rules of the workflow are deterministic. Three rules fail.

| Rule | Required | Actual | Result |
| --- | --- | --- | --- |
| 1. P0 criteria with FULL coverage | 100 % | 70 % (16 of 23) | NOT MET |
| 2. All criteria with FULL coverage | 80 % or more | 69 % (44 of 64) | NOT MET |
| 3. P1 criteria with FULL coverage | 80 % or more (90 % for PASS) | 71 % (20 of 28) | NOT MET |
| No criterion without a test | 0 with NONE | 0 with NONE | MET |
| Latest CI `ci-gate` | green | green (run 48049777039) | MET |

Three facts make this result more than an arithmetic result:

1. **A product gate is missed (Story 2.13 AC 1, DW-111, high, blocking).** The scale-anchor run projects 34.6 hours for
   the initial evaluation of 3,030 images. The gate is 18 hours and the bound is 24 hours (NFR1, NFR3). The estimate
   gate and the read p95 on a fully evaluated fleet are not measured, because the run stopped at 1.2 hours.
2. **A vulnerable package can read as clean (Story 2.7 AC 3, DW-100, high).** A Cargo crate or Go module version is not
   in its own SBOM, so Grype does not find the vulnerabilities of that version itself.
3. **Three Playwright spec files are not in CI (new, DW-112).** `home.spec.ts`, `software.spec.ts` and
   `connections.spec.ts` are not in the `ci:e2e` spec list (`okteto.yaml:85`). `ci-gate` never ran them. They run
   only in `mise run e2e` on the dev deployment.

Every AC has at least one real test, and no mapped test is skipped, ignored or marked `.only`. Most gaps are single
clauses with a low risk. The list is in "Gaps".

`main` does not move on this result. Only Daniel can change that: he fixes the gaps, or he records a waiver for each
one that he accepts.

## Coverage Summary

| Priority | Criteria | FULL | Coverage | Status |
| --- | --- | --- | --- | --- |
| P0 | 23 | 16 | 70 % | FAIL (100 % required) |
| P1 | 28 | 20 | 71 % | FAIL (80 % minimum) |
| P2 | 12 | 7 | 58 % | information |
| P3 | 1 | 1 | 100 % | information |
| **Total** | **64** | **44** | **69 %** | **FAIL (80 % minimum)** |

- PARTIAL: 20 criteria. NONE: 0 criteria.
- DOCUMENT: 5 planning criteria (Story 2.4 AC 1, 2 and 4, Story 2.10 AC 1 and 2) ask for a recorded decision, not for
  code. The named documents hold each decision. The table counts them as FULL.
- Priorities: P0 is security, tamper evidence, credentials, authorisation, data loss and the rule that a gap never
  shows as clean. P1 is the primary journey of a story. P2 is secondary. P3 is polish.
- Mapped tests: 301 test cases in 95 files. 188 run in the CI `fast` job, 99 in `cluster` and 4 in `e2e`. 9 run in
  the local `mise run e2e` only, and 1 runs in `perf:minute-29` only.

## Method

1. The oracle is the ACs of Epic 2 in `epics.md` (formal requirements, high confidence). One AC is one Given/When/Then
   block with its And clauses.
2. The `## AC-to-test` table of each spec was the starting point. Seven fresh-context reviewers on
   `anthropic/claude-fable-5-2` read each named test and each AC clause. A test that names an AC but asserts none of
   its clauses is rejected evidence. The reviewers also searched for tests that the tables do not list.
3. FULL means that a test (or the committed record or document that the AC asks for) establishes every clause.
   PARTIAL means that one clause or more has no test, or that the measured result does not meet the clause.
4. The trace ran no gate step and changed no code and no test. The CI result comes from GitHub Actions. The trace
   ran `mise run e2e` one time on the dev deployment, because three spec files are not in CI.
5. Checks by the trace itself on the reviewers' main findings: no `aws` or `google` credential in
   `control-plane/tests/`; no SBOM guard in `mise-tasks/check/api.test.mjs`; the gap copy in
   `web/src/routes/(app)/home.test.ts:124`; the `ci:e2e` spec list in `okteto.yaml:85` and in the `e2e` job log.

## Latest Test Results

| Where | Run | Commit | Result |
| --- | --- | --- | --- |
| CI `fast` | 48049777039, attempt 1 | `04b2cb38832d` | success: nextest 207 passed, Vitest 514 passed in 38 files, the task tests and guards |
| CI `cluster` | 48049777039 | `04b2cb38832d` | success: nextest `ci-db` 132 passed, 0 skipped; `api` in sync |
| CI `codeql` | 48049777039 | `04b2cb38832d` | success |
| CI `e2e` | 48049777039 | `04b2cb38832d` | success: 44 passed, durability 1 passed, air-gap 1 passed (11 spec files) |
| CI `ci-gate` | 48049777039 | `04b2cb38832d` | success |
| CI, epic end push | 48063676614, attempt 1 | `aed09a1556a0` (this report) | success: `fast`, `cluster`, `codeql`, `e2e` and `ci-gate`; recorded after the push |
| Local `mise run e2e` | 2026-12-08, 12:35Z to 12:43Z, this trace | dev deployment (`/readyz` 200) | 53 passed in 8.4 min, with `home.spec.ts`, `software.spec.ts` and `connections.spec.ts` |
| `mise run perf:minute-29` | `perf/minute-29/record.md` | four rows | pass: 1m 51s to 2m 36s against the 30-minute gate |
| `mise run perf:scale-anchor` | `perf/scale-anchor/record.md`, 2026-12-08T11:10Z | `c607188cc010` | **miss: throughput, estimate** (projected 34.6 h; read p95 280, 242 and 172 ms) |

CI run: https://github.com/Infantry-Cloud/Armoury/actions/runs/48049777039

The dev deployment check: the Story 2.13 close compared the files in the dev pod with the local files (spec Change
Log, 2026-12-08). No code or test changed after that, so the deployment serves the code under trace.

## Traceability Matrix

"Where the tests run" counts the mapped tests by place: `fast`, `cluster` and `e2e` are CI jobs of run 48049777039
(all green). `local-e2e` is `mise run e2e` only. `perf-run` and `perf-record` are the measured runs and their committed
records. `document` is a planning artifact. The column shows at most four tests; the JSON file has all of them.

### Story 2.1: Tamper-evident evidence ledger

| AC | Priority | Coverage | Tests (level) | Where the tests run | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: Append writes a hash-chained entry in the caller's transaction; month partitions; armoury_app cannot UPDATE/DELETE and owns nothing; one append functi | P0 | FULL | `control-plane/tests/evidence_ledger.rs:23` append_chains_entries_in_the_callers_transaction (db-integration)<br>`control-plane/tests/evidence_ledger.rs:153` concurrent_appends_form_one_chain (db-integration)<br>`control-plane/tests/evidence_ledger.rs:255` append_refuses_an_entry_that_records_nothing_or_a_malformed_digest (db-integration)<br>`control-plane/tests/evidence_rights.rs:73` application_login_cannot_update_or_delete_ledger_rows (db-integration)<br>and 7 more | cluster 8, fast 3 |  |
| 2: History trigger: old version into an insert-only, month-partitioned history table; no overlap across a month boundary; dropped old month; no-op write; | P0 | FULL | `control-plane/tests/evidence_history.rs:39` versions_never_overlap_across_a_month_boundary (db-integration)<br>`control-plane/tests/evidence_history.rs:135` closing_a_version_from_a_dropped_month_succeeds (db-integration)<br>`control-plane/tests/evidence_history.rs:198` unchanged_write_creates_no_version (db-integration)<br>`control-plane/tests/evidence_rights.rs:118` application_login_cannot_update_or_delete_history (db-integration)<br>and 4 more | cluster 8 |  |
| 3: Maintenance CronJob (daily, owner) restores partitions 3 months ahead; health warns below 1 month | P1 | FULL | `control-plane/tests/health_storage.rs:284` warns_when_less_than_one_month_of_partitions_remains (api)<br>`control-plane/tests/maintenance.rs:34` maintain_restores_partitions_three_months_ahead (db-integration)<br>`control-plane/tests/maintenance.rs:146` overlapping_partition_upkeep_runs_one_after_the_other (db-integration)<br>`mise-tasks/check/chart-evidence.test.mjs:80` maintenance CronJob runs daily as the owner login (chart) | cluster 3, fast 1 |  |
| 4: History coverage test: every table has history or a 'not evidence' marker; pre-existing operational tables are marked | P0 | FULL | `control-plane/tests/evidence_coverage.rs:48` every_table_has_history_or_a_not_evidence_marker (db-integration) | cluster 1 |  |
| 5: State at an earlier time T is rebuilt from history and equals the recorded state | P1 | FULL | `control-plane/tests/evidence_history.rs:250` state_at_t_is_rebuilt_from_history (db-integration) | cluster 1 |  |
| 6: No credential or secret of any connection type appears in the ledger or in history | P0 | PARTIAL | `control-plane/tests/evidence_coverage.rs:168` no_credential_reaches_ledger_or_history (api)<br>`control-plane/tests/connections.rs:107` credentials_never_reach_responses_logs_or_plaintext_columns (api)<br>`control-plane/tests/feeds.rs:34` a_basic_npm_feed_is_tested_sealed_and_saved (api) | cluster 3 | G1 |
| 7: GET /api/v1/evidence/verification recomputes the chain and reports intact or the first broken entry; superuser tamper is reported | P0 | FULL | `web/e2e/evidence.spec.ts:42` an admin verifies the ledger and reads the storage health of the bundl (e2e)<br>`control-plane/tests/evidence_verification.rs:72` intact_chain_reports_intact (api)<br>`control-plane/tests/evidence_verification.rs:144` superuser_tamper_reports_the_first_broken_entry (api)<br>`control-plane/tests/evidence_verification.rs:216` a_ledger_longer_than_one_page_verifies_and_a_stray_seq_breaks_it (api)<br>and 5 more | cluster 4, e2e 1, fast 4 |  |
| 8: A correction is a new superseding entry that references the original; the original stays readable | P1 | FULL | `control-plane/tests/evidence_verification.rs:72` intact_chain_reports_intact (api)<br>`control-plane/tests/evidence_ledger.rs:200` correction_supersedes_and_the_original_stays_readable (db-integration) | cluster 2 |  |
| 9: SeaweedFS ingress NetworkPolicy (control plane and migration Job only, port 8333) in every mode; unused ports off; README ports and CNI note; e2e prob | P0 | FULL | `web/e2e/object-store.spec.ts:90` a probe without control-plane labels cannot read a stored object (e2e)<br>`mise-tasks/check/chart-evidence.test.mjs:32` object store admits only Armoury binaries on 8333 (chart)<br>`mise-tasks/check/chart-evidence.test.mjs:65` unused SeaweedFS ports are off (chart)<br>`mise-tasks/check/chart-evidence.test.mjs:163` README lists the open SeaweedFS ports, the CNI need and the storage he (chart)<br>and 2 more | document 1, e2e 1, fast 4 |  |
| 10: Health endpoint: ledger and history size, volume headroom (bundled PVC or external budget), warning threshold default 80 %; no budget gives sizes only | P2 | FULL | `web/e2e/evidence.spec.ts:42` an admin verifies the ledger and reads the storage health of the bundl (e2e)<br>`control-plane/tests/health_storage.rs:121` external_without_budget_reports_sizes_only (api)<br>`control-plane/tests/health_storage.rs:140` external_budget_warns_at_the_threshold (api)<br>`control-plane/tests/health_storage.rs:227` unreadable_volume_reports_sizes_only (api)<br>and 6 more | cluster 3, document 1, e2e 1, fast 5 |  |

### Story 2.2: Connect a container registry and enumerate its images

| AC | Priority | Coverage | Tests (level) | Where the tests run | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: Add a registry, Test connection validates before save; credentials envelope-encrypted (ARCH17), never in responses, logs or argv; moved ciphertext fai | P0 | PARTIAL | `web/e2e/connections.spec.ts:14` an admin tests an unreachable registry and nothing is saved (e2e)<br>`control-plane/tests/connections.rs:34` a_failing_test_saves_nothing (api)<br>`control-plane/tests/connections.rs:107` credentials_never_reach_responses_logs_or_plaintext_columns (api)<br>`control-plane/tests/enumeration_failures.rs:269` a_registry_that_echoes_a_secret_leaks_nothing (api)<br>and 9 more | cluster 6, fast 6, local-e2e 1 | G2 |
| 2: Discovery mode: catalog (default), provider API (ECR, Artifact Registry, Docker Hub) or repository list; Test connection names a missing catalog and t | P1 | FULL | `web/e2e/minute-29.spec.ts:109` install to a visibly checking Home and Software within the deadline (measured-run)<br>`control-plane/tests/connections.rs:216` each_discovery_mode_finds_its_repositories (api)<br>`control-plane/tests/enumeration.rs:276` a_missing_listed_repository_is_reported_after_the_others (api)<br>`control-plane/tests/enumeration.rs:233` a_prefix_of_many_pages_stops_at_its_end (db-integration)<br>and 11 more | cluster 3, fast 11, perf-run 1 |  |
| 3: Enumeration as a River job enqueued in the save's transaction; artifacts (UUIDv7) with one ledger entry per discovery; paginated and resumable | P1 | PARTIAL | `perf/scale-anchor/record.md:39` scale-anchor record 2026-12-08T11:10Z: 3,030 artifacts enumerated in 1 (measured-run)<br>`control-plane/tests/enumeration.rs:19` save_enqueues_in_the_same_transaction (db-integration)<br>`control-plane/tests/enumeration.rs:84` digests_become_artifacts_with_one_ledger_entry_each (db-integration)<br>`control-plane/tests/enumeration.rs:182` a_stopped_enumeration_resumes_at_its_cursor (db-integration)<br>and 3 more | cluster 3, fast 3, perf-record 1 | G3 |
| 4: Unreachable or rejected registry: error, last success and next retry shown; state queryable; backoff 1 min doubled to 1 h, no retry limit; never dropp | P0 | PARTIAL | `control-plane/tests/enumeration_failures.rs:30` an_unreachable_registry_shows_error_last_success_and_next_retry (api)<br>`control-plane/tests/enumeration_failures.rs:68` rejected_credentials_keep_retrying (api)<br>`control-plane/tests/enumeration_failures.rs:133` editing_a_failing_connection_starts_a_fresh_job (api)<br>`control-plane/tests/enumeration_failures.rs:199` an_edit_during_an_attempt_restarts_it_with_the_new_settings (api)<br>and 5 more | cluster 4, fast 5 | G4 |
| 5: Analyst or auditor sees connection status read-only; add, edit and delete controls are absent | P0 | FULL | `control-plane/tests/roles.rs:107` every_route_admits_its_role_and_above_and_refuses_every_other_caller (api)<br>`web/src/routes/(app)/settings/connections/connections.test.ts:129` analysts and auditors see no add, edit or delete control (component)<br>`web/src/routes/(app)/settings/connections/connections.test.ts:141` a status row shows the server message in a details line (component)<br>`web/src/routes/(app)/surfaces.test.ts:232` Settings → Connections > an auditor gets the listed controls, an analy (component)<br>and 1 more | cluster 1, fast 4 |  |

### Story 2.3: Central SBOM generation with Syft

| AC | Priority | Coverage | Tests (level) | Where the tests run | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: SBOM job runs the pinned Syft through tools (credentials in env, timeout, stderr capture); SBOM stored by digest with the Syft version; binary pinned  | P0 | PARTIAL | `control-plane/tests/sbom.rs:20` an_image_gets_an_sbom_from_the_pinned_syft (db-integration)<br>`control-plane/tests/sbom.rs:138` enumeration_enqueues_one_sbom_job_per_image_without_one (db-integration)<br>`control-plane/tests/sbom_runs.rs:101` syft_on_path_makes_the_sbom (db-integration)<br>`control-plane/tests/sbom_failures.rs:66` a_failing_syft_marks_sbom_failed_and_retries (db-integration)<br>and 8 more | cluster 4, fast 8 | G5 |
| 2: Successful SBOM: packages indexed for querying; evidence entry records digest, SBOM content hash and Syft version | P1 | FULL | `control-plane/tests/sbom.rs:20` an_image_gets_an_sbom_from_the_pinned_syft (db-integration)<br>`control-plane/tests/sbom_runs.rs:125` an_object_store_outage_marks_sbom_failed_until_it_recovers (db-integration)<br>`control-plane/tests/sbom_failures.rs:151` a_later_success_clears_sbom_failed (db-integration)<br>`control-plane/src/inventory/sbom/syft/tests.rs:90` package_values_fit_the_database_and_its_indexes (unit)<br>and 1 more | cluster 3, fast 2 |  |
| 3: Syft fails or times out: artifact marked sbom_failed with the captured reason, retried with backoff, visible as a coverage gap, not dropped | P0 | PARTIAL | `control-plane/tests/sbom_failures.rs:66` a_failing_syft_marks_sbom_failed_and_retries (db-integration)<br>`control-plane/tests/sbom_failures.rs:151` a_later_success_clears_sbom_failed (db-integration)<br>`control-plane/tests/sbom_failures.rs:213` a_deleted_connection_ends_the_job_with_its_reason (db-integration)<br>`control-plane/tests/sbom_runs.rs:125` an_object_store_outage_marks_sbom_failed_until_it_recovers (db-integration)<br>and 6 more | cluster 5, fast 5 | G6 |
| 4: Bounded SBOM worker pool; default worker count is the pod's CPU limit, at least 2 (Helm value) | P2 | FULL | `perf/scale-anchor/record.md:39` scale-anchor record 2026-12-08T11:10Z: workers SBOM 2, read p95 postur (measured-run)<br>`control-plane/tests/sbom_runs.rs:46` one_worker_runs_one_syft_at_a_time (db-integration)<br>`control-plane/tests/sbom.rs:138` enumeration_enqueues_one_sbom_job_per_image_without_one (db-integration)<br>`mise-tasks/check/chart-sbom.test.mjs:7` sbom workers, scratch volume and limits (chart)<br>and 3 more | cluster 3, fast 3, perf-record 1 |  |

### Story 2.4: Uniform vulnerability scanning of stored SBOMs

| AC | Priority | Coverage | Tests (level) | Where the tests run | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: N1 alias source decided in architecture.md and approved before implementation | P2 | DOCUMENT | `_bmad-output/planning-artifacts/architecture.md:261` Aliases, key ID and severity: N1 — alias source (document)<br>`control-plane/src/scan/grype/tests.rs:71` aliases_are_the_key_and_the_related_ids_sorted (unit) | document 1, fast 1 |  |
| 2: N2 alias storage and index decided in architecture.md and approved before implementation | P2 | DOCUMENT | `_bmad-output/planning-artifacts/architecture.md:262` Aliases, key ID and severity: N2 — storage and lookup (document)<br>`control-plane/tests/scan.rs:45` a_stored_sbom_gets_typed_findings_and_a_ledger_entry (db-integration)<br>`control-plane/src/scan/grype/tests.rs:71` aliases_are_the_key_and_the_related_ids_sorted (unit) | cluster 1, document 1, fast 1 |  |
| 3: N3 key ID changes decided; decisions stay attached on a key change, proven by a test | P1 | PARTIAL | `control-plane/tests/scan.rs:218` a_key_change_keeps_the_old_key_as_an_alias (db-integration)<br>`_bmad-output/planning-artifacts/architecture.md:263` Aliases, key ID and severity: N3 — key ID and its changes (document) | cluster 1, document 1 | G7 |
| 4: N10 severity and description source decided in architecture.md and approved before implementation | P2 | DOCUMENT | `_bmad-output/planning-artifacts/architecture.md:264` Aliases, key ID and severity: N10 — severity and description (document)<br>`control-plane/src/scan/grype/tests.rs:120` an_unknown_severity_takes_the_first_rated_related_record (unit)<br>`control-plane/src/scan/grype/tests.rs:71` aliases_are_the_key_and_the_related_ids_sorted (unit) | document 1, fast 2 |  |
| 5: Connected start fetches the Grype DB into its version folder and records it; auto-update off; pinned, checksum-verified Grype in the image | P0 | FULL | `control-plane/tests/scan_feeds.rs:23` a_connected_start_fetches_the_db_into_its_version_folder (db-integration)<br>`control-plane/tests/scan.rs:45` a_stored_sbom_gets_typed_findings_and_a_ledger_entry (db-integration)<br>`control-plane/tests/scan_feeds.rs:192` a_scan_waits_for_a_failed_download_to_succeed (db-integration)<br>`mise-tasks/check/chart-sbom.test.mjs:34` the Grype DB lives in the feeds emptyDir (chart)<br>and 4 more | cluster 3, fast 5 |  |
| 6: Air-gapped without a DB: no scan runs, state 'no vulnerability database — import a feed bundle', never zero findings | P0 | FULL | `control-plane/tests/posture.rs:102` the_posture_counts_states_gaps_and_sources (api)<br>`control-plane/tests/scan_feeds.rs:100` an_air_gapped_start_without_a_db_reports_it_and_runs_no_grype (db-integration)<br>`control-plane/src/feeds/tests.rs:57` a_missing_db_reads_by_mode (unit) | cluster 2, fast 1 |  |
| 7: Scan job stores typed findings with key ID and aliases, scan versions and a scan.completed ledger entry | P1 | FULL | `control-plane/tests/issues.rs:133` the_findings_list_groups_places_and_counts (api)<br>`control-plane/tests/scan.rs:45` a_stored_sbom_gets_typed_findings_and_a_ledger_entry (db-integration)<br>`control-plane/src/scan/grype/tests.rs:94` severities_map_to_the_typed_groups (unit)<br>`control-plane/src/scan/grype/tests.rs:85` a_ghsa_without_a_cve_keeps_its_own_id (unit)<br>and 4 more | cluster 2, fast 6 |  |
| 8: Same SBOM and same DB version scanned twice give identical stored findings | P1 | FULL | `control-plane/tests/scan.rs:190` the_same_sbom_and_db_give_identical_findings (db-integration)<br>`control-plane/src/scan/grype/tests.rs:35` the_fixture_gives_the_grype_and_db_versions_and_sorted_findings (unit)<br>`control-plane/src/scan/grype/tests.rs:150` unusable_matches_drop_and_duplicates_merge_in_any_order (unit) | cluster 1, fast 2 |  |
| 9: No API or per-artifact override of the scan configuration | P2 | PARTIAL | `control-plane/tests/scan.rs:45` a_stored_sbom_gets_typed_findings_and_a_ledger_entry (db-integration)<br>`control-plane/src/scan/tests.rs:8` grype_gets_one_fixed_call (unit)<br>`control-plane/src/tools/tests.rs:28` only_the_given_environment_reaches_the_tool (unit) | cluster 1, fast 2 | G8 |

### Story 2.5: Continuous onboarding within one hour

| AC | Priority | Coverage | Tests (level) | Where the tests run | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: A pushed digest is discovered by the 15 min re-enumeration and SBOM'd and scanned with no manual trigger; integration test of discovery to findings | P1 | FULL | `control-plane/tests/onboarding.rs:24` a_pushed_image_is_found_sbomd_and_scanned_without_a_trigger (db-integration)<br>`control-plane/tests/onboarding_runs.rs:183` the_leaders_start_runs_a_reenumeration (db-integration)<br>`mise-tasks/check/chart-sbom.test.mjs:49` every connection is enumerated again at the interval (chart)<br>`control-plane/src/inventory/reenumerate/tests.rs:6` the_interval_defaults_to_15_min_and_refuses_zero (unit) | cluster 2, fast 2 |  |
| 2: Backlog (queued, running, failed per stage) and a completion estimate are available | P2 | FULL | `control-plane/tests/posture.rs:102` the_posture_counts_states_gaps_and_sources (api)<br>`control-plane/tests/backlog.rs:65` the_backlog_counts_jobs_per_stage_and_estimates_completion (db-integration)<br>`control-plane/tests/backlog.rs:49` an_idle_pipeline_has_zero_backlog (db-integration)<br>`control-plane/tests/backlog.rs:122` a_short_window_rates_from_the_earliest_recent_attempt (db-integration) | cluster 4 |  |
| 3: A digest removed from the registry is marked no-longer-present with a timestamp; history and evidence remain | P0 | FULL | `control-plane/tests/onboarding.rs:79` a_removed_digest_is_marked_and_keeps_its_history_and_evidence (db-integration)<br>`control-plane/tests/onboarding.rs:159` a_deleted_repository_is_marked_at_the_end_of_the_run (db-integration)<br>`control-plane/tests/onboarding.rs:204` a_returned_digest_is_present_again (db-integration)<br>`control-plane/tests/onboarding.rs:245` the_sbom_job_of_a_removed_artifact_ends_without_syft (db-integration)<br>and 3 more | cluster 7 |  |

### Story 2.6: Package feed connections: npm and PyPI

| AC | Priority | Coverage | Tests (level) | Where the tests run | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: npm or PyPI feed is tested and saved with registry validation, envelope encryption and status handling | P0 | PARTIAL | `control-plane/tests/feeds.rs:34` a_basic_npm_feed_is_tested_sealed_and_saved (api)<br>`control-plane/tests/feed_runs.rs:58` an_archive_on_the_feeds_origin_gets_its_credentials (api)<br>`control-plane/tests/feed_runs.rs:98` a_feed_run_that_ends_missing_marks_nothing (api)<br>`control-plane/tests/feeds.rs:212` pypi_versions_are_fetched_checked_unpacked_and_scanned (api)<br>and 3 more | cluster 4, fast 3 | G9 |
| 2: In-scope versions become package artifacts; archive fetched, checksum-checked, safely unpacked, SBOM'd by Syft, scanned; no-lock-file caveat; Syft out | P0 | FULL | `control-plane/tests/feeds.rs:152` npm_versions_are_fetched_checked_unpacked_and_scanned (api)<br>`control-plane/tests/feeds.rs:212` pypi_versions_are_fetched_checked_unpacked_and_scanned (api)<br>`control-plane/tests/feed_runs.rs:24` an_archive_that_does_not_match_its_checksum_is_not_sbomd (api)<br>`control-plane/src/inventory/packages/archive/tests.rs:107` traversal_is_refused (unit)<br>and 9 more | cluster 3, document 1, fast 9 |  |
| 3: A newly published version is found by re-enumeration, SBOM'd and scanned with no trigger; one integration test per connector | P1 | FULL | `control-plane/tests/feed_onboarding.rs:80` a_published_npm_version_is_found_sbomd_and_scanned_without_a_trigger (api)<br>`control-plane/tests/feed_onboarding.rs:95` a_published_pypi_version_is_found_sbomd_and_scanned_without_a_trigger (api)<br>`control-plane/src/inventory/reenumerate/tests.rs:6` the_interval_defaults_to_15_min_and_refuses_zero (unit) | cluster 2, fast 1 |  |
| 4: Feeds register in one connector collection; the pipeline does not branch on ecosystem beyond the connector | P2 | PARTIAL | `control-plane/tests/feed_onboarding.rs:80` a_published_npm_version_is_found_sbomd_and_scanned_without_a_trigger (api)<br>`control-plane/tests/feed_onboarding.rs:95` a_published_pypi_version_is_found_sbomd_and_scanned_without_a_trigger (api) | cluster 2 | G10 |
| 5: Air-gapped mode: no default public feed endpoint; the admin must supply one | P1 | FULL | `control-plane/tests/feeds.rs:34` a_basic_npm_feed_is_tested_sealed_and_saved (api)<br>`web/src/routes/(app)/settings/connections/connections.test.ts:163` the feed URL has no default in air-gapped mode (unit)<br>`web/src/routes/(app)/settings/connections/connections.test.ts:224` a kind change follows the instance's air_gapped value (unit)<br>`control-plane/src/inventory/validate/tests.rs:104` feed_inputs_follow_their_ecosystem (unit) | cluster 1, fast 3 |  |

### Story 2.7: Package feed connections: Maven, Cargo and Go modules

| AC | Priority | Coverage | Tests (level) | Where the tests run | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: Maven, Cargo and Go feeds connect, validate and report status as npm/PyPI feeds do | P1 | FULL | `control-plane/tests/feed_kinds.rs:55` maven_cargo_and_go_feeds_are_tested_and_saved (api)<br>`control-plane/src/inventory/validate/tests.rs:251` maven_entries_follow_their_rules (unit)<br>`control-plane/src/inventory/validate/tests.rs:271` cargo_entries_follow_their_rules (unit)<br>`control-plane/src/inventory/validate/tests.rs:286` go_entries_follow_their_rules (unit)<br>and 3 more | cluster 1, fast 6 |  |
| 2: Maven/Cargo/Go versions become artifacts, are SBOM'd (JAR by `syft file:`) and scanned; one onboarding test per connector | P1 | FULL | `control-plane/tests/feed_kinds.rs:168` maven_versions_are_fetched_checked_and_scanned (api)<br>`control-plane/tests/feed_kinds.rs:237` cargo_versions_are_fetched_checked_and_scanned (api)<br>`control-plane/tests/feed_kinds.rs:284` go_versions_are_fetched_checked_and_scanned (api)<br>`control-plane/tests/feed_onboarding.rs:110` a_published_maven_version_is_found_sbomd_and_scanned_without_a_trigger (api)<br>and 9 more | cluster 6, fast 7 |  |
| 3: A known-vulnerable package version per ecosystem (five) produces the expected finding end to end | P1 | PARTIAL | `control-plane/tests/feed_findings.rs:54` each_ecosystem_finds_its_known_vulnerability (api) | cluster 1 | G11 |

### Story 2.8: OCI artifacts beyond container images

| AC | Priority | Coverage | Tests (level) | Where the tests run | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: Non-image OCI artifacts are recorded as `oci_artifact` with their media type through the existing connection | P1 | FULL | `control-plane/tests/oci_artifacts.rs:71` non_image_artifacts_are_recorded_with_their_media_type (api)<br>`control-plane/src/inventory/registry/media/tests.rs:50` each_manifest_form_gets_its_media_type (unit)<br>`control-plane/src/inventory/registry/media/tests.rs:159` a_body_that_is_no_manifest_has_no_media_type (unit)<br>`control-plane/src/inventory/registry/media/tests.rs:171` a_type_that_cannot_be_stored_counts_as_absent (unit)<br>and 2 more | cluster 1, fast 5 |  |
| 2: An OCI artifact Syft can catalogue is pulled, SBOM'd and scanned through the same pipeline | P1 | FULL | `control-plane/tests/oci_artifacts.rs:177` a_model_is_pulled_sbomd_and_scanned (api)<br>`control-plane/src/inventory/sbom/syft/tests.rs:127` a_model_is_pulled_from_oci_model_with_the_image_credentials (unit) | cluster 1, fast 1 |  |
| 3: A type Syft cannot catalogue appears as a coverage gap with its media type, never skipped or shown as clean | P0 | FULL | `control-plane/tests/oci_artifacts.rs:248` an_uncatalogued_type_is_unsupported_not_skipped (api)<br>`control-plane/tests/posture.rs:102` the_posture_counts_states_gaps_and_sources (api)<br>`web/src/routes/(app)/home.test.ts:129` %s shows each gap as a plain row that links to its cause, not to itsel (component)<br>`web/src/lib/posture/posture.test.ts:132` each gap sentence names the count and where, and ends unknown, not abs (unit)<br>and 1 more | cluster 2, fast 3 |  |

### Story 2.9: Home summary: checking, coverage and freshness

| AC | Priority | Coverage | Tests (level) | Where the tests run | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: GET /api/v1/posture returns fleet counts and the mandatory provenance block; contract test on provenance | P0 | FULL | `control-plane/tests/posture.rs:102` the_posture_counts_states_gaps_and_sources (api)<br>`mise-tasks/check/api.test.mjs:180` every answer-bearing operation declares the shared provenance block (contract)<br>`control-plane/src/posture/tests.rs:26` gaps_name_the_biggest_source_and_follow_the_state_order (unit)<br>`control-plane/src/posture/tests.rs:126` scans_on_an_older_db_give_one_caveat_and_the_current_db_is_listed (unit)<br>and 4 more | cluster 1, fast 7 |  |
| 2: Home with queued work: title, summary line, Last checked, Checking band, 10 s polling, Checked gauge, skeletons, polite status, reduced motion | P1 | FULL | `web/e2e/minute-29.spec.ts:109` install to a visibly checking Home and Software within the deadline (measured-run)<br>`web/e2e/home.spec.ts:82` while software waits its turn, Home shows the Checking band and asks a (e2e)<br>`web/e2e/home.spec.ts:92` with everything checked, Home asks one time and then waits (e2e)<br>`web/e2e/a11y.spec.ts:225` reduced motion turns every transition and the skeleton pulse off (e2e)<br>and 14 more | cluster 1, e2e 2, fast 12, local-e2e 2, perf-run 1 |  |
| 3: Coverage gaps appear as plain, non-dismissible gap rows on Home and Software ('Not checked yet N ... unknown, not absent') linked to their cause | P0 | PARTIAL | `web/e2e/minute-29.spec.ts:109` install to a visibly checking Home and Software within the deadline (measured-run)<br>`control-plane/tests/posture.rs:102` the_posture_counts_states_gaps_and_sources (api)<br>`web/src/routes/(app)/home.test.ts:129` %s shows each gap as a plain row that links to its cause, not to itsel (component)<br>`web/src/routes/(app)/software/software.test.ts:63` while software waits, the Checking band and the gap rows show above th (component)<br>and 3 more | cluster 1, fast 5, perf-run 1 | G12 |
| 4: Freshness strip: sources with ages, technical term in text-3, amber when stale, Sources link; uniformity claim with N = checked (O18) | P0 | FULL | `control-plane/tests/posture.rs:102` the_posture_counts_states_gaps_and_sources (api)<br>`web/src/routes/(app)/home.test.ts:158` a stale source turns amber with a dot and its age in words; the term i (component)<br>`web/src/routes/(app)/home.test.ts:187` the freshness strip lists each source with its age (component)<br>`web/src/routes/(app)/home.test.ts:64` Across all software shows Checked as a gauge with those waiting, and t (component)<br>and 8 more | cluster 1, document 1, fast 10 |  |
| 5: No sources connected: title and 'Connect a registry' with a copy-paste one-liner in a code block with Copy; no illustration | P2 | PARTIAL | `control-plane/tests/posture.rs:102` the_posture_counts_states_gaps_and_sources (api)<br>`web/src/routes/(app)/home.test.ts:196` the empty Home has the title and, for an admin, Connect a registry; no (component)<br>`web/src/routes/(app)/surfaces.test.ts:220` Home > the title equals the nav label, with one summary line and the t (component)<br>`web/src/routes/(app)/surfaces.test.ts:232` Home > an auditor gets the listed controls, an analyst and an admin al (component)<br>and 1 more | cluster 1, fast 4 | G13 |

### Story 2.10: Home: Needs attention and open issues by severity

| AC | Priority | Coverage | Tests (level) | Where the tests run | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: Q2 decision (issue sentence cut and source label) recorded in architecture.md and EXPERIENCE.md, approved before implementation | P2 | DOCUMENT | `_bmad-output/planning-artifacts/architecture.md:257` Issues and review → Issue sentence: Q2, decided 2026-12-07 (cut rule,  (document)<br>`_bmad-output/planning-artifacts/ux-designs/ux-Armoury-2026-11-06/EXPERIENCE.md:62` Home → Overview: Q2, decided 2026-12-07, Story 2.10 (sentence end rule (document)<br>`control-plane/src/posture/issues/sentence.rs:30` the_sentence_ends_at_the_first_stop_that_whitespace_or_the_end_follows (unit) | document 2, fast 1 |  |
| 2: Q4 decision (Negligible and Not rated yet markers) recorded in DESIGN.md Components → Severity, approved before implementation | P3 | DOCUMENT | `_bmad-output/planning-artifacts/ux-designs/ux-Armoury-2026-11-06/DESIGN.md:712` Components → Severity: Q4, confirmed 2026-12-07 (Story 2.10) (document)<br>`web/src/lib/design/SeverityMarker.test.ts:32` Negligible lights no bar and draws its unlit bars in slate-dot; the wo (component)<br>`web/src/lib/design/SeverityMarker.test.ts:40` Not rated yet draws four empty bars with a 1px dashed text-3 edge (component) | document 1, fast 2 |  |
| 3: Home list: Needs attention N rows, Open issues N summary rows, review line; rule computed on the server; sidebar Issues badge | P1 | PARTIAL | `web/e2e/home.spec.ts:128` a Needs attention row selects its issue: the detail and the URL follow (e2e)<br>`control-plane/tests/issues.rs:133` the_findings_list_groups_places_and_counts (api)<br>`web/src/routes/(app)/needs-attention.test.ts:65` the summary line counts what needs attention and what is not reviewed  (component)<br>`web/src/routes/(app)/needs-attention.test.ts:71` the first 10 rows: name and version, severity and where, places on the (component)<br>and 8 more | cluster 1, fast 10, local-e2e 1 | G14 |
| 4: Selected issue detail: Overview (sentence and source, severity marker, key ID, Found in, The fix, Review status); findings API groups with counts and  | P1 | FULL | `web/e2e/home.spec.ts:128` a Needs attention row selects its issue: the detail and the URL follow (e2e)<br>`control-plane/tests/issues.rs:133` the_findings_list_groups_places_and_counts (api)<br>`control-plane/tests/issues_trend.rs:19` the_trend_counts_issues_from_history (api)<br>`web/src/routes/(app)/needs-attention.test.ts:127` the Overview: one tab, the title, the sentence and its source, severit (component)<br>and 10 more | cluster 2, fast 11, local-e2e 1 |  |
| 5: Nothing needs attention over partial coverage: 'Nothing needs you today.' with the scope sentence, no Issues badge, lime action per EXPERIENCE | P0 | FULL | `web/e2e/home.spec.ts:92` with everything checked, Home asks one time and then waits (e2e)<br>`web/e2e/shell.spec.ts:59` the shell, Settings, the auditor view and sign-out (e2e)<br>`web/src/routes/(app)/needs-attention.test.ts:173` All clear: nothing needs you, scoped to what is checked; stats, severi (component)<br>`web/src/routes/(app)/needs-attention.test.ts:203` before anything is checked, the Story 2.9 line stands and no issue cou (component)<br>and 5 more | e2e 1, fast 7, local-e2e 1 |  |

### Story 2.11: Software list and software detail

| AC | Priority | Coverage | Tests (level) | Where the tests run | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: Software list: summary, standard rows, gap row, pager, Add software, Checking band and step text; no Deployed split; type and source in detail | P1 | PARTIAL | `web/e2e/software.spec.ts:176` the list selects a row by ?software= and opens its tabs (e2e)<br>`web/e2e/software.spec.ts:192` the pager pages forward and back, keeping its trail (e2e)<br>`control-plane/tests/software.rs:70` the_list_pages_states_steps_and_issue_counts (api)<br>`web/src/routes/(app)/software/software.test.ts:21` the list > the summary, the standard rows with one right column, and n (component)<br>and 11 more | cluster 1, document 1, fast 11, local-e2e 2 | G15 |
| 2: Detail via GET /api/v1/artifacts/{id} with provenance: tabs, Overview in UX-DR25 order, inline provenance, Where it runs placeholder | P1 | PARTIAL | `web/e2e/software.spec.ts:176` the list selects a row by ?software= and opens its tabs (e2e)<br>`control-plane/tests/software.rs:122` the_detail_has_packages_built_trend_trail_and_provenance (api)<br>`control-plane/tests/software_check.rs:71` check_again_requeues_and_records_who (api)<br>`mise-tasks/check/api.test.mjs:180` every answer-bearing operation declares the shared provenance block (contract)<br>and 6 more | cluster 2, document 1, fast 6, local-e2e 1 | G16 |
| 3: A failed SBOM or scan shows its reason and retry status in place of the Issues cell, never zero issues | P0 | FULL | `control-plane/tests/software.rs:305` a_failed_artifact_shows_its_reason_and_retry (api)<br>`control-plane/tests/software_check.rs:170` a_failed_recheck_shows_its_failure_and_waits (api)<br>`control-plane/tests/software.rs:70` the_list_pages_states_steps_and_issue_counts (api)<br>`web/src/routes/(app)/software/software.test.ts:135` the detail > a failed SBOM or scan shows its reason and retry in the I (component)<br>and 3 more | cluster 3, fast 4 |  |
| 4: Unreachable registry: error band, lime Try again, grey Add software, Open connection settings, amber "As of" rows, nothing removed | P1 | FULL | `web/e2e/software.spec.ts:240` an unreachable registry shows its band; a failed Try again shows the i (e2e)<br>`control-plane/tests/software_check.rs:234` try_again_makes_the_enumeration_due (api)<br>`control-plane/tests/enumeration_failures.rs:30` an_unreachable_registry_shows_error_last_success_and_next_retry (api)<br>`web/src/routes/(app)/software/software.test.ts:183` an unreachable registry > the band names it, since when, what it affec (component)<br>and 7 more | cluster 2, fast 8, local-e2e 1 |  |
| 5: Check again re-queues the SBOM and scan, shows step text, appends who and when to the ledger, inline error on failure; analyst minimum role, absent be | P0 | FULL | `web/e2e/software.spec.ts:225` Check again shows the inline error with Try again, then the step text (e2e)<br>`web/e2e/software.spec.ts:251` an auditor’s palette leaves out Check again (DW-62) (e2e)<br>`control-plane/tests/software_check.rs:71` check_again_requeues_and_records_who (api)<br>`control-plane/tests/software_check.rs:170` a_failed_recheck_shows_its_failure_and_waits (api)<br>and 8 more | cluster 2, document 1, fast 7, local-e2e 2 |  |

### Story 2.12: Prove minute 29: scripted install-to-posture run

| AC | Priority | Coverage | Tests (level) | Where the tests run | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: Scripted okteto deploy into a fresh namespace, timed customer steps, Home and Software visibly checking in under 30 min, no extra input, namespace del | P1 | FULL | `web/e2e/minute-29.spec.ts:109` install to a visibly checking Home and Software within the deadline (measured-run)<br>`perf/minute-29/record.md:24` four pass rows (lines 21-24): totals 2m 31s, 2m 26s, 2m 36s, 1m 51s wi (measured-run)<br>`mise-tasks/perf/minute-29.test.mjs:118` perf:minute-29 records pass, miss and fail rows, adds none on interrup (task)<br>`mise-tasks/cluster-context.test.mjs:303` VAL-15 cluster tasks require and pass an explicit Okteto and kube cont (task) | fast 2, perf-record 1, perf-run 1 |  |
| 2: Timing appended to a committed performance record; a miss is a blocking finding, never accepted | P1 | FULL | `perf/minute-29/record.md:21` committed record: rule, 'a miss is a blocking finding', four appended  (measured-run)<br>`mise-tasks/perf/minute-29.test.mjs:118` perf:minute-29 records pass, miss and fail rows, adds none on interrup (task) | fast 1, perf-record 1 |  |
| 3: Own mise task outside the default `mise run check`; reusable by Epic 3 for the agent install step | P2 | PARTIAL | `mise-tasks/check/check.test.mjs:43` check, check:fast and ci:cluster run their steps in order and stop at  (task)<br>`mise-tasks/perf/minute-29.test.mjs:118` perf:minute-29 records pass, miss and fail rows, adds none on interrup (task) | fast 2 | G17 |

### Story 2.13: Prove the scale anchor: initial-evaluation load test

| AC | Priority | Coverage | Tests (level) | Where the tests run | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: Scale-anchor fleet: throughput over at least 1 h after a 10-min warm-up, projected completion 18 h or less, per-SBOM Syft and Grype costs recorded | P1 | PARTIAL | `perf/scale-anchor/record.md:39` full run 2026-12-08T11:10Z, 300 × 10 + 30 bases (3,030): window 10m 00 (measured-run)<br>`mise-tasks/perf/scale-anchor.test.mjs:229` perf:scale-anchor records pass, miss, smoke and fail rows, adds none o (task)<br>`mise-tasks/perf/scale-anchor.test.mjs:45` scale-anchor measure computes percentiles, projection, estimate error, (unit)<br>`mise-tasks/perf/scale-anchor.test.mjs:111` scale-anchor advance follows the warm-up, a full window, the stop rule (unit)<br>and 1 more | fast 4, perf-record 1 | G18 |
| 2: Under that load: posture, findings (50 rows) and artifact list p95 at most 500 ms; Checking estimate at 10 % within ±25 % of actual | P1 | PARTIAL | `perf/scale-anchor/record.md:39` full run: p95 posture 280 ms, findings 242 ms, artifacts 172 ms (2,067 (measured-run)<br>`mise-tasks/perf/scale-anchor.test.mjs:45` scale-anchor measure computes percentiles, projection, estimate error, (unit)<br>`mise-tasks/perf/scale-anchor.test.mjs:111` scale-anchor advance follows the warm-up, a full window, the stop rule (unit) | fast 2, perf-record 1 | G19 |
| 3: Results in the committed performance record; any miss is a blocking finding with the R11 fallback evaluated | P1 | FULL | `perf/scale-anchor/record.md:39` committed full-run row 'miss: throughput, estimate' with its R11 line  (measured-run)<br>`mise-tasks/perf/scale-anchor.test.mjs:229` perf:scale-anchor records pass, miss, smoke and fail rows, adds none o (task)<br>`mise-tasks/perf/scale-anchor.test.mjs:45` scale-anchor measure computes percentiles, projection, estimate error, (unit)<br>`_bmad-output/implementation-artifacts/deferred-work.md:1019` DW-111: Initial evaluation misses the 18-hour gate at the scale anchor (document) | document 1, fast 2, perf-record 1 |  |
| 4: Own mise task outside `mise run check`; fixtures reusable by the Epic 4 (R2) and Epic 6 (R1) load tests | P2 | PARTIAL | `mise-tasks/check/check.test.mjs:43` check, check:fast and ci:cluster run their steps in order and stop at  (task)<br>`mise-tasks/perf/scale-anchor.test.mjs:229` perf:scale-anchor records pass, miss, smoke and fail rows, adds none o (task) | fast 2 | G20 |

## Gaps

### Criteria below FULL

| Gap | AC | Priority | What is not established | Risk | Ledger |
| --- | --- | --- | --- | --- | --- |
| G1 | 2.1 AC 6 | P0 | No test searches the ledger and the history for an `aws` or `google` secret, or for the password of a PyPI, Maven, Cargo or Go feed. The proof exists for a `basic` registry and a `basic` npm feed only. | low: one function builds the ledger payload from settings | DW-113 |
| G2 | 2.2 AC 1 | P0 | No test pins the cipher (AES-256-GCM) or shows one data key for each credential. The two tests that the AC names (moved ciphertext, rotation) exist. | low | DW-113 |
| G3 | 2.2 AC 3 | P1 | No test executes the 5-minute budget `Snooze` that keeps a large registry below the job timeout. | low | DW-82 (accepted) |
| G4 | 2.2 AC 4 | P0 | No test executes the last-attempt `Snooze` behind "no retry limit". The cap is reached after about 3.7 years of hourly retries. | low | DW-82 (accepted) |
| G5 | 2.3 AC 1 | P0 | "Syft runs only in the control plane; no SBOM produced elsewhere is used" has a review check only, no test and no contract guard. | low today; a later upload operation would pass every test | DW-113 |
| G6 | 2.3 AC 3 | P0 | No test drives a Syft timeout through the job to `sbom_failed` and a retry. The kill and the reason words have unit tests; the last-attempt `Snooze` has none. | low: the timeout and the exit share one failure path | DW-113, DW-82 |
| G7 | 2.4 AC 3 | P1 | "Every decision and its history stay attached when the key ID changes, and a test proves it." No decision exists before Story 5.3. The test proves the alias lookup and the history row only. | medium, for Story 5.3 | DW-113 (owner Story 5.3) |
| G8 | 2.4 AC 9 | P2 | No guard proves that no API operation or field overrides the scan configuration. The spec's review result is stale. | low | DW-113 |
| G9 | 2.6 AC 1 | P0 | No served test saves a PyPI feed with credentials. No component or e2e test renders the feed form. | low: the sealing code does not depend on the kind | DW-113 |
| G10 | 2.6 AC 4 | P2 | "The pipeline does not branch on ecosystem beyond the connector" has a manual `rg` only, and its recorded result is stale. | low | DW-113 |
| G11 | 2.7 AC 3 | P1 | For Cargo and Go the finding comes from a dependency of a seeded `app`. A published vulnerable version itself gets no finding. | **high: a product gap, the artifact reads as clean** | DW-100 |
| G12 | 2.9 AC 3 | P0 | For an unreachable registry the tests assert "Can’t be updated right now N … They show what we knew …". The AC text says "Not checked yet N … Their issues are unknown, not absent." The product changed by decision (DW-108); `epics.md` did not. | medium: the AC and the product disagree | DW-114 |
| G13 | 2.9 AC 5 | P2 | The copy-paste one-liner in a code block with Copy is not built. | medium | DW-107 (Story 3.2) |
| G14 | 2.10 AC 3 | P1 | The exploited, licence and reviewed branches of the Needs-attention rule have no test: the SQL holds constants until Epics 4, 5 and 7. No test renders the "Actively exploited" pill or a licence row. | medium, for Stories 4.3, 5.3 and 7.4 | DW-113 |
| G15 | 2.11 AC 1 | P1 | No Software test returns or renders the types `package`, `oci_artifact` or `filesystem`. The step text ("step 1 of 2") and row line 2 differ from the AC text by a recorded decision (EXPERIENCE.md). | low | DW-113, DW-114 |
| G16 | 2.11 AC 2 | P1 | No UI test asserts "Last checked", the mono fingerprint or the absence of a freshness strip. No UI test renders the Issues, Packages or Audit trail tab with rows. | low: the APIs behind the tabs have served tests | DW-113 |
| G17 | 2.12 AC 3 | P2 | "Reusable by Epic 3" is a design property with no test. Story 3.6 proves it by use. | low | none needed |
| G18 | 2.13 AC 1 | P1 | **The criterion is not met.** Projected completion is 34.6 h; the gate is 18 h. | **high, blocking** | DW-111 |
| G19 | 2.13 AC 2 | P1 | The estimate at 10 % is not measured. The read p95 covers the first 1.2 h only (3 % checked). | high, with G18 | DW-111, DW-109 |
| G20 | 2.13 AC 4 | P2 | "Fixtures reusable by the Epic 4 and Epic 6 load tests" is a design property with no test. Story 4.8 proves it by use. | low | none needed |

### Findings across stories

- **X1, three spec files are outside CI (new, DW-112, medium).** `okteto.yaml:85` lists the spec files of `ci:e2e` by
  name. `web/e2e/home.spec.ts` (Stories 2.9 and 2.10), `web/e2e/software.spec.ts` (Story 2.11) and
  `web/e2e/connections.spec.ts` (Story 2.2) are not in the list. The `e2e` job log of run 48049777039 shows 11 spec
  files and none of these three. The closes of Stories 2.2 and 2.9 to 2.11 recorded a green `e2e` job, but that job
  did not run their browser tests. Nine mapped tests are affected (Story 2.2 AC 1, 2.9 AC 2, 2.10 AC 3 to 5,
  2.11 AC 1, 2, 4 and 5). One clause depends on them alone: the inline error when Check again cannot start
  (Story 2.11 AC 5). Their latest result is the local run of this trace: 53 of 53 passed.
- **X2, the planning ACs have a standing approval only.** Story 2.4 AC 1 to 4 and Story 2.10 AC 1 and 2 say "approved
  by the user before implementation". The decisions (N1, N2, N3, N10, Q2, Q4) are in `architecture.md`,
  `EXPERIENCE.md` and `DESIGN.md`, under Daniel's standing approval for the unattended loop. See "For Daniel".
- **X3, seven of thirteen AC-to-test tables have errors.** Stories 2.1, 2.2, 2.3, 2.4, 2.6, 2.9 and 2.12. Every named
  test exists. The errors are stale paths, review checks listed as tests, rows that claim more than the test asserts,
  and tests that are missing from the table. The tables of Stories 2.5, 2.7, 2.8, 2.10, 2.11 and 2.13 are accurate.
  The JSON file lists each error. The trace did not edit the specs of closed stories.
- **X4, rejected evidence.** 26 entries (table rows or review checks) claim an AC and establish none of its clauses (for example a role test under
  an AC about verification). They are real tests of other rules. None of them hides a gap that the list above does not
  show.

### Weak spots in criteria that are FULL

- **2.1 AC 4:** the AC says that the history coverage test runs in `mise run check`. It runs in `check:test-db` and
  in the CI `cluster` job only (SD-21).
- **2.1 AC 7:** removal of the newest ledger entries still reports `intact` (DW-72, Story 9.7). The AC text does not
  name this case.
- **2.1 AC 8:** only the SQL function proves a superseding entry. No Rust caller can record a correction yet.
- **2.2 AC 2:** ECR and Artifact Registry are proven against stubs only (DW-81). No CI test fails when the default
  discovery mode changes.
- **2.2 AC 5:** `roles.rs` reads each role from the generated table. A contract change that lowers
  `createConnection` below admin fails no test.
- **2.3 AC 1 and 2.4 AC 5:** a static text check of the Dockerfile against `mise.lock` proves the pinned and
  checksum-verified Syft and Grype. No test builds the image.
- **2.4 AC 5, 7 and 8, 2.5 AC 1, 2.6 and 2.7:** most served tests use a fake Grype. Real Grype runs in
  `feed_findings.rs`.
- **2.8 AC 2:** a real Grype has no matcher for type `model`, so a model reads as clean (DW-96).
- **2.9 AC 1:** the provenance contract test selects operations by a tag list. `listFindings` and the operations with
  the `artifacts` tag are outside it.
- **2.12 AC 1:** only `perf:minute-29` runs the browser assertions of the install-to-posture run. The evidence is
  the four pass rows of the record.

## Recommendations

1. **Decide DW-111 through Correct Course, then run `mise run perf:scale-anchor` again to completion.** That run also
   measures the estimate gate and the full-data p95 (G18, G19, DW-109).
2. **Decide DW-100:** add the artifact's own package to a Cargo or Go SBOM, or record the limit through Correct Course
   and show it as a caveat (G11).
3. **Add the three spec files to the `ci:e2e` list in `okteto.yaml` (DW-112).** This is a one-line change.
4. **Close the P0 test gaps in one small test change (DW-113):** loop the credential search over each auth type and
   feed kind (G1), add a served PyPI feed with credentials (G9), add a contract guard that no operation takes an SBOM
   or a scan setting (G5, G8), and give `SYFT_TIMEOUT` a test seam (G6). G2 needs two unit tests.
5. **Align `epics.md` with the decided product through Correct Course (DW-114):** the unreachable-registry gap row
   (G12) and the Story 2.11 step text and row line 2 (G15).
6. **Carry G7 and G14 into the plans of Stories 4.3, 5.3 and 7.4.** Each story adds the test when its data exists.

## For Daniel

Source: `_bmad-output/implementation-artifacts/epic-2-unattended-decisions.md` (86 unattended decisions, 29 open
deferred entries, with the entries of this trace). Each line is one item that needs you.

### Decide before `main` moves

- **Trace gate FAIL.** `main` stays where it is. Fix the gaps, or record a waiver for each gap that you accept
  (`_bmad-output/test-artifacts/gate-waivers.md`), then run the trace again.
- **DW-111 (high, blocking):** initial evaluation projects 34.6 h at the scale anchor; the gate is 18 h. Choose the
  fix through Correct Course: the R11 Go matcher sidecar (about 6.6 h projected), more scan workers with a higher CPU
  limit, or a Grype mode that keeps the DB open. Story 2.13 closed with this miss open (unattended decision, D6).
- **DW-100 (high):** a Cargo crate or Go module version is not in its own SBOM, so its own vulnerabilities are not
  found. Decide: add the package to the SBOM, or record the limit through Correct Course.
- **DW-78 (low):** keep the forward-only evidence migrations 0004 to 0008, or fold 0007 and 0008 into 0004 and 0005.
  The fold is possible only before a release holds them, so it ends when `main` moves.
- **DW-81 (medium):** the ECR, Artifact Registry and Docker Hub provider APIs are proven against stubs only. The check
  needs your read-only credentials for each provider.
- **DW-112 (medium, new):** `home.spec.ts`, `software.spec.ts` and `connections.spec.ts` are not in `ci:e2e`.
  Approve the addition to `okteto.yaml`.
- **DW-113 (medium, new):** the P0 and P1 test gaps of this trace (G1, G2, G5 to G10, G14 to G16). Decide: one test
  change before `main`, or a waiver.
- **DW-114 (medium, new):** `epics.md` differs from the decided product for Story 2.9 AC 3 and Story 2.11 AC 1. A
  Correct Course updates the AC text.

### Confirm decisions that stood in for your approval

- **Story 2.4, N1, N2, N3 and N10** (alias source, alias storage, key ID changes, severity source): recorded in
  `architecture.md` ("Aliases, key ID and severity"). The ACs ask for your approval before implementation.
- **Story 2.10, Q2 and Q4** (the issue sentence cut and its source label; the Negligible and Not rated yet markers):
  recorded in `architecture.md`, `EXPERIENCE.md` and `DESIGN.md`. The ACs ask for your approval.
- **Story 2.9:** the place of the uniformity claim (O18), the gap and summary copy ("copy to confirm with UX"), and
  the deferral of the AC 5 one-liner to Story 3.2 (DW-107).
- **Story 2.11:** Check again needs the analyst role (O4); Open items 15, 18, 28 and 32; the two-step text; row
  line 2; the new copy of the unreachable-registry gap row (DW-108).
- **Story 2.5, DW-94 (low):** a listed repository that answers 404 keeps its artifacts present. A change needs a
  Correct Course on AC 3.
- **Story 2.5 close:** the close stage changed production code to fix DW-90: the application pool size and a 10 s
  acquire timeout (`postgres/mod.rs`).
- **Story 2.3:** review fix G1 touched the frozen Argv rule (read the manifest, then pick the platform).
- **Story 2.1:** the answers to Open Questions 1 to 3 (auditor `GET /api/v1/health`, `armoury store-check`, "volume
  size not readable" in air-gapped mode); removal of the newest ledger entries still verifies `intact` (DW-72,
  deferred to Story 9.7).
- **Stories 2.12 and 2.13:** the measured runs use an in-namespace seeded registry and default chart values; the
  image build is outside the timed install; the fleet is 300 repositories × 10 tags on 30 real bases.
- **Story 2.13 review model:** the Build review layers ran on the session model, because
  `anthropic/claude-fable-5-2` answered HTTP 429. No code review on the review model read that story.

### Other open items that you own

- **DW-88 (medium):** nothing prunes the ARC runner cache volume. It fills again over time.
- **DW-97 (medium, unverified):** npm scope paging over search can miss a reordered name. Decide if the check on
  `registry.npmjs.org` is needed.

### No action needed

- The other unattended decisions are routine: scope checks, plan approvals at CHECKPOINT 1, workflow modes, review
  triage, and pushes after an infrastructure failure. The decision report lists each one.
- The other open deferred entries have a story or a file as owner: DW-72, 73, 76, 79, 80, 84, 86, 89, 91, 93, 95, 96,
  99, 102, 104, 105, 106, 107 and 109. DW-95 (medium: a feed that needs a bearer token cannot connect) and DW-107
  (medium: no one-liner on empty Home) are the two to know.
- Linear: the task issues T1 to T8 of Story 2.13 are not published (free issue limit).

## Unattended decisions of this stage

- Unattended: Create mode taken at the trace menu (the first option).
- Unattended: the gate decision is FAIL by the deterministic rules. No waiver is applied; a waiver is Daniel's.
- Unattended: the new findings went to the ledger as DW-112, DW-113 and DW-114, and into the decision report. The
  trace changed no code, no test and no spec table.
- Unattended: `develop` is pushed one time with this report (jj-vcs.md "Epic end", step 1). The commands for `main`
  and the tag are not shown, because the gate decision is FAIL.
- Epic end push (recorded after it): `jj push --bookmark develop` moved `develop` from `04b2cb38832d` to
  `aed09a1556a0`. CI run 48063676614 is green, `ci-gate` with CodeQL:
  https://github.com/Infantry-Cloud/Armoury/actions/runs/48063676614. Linear: INF-14 is In Review (note
  `in-review:04b2cb38`).

## Next Actions

1. Daniel reads "For Daniel" and decides DW-111 and DW-100.
2. A fix change closes DW-112 and DW-113; a Correct Course closes DW-114.
3. `mise run perf:scale-anchor` runs again to completion after the DW-111 fix.
4. `bmad-testarch-trace` runs again for Epic 2. On PASS or CONCERNS with a green `ci-gate`, the epic end shows the
   commands for `main` and the tag.

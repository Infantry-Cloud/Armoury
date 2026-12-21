---
stepsCompleted: ['step-01-load-context', 'step-02-discover-tests', 'step-03-map-criteria', 'step-04-analyze-gaps', 'step-05-gate-decision']
lastStep: 'step-05-gate-decision'
lastSaved: '2026-12-21'
workflowType: 'testarch-trace'
gateType: 'epic'
gateDecision: 'FAIL'
coverageBasis: 'acceptance_criteria'
oracleConfidence: 'high'
oracleResolutionMode: 'formal_requirements'
oracleSources: ['_bmad-output/planning-artifacts/epics.md#epic-4', '_bmad-output/implementation-artifacts/spec-4-*.md']
externalPointerStatus: 'not_used'
collectionMode: 'contract_static'
inputDocuments:
  - '_bmad-output/planning-artifacts/epics.md'
  - '_bmad-output/implementation-artifacts/spec-4-1 to spec-4-13 (AC-to-test tables)'
  - '_bmad-output/implementation-artifacts/epic-4-unattended-decisions.md'
  - '_bmad-output/implementation-artifacts/deferred-work.md'
  - 'perf/reeval/record.md'
---

# Traceability Report: Epic 4 (Fresh, enriched findings, connected or air-gapped)

- **Target:** Epic 4, Stories 4.1 to 4.13, 66 acceptance criteria (ACs) from `epics.md`
- **Date:** 2026-12-21
- **Evaluator:** TEA trace workflow (`bmad-testarch-trace`), unattended loop run
- **Code under trace:** `abe580167f31` (`develop`, the last commit that changes code or tests; its tree equals
  `75e2c962fc59`). The later changes hold documents only.
- **Machine-readable matrix:** `epic-4-trace.json` (each AC with its priority, coverage, main tests, gaps, weak spots,
  and the errors of each spec table)

## Gate Decision: FAIL

The decision rules of the workflow are deterministic. Two rules fail.

| Rule | Required | Actual | Result |
| --- | --- | --- | --- |
| 1. P0 criteria with FULL coverage | 100 % | 90 % (28 of 31) | NOT MET |
| 2. All criteria with FULL coverage | 80 % or more | 82 % (54 of 66) | MET |
| 3. P1 criteria with FULL coverage | 80 % or more (90 % for PASS) | 67 % (16 of 24) | NOT MET |
| No criterion without a test | 0 with NONE | 0 with NONE | MET |
| Latest CI `ci-gate` | green | green (run 50696758793) | MET |

`main` does not move on this result. This report shows no commands for `main` or the tag. Only Daniel can change that:
he fixes the gaps, or he records a waiver for each gap that he accepts.

**The decision does not depend on a judgement call.** Rule 3 fails on eight P1 criteria, and each one has hard
evidence:

1. **A product gate is missed (Story 4.8 AC 1 and AC 3, DW-181, high, blocking).** Re-evaluation of the 3,030-image
   fleet after a 7-day feed delta projects 4.3 h and 18.6 h online and 20.5 h by bundle. The bound is one hour (NFR5).
   Story 4.8 AC 4 calls a miss a blocking finding. Three later stories closed with it open; this gate is the first
   place that holds it.
2. **A known defect breaks two primary journeys on some days (Story 4.4 AC 2 and Story 4.5 AC 2, DW-178, high).**
   The CVE List baseline URL is wrong when a release holds the file of the day before. Then a connected first load
   fails, and `armoury bundle create` fails whole, which stops each air-gapped bundle. CI cannot see it, because the
   stub and the unit test hold the same URL rule.
3. **OSV findings are narrower than their AC and not measured (Story 4.13 AC 2 and AC 4, DW-191, DW-194).** Only npm,
   PyPI, Go and crates.io packages get findings. No test makes a finding from a bundle. The one-hour bound of the
   OSV pass has no scale measure.
4. **Two UI criteria name surfaces that do not have the feature (Story 4.3 AC 3 and Story 4.4 AC 4, DW-193).** The
   pill, the KEV tag and the technical-details block are only on Home's issue overview. Issues is empty until Epic 5.

Rule 1 fails on three P0 criteria. These three are judgement calls, and the report gives them to Daniel:

- **Story 4.2 AC 2 (UNIT-ONLY, DW-144):** the equivalence test is a model. The trace rates the AC P0, because an SBOM
  that the selection misses reads as evaluated on the new DB. If Daniel rates it P1, P0 is 93 % and P1 is 64 %.
- **Story 4.11 AC 3 (PARTIAL, DW-170):** the chart generates the signing key, not the control plane. Each other
  clause is met and tested.
- **Story 4.10 AC 3 (PARTIAL, DW-192):** the registry credential goes to cosign in a per-call Docker config file, not
  in the environment. The behaviour is tested and `architecture.md` decides it; the AC words are old.

If Daniel accepts the last two deviations through Correct Course and rates Story 4.2 AC 2 as covered, P0 is 100 %.
The gate stays FAIL on rule 3 until P1 is 80 % or more, which needs four of the eight P1 gaps closed.

Each AC has one real test or more, and each mapped test passed in CI. No mapped test is skipped, ignored or marked
`.only`.

## Coverage Summary

| Priority | Criteria | FULL | Coverage | Status |
| --- | --- | --- | --- | --- |
| P0 | 31 | 28 | 90 % | FAIL (100 % required) |
| P1 | 24 | 16 | 67 % | FAIL (80 % minimum) |
| P2 | 11 | 10 | 91 % | information |
| P3 | 0 | 0 | n/a | n/a |
| **Total** | **66** | **54** | **82 %** | **PASS (80 % minimum)** |

- PARTIAL: 11 criteria. UNIT-ONLY: 1 criterion. NONE: 0 criteria.
- DOCUMENT: 6 planning criteria (the first AC of Stories 4.4, 4.5, 4.9, 4.10, 4.11 and 4.13) ask for a recorded and
  approved decision. `architecture.md` holds each decision. Each approval is Daniel's standing approval for the
  unattended loop, not a named approval (see "For Daniel"). The table counts them as FULL.
- Priorities: P0 is authentication, authorisation, signing, credentials, tamper evidence, data loss, fail-closed
  activation, no outbound request in air-gapped mode, no private data sent outside, and the rule that a gap or stale
  data never shows as clean. P1 is the primary journey of a story. P2 is secondary behaviour, documents and settings.
- Mapped tests in the matrix: 230 references (the main tests of each AC). 204 of them name a test in a CI job; a script
  checked each one against its source file and the job log of run 50696758793.

## Method

1. The oracle is the ACs of Epic 4 in `epics.md` (formal requirements, high confidence). One AC is one
   Given/When/Then block with its And clauses.
2. The `## AC-to-test` table of each spec was the starting point. Eight fresh-context reviewers on the review model
   `anthropic/claude-fable-5-2` read each named test and each AC clause, searched for tests that the tables do not
   list, and confirmed each test in the CI job logs. All eight completed.
3. FULL means that tests (or the document that the AC asks for) establish each clause. PARTIAL means that one clause
   or more has no test, or that the AC as worded is not met. UNIT-ONLY means that only a unit test exists and the AC
   states behaviour that it cannot reach.
4. The trace changed no code, no test and no spec table. CI results come from the job logs of run 50696758793.
5. The trace checked the main findings itself: the model test of Story 4.2 AC 2 (`reeval/tests/mod.rs:104`), the
   chart-generated key (`charts/armoury/charts/control-plane/templates/signing-key-secret.yaml`), the Docker config
   of cosign (`inventory/signatures/cosign.rs:30-36`), the baseline URL (`enrichment/cve.rs:114`), the three full rows
   of `perf/reeval/record.md`, the bound of `osv_passes.rs:114`, and the one use of `TechnicalDetails.svelte`.

## Latest Test Results

| Where | Run | Commit | Result |
| --- | --- | --- | --- |
| CI `fast` | 50696758793, attempt 1 | `abe580167f31` | success: nextest 474 of 474, Vitest 627 of 627 in 50 files, task and chart tests 128 of 128 |
| CI `cluster` | 50696758793 | `abe580167f31` | success: nextest `ci-db` 295 of 295 in 4,137 s (261 slow), 0 skipped; `ci:cluster: all steps passed` |
| CI `codeql` | 50696758793 | `abe580167f31` | success |
| CI `e2e` | 50696758793 | `abe580167f31` | success: 61 of 61 (14 spec files), durability 1 of 1, air gap 3 of 3 |
| CI `ci-gate` | 50696758793 | `abe580167f31` | success (2026-12-21T01:08:37Z) |
| CI, epic end push | 50709381868, attempt 2 | `601a67fad4e3` (this report) | success after one rerun of the failed job: `fast`, `codeql`, `cluster` (295 of 295 in 3,913 s), `e2e` (61 of 61, durability 1 of 1, air gap 3 of 3) and `ci-gate`. Attempt 1: `e2e` failed on a time bound of `airgap.spec.ts:111` (DW-195). Recorded after the push |
| Local `mise run e2e` | 2026-12-21, this trace | dev deployment (`/readyz` 200) | 58 of 58 in 11.6 min |
| `mise run perf:reeval` | `perf/reeval/record.md`, 3 full rows (2026-12-19, 2026-12-20) | `d83f8756cf2b`, `b87ad0d689d5` | **miss** in each row (DW-181); not run again by this trace |

CI run: https://github.com/Infantry-Cloud/Armoury/actions/runs/50696758793

Each Playwright spec file except `minute-29.spec.ts` is in the `ci:e2e` lists (`okteto.yaml`). `perf:reeval` and
`perf:minute-29` never run in CI, by design. No `perf:reeval` row has the Story 4.13 code.

**Dev deployment check (this trace).** `/readyz` answered 200. The 363 files of `control-plane/src`,
`control-plane/migrations`, `control-plane/Cargo.toml`, `Cargo.lock` and `web/build` in the dev container have the same
SHA-256 as the local files. The dev binary was built at 23:23:12 UTC on 2026-12-20, after the last source edit
(23:22:53 UTC). Signed in as the bootstrap admin:

- `GET /api/v1/feeds`: `osv_mode: ids`, `air_gapped: false`, six feeds (`vulnerability_db` 10 versions, `kev`, `epss`,
  `cve_list`, `osv`, `end_of_life`), each with a `last_success` and no `last_failure`.
- `GET /api/v1/posture`: seven sources in `provenance.sources`, six `freshness` entries, none stale; 474 in scope,
  403 scanned.
- `GET /api/v1/evidence/verification`: `intact`, 5,977 entries, `latest_checkpoint` at `seq` 5962,
  `uncovered_entries` 15.
- `GET /api/v1/signature-policy`: version 18, no signers; an image detail answers `signature: {state: no_policy}`.
- `GET /api/v1/findings`: an issue with `kev`, `epss`, two `cvss` entries, `cna` and `osv` details, each with its
  version and `retrieved_at`; `sources: ["grype_db"]`.
- `GET /api/v1/artifacts/{id}` of `stefanprodan/podinfo:4.0.0`: `packages` with `past_end_of_life: 2` and
  `no_end_of_life_data: 88`; `/packages` rows carry `end_of_life` with `status`, the snapshot `version` and
  `retrieved_at`.

The dev instance runs `ids` mode, so it has no OSV finding. A DB update of the dev instance was not forced.

## Traceability Matrix

"Where" names the CI job of run 50696758793 (all green): `fast`, `cluster` or `e2e`. `perf-record` is a committed row
of `perf/reeval/record.md`, `document` a planning artifact. Paths are short: `x.rs:N` without a folder is
`control-plane/tests/`, a path that starts with a module name is `control-plane/src/`, `routes/` and `lib/` are
`web/src/`, `*.test.mjs` is `mise-tasks/`. The JSON file has the full paths.

### Story 4.1: Scheduled vulnerability database updates with versioned history

| AC | Priority | Coverage | Main tests | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: Scheduled download (6 h, Helm value), checksum and schema check, atomic activation; each version stored and in the ledger | P1 | FULL | `scan_feeds.rs:21` a_connected_start_fetches_the_db_into_its_version_folder; `feed_updates.rs:92` the_schedule_activates_a_newer_db_and_keeps_the_previous; `feeds/tests.rs:103` a_listing_is_checked_before_any_download; `feeds/tests.rs:146` the_imported_db_must_be_the_listed_one; `chart-sbom.test.mjs:62` the Grype DB listing is checked at the update interval | cluster, fast |  |
| 2: A failed download or a failed validation keeps the previous version, reports the feed stale with the reason, and activates nothing partial | P0 | FULL | `feed_updates.rs:175` a_db_that_fails_validation_is_never_activated; `posture/freshness/tests.rs:31` a_failed_update_makes_the_vulnerability_data_stale_with_its_reason; `posture/tests.rs:242` a_failed_update_gives_one_plain_caveat_in_freshness_and_caveats; `feeds/tests.rs:50` staging_folders_are_removed_at_open | cluster, fast |  |
| 3: Air-gapped: no outbound request; only a bundle import changes the database | P0 | FULL | `scan_feeds.rs:116` an_air_gapped_start_without_a_db_reports_it_and_runs_no_grype; `airgap.spec.ts:111` air-gapped control plane makes no outbound connections @VAL-13; `bundle_import.rs:38` an_admin_import_activates_every_component_together | cluster, e2e |  |
| 4: Retention keeps the current and the previous version | P2 | FULL | `feeds/tests.rs:162` retention_keeps_the_current_and_previous_versions; `feed_updates.rs:92` the_schedule_activates_a_newer_db_and_keeps_the_previous; `chart-sbom.test.mjs:46` the Grype DB lives in the feeds emptyDir | fast, cluster |  |

### Story 4.2: Feed-delta re-evaluation of stored SBOMs

| AC | Priority | Coverage | Main tests | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: Delta through `grype db diff` and `tools`, selection through the package index, re-match of the subset; no SQLite read, no pull, no new SBOM | P1 | FULL | `reeval_runs.rs:27` a_new_db_rescans_only_the_software_its_delta_names; `reeval/delta/tests.rs:13` the_diff_gives_package_keys_and_record_ids; `reeval/delta/tests.rs:60` a_real_diff_gives_every_ecosystem_its_keys; `inventory/sbom/keys/tests.rs:13` keys_cover_the_names_grype_matches_on; `perf/reeval/record.md:61` row 2026-12-18T19:46Z (bundle smoke): real diff, subset 46 of 50 | cluster, fast, perf-record |  |
| 2: Delta re-evaluation and a full rescan give identical findings (equivalence test) | P0 | UNIT-ONLY | `reeval/tests/mod.rs:135` delta_and_full_rescan_give_the_same_findings | fast | G1 |
| 3: New time and version, added findings, resolved-by-feed with the version, each change in the ledger, no history version for unaffected findings, one run entry | P1 | FULL | `reeval_runs.rs:132` a_dropped_finding_is_resolved_by_the_new_version; `reeval_runs.rs:217` unaffected_software_reads_the_run_without_a_history_version; `reeval_view.rs:21` each_scan_reads_its_own_or_the_runs_evaluation; `reeval_fallbacks.rs:158` a_failed_rescan_is_counted_and_an_unindexed_sbom_is_selected | cluster |  |
| 4: A newer version during a run: work is coalesced and the backlog is shown, never hidden | P0 | FULL | `reeval_coalesce.rs:15` a_newer_db_supersedes_a_waiting_run; `posture/tests.rs:220` a_waiting_run_keeps_checking_active; `routes/(app)/home.test.ts:74` a re-evaluation keeps the band up with its own words, never hidden | cluster, fast |  |
| 5: Software detail, Exposure answers and posture provenance show the evaluation inline, with no rescan | P2 | PARTIAL | `routes/(app)/software/software-detail.test.ts:158` Story 4.2: after a re-evaluation, how we know names the new DB and when it was checked; `reeval_runs.rs:217` unaffected_software_reads_the_run_without_a_history_version; `reeval_view.rs:21` each_scan_reads_its_own_or_the_runs_evaluation | fast, cluster | G12 |

### Story 4.3: KEV and EPSS enrichment with source attribution

| AC | Priority | Coverage | Main tests | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: Scheduled fetch of KEV and EPSS, validation, snapshots with source, version and retrieved_at, ledger entries | P1 | FULL | `enrichment_updates.rs:126` kev_and_epss_snapshots_are_stored_attributed_and_ledgered; `enrichment_updates.rs:250` an_older_document_never_replaces_the_current_snapshot; `enrichment/kev/tests.rs:51` a_catalogue_that_fails_any_check_is_refused_whole; `enrichment/epss/tests.rs:48` scores_that_fail_any_check_are_refused_whole; `chart-sbom.test.mjs:74` KEV and EPSS are fetched at the enrichment interval | cluster, fast |  |
| 2: A new snapshot re-joins findings on any alias without a re-match; each datum has its source and time | P1 | FULL | `enrichment_issues.rs:119` a_new_snapshot_rejoins_issues_by_any_alias_without_a_scan; `enrichment_issues.rs:224` a_kev_listed_issue_below_critical_needs_attention | cluster |  |
| 3: A KEV-listed issue on Home, Issues and Software detail: the clay marker, the pill with the KEV tag, the technical-details block; EPSS never a rating | P1 | PARTIAL | `routes/(app)/needs-attention.test.ts:99` an exploited issue says "Actively exploited" in its row; `routes/(app)/needs-attention.test.ts:213` a KEV-listed issue: the pill with a grey KEV tag, and the technical details with every source (Story 4.3); `routes/(app)/software/software-detail.test.ts:205` Issues: a KEV-listed issue says Actively exploited in clay with the pulse icon, never shrunk (Story 4.3); `lib/design/TechnicalDetails.test.ts:34` every datum carries its source and retrieval day; the raw EPSS value names its CVE alias | fast | G10 |
| 4: A fetch or validation failure keeps the previous snapshot and reports the source stale; nothing partial | P0 | FULL | `enrichment_failures.rs:27` a_failed_or_invalid_fetch_keeps_the_previous_snapshot_and_is_stale; `posture/freshness/tests.rs:50` an_enrichment_source_is_stale_without_a_snapshot_after_a_failure_or_48_hours_or_7_days_air_gapped; `posture/enrichment_tests.rs:109` a_failed_check_gives_a_plain_caveat_and_keeps_its_reason_apart | cluster, fast |  |
| 5: Air-gapped: no outbound request; enrichment arrives only by bundle | P0 | FULL | `enrichment_failures.rs:179` air_gapped_makes_no_enrichment_request; `airgap.spec.ts:111` air-gapped control plane makes no outbound connections @VAL-13; `bundle_import.rs:38` an_admin_import_activates_every_component_together | cluster, e2e |  |

### Story 4.4: OSV and CNA record enrichment

| AC | Priority | Coverage | Main tests | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: Q2 (the description of the issue sentence) recorded in `architecture.md` and approved | P2 | DOCUMENT | `architecture.md:309` "Q2 precedence (decided 2026-12-12 ...)": CNA, then Grype DB, then OSV; `spec-4-4` Change Log: "Unattended: plan approved" | document |  |
| 2: CVE List v5 baseline and daily deltas as versioned snapshots; OSV in a configured mode; both join on any alias | P1 | PARTIAL | `enrichment_records.rs:111` a_cve_baseline_then_daily_deltas_are_stored_attributed_and_ledgered; `enrichment_catch_up.rs:23` two_deltas_catch_up_in_order_and_a_bad_delta_writes_nothing; `enrichment_osv.rs:78` osv_fleet_scope_asks_for_sbom_packages_and_finding_aliases; `enrichment_osv.rs:209` osv_full_mirror_stores_every_record; `enrichment_record_issues.rs:55` cna_and_osv_join_on_any_alias_and_keep_their_own_labels | cluster | G6 |
| 3: Each value shows with its own source label; no source overwrites another | P1 | FULL | `enrichment_record_issues.rs:55` cna_and_osv_join_on_any_alias_and_keep_their_own_labels; `lib/design/TechnicalDetails.test.ts:34` every datum carries its source and retrieval day; the raw EPSS value names its CVE alias; `routes/(app)/needs-attention.test.ts:173` the Overview: one tab, the title, the sentence and its source, severity and the facts | cluster, fast |  |
| 4: Software detail and the Issues detail: the block lists each source with its time; the strip has an entry for each enrichment source | P1 | PARTIAL | `lib/design/TechnicalDetails.test.ts:34` every datum carries its source and retrieval day; the raw EPSS value names its CVE alias; `lib/posture/posture.test.ts:203` the strip draws each enrichment source in plain words with its term small (Stories 4.3, 4.4); `routes/(app)/home.test.ts:180` a stale source turns amber with a dot and its age in words; the term is small in text-3; `posture.rs:105` the_posture_counts_states_gaps_and_sources | fast, cluster | G11 |
| 5: A later correction is a superseding version | P1 | FULL | `enrichment_records.rs:219` a_corrected_record_supersedes_and_keeps_its_history; `enrichment_osv_refetch.rs:18` a_fleet_record_not_fetched_for_7_days_is_fetched_again_and_superseded | cluster |  |

### Story 4.5: Offline feed bundle format and creation

| AC | Priority | Coverage | Main tests | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: Bundle format recorded as an `architecture.md` amendment and approved | P2 | DOCUMENT | `architecture.md:335` "Offline feed bundles (ARCH20, decided 2026-12-12, Story 4.5)" items 1-8; `spec-4-5` Change Log: "Unattended: plan approved" | document |  |
| 2: `bundle create` writes one archive with every feed and a manifest; CVE List as deltas on a base; OSV in the configured mode; a small fleet bundle | P1 | PARTIAL | `bundle_create.rs:57` a_fleet_bundle_holds_every_feed_with_its_manifest; `bundle_create.rs:338` a_current_base_carries_no_cve_list_file; `bundle_create_plans.rs:74` a_scope_without_a_base_gets_a_baseline; `bundle_create_plans.rs:137` a_full_mode_scope_carries_the_mirror_and_the_deltas; `bundle_create_refusals.rs:38` a_failed_source_leaves_no_bundle | fast | G7 |
| 3: The scope manifest lists IDs and package coordinates only, and `create` uses it | P0 | FULL | `bundle_scope.rs:73` the_scope_lists_only_vulnerability_ids_and_package_coordinates; `bundle_create.rs:215` fleet_osv_asks_only_for_the_scope; `bundle_create_preconditions.rs:41` a_bad_scope_is_refused_before_any_download; `feeds/bundle/tests/scope.rs:33` a_scope_that_breaks_a_rule_is_refused | cluster, fast |  |
| 4: The manifest is signed with cosign and the offline command is printed; the `signing` module; the pinned cosign in the image | P0 | FULL | `bundle_signing.rs:53` the_manifest_is_signed_and_the_printed_command_verifies; `bundle_signing.rs:126` the_key_password_reaches_cosign_only_through_its_environment; `bundle_signing.rs:233` the_image_and_the_gate_pin_the_same_cosign; `bundle_operator.rs:46` relative_key_paths_sign_and_the_printed_command_verifies; `perf/reeval/record.md:61` bundle smoke row: `bundle create` of the built image, then the import | fast, perf-record |  |
| 5: Any changed byte fails verification | P0 | FULL | `bundle_verify.rs:85` any_changed_byte_fails_verification; `bundle_verify.rs:115` another_key_fails; `bundle_verify_tar.rs:18` an_added_removed_or_repeated_entry_fails; `bundle_verify_tar.rs:81` a_changed_header_padding_or_end_fails; `feeds/bundle/tests/tar.rs:44` a_change_to_any_byte_that_is_not_entry_data_is_refused | fast |  |

### Story 4.11: Signed ledger checkpoints (high risk)

| AC | Priority | Coverage | Main tests | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: The three decisions recorded in `architecture.md` (Retention) and approved | P2 | DOCUMENT | `architecture.md:258` Retention item 2 "Decisions (Story 4.11, 2026-12-13)"; `spec-4-11` Change Log 2026-12-13: "Unattended: plan approved" | document |  |
| 2: A daily checkpoint by default; the interval is a Helm value | P2 | FULL | `chart-signing.test.mjs:93` the checkpoint interval is 24h unless the value sets another; `evidence/checkpoint/tests.rs:27` the_interval_is_daily_unless_set_and_never_zero; `ledger_checkpoints.rs:205` a_checkpoint_follows_each_interval_and_skips_an_idle_ledger | fast, cluster |  |
| 3: The operator key from the Secret, or a generated key in a named Secret; each public key in the ledger; the private key never leaks | P0 | PARTIAL | `ledger_checkpoint_key.rs:101` an_operator_cosign_key_signs_the_checkpoints; `ledger_checkpoint_key.rs:52` each_public_key_in_use_is_appended_once; `ledger_checkpoint_secrecy.rs:21` the_private_key_never_reaches_the_database_the_api_or_the_logs; `chart-signing.test.mjs:34` the chart generates and keeps a P-256 key unless an existing Secret is set; `airgap.spec.ts:159` the redeploy keeps the signing key, so the ledger and its checkpoints verify | cluster, fast, e2e | G2 |
| 4: A signed checkpoint entry, the same bytes outside the database and never overwritten; a signing failure keeps the previous one, shows in health and is retried | P0 | FULL | `ledger_checkpoints.rs:62` a_checkpoint_seals_the_head_and_is_kept_outside_the_database; `ledger_checkpoint_failures.rs:50` a_signing_failure_keeps_the_previous_checkpoint_and_is_retried; `ledger_checkpoint_failures.rs:250` an_outside_checkpoint_is_never_overwritten; `ledger_checkpoint_failures.rs:139` a_failed_outside_write_is_written_from_the_ledger; `blob/once.rs:117` a_write_once_put_never_replaces_and_accepts_the_same_bytes | cluster, fast |  |
| 5: Verification checks each checkpoint signature and position with keys from outside the database; a recompute, a removed tail and another key are reported | P0 | FULL | `ledger_checkpoint_tamper.rs:43` a_full_recompute_fails_at_the_first_checkpoint_after_the_change; `ledger_checkpoint_tamper.rs:100` a_removed_tail_ends_before_the_newest_outside_checkpoint; `ledger_checkpoint_tamper.rs:133` a_checkpoint_signed_with_another_key_is_refused; `ledger_checkpoint_tamper.rs:279` an_older_checkpoint_appended_again_is_refused; `ledger_checkpoint_trust.rs:76` an_unreadable_object_store_never_reports_intact | cluster |  |
| 6: The verification answer names the latest checkpoint, its time and the uncovered entries; the README has the offline command and the limits | P1 | FULL | `ledger_checkpoints.rs:254` the_verification_names_the_latest_checkpoint_and_the_uncovered_entries; `chart-signing.test.mjs:105` the README gives the offline verification command and states the limits; `airgap.spec.ts:159` the redeploy keeps the signing key, so the ledger and its checkpoints verify | cluster, fast, e2e |  |

### Story 4.12: OSV without package names by default

| AC | Priority | Coverage | Main tests | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: Mode unset or `ids`: only `GET /v1/vulns/{id}` for in-scope aliases; no package name, version or purl is sent | P0 | FULL | `enrichment_osv_privacy.rs:100` by_default_osv_is_asked_by_vulnerability_id_only; `enrichment_record_issues.rs:55` cna_and_osv_join_on_any_alias_and_keep_their_own_labels; `enrichment/schedule.rs:181` the_osv_mode_is_ids_unless_fleet_or_full_and_nothing_else | cluster, fast |  |
| 2: `fleet` mode sends no package of the exclusion list; the log gives a count only; a bad entry refuses the start | P0 | FULL | `enrichment_osv_privacy.rs:137` fleet_mode_leaves_out_the_exclusion_list; `feed_settings.rs:10` a_bad_setting_refuses_to_start; `enrichment/osv/exclude.rs:136` an_entry_that_is_not_a_purl_prefix_is_refused_by_name; `enrichment/osv/exclude.rs:170` a_prefix_matches_decoded_and_without_ascii_case | cluster, fast |  |
| 3: `bundle scope`: no package in `ids` mode, no excluded package in `fleet` mode; `create`, `verify` and the manifest accept `ids` | P0 | FULL | `bundle_scope_privacy.rs:54` the_scope_holds_no_excluded_package_and_ids_mode_no_package; `bundle_create_plans.rs:199` an_ids_scope_carries_the_records_of_its_ids; `feeds/bundle/tests/manifest.rs:54` a_manifest_that_breaks_a_rule_is_refused | cluster, fast |  |
| 4: An upgrade with the value unset runs `ids`; the README states the change | P0 | FULL | `enrichment/schedule.rs:181` the_osv_mode_is_ids_unless_fleet_or_full_and_nothing_else; `chart-sbom.test.mjs:82` the OSV mode is a Helm value; `enrichment_osv_privacy.rs:100` by_default_osv_is_asked_by_vulnerability_id_only; `charts/armoury/README.md:383` "Upgrade note (Story 4.12)" | fast, cluster, document |  |
| 5: A test proves that no request holds a package name (`ids`) or an excluded package (`fleet`) | P0 | FULL | `enrichment_osv_privacy.rs:100` by_default_osv_is_asked_by_vulnerability_id_only; `enrichment_osv_privacy.rs:137` fleet_mode_leaves_out_the_exclusion_list; `bundle_scope_privacy.rs:54` the_scope_holds_no_excluded_package_and_ids_mode_no_package | cluster |  |

### Story 4.6: Import an offline bundle into an air-gapped instance (high risk)

| AC | Priority | Coverage | Main tests | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: Admin-only import: signature against the chart's keys, each checksum and schema, one activation; a bad bundle is rejected whole with its reason | P0 | FULL | `bundle_import.rs:38` an_admin_import_activates_every_component_together; `bundle_import_refusals.rs:50` a_tampered_partial_unsigned_or_untrusted_bundle_changes_nothing; `bundle_import_refusals.rs:238` only_an_admin_imports_one_bundle_at_a_time_within_the_cap; `bundle_import_trust.rs:17` the_trusted_keys_come_from_the_chart_value; `bundle_import_refusals.rs:208` a_signed_bundle_with_an_invalid_end_of_life_document_is_refused; `airgap.spec.ts:183` the posture names the bundle and Settings → Sources offers the import to an admin | cluster, e2e |  |
| 2: After activation the re-evaluation and the re-join run; the import is in the ledger with the manifest digest | P1 | FULL | `bundle_import.rs:143` a_newer_bundle_re_evaluates_and_is_in_the_ledger; `bundle_import.rs:221` after_the_grype_folder_is_gone_the_same_bundle_imports_again_but_an_older_one_does_not; `perf/reeval/record.md:61` bundle smoke row (import, diff, re-match, ledger intact) | cluster, perf-record |  |
| 3: A bundle that is not newer is refused with the stated words | P0 | FULL | `bundle_import_refusals.rs:115` a_bundle_not_newer_than_the_active_feeds_is_refused; `feeds/bundle/import/tests.rs:139` a_bundle_is_refused_when_any_component_is_older_or_none_is_newer; `feeds/bundle/import/tests.rs:62` a_kev_or_epss_document_is_older_only_when_published_before_the_active_one | cluster, fast |  |
| 4: Air-gapped: the strip shows the bundle age and offers "Import bundle" to admins | P1 | FULL | `posture_bundle.rs:19` air_gapped_posture_names_the_bundle_age; `routes/(app)/import-bundle.test.ts:8` the air-gapped strip shows the bundle age and Import bundle to an admin only; `lib/posture/posture.test.ts:230` the strip names the bundle age in plain words, stale without an import; `airgap.spec.ts:183` the posture names the bundle and Settings → Sources offers the import to an admin | cluster, fast, e2e |  |

### Story 4.7: Honest feed staleness across Home and Issues

| AC | Priority | Coverage | Main tests | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: Thresholds from Helm values; a stale or failed feed turns amber, Home gets a scoped caveat, no claim on old data, the same text in `provenance.caveats[]` | P0 | FULL | `chart-freshness.test.mjs:24` by default each daily feed is stale after 48h and the bundle after 168h; `posture/freshness/tests.rs:156` thresholds_come_from_settings_and_refuse_a_bad_value; `posture/tests.rs:413` each_feed_follows_its_own_threshold; `feed_sources.rs:184` a_stale_feed_caveat_is_the_same_in_freshness_and_caveats; `routes/(app)/stale-feeds.test.ts:27` its caveat follows the summary line, and nothing is claimed for today; `routes/(app)/stale-feeds.test.ts:51` the strip turns amber with the age in words | fast, cluster |  |
| 2: A feed that was never loaded is a coverage-gap row that names the feed | P0 | FULL | `posture/caveats/tests.rs:140` feed_missing_gaps_skip_a_db_without_scans_and_air_gapped_name_only_the_bundle; `posture/enrichment_tests.rs:57` a_missing_snapshot_is_a_gap_and_an_old_one_a_plain_caveat; `posture.rs:105` the_posture_counts_states_gaps_and_sources; `routes/(app)/stale-feeds.test.ts:64` a never-loaded feed is a gap row that names it and links to Sources, with no age caveat | fast, cluster |  |
| 3: The Sources link opens Settings → Sources with each feed's versions, last success, last failure and reason | P2 | FULL | `feed_sources.rs:76` every_feed_lists_its_versions_last_success_and_last_failure; `routes/(app)/settings/sources/sources.test.ts:209` the feed status: each feed in words, its last success and failure with the reason, and its versions; `airgap.spec.ts:183` the posture names the bundle and Settings → Sources offers the import to an admin; `a11y.spec.ts:161` every route reflows with no horizontal scroll and every control is reachable by keyboard | cluster, fast, e2e |  |

### Story 4.8: Prove one-hour re-evaluation at the scale anchor

| AC | Priority | Coverage | Main tests | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: Fleet-wide re-evaluation within one hour, each stage measured; a full re-check measured; the choice recorded (ARCH6) | P1 | PARTIAL | `perf/reeval/record.md:64` row 2026-12-19T06:22Z online (3,030): miss; diff 27m 48s; subset 2,828 of 3,030; projected 4.3 h; full re-check projected 4.8 h; choice delta; `perf/reeval/record.md:66` row 2026-12-20T00:23Z online (3,030): miss; diff 24m 39s; projected 18.6 h; `architecture.md:361` "Delta or full (Story 4.8, ARCH6, measured 2026-12-19)"; `reeval.test.mjs:64` reeval measure times the stages, the full re-check, each re-join, the gates and the row | perf-record, document, fast | G4 |
| 2: An enrichment-only update completes within the one-hour bound | P1 | FULL | `perf/reeval/record.md:64` row 2026-12-19T06:22Z: KEV 0m 30s, EPSS 0m 46s, CVE List 6m 01s, OSV 0m 32s; `perf/reeval/record.md:66` row 2026-12-20T00:23Z: KEV 0m 26s, EPSS 0m 37s, CVE List 7m 25s, OSV 0m 31s; `reeval.test.mjs:64` reeval measure times the stages, the full re-check, each re-join, the gates and the row | perf-record, fast |  |
| 3: A bundle import of the same delta meets the same bound | P1 | PARTIAL | `perf/reeval/record.md:65` row 2026-12-19T06:54Z bundle (3,030): miss; import 4m 43s; diff 23m 31s; projected 20.5 h; `perf/reeval/record.md:61` row 2026-12-18T19:46Z bundle (50 images): smoke, 30m 42s; `reeval.test.mjs:64` reeval measure times the stages, the full re-check, each re-join, the gates and the row | perf-record, fast | G5 |
| 4: Results in the committed record; a miss is a blocking finding with the R11 fallback evaluated | P1 | FULL | `perf/reeval/record.md:64-66` three full rows, each a miss with its R11 line; `deferred-work.md` DW-181: open, high, owner Daniel, blocking; `reeval.test.mjs:267` perf:reeval records pass, miss, smoke and fail rows, adds none on interrupt and always deletes its namespace | perf-record, document, fast |  |
| 5: The load test is its own mise task outside `mise run check` | P2 | FULL | `reeval.test.mjs:267` perf:reeval records pass, miss, smoke and fail rows, adds none on interrupt and always deletes its namespace; `check.test.mjs:43` check, check:fast and ci:cluster run their steps in order and stop at the first failure | fast |  |

### Story 4.9: End-of-life data for packages

| AC | Priority | Coverage | Main tests | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: The end-of-life decisions recorded as an `architecture.md` amendment and approved | P2 | DOCUMENT | `architecture.md:213-219` "End-of-life data ... Decided 2026-12-19"; `spec-4-9` Change Log 2026-12-19: "Unattended: plan approved" | document |  |
| 2: Scheduled fetch, validation, a versioned snapshot in the ledger; a failure keeps the previous snapshot and reports the source stale | P0 | FULL | `end_of_life.rs:29` a_snapshot_is_stored_attributed_and_ledgered; `enrichment_failures.rs:27` a_failed_or_invalid_fetch_keeps_the_previous_snapshot_and_is_stale; `enrichment/end_of_life/tests.rs:79` a_document_that_fails_any_check_is_refused_whole | cluster, fast |  |
| 3: A new snapshot re-joins each package without a re-match; a package without data is `unknown`, never `supported` | P0 | FULL | `end_of_life.rs:130` a_new_snapshot_rejoins_every_package_without_a_scan; `enrichment/end_of_life/tests.rs:143` a_package_matches_only_its_exact_purl_and_longest_cycle; `enrichment/end_of_life/tests.rs:225` two_products_under_one_purl_take_the_longer_cycle_then_the_first_name | cluster, fast |  |
| 4: Air-gapped: no outbound request; the dataset is one more bundle component, verified and activated with the others | P0 | FULL | `enrichment_failures.rs:179` air_gapped_makes_no_enrichment_request; `bundle_create.rs:57` a_fleet_bundle_holds_every_feed_with_its_manifest; `bundle_import.rs:38` an_admin_import_activates_every_component_together; `bundle_import_refusals.rs:208` a_signed_bundle_with_an_invalid_end_of_life_document_is_refused | cluster, fast |  |
| 5: Software detail: one end-of-life line scoped to the data; each package row in words; no severity colour, no issue, no Needs attention | P0 | FULL | `routes/(app)/software/software-detail.test.ts:233` Packages: each row states its end of life in words, the source small, and no severity colour (Story 4.9); `end_of_life.rs:281` end_of_life_makes_no_issue_and_no_needs_attention | fast, cluster |  |
| 6: The artifact API carries each package's status, date and source; the source version and age are in `provenance.sources` | P1 | FULL | `end_of_life.rs:181` the_detail_and_packages_carry_status_date_source_and_provenance | cluster |  |
| 7: Settings → Sources lists the source with its history and failures; the Software detail line has a scoped caveat when stale | P0 | FULL | `posture/caveats/tests.rs:36` each_feed_has_its_subject_and_consequence; `feed_sources.rs:76` every_feed_lists_its_versions_last_success_and_last_failure; `end_of_life.rs:181` the_detail_and_packages_carry_status_date_source_and_provenance; `routes/(app)/settings/sources/sources.test.ts:209` the feed status: each feed in words, its last success and failure with the reason, and its versions | fast, cluster |  |
| 8: The end-of-life re-join is within the one-hour bound at the scale anchor and in the record | P1 | FULL | `perf/reeval/record.md:66` row 2026-12-20T00:23Z: End of life 0m 04s; `reeval.test.mjs:64` reeval measure times the stages, the full re-check, each re-join, the gates and the row | perf-record, fast |  |

### Story 4.10: Verify artifact signatures against trusted signers (high risk)

| AC | Priority | Coverage | Main tests | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: The FR32 decisions recorded as an `architecture.md` amendment and approved | P2 | DOCUMENT | `architecture.md:205-212` "Artifact signature verification ... Decided 2026-12-20" (O6-O10); `spec-4-10` Change Log: "Unattended: plan approved" | document |  |
| 2: An admin adds and removes keys and keyless identities; default none; each change is a ledgered version; other roles read only | P0 | FULL | `signature_policy.rs:92` a_policy_change_is_a_ledgered_version_and_needs_admin; `signature_policy.rs:29` a_default_install_has_no_policy_and_checks_nothing; `signature_helm.rs:108` a_helm_policy_is_read_only; `routes/(app)/settings/policy/policy.test.ts:87` analysts and auditors get no add or remove control; an admin can remove each signer; `policy.spec.ts:74` each add is saved at once with the version that it replaces | cluster, fast, e2e |  |
| 3: cosign through `tools` at discovery or a policy change, credentials in per-invocation env (never argv), the result recorded and in the ledger; no SBOM rescan | P0 | PARTIAL | `signature_checks.rs:38` discovery_checks_with_cosign_and_ledgers_the_result; `signature_checks.rs:139` a_policy_change_rechecks_without_an_sbom_job; `signature_cosign_calls.rs:76` the_registry_password_reaches_cosign_only_in_its_docker_config; `inventory/signatures/cosign.rs:121` tests::a_call_has_credentials_only_in_its_docker_config | cluster, fast | G3 |
| 4: Air-gapped: no network call for keys; keyless uses the offline trusted root; no call to Fulcio, Rekor or TUF | P0 | FULL | `signature_cosign_calls.rs:164` cosign_reaches_only_the_registry; `signature_trusted_root.rs:24` a_replaced_trusted_root_is_the_only_trust_anchor; `signature_guard.rs:50` the_proxy_of_a_check_refuses_sigstore_and_tunnels_other_hosts; `airgap.spec.ts:111` air-gapped control plane makes no outbound connections @VAL-13 | cluster, e2e |  |
| 5: "Signed" reads "Yes" only for a verified trusted signature; plain words for each other state; never hidden, no severity colour; a type that is not checked says so | P0 | FULL | `routes/(app)/software/software-signature.test.ts:54` %s reads its plain words; `routes/(app)/software/software-signature.test.ts:70` only a verified signature reads "Yes"; `signature_failures.rs:35` a_registry_failure_is_failed_with_its_reason_and_retried; `signature_failures.rs:223` a_signature_read_that_the_registry_fails_is_failed_never_not_signed | fast, cluster |  |
| 6: A tampered image, a removed key and a keyless identity that does not match are never verified | P0 | FULL | `signature_refusals.rs:49` a_tampered_image_is_not_verified; `signature_refusals.rs:92` a_removed_key_is_not_verified; `signature_refusals.rs:146` a_keyless_identity_that_does_not_match_is_not_verified; `inventory/signatures/outcome/tests.rs:33` only_a_json_answer_for_this_digest_is_verified | cluster, fast |  |
| 7: `GET /api/v1/artifacts/{id}` includes the signature result | P1 | FULL | `signature_detail.rs:26` the_detail_carries_the_signature_result; `signature_checks.rs:38` discovery_checks_with_cosign_and_ledgers_the_result | cluster |  |

### Story 4.13: OSV findings for vulnerabilities that Grype misses

| AC | Priority | Coverage | Main tests | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: The design recorded in `architecture.md` and approved | P2 | DOCUMENT | `architecture.md:223-230` "OSV findings ... Decided 2026-12-20"; `spec-4-13` Change Log: "Unattended: plan approved" | document |  |
| 2: `fleet` or `full` mode (connected, or by bundle): an OSV record that holds a package version and that Grype did not match becomes a finding with the source OSV; `ids` mode makes none | P1 | PARTIAL | `osv_findings.rs:43` fleet_mode_makes_a_finding_for_a_record_grype_misses; `osv_modes.rs:97` pypi_go_and_crates_packages_meet_their_records; `osv_findings.rs:91` ids_mode_makes_no_osv_finding_and_the_feeds_say_so; `scan/osv/tests.rs:82` records_that_alias_each_other_give_one_finding_with_the_cve_key; `routes/(app)/software/IssueRows.test.ts:12` an OSV-found issue has its Found by line in text-3; a Grype-only one has none; `routes/(app)/settings/sources/sources.test.ts:231` Story 4.13: the OSV feed says in plain words what its mode adds | cluster, fast | G8 |
| 3: A later Grype match leaves one finding; a withdrawn record removes its OSV finding | P1 | FULL | `osv_findings.rs:146` a_grype_alias_of_the_record_keeps_one_finding; `osv_passes.rs:22` a_withdrawn_record_removes_its_finding; `scan/osv/tests.rs:82` records_that_alias_each_other_give_one_finding_with_the_cve_key | cluster, fast |  |
| 4: A new OSV snapshot: the findings are evaluated again within the one-hour bound, and the evaluation is in the ledger | P1 | PARTIAL | `osv_passes.rs:57` a_new_osv_snapshot_is_evaluated_and_recorded; `osv_passes.rs:22` a_withdrawn_record_removes_its_finding; `osv_modes.rs:56` a_mode_that_returns_on_the_same_snapshot_gets_a_pass | cluster | G9 |

## Gaps

### Criteria below FULL

| Gap | AC | Priority | Coverage | What is not established | Ledger |
| --- | --- | --- | --- | --- | --- |
| G1 | 4.2 AC 2 | P0 | UNIT-ONLY | "When delta re-evaluation and a full rescan are both run, they produce identical findings": the test is a model. A hand-written matcher and the test's own copy of the selection rule (`selected`, `reeval/tests/mod.rs:104`) stand in for Grype and for the SQL selection. Only `package_keys` and `delta::parse` are product code. No test compares stored findings after a real delta run and a real full run (DW-144). | DW-144 |
| G2 | 4.11 AC 3 | P0 | PARTIAL | "or generates a key on first start and stores it in a named Secret": the control plane generates no key. The chart does, at the first install (`genPrivateKey`, `lookup`). Without a key the binary refuses the start, and the chart test asserts that the control plane has no right on Secrets. The Secret exists, so the outcome holds; the actor differs, and a GitOps render without `lookup` makes a new key (DW-170). | DW-170 |
| G3 | 4.10 AC 3 | P0 | PARTIAL | "credentials in per-invocation env": not met as worded. The credential is in a 0600 `config.json` in a per-call 0700 folder, and the environment only names the folder (`DOCKER_CONFIG`). The tests assert that the environment holds no credential. `architecture.md:211` decides this, because cosign 3.1.6 reads no credential variable; `epics.md:1590` still has the old words (DW-192). | DW-192 |
| G4 | 4.8 AC 1 | P1 | PARTIAL | "fleet-wide re-evaluation completes within one hour": NOT MET. Both full online runs miss (projected 4.3 h and 18.6 h). DW-181 is open (high, blocking). "re-match time measured separately" and "a full re-check is measured": the runs did not end, so both are projections from a sample. | DW-181 |
| G5 | 4.8 AC 3 | P1 | PARTIAL | "it meets the same bound": NOT MET. 368 of 2,828 rescans in 2.6 h, projected 20.5 h (DW-181). Only the 50-image smoke row is below one hour. | DW-181 |
| G6 | 4.4 AC 2 | P1 | PARTIAL | "an initial full snapshot": `cve.rs::baseline_url` asks for `cve_<day>_0000Z/<day>_all_CVEs_at_midnight.zip.zip`. On some days the release holds the file of the day before, both tries answer 404 and the first load fails (DW-178, high). The stub and `cve/tests.rs:73` hold the same URL rule, so CI cannot see the defect. | DW-178 |
| G7 | 4.5 AC 2 | P1 | PARTIAL | "a full snapshot only when the target instance has no base" with the real source: on 2026-12-18 `bundle create` failed whole on HTTP 404 for the CVE List baseline (DW-178, high). The tests use a stub. "a routine fleet-scoped bundle stays in the low hundreds of MB": no test and no record asserts a size. The evidence is a manual run (225.6 MB, spec Change Log). | DW-178, DW-194 |
| G8 | 4.13 AC 2 | P1 | PARTIAL | "an OSV record whose affected ranges hold the version of a package in a stored SBOM": met only for npm, PyPI, Go and crates.io with `SEMVER` or `ECOSYSTEM` ranges. Maven, NuGet, RubyGems, Packagist, distributions, `GIT` ranges and `versions` lists make no finding, and tests assert that (DW-191). "(connected, or by bundle)": no test makes an OSV finding or a pass from an imported bundle. The path holds by construction only (DW-194). | DW-191, DW-194 |
| G9 | 4.13 AC 4 | P1 | PARTIAL | "within the same one-hour bound as a feed delta": the only evidence is the assertion at `osv_passes.rs:114` on one artifact under a 120 s poll, so the bound cannot fail. `perf:reeval` never sets `fleet` or `full` mode and never reads `scan.osv_fleet_evaluated`; no scale-anchor measure exists (DW-194). The feed-delta bound itself is a measured miss (DW-181). | DW-181, DW-194 |
| G10 | 4.3 AC 3 | P1 | PARTIAL | "an issue in the UI (Home, Issues, Software detail)": the Issues surface is empty until Epic 5, so it has no test. "detail views show the Actively exploited pill with a grey KEV tag, and the technical-details block": only Home's issue overview has them (`TechnicalDetails.svelte` is used only in `IssueOverview.svelte`). Software detail has the row marker only. | DW-193 |
| G11 | 4.4 AC 4 | P1 | PARTIAL | "Given Software detail and the Issues detail ... its technical-details block": the block is on neither surface (Home's issue overview only). "check time": the block has no check-time line. | DW-193, DW-192 |
| G12 | 4.2 AC 5 | P2 | PARTIAL | "and, on Exposure, 'Answered N min ago'": Exposure is an empty surface until Story 6.3 (DW-143). | DW-143 |

Risk: G4, G5 and G6 are high (an open high entry each). G1, G3, G7, G8, G9, G10 and G11 are medium. G2 and G12 are low.

### Findings across stories

- **X1, the `AC-to-test` tables have errors (low).** One named test does not exist any more (Story 4.1 row 2,
  replaced by Story 4.7). Each other named test exists and passed in CI. The other errors are moved paths, rows
  without a test name, rows that claim more than the test asserts (4.2 row 2, 4.3 row 3, 4.4 row 4, 4.5 row 2,
  4.6 row 4, 4.11 rows 3 and 4, 4.13 rows 2 and 4), and strong tests that the tables omit (for example
  `airgap.spec.ts:159` for Story 4.11). The JSON file lists them. The trace did not edit the specs of closed stories.
- **X2, rejected evidence.** Fifteen table entries assert no clause of their AC (for example the two tests under
  Story 4.8 AC 1 and the signal test under Story 4.11 AC 5). They are real tests of other rules. None hides a gap that
  the list above does not show.
- **X3, the fakes are everywhere (medium).** Each CI database test uses a fake Grype, and each feed source is a stub.
  The real Grype, the real feeds and the built image ran only in `perf:reeval` and in manual dev checks. DW-178 shows
  the cost: a stub that follows the code cannot find a wrong URL rule. No CI tier imports a signed bundle with a
  trusted key, and no CI tier runs a signature check in the built image (DW-158).
- **X4, "blocking" did not block.** DW-181 is a blocking finding by Story 4.8 AC 4. Stories 4.9, 4.10 and 4.13 were
  built and closed after it. DW-111 and DW-109 (Epic 2, the same scale anchor) are also open with Daniel.
- **X5, most UI criteria rest on rendered fixtures.** The stale strip, the Home caveats, the Signed row, the
  end-of-life line and the OSV source have component tests only. No Playwright spec shows them from served data.
- **X6, duplicate coverage.** The trace made no separate pass for duplicate tests. The overlap that the reviewers saw
  is a unit rule below a served test of the same rule (for example the validation of each feed document). That is
  defence in depth on fail-closed paths, not waste. The test quality of the four high-risk stories has its own TEA
  test review (Stories 4.5, 4.6, 4.10 and 4.11, each `passed`).

### Weak spots in criteria that are FULL

The matrix JSON has the weak spots of each AC. These are the ones that matter most:

- **4.1 AC 3, 4.3 AC 5, 4.9 AC 4:** "no outbound request" is a short silence against a stub plus the egress probe of
  `airgap.spec.ts:111`. The probe proves the NetworkPolicy, not that the binary attempts no call.
- **4.2 AC 4 (DW-145):** nothing shows while `grype db diff` runs (17 to 28 min on real DBs) when no older run waits,
  and a diff that always fails is not shown and never falls back to a full run.
- **4.5 AC 3:** in `fleet` mode a private Go module path is a package coordinate and reaches `api.osv.dev` unless
  `osv.exclude` names it. Story 4.12 made `ids` the default.
- **4.5 AC 4 and AC 5, 4.6 AC 1 (DW-158):** no CI test runs a bundle command or a trusted-key import with the cosign
  of the built image.
- **4.11 AC 4 (DW-171):** "never overwritten" rests on the store's 412. Only the stub gives it in CI; the bundled
  SeaweedFS was checked by hand.
- **4.11 AC 5 (DW-167, DW-168):** a database clock that goes back, or a person who can also delete the outside
  objects, gives `intact` for a removed tail. The AC does not state these cases; the README states the second one.
- **4.12 AC 1:** "to any endpoint" is checked on the OSV paths of the stub only.
- **4.6 AC 1 (DW-176):** an upload cut during the stream has a unit test only. If a cut upload is a "partial bundle",
  this AC is PARTIAL.
- **4.7 AC 1:** the connected 48 h rule and each threshold value are unit-level; the served binary is aged only
  air-gapped.
- **4.8 AC 2:** each re-join time is a first load, and the feeds opened while the delta run was not finished. The
  read p95 on the same fleet is 7.2 s for findings (DW-109).
- **4.9 AC 6 (DW-192):** the package rows are on `/api/v1/artifacts/{id}/packages`, not in the detail body that the
  AC names.
- **4.10 AC 4 (DW-185):** the proxy guard tunnels each host that is not a Sigstore host. The approved O8 text says
  "a closed local port".
- **4.10 AC 5 (DW-190):** a failed read of one bundle among several reads `untrusted`, not `failed`. No open case
  reads `verified` wrongly.

## Recommendations

1. **Decide DW-181 through Correct Course** (with DW-109 and DW-111): choose the fix for the one-hour bound, then run
   `mise run perf:reeval` on both paths. A pass row closes G4 and G5. Measure the OSV pass in the same run (DW-194, G9).
2. **Fix DW-178:** look the CVE List baseline up by name in the day's releases, in the online update and in
   `bundle create`, with a stub test of a release that holds the file of the day before. This closes G6 and half of G7.
3. **Run one Correct Course for the AC words** (DW-170, DW-185, DW-192, DW-191): the chart-generated key, the Docker
   config of cosign, the proxy guard, the v1 ecosystems of OSV findings, NFR5 in Story 4.13 AC 4. This closes G2 and
   G3 and decides G8.
4. **Add the served equivalence test of DW-144** before the DW-181 selection change (G1).
5. **Give Stories 5.2 and 5.4 the technical-details block and the pill** with a test for each surface (DW-193, G10,
   G11).
6. **Add a CI tier that imports a signed bundle with a trusted key** (DW-158). It also gives the bundle path of OSV
   findings a place to run (DW-194).

## For Daniel

Source: `_bmad-output/implementation-artifacts/epic-4-unattended-decisions.md` (140 unattended decisions, 32 open
deferred entries of the epic), with the findings of this trace. The trace added DW-192, DW-193, DW-194 and DW-195, so
36 entries are open. Each line is one item that needs you.

### Decide before `main` moves

- **Trace gate FAIL.** P0 is 90 %, P1 is 67 %, overall 82 %. `main` stays where it is. Fix the gaps, or record a
  waiver for each gap that you accept.
- **DW-181 (high, blocking):** re-evaluation misses the one-hour bound at the scale anchor (projected 4.3 h to 20.5 h;
  the 7-day delta selects 93 % of the fleet). The R11 sidecar alone gives 2.8 h. Choose the fix (G4, G5).
- **DW-109 and DW-111 (blocking, from Epic 2):** the read p95 (findings 7.2 s against 500 ms) and the 18-hour gate of
  the initial evaluation are missed on the same fleet. Decide them with DW-181.
- **DW-178 (high):** the CVE List baseline URL fails on some days; a connected first load and `bundle create` fail
  (G6, G7).
- **DW-170 (low) and Story 4.11 AC 3 (P0):** accept the chart-generated signing key, or reopen Story 4.11 (G2).
- **DW-192 (medium, new):** accept the per-call Docker config for cosign credentials (Story 4.10 AC 3, P0), and the
  three other AC wordings (G3).
- **DW-185 (medium):** accept the cosign proxy guard in place of the closed port of O8, through Correct Course.
- **DW-144 (medium) and Story 4.2 AC 2:** confirm the P0 rating, and decide when the served equivalence test is
  written (G1).
- **DW-191 (medium, now yours):** accept the v1 scope of OSV findings (npm, PyPI, Go, crates.io) in the AC, or add a
  backlog story (G8).
- **DW-169 (medium):** the loop raised the test database Pod deadline from 3600 s to 7200 s (a gate change). The CI
  run now takes 4,137 s for 295 tests. Confirm it, or split the run.

### Confirm decisions that stood in for your approval

- **Six `architecture.md` amendments** were approved under the standing approval: Q2 precedence (4.4), the bundle
  format (4.5), the checkpoint decisions (4.11), end-of-life data D1 to D6 (4.9), signature verification O6 to O10
  (4.10) and OSV findings (4.13).
- **Risk:** Stories 4.5, 4.6 and 4.10 took `risk: 'high'` (not in `flow.json`); the others took `normal`.
- **Story 4.2:** the Exposure part of AC 5 went to Story 6.3 (DW-143).
- **Story 4.3:** the Issues list and its detail stay with Epic 5 (now also DW-193).
- **Story 4.5:** the scope manifest keeps package coordinates that can hold an internal host (finding 25, README
  warning); a CodeQL result was dismissed at one location with a reason.
- **Story 4.11:** the three open questions took the recommended options; ATDD fixed names and two behaviours; the
  code review changed two frozen lines (`uncovered_entries` counts from the sealed head).
- **Story 4.8:** `reeval` changed against the frozen Never rule to fix DW-179 (the diff runs on a copy of the current
  DB, about 3.8 GB of `/tmp`). The option `GRYPE_DB_VALIDATE_BY_HASH_ON_START=false` was not taken.
- **Story 4.10:** the decision finding F1 took the recommended fix (`not_signed` stands only after the control
  plane's own read of the referrers); the guard of DW-185 was kept against the frozen bullet (R25).
- **Copy without UX confirmation:** the stale caveats and the gap row (4.7), the strip labels (4.4), the end-of-life
  line O14 and "not on the Home strip" O15 (4.9), the Signed words O7 (4.10).
- **Test reviews:** the registry HIGH rows were triaged low for the team verdict in Stories 4.5, 4.6, 4.10 and 4.11.
  You can reverse each one.
- **CI reruns:** the loop reran jobs of a red run at the close of Stories 4.1, 4.2, 4.4, 4.5, 4.6, 4.7, 4.8, 4.9 and
  4.10 (DW-129 p95 test, DW-182 e2e container, DW-88 cache volume). The Story 4.12 close pushed again in place of a
  rerun.
- **Test waits and groups:** `ENUMERATES_WITHIN` and `NOTICED_WITHIN` went from 60 s to 180 s (DW-119), one Home
  locator was corrected (DW-154), and the import tests run in the nextest group `db-load`.
- **Story 4.13, history:** change `zzptqnxw` is divergent (`55dc47e2` and `aa7be30e`). The loop joined them with the
  empty merge `ltzzsplu` to move `develop` forward. Decide if one copy is abandoned.
- **Review model:** `anthropic/claude-fable-5-2` answered HTTP 429 in reviews of Stories 4.1, 4.6 and 4.11; those
  layers ran on the session model. This trace ran on the review model.

### Other open items that you own

- **DW-88:** the ARC runner cache volume fills up; it stopped the Story 4.4 close until it was freed.
- **DW-173, DW-177 (low):** the `AGENTS.md` layout does not name the OSV modes, the exclusion list and the Story 4.7
  feed status.
- **DW-195 (medium, new):** the epic end push was red on its first CI attempt. The air-gap probe took 10 s for one
  Sigstore host against its bound of 6 s; the block itself held. One rerun was green. Decide if the loop may rerun.
- **DW-136:** `check:workflows` needs `MISE_SHELLCHECK_VERSION=0.12.0` on this host; each push of the epic used it.
- **Linear:** Stories 4.12 and 4.13 and their tasks are not published (the free issue limit of the workspace).

### No action needed

- The other unattended decisions are routine: mode choices, plan approvals at CHECKPOINT 1, review triage, "apply
  every patch", and status moves. The decision report lists each one.
- The other open deferred entries have a story or a path as owner: DW-141, DW-143, DW-145, DW-148, DW-155, DW-156,
  DW-158, DW-162, DW-163, DW-166, DW-167, DW-168, DW-171, DW-176, DW-180, DW-182, DW-183, DW-184, DW-186 to DW-190,
  and the new DW-193 and DW-194.

## Unattended decisions of this stage

- Unattended: Create mode taken at the trace menu (the first option).
- Unattended: the gate decision is FAIL by the deterministic rules. No waiver is applied; a waiver is Daniel's.
- Unattended: Story 4.2 AC 2 is rated P0 and UNIT-ONLY, as its reviewer rated it. Story 4.11 AC 3 and Story 4.10 AC 3
  are PARTIAL, because a clause is not met as worded (the rule of the Epic 3 trace for Story 3.2 AC 6). Story 4.9 AC 6
  and Story 4.6 AC 1 stay FULL with a weak spot. None of these calls changes the decision.
- Unattended: the new gaps went to the ledger as DW-192, DW-193 and DW-194, with progress lines on DW-144, DW-170,
  DW-178 and DW-181. DW-191 moved to Daniel, because its owner was this trace decision.
- Unattended: `mise run perf:reeval` was not run again. Three full rows exist, each one a miss, and a run takes many
  hours and changes no decision.
- Linear: no write. INF-16 (Epic 4) stays In Progress. Eleven stories are Done in Linear (INF-50 to INF-57, INF-85,
  INF-112, INF-113, read in this stage). Stories 4.12 and 4.13 are not published (the free issue limit; the last
  refusal was at the Story 4.13 close, one hour before this stage), so the rule for In Review is not met. The move and
  its note stay `pending` for Reconcile; the manifest item `epic:4` records the evidence and the gate result.
- Advisor (final check): it asked for the changed files, the checklist, real tests behind the matrix and a gate that
  follows the numbers. A script checked the 204 CI test references against their source lines and the job logs, and a
  script computes the percentages from the matrix. The advisor named `git status`; this repository uses `jj` only.
- Unattended: `develop` is pushed one time with this report (jj-vcs.md "Epic end", step 1). The commands for `main`
  and the tag are not shown, because the gate decision is FAIL.

- Epic end push (recorded after it): `MISE_SHELLCHECK_VERSION=0.12.0 jj push --bookmark develop` moved `develop` forward
  from `abe580167f31` to `601a67fad4e3` (push gate: the fast checks passed, task tests 128 of 128). CI run 50709381868
  (https://github.com/Infantry-Cloud/Armoury/actions/runs/50709381868), attempt 1: `fast`, `codeql` and `cluster`
  success; `e2e` failure; `ci-gate` failure. The main e2e container passed 61 of 61 and durability 1 of 1. In the
  air-gapped container `airgap.spec.ts:111` failed at line 153: `tuf-repo-cdn.sigstore.dev:443 fails within 5 seconds`,
  expected 6 or less, received 10. The state assertion at line 152 passed for each target, so the egress policy held:
  the Pod reached no blocked host. The commit holds documents only. The probe is `nc -z -w 5`, and the host has an A
  and an AAAA record today, so two tries of 5 s are the likely cause (not verified in the CI Pod). New DW-195.
- Unattended: one rerun of the failed job (`gh run rerun 50709381868 --failed`), as the story closes of this epic did
  for a failure outside the pushed change. Attempt 2: `e2e` success (61 of 61, durability 1 of 1, air gap 3 of 3; the
  air-gap test took 35.8 s) and `ci-gate` success at 03:17:58Z. The `build` run 50709381804 is green too. For Daniel:
  the green result is attempt 2. No command for `main` or the tag is shown, because the gate decision is FAIL.
- The change that records this result (`docs(epic-4): record the epic end push and its CI result`) stays local. It
  goes out with the next push.

## Next Actions

1. Daniel reads "For Daniel" and decides DW-181 and DW-178 first.
2. A Correct Course settles the AC words (DW-170, DW-185, DW-191, DW-192).
3. After the fixes, run the trace again (`bmad-testarch-trace`, Epic 4). `main` moves only on PASS, CONCERNS or a
   recorded waiver.
4. The Epic 4 retrospective is optional and does not block the next epic.

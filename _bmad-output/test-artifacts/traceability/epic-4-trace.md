---
stepsCompleted: ['step-01-load-context', 'step-02-discover-tests', 'step-03-map-criteria', 'step-04-analyze-gaps', 'step-05-gate-decision']
lastStep: 'step-05-gate-decision'
lastSaved: '2026-12-22'
workflowType: 'testarch-trace'
gateType: 'epic'
gateDecision: 'CONCERNS'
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
  - '_bmad-output/planning-artifacts/sprint-change-proposal-2026-12-21-epic-4-trace.md'
---

# Traceability Report: Epic 4 (Fresh, enriched findings, connected or air-gapped)

- **Target:** Epic 4, Stories 4.1 to 4.13, 66 acceptance criteria (ACs) from `epics.md`
- **Date:** 2026-12-22 (second run; the first run, 2026-12-21, was FAIL)
- **Evaluator:** TEA trace workflow (`bmad-testarch-trace`), run on request of Daniel
- **Code under trace:** `958e0a9e147e` (`develop`); the change that holds this version corrects two tests (DW-198)
- **Machine-readable matrix:** `epic-4-trace.json` (each AC with its priority, coverage, main tests, gaps, weak spots,
  and the errors of each spec table)

## Gate Decision: CONCERNS

| Rule | Required | First run (2026-12-21) | Now | Result |
| --- | --- | --- | --- | --- |
| 1. P0 criteria with FULL coverage | 100 % | 90 % (28 of 31) | 100 % (31 of 31) | MET |
| 2. All criteria with FULL coverage | 80 % or more | 82 % (54 of 66) | 94 % (62 of 66) | MET |
| 3. P1 criteria with FULL coverage | 80 % or more (90 % for PASS) | 67 % (16 of 24) | 83 % (20 of 24) | CONCERNS |
| No criterion without a test | 0 with NONE | 0 | 0 | MET |
| Latest CI `ci-gate` | green | green | green on the code under trace (run 51130153494); `main` also needs a green run on the commit of this report | MET |

CONCERNS permits `main` to move with the open gaps in view. Only Daniel moves `main`.

**What stays open.** Four P1 criteria are PARTIAL:

1. **The one-hour bound is missed (Story 4.8 AC 1 and AC 3, DW-181, high).** The last full runs on 3,030 images project
   4.3 h and 18.6 h online and 20.5 h by bundle. Daniel accepted on 2026-12-21 that `main` can move with this open.
   Story 4.15 owns the fix. No product change since the first run is shown to make it faster.
2. **The OSV pass has no time measure at scale (Story 4.13 AC 4, DW-194).** Story 4.15 measures it.
3. **No test or record has the size of a routine bundle (Story 4.5 AC 2, DW-194).** The evidence is one manual run
   (225.6 MB).

**How the eight other gaps closed.** The gate moved through tests and through corrected AC words. Both kinds are listed,
so that the result is not read as test work only:

| AC | Priority | Closed by |
| --- | --- | --- |
| 4.2 AC 2 | P0 | a new served test on two real Grype DBs (DW-144); the words did not change |
| 4.4 AC 2 | P1 | a product fix with tests (DW-178); the words did not change |
| 4.10 AC 3 | P0 | corrected words (Docker config in a 0700 run folder) and a new assertion on the modes |
| 4.13 AC 2 | P1 | corrected words (v1 ecosystems; what is counted; the Issues list is in Story 5.2) and new tests (bundle path, each package type) |
| 4.11 AC 3 | P0 | corrected words only: the chart generates the signing key |
| 4.3 AC 3 | P1 | corrected words only: the Issues list and detail follow in Stories 5.2 and 5.4 |
| 4.4 AC 4 | P1 | corrected words only: the Issues detail and the check time follow in Story 5.4 |
| 4.2 AC 5 | P2 | corrected words only: Exposure answers follow in Story 6.3 |

Daniel approved each change of words (sprint-change-proposal-2026-12-21-epic-4-trace.md, sections 3 and 6). **Rule 3 has
a margin of one criterion:** with one P1 criterion less, P1 is 79 % and the gate is FAIL.

## Coverage Summary

| Priority | Criteria | FULL | Coverage | Status |
| --- | --- | --- | --- | --- |
| P0 | 31 | 31 | 100 % | PASS |
| P1 | 24 | 20 | 83 % | CONCERNS (80 % minimum, 90 % for PASS) |
| P2 | 11 | 11 | 100 % | information |
| P3 | 0 | 0 | n/a | n/a |
| **Total** | **66** | **62** | **94 %** | **PASS (80 % minimum)** |

- PARTIAL: 4 criteria. NONE: 0 criteria.
- DOCUMENT: 6 planning criteria (the first AC of Stories 4.4, 4.5, 4.9, 4.10, 4.11 and 4.13) ask for a recorded and
  approved decision. The table counts them as FULL.
- Priorities did not change from the first run. P0 is authentication, authorisation, signing, credentials, tamper
  evidence, data loss, fail-closed activation, no outbound request in air-gapped mode, no private data sent outside, and
  the rule that a gap or stale data never shows as clean. P1 is the primary journey of a story. P2 is the rest.

## Method

1. The oracle is the current text of the ACs of Epic 4 in `epics.md`.
2. The second run reviewed again the 12 ACs that were below FULL. Fresh-context reviewers on
   `anthropic/claude-fable-5-2`, with read tools only, judged each one from zero. Story 4.10 AC 3 and Story 4.13 AC 2
   were PARTIAL in their first review of the day. After new tests (and, for Story 4.13, the approved correction of the
   words), a new reviewer judged them again. No reviewer rating was changed by hand.
3. The other 54 ACs keep the rating of the first run (the JSON field `reviewed` gives the date). They were not reviewed
   again. A script confirmed that each mapped test still exists in its source file,
   and that each of the 164 Rust test references passed in run 51130153494.
4. FULL means that tests (or the document that the AC asks for) establish each clause. PARTIAL means that a clause has
   no test, or that the AC as worded is not met.
5. The subagent tool could not start (the `pi` shim has no version in the global mise config), so the reviewers ran
   through `pi-bolt -p` with `--tools read,grep,find,ls`.

## Latest Test Results

| Where | Run | Commit | Result |
| --- | --- | --- | --- |
| CI `fast` | 51130153494, attempt 1 | `958e0a9e147e` | success: nextest 477 of 477, Vitest 627 of 627 in 50 files, task and chart tests 129 of 129 |
| CI `cluster` | 51130153494 | `958e0a9e147e` | success: nextest `ci-db` 297 of 297 in 835 s, 0 skipped |
| CI `e2e` | 51130153494 | `958e0a9e147e` | success: 61 of 61, durability 1 of 1, air gap 3 of 3 |
| CI `codeql`, `ci-gate` | 51130153494 | `958e0a9e147e` | success |
| CI, all jobs | 51136833126, attempt 1 | `4d78cbb9d5ad` (this report, first version) | **failure** of one test in `cluster`: an order race in the test, not in the product (DW-198, fixed in the change that holds this version) |
| CI, all jobs | 51121564182, attempt 1 | `7753e4feed59` | success, `ci-gate` included |
| CI, all jobs | 51109662965, attempt 1 | `9b1b23135a35` | **failure** of one test in `cluster`: a port race in the test harness, not in the product (DW-197, fixed) |
| CI, all jobs | 51103246660, attempt 1 | `2f5bf34866e6` | success; the first run without the test database tunnel (DW-129) |
| `mise run check` | 2026-12-22 | the code under trace without its last unit test | all steps passed |
| `mise run perf:reeval` | 3 full rows (2026-12-19, 2026-12-20) | `d83f8756cf2b`, `b87ad0d689d5` | **miss** in each row (DW-181); not run again |

The second run made no new check on the dev deployment. The check of 2026-12-21 is in the first version of this report
(`601a67fad4e3`).

## Traceability Matrix

"Where" names the CI job: `fast`, `cluster` or `e2e`. `perf-record` is a committed row of `perf/reeval/record.md`,
`document` a planning artifact. Paths are short: `x.rs:N` without a folder is `control-plane/tests/`, a path that starts
with a module name is `control-plane/src/`, `routes/` and `lib/` are `web/src/`, `*.test.mjs` is `mise-tasks/`. The JSON
file has the full paths and the weak spots of each AC.

### Story 4.1: Scheduled vulnerability database updates with versioned history

| AC | Priority | Coverage | Main tests | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: Scheduled download (6 h, Helm value), checksum and schema check, atomic activation; each version stored and in the ledger | P1 | FULL | `scan_feeds.rs:21` a_connected_start_fetches_the_db_into_its_version_folder; `feed_updates.rs:92` the_schedule_activates_a_newer_db_and_keeps_the_previous; `feeds/tests.rs:103` a_listing_is_checked_before_any_download; `feeds/tests.rs:146` the_imported_db_must_be_the_listed_one; `chart-sbom.test.mjs:74` the Grype DB listing is checked at the update interval | cluster, fast |  |
| 2: A failed download or a failed validation keeps the previous version, reports the feed stale with the reason, and activates nothing partial | P0 | FULL | `feed_updates.rs:177` a_db_that_fails_validation_is_never_activated; `posture/freshness/tests.rs:31` a_failed_update_makes_the_vulnerability_data_stale_with_its_reason; `posture/tests.rs:242` a_failed_update_gives_one_plain_caveat_in_freshness_and_caveats; `feeds/tests.rs:50` staging_folders_are_removed_at_open | cluster, fast |  |
| 3: Air-gapped: no outbound request; only a bundle import changes the database | P0 | FULL | `scan_feeds.rs:116` an_air_gapped_start_without_a_db_reports_it_and_runs_no_grype; `airgap.spec.ts:111` air-gapped control plane makes no outbound connections @VAL-13; `bundle_import.rs:38` an_admin_import_activates_every_component_together | cluster, e2e |  |
| 4: Retention keeps the current and the previous version | P2 | FULL | `feeds/tests.rs:162` retention_keeps_the_current_and_previous_versions; `feed_updates.rs:92` the_schedule_activates_a_newer_db_and_keeps_the_previous; `chart-sbom.test.mjs:58` the Grype DB lives in the feeds emptyDir | fast, cluster |  |

### Story 4.2: Feed-delta re-evaluation of stored SBOMs

| AC | Priority | Coverage | Main tests | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: Delta through `grype db diff` and `tools`, selection through the package index, re-match of the subset; no SQLite read, no pull, no new SBOM | P1 | FULL | `reeval_runs.rs:27` a_new_db_rescans_only_the_software_its_delta_names; `reeval/delta/tests.rs:13` the_diff_gives_package_keys_and_record_ids; `reeval/delta/tests.rs:60` a_real_diff_gives_every_ecosystem_its_keys; `inventory/sbom/keys/tests.rs:13` keys_cover_the_names_grype_matches_on; `perf/reeval/record.md:61` row 2026-12-18T19:46Z (bundle smoke): real diff, subset 46 of 50 | cluster, fast, perf-record |  |
| 2: Delta re-evaluation and a full rescan give identical findings (equivalence test) | P0 | FULL | `reeval_equivalence.rs:60` a_delta_and_a_full_rescan_store_the_same_findings; `reeval/tests/mod.rs:135` delta_and_full_rescan_give_the_same_findings | cluster, fast |  |
| 3: New time and version, added findings, resolved-by-feed with the version, each change in the ledger, no history version for unaffected findings, one run entry | P1 | FULL | `reeval_runs.rs:132` a_dropped_finding_is_resolved_by_the_new_version; `reeval_runs.rs:217` unaffected_software_reads_the_run_without_a_history_version; `reeval_view.rs:21` each_scan_reads_its_own_or_the_runs_evaluation; `reeval_fallbacks.rs:158` a_failed_rescan_is_counted_and_an_unindexed_sbom_is_selected | cluster |  |
| 4: A newer version during a run: work is coalesced and the backlog is shown, never hidden | P0 | FULL | `reeval_coalesce.rs:15` a_newer_db_supersedes_a_waiting_run; `posture/tests.rs:220` a_waiting_run_keeps_checking_active; `routes/(app)/home.test.ts:74` a re-evaluation keeps the band up with its own words, never hidden | cluster, fast |  |
| 5: Software detail, Exposure answers and posture provenance show the evaluation inline, with no rescan | P2 | FULL | `routes/(app)/software/software-detail.test.ts:158` Story 4.2: after a re-evaluation, how we know names the new DB and when it was checked; `routes/(app)/software/software-detail.test.ts:149` Last checked reads its age with how we know under it, and "Not yet" before a check; `reeval_runs.rs:217` unaffected_software_reads_the_run_without_a_history_version; `reeval_view.rs:21` each_scan_reads_its_own_or_the_runs_evaluation | fast, cluster |  |

### Story 4.3: KEV and EPSS enrichment with source attribution

| AC | Priority | Coverage | Main tests | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: Scheduled fetch of KEV and EPSS, validation, snapshots with source, version and retrieved_at, ledger entries | P1 | FULL | `enrichment_updates.rs:126` kev_and_epss_snapshots_are_stored_attributed_and_ledgered; `enrichment_updates.rs:250` an_older_document_never_replaces_the_current_snapshot; `enrichment/kev/tests.rs:51` a_catalogue_that_fails_any_check_is_refused_whole; `enrichment/epss/tests.rs:48` scores_that_fail_any_check_are_refused_whole; `chart-sbom.test.mjs:86` KEV and EPSS are fetched at the enrichment interval | cluster, fast |  |
| 2: A new snapshot re-joins findings on any alias without a re-match; each datum has its source and time | P1 | FULL | `enrichment_issues.rs:119` a_new_snapshot_rejoins_issues_by_any_alias_without_a_scan; `enrichment_issues.rs:224` a_kev_listed_issue_below_critical_needs_attention | cluster |  |
| 3: A KEV-listed issue on Home, Issues and Software detail: the clay marker, the pill with the KEV tag, the technical-details block; EPSS never a rating | P1 | FULL | `routes/(app)/needs-attention.test.ts:99` an exploited issue says "Actively exploited" in its row; a licence issue reads "Licences" with no severity marker; `routes/(app)/needs-attention.test.ts:213` a KEV-listed issue: the pill with a grey KEV tag, and the technical details with every source (Story 4.3); `routes/(app)/software/software-detail.test.ts:205` Issues: a KEV-listed issue says Actively exploited in clay with the pulse icon, never shrunk (Story 4.3); `lib/design/TechnicalDetails.test.ts:34` every datum carries its source and retrieval day; the raw EPSS value names its CVE alias; `enrichment_issues.rs:119` a_new_snapshot_rejoins_issues_by_any_alias_without_a_scan | fast, cluster |  |
| 4: A fetch or validation failure keeps the previous snapshot and reports the source stale; nothing partial | P0 | FULL | `enrichment_failures.rs:27` a_failed_or_invalid_fetch_keeps_the_previous_snapshot_and_is_stale; `posture/freshness/tests.rs:50` an_enrichment_source_is_stale_without_a_snapshot_after_a_failure_or_48_hours_or_7_days_air_gapped; `posture/enrichment_tests.rs:109` a_failed_check_gives_a_plain_caveat_and_keeps_its_reason_apart | cluster, fast |  |
| 5: Air-gapped: no outbound request; enrichment arrives only by bundle | P0 | FULL | `enrichment_failures.rs:179` air_gapped_makes_no_enrichment_request; `airgap.spec.ts:111` air-gapped control plane makes no outbound connections @VAL-13; `bundle_import.rs:38` an_admin_import_activates_every_component_together | cluster, e2e |  |

### Story 4.4: OSV and CNA record enrichment

| AC | Priority | Coverage | Main tests | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: Q2 (the description of the issue sentence) recorded in `architecture.md` and approved | P2 | DOCUMENT | `architecture.md:309` "Q2 precedence (decided 2026-12-12 ...)": CNA, then Grype DB, then OSV; `spec-4-4` Change Log: "Unattended: plan approved" | document |  |
| 2: CVE List v5 baseline and daily deltas as versioned snapshots; OSV in a configured mode; both join on any alias | P1 | FULL | `enrichment_records.rs:111` a_cve_baseline_then_daily_deltas_are_stored_attributed_and_ledgered; `enrichment/cve/tests.rs:73` the_release_urls_follow_the_cve_list_tags; `enrichment_catch_up.rs:23` two_deltas_catch_up_in_order_and_a_bad_delta_writes_nothing; `enrichment_osv.rs:78` osv_fleet_scope_asks_for_sbom_packages_and_finding_aliases; `enrichment_osv.rs:209` osv_full_mirror_stores_every_record; `enrichment_record_issues.rs:55` cna_and_osv_join_on_any_alias_and_keep_their_own_labels | cluster, fast |  |
| 3: Each value shows with its own source label; no source overwrites another | P1 | FULL | `enrichment_record_issues.rs:55` cna_and_osv_join_on_any_alias_and_keep_their_own_labels; `lib/design/TechnicalDetails.test.ts:34` every datum carries its source and retrieval day; the raw EPSS value names its CVE alias; `routes/(app)/needs-attention.test.ts:173` the Overview: one tab, the title, the sentence and its source, severity and the facts | cluster, fast |  |
| 4: Software detail and the Issues detail: the block lists each source with its time; the strip has an entry for each enrichment source | P1 | FULL | `routes/(app)/needs-attention.test.ts:213` a KEV-listed issue: the pill with a grey KEV tag, and the technical details with every source (Story 4.3); `lib/design/TechnicalDetails.test.ts:34` every datum carries its source and retrieval day; the raw EPSS value names its CVE alias; `lib/posture/posture.test.ts:203` the strip draws each enrichment source in plain words with its term small (Stories 4.3, 4.4); `routes/(app)/stale-feeds.test.ts:51` the strip turns amber with the age in words; `routes/(app)/home.test.ts:180` a stale source turns amber with a dot and its age in words; the term is small in text-3; `posture.rs:105` the_posture_counts_states_gaps_and_sources | fast, cluster |  |
| 5: A later correction is a superseding version | P1 | FULL | `enrichment_records.rs:226` a_corrected_record_supersedes_and_keeps_its_history; `enrichment_osv_refetch.rs:18` a_fleet_record_not_fetched_for_7_days_is_fetched_again_and_superseded | cluster |  |

### Story 4.5: Offline feed bundle format and creation

| AC | Priority | Coverage | Main tests | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: Bundle format recorded as an `architecture.md` amendment and approved | P2 | DOCUMENT | `architecture.md:335` "Offline feed bundles (ARCH20, decided 2026-12-12, Story 4.5)" items 1-8; `spec-4-5` Change Log: "Unattended: plan approved" | document |  |
| 2: `bundle create` writes one archive with every feed and a manifest; CVE List as deltas on a base; OSV in the configured mode; a small fleet bundle | P1 | PARTIAL | `bundle_create.rs:57` a_fleet_bundle_holds_every_feed_with_its_manifest; `bundle_create.rs:338` a_current_base_carries_no_cve_list_file; `bundle_create_plans.rs:74` a_scope_without_a_base_gets_a_baseline; `bundle_create_plans.rs:137` a_baseline_in_a_later_release_of_its_day_is_found; `bundle_create_plans.rs:164` a_full_mode_scope_carries_the_mirror_and_the_deltas; `bundle_create.rs:261` without_a_scope_the_bundle_is_complete | cluster | G7 |
| 3: The scope manifest lists IDs and package coordinates only, and `create` uses it | P0 | FULL | `bundle_scope.rs:73` the_scope_lists_only_vulnerability_ids_and_package_coordinates; `bundle_create.rs:215` fleet_osv_asks_only_for_the_scope; `bundle_create_preconditions.rs:41` a_bad_scope_is_refused_before_any_download; `feeds/bundle/tests/scope.rs:33` a_scope_that_breaks_a_rule_is_refused | cluster, fast |  |
| 4: The manifest is signed with cosign and the offline command is printed; the `signing` module; the pinned cosign in the image | P0 | FULL | `bundle_signing.rs:53` the_manifest_is_signed_and_the_printed_command_verifies; `bundle_signing.rs:126` the_key_password_reaches_cosign_only_through_its_environment; `bundle_signing.rs:233` the_image_and_the_gate_pin_the_same_cosign; `bundle_operator.rs:46` relative_key_paths_sign_and_the_printed_command_verifies; `perf/reeval/record.md:61` bundle smoke row: `bundle create` of the built image, then the import | fast, perf-record |  |
| 5: Any changed byte fails verification | P0 | FULL | `bundle_verify.rs:85` any_changed_byte_fails_verification; `bundle_verify.rs:115` another_key_fails; `bundle_verify_tar.rs:18` an_added_removed_or_repeated_entry_fails; `bundle_verify_tar.rs:81` a_changed_header_padding_or_end_fails; `feeds/bundle/tests/tar.rs:44` a_change_to_any_byte_that_is_not_entry_data_is_refused | fast |  |

### Story 4.11: Signed ledger checkpoints (high risk)

| AC | Priority | Coverage | Main tests | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: The three decisions recorded in `architecture.md` (Retention) and approved | P2 | DOCUMENT | `architecture.md:258` Retention item 2 "Decisions (Story 4.11, 2026-12-13)"; `spec-4-11` Change Log 2026-12-13: "Unattended: plan approved" | document |  |
| 2: A daily checkpoint by default; the interval is a Helm value | P2 | FULL | `chart-signing.test.mjs:93` the checkpoint interval is 24h unless the value sets another; `evidence/checkpoint/tests.rs:27` the_interval_is_daily_unless_set_and_never_zero; `ledger_checkpoints.rs:205` a_checkpoint_follows_each_interval_and_skips_an_idle_ledger | fast, cluster |  |
| 3: The operator key, or a chart-generated P-256 key kept in a named Secret; each public key in the ledger; the private key never in the database, API or logs | P0 | FULL | `chart-signing.test.mjs:34` the chart generates and keeps a P-256 key unless an existing Secret is set; `ledger_checkpoint_key.rs:52` each_public_key_in_use_is_appended_once; `ledger_checkpoint_key.rs:101` an_operator_cosign_key_signs_the_checkpoints; `ledger_checkpoint_key.rs:138` a_missing_or_unreadable_key_refuses_the_start; `ledger_checkpoint_secrecy.rs:21` the_private_key_never_reaches_the_database_the_api_or_the_logs; `airgap.spec.ts:159` the redeploy keeps the signing key, so the ledger and its checkpoints verify | fast, cluster, e2e |  |
| 4: A signed checkpoint entry, the same bytes outside the database and never overwritten; a signing failure keeps the previous one, shows in health and is retried | P0 | FULL | `ledger_checkpoints.rs:62` a_checkpoint_seals_the_head_and_is_kept_outside_the_database; `ledger_checkpoint_failures.rs:50` a_signing_failure_keeps_the_previous_checkpoint_and_is_retried; `ledger_checkpoint_failures.rs:250` an_outside_checkpoint_is_never_overwritten; `ledger_checkpoint_failures.rs:139` a_failed_outside_write_is_written_from_the_ledger; `blob/once.rs:117` a_write_once_put_never_replaces_and_accepts_the_same_bytes | cluster, fast |  |
| 5: Verification checks each checkpoint signature and position with keys from outside the database; a recompute, a removed tail and another key are reported | P0 | FULL | `ledger_checkpoint_tamper.rs:43` a_full_recompute_fails_at_the_first_checkpoint_after_the_change; `ledger_checkpoint_tamper.rs:100` a_removed_tail_ends_before_the_newest_outside_checkpoint; `ledger_checkpoint_tamper.rs:133` a_checkpoint_signed_with_another_key_is_refused; `ledger_checkpoint_tamper.rs:279` an_older_checkpoint_appended_again_is_refused; `ledger_checkpoint_trust.rs:76` an_unreadable_object_store_never_reports_intact | cluster |  |
| 6: The verification answer names the latest checkpoint, its time and the uncovered entries; the README has the offline command and the limits | P1 | FULL | `ledger_checkpoints.rs:254` the_verification_names_the_latest_checkpoint_and_the_uncovered_entries; `chart-signing.test.mjs:105` the README gives the offline verification command and states the limits; `airgap.spec.ts:159` the redeploy keeps the signing key, so the ledger and its checkpoints verify | cluster, fast, e2e |  |

### Story 4.12: OSV without package names by default

| AC | Priority | Coverage | Main tests | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: Mode unset or `ids`: only `GET /v1/vulns/{id}` for in-scope aliases; no package name, version or purl is sent | P0 | FULL | `enrichment_osv_privacy.rs:100` by_default_osv_is_asked_by_vulnerability_id_only; `enrichment_record_issues.rs:55` cna_and_osv_join_on_any_alias_and_keep_their_own_labels; `enrichment/schedule.rs:181` the_osv_mode_is_ids_unless_fleet_or_full_and_nothing_else | cluster, fast |  |
| 2: `fleet` mode sends no package of the exclusion list; the log gives a count only; a bad entry refuses the start | P0 | FULL | `enrichment_osv_privacy.rs:137` fleet_mode_leaves_out_the_exclusion_list; `feed_settings.rs:10` a_bad_setting_refuses_to_start; `enrichment/osv/exclude.rs:136` an_entry_that_is_not_a_purl_prefix_is_refused_by_name; `enrichment/osv/exclude.rs:170` a_prefix_matches_decoded_and_without_ascii_case | cluster, fast |  |
| 3: `bundle scope`: no package in `ids` mode, no excluded package in `fleet` mode; `create`, `verify` and the manifest accept `ids` | P0 | FULL | `bundle_scope_privacy.rs:54` the_scope_holds_no_excluded_package_and_ids_mode_no_package; `bundle_create_plans.rs:226` an_ids_scope_carries_the_records_of_its_ids; `feeds/bundle/tests/manifest.rs:54` a_manifest_that_breaks_a_rule_is_refused | cluster, fast |  |
| 4: An upgrade with the value unset runs `ids`; the README states the change | P0 | FULL | `enrichment/schedule.rs:181` the_osv_mode_is_ids_unless_fleet_or_full_and_nothing_else; `chart-sbom.test.mjs:94` the OSV mode is a Helm value; `enrichment_osv_privacy.rs:100` by_default_osv_is_asked_by_vulnerability_id_only; `charts/armoury/README.md:383` "Upgrade note (Story 4.12)" | fast, cluster, document |  |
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
| 1: Fleet-wide re-evaluation within one hour, each stage measured; a full re-check measured; the choice recorded (ARCH6) | P1 | PARTIAL | `perf/reeval/record.md:65` row 2026-12-19T06:22Z online, 3,030 images: miss (delta, delta re-match, delta posture); diff 27m 48s; subset 2,828 of 3,030; re-match not done, projected 3.8 h; total projected 4.3 h; full re-check not done (638 of 3,030, projected 4.8 h); choice delta; `perf/reeval/record.md:67` row 2026-12-20T00:23Z online, 3,030 images: miss; diff 24m 39s; total projected 18.6 h; full re-check projected 3.8 h; choice delta; `perf/reeval/record.md:68` row 2026-12-21T23:05Z online, 3,030 images: fail at driver (no measurement); `reeval.test.mjs:64` reeval measure times the stages, the full re-check, each re-join, the gates and the row; `reeval.test.mjs:267` perf:reeval records pass, miss, smoke and fail rows, adds none on interrupt and always deletes its namespace; `architecture.md:361` Delta or full (Story 4.8, ARCH6, measured 2026-12-19): the delta stays | perf-record, fast, document | G4 |
| 2: An enrichment-only update completes within the one-hour bound | P1 | FULL | `perf/reeval/record.md:64` row 2026-12-19T06:22Z: KEV 0m 30s, EPSS 0m 46s, CVE List 6m 01s, OSV 0m 32s; `perf/reeval/record.md:66` row 2026-12-20T00:23Z: KEV 0m 26s, EPSS 0m 37s, CVE List 7m 25s, OSV 0m 31s; `reeval.test.mjs:64` reeval measure times the stages, the full re-check, each re-join, the gates and the row | perf-record, fast |  |
| 3: A bundle import of the same delta meets the same bound | P1 | PARTIAL | `perf/reeval/record.md:66` row 2026-12-19T06:54Z bundle, 3,030 images: miss (bundle, bundle re-match, bundle posture); import 4m 43s; diff 23m 31s; subset 2,828 of 3,030; 368 rescanned in 2.6 h; projected 20.5 h; `perf/reeval/record.md:62` row 2026-12-18T19:46Z bundle, 50 images: smoke, 30m 42s from upload start to done; `reeval.test.mjs:64` reeval measure times the stages, the full re-check, each re-join, the gates and the row | perf-record, fast | G5 |
| 4: Results in the committed record; a miss is a blocking finding with the R11 fallback evaluated | P1 | FULL | `perf/reeval/record.md:64-66` three full rows, each a miss with its R11 line; `deferred-work.md` DW-181: open, high, owner Daniel, blocking; `reeval.test.mjs:267` perf:reeval records pass, miss, smoke and fail rows, adds none on interrupt and always deletes its namespace | perf-record, document, fast |  |
| 5: The load test is its own mise task outside `mise run check` | P2 | FULL | `reeval.test.mjs:267` perf:reeval records pass, miss, smoke and fail rows, adds none on interrupt and always deletes its namespace; `check.test.mjs:47` check, check:fast and ci:cluster run their steps in order and stop at the first failure | fast |  |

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
| 3: cosign through `tools`, credentials in a Docker config of the 0700 run folder of the call, result in the ledger, re-check on a policy change | P0 | FULL | `signature_cosign_calls.rs:76` the_registry_password_reaches_cosign_only_in_its_docker_config; `signature_checks.rs:38` discovery_checks_with_cosign_and_ledgers_the_result; `signature_checks.rs:139` a_policy_change_rechecks_without_an_sbom_job; `inventory/signatures/cosign.rs:121` tests::a_call_has_credentials_only_in_its_docker_config; `signature_helm.rs:26` a_withdrawn_helm_list_trusts_nobody | cluster, fast |  |
| 4: Air-gapped: no network call for keys; keyless uses the offline trusted root; no call to Fulcio, Rekor or TUF | P0 | FULL | `signature_cosign_calls.rs:167` cosign_reaches_only_the_registry; `signature_trusted_root.rs:24` a_replaced_trusted_root_is_the_only_trust_anchor; `signature_guard.rs:50` the_proxy_of_a_check_refuses_sigstore_and_tunnels_other_hosts; `airgap.spec.ts:111` air-gapped control plane makes no outbound connections @VAL-13 | cluster, e2e |  |
| 5: "Signed" reads "Yes" only for a verified trusted signature; plain words for each other state; never hidden, no severity colour; a type that is not checked says so | P0 | FULL | `routes/(app)/software/software-signature.test.ts:62` %s reads its plain words; `routes/(app)/software/software-signature.test.ts:70` only a verified signature reads "Yes"; `signature_failures.rs:35` a_registry_failure_is_failed_with_its_reason_and_retried; `signature_failures.rs:223` a_signature_read_that_the_registry_fails_is_failed_never_not_signed | fast, cluster |  |
| 6: A tampered image, a removed key and a keyless identity that does not match are never verified | P0 | FULL | `signature_refusals.rs:49` a_tampered_image_is_not_verified; `signature_refusals.rs:92` a_removed_key_is_not_verified; `signature_refusals.rs:146` a_keyless_identity_that_does_not_match_is_not_verified; `inventory/signatures/outcome/tests.rs:33` only_a_json_answer_for_this_digest_is_verified | cluster, fast |  |
| 7: `GET /api/v1/artifacts/{id}` includes the signature result | P1 | FULL | `signature_detail.rs:26` the_detail_carries_the_signature_result; `signature_checks.rs:38` discovery_checks_with_cosign_and_ledgers_the_result | cluster |  |

### Story 4.13: OSV findings for vulnerabilities that Grype misses

| AC | Priority | Coverage | Main tests | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: The design recorded in `architecture.md` and approved | P2 | DOCUMENT | `architecture.md:223-230` "OSV findings ... Decided 2026-12-20"; `spec-4-13` Change Log: "Unattended: plan approved" | document |  |
| 2: An OSV finding for npm, PyPI, Go and crates.io that Grype misses, with its source; none in `ids` mode; what is and is not counted as `not_evaluated` | P1 | FULL | `osv_findings.rs:43` fleet_mode_makes_a_finding_for_a_record_grype_misses; `bundle_import_osv.rs:25` an_imported_osv_snapshot_makes_findings_only_in_the_instances_own_mode; `osv_modes.rs:97` pypi_go_and_crates_packages_meet_their_records; `osv_passes.rs:57` a_new_osv_snapshot_is_evaluated_and_recorded; `scan/osv/tests.rs:187` each_other_language_package_is_counted_and_no_distribution_package_is; `osv_findings.rs:91` ids_mode_makes_no_osv_finding_and_the_feeds_say_so | cluster, fast |  |
| 3: A later Grype match leaves one finding; a withdrawn record removes its OSV finding | P1 | FULL | `osv_findings.rs:146` a_grype_alias_of_the_record_keeps_one_finding; `osv_passes.rs:22` a_withdrawn_record_removes_its_finding; `scan/osv/tests.rs:82` records_that_alias_each_other_give_one_finding_with_the_cve_key | cluster, fast |  |
| 4: A new OSV snapshot: the findings are evaluated again within the one-hour bound, and the evaluation is in the ledger | P1 | PARTIAL | `osv_passes.rs:57` a_new_osv_snapshot_is_evaluated_and_recorded; `osv_passes.rs:22` a_withdrawn_record_removes_its_finding; `bundle_import_osv.rs:25` an_imported_osv_snapshot_makes_findings_only_in_the_instances_own_mode; `osv_modes.rs:56` a_mode_that_returns_on_the_same_snapshot_gets_a_pass | cluster | G9 |

## Gaps

### Criteria below FULL

| Gap | AC | Priority | Coverage | What is not established | Ledger |
| --- | --- | --- | --- | --- | --- |
| G4 | 4.8 AC 1 | P1 | PARTIAL | "completes within one hour": NOT MET (projected 4.3 h and 18.6 h). The re-match time and the full re-check are projections from a sample, because the runs did not end. | DW-181, Story 4.15 |
| G5 | 4.8 AC 3 | P1 | PARTIAL | "it meets the same bound": NOT MET (projected 20.5 h by bundle). Only the 50-image row is below one hour. | DW-181, Story 4.15 |
| G7 | 4.5 AC 2 | P1 | PARTIAL | "a routine fleet-scoped bundle stays in the low hundreds of MB": no test and no record has the size. The other half of G7 (DW-178) is closed. | DW-194 |
| G9 | 4.13 AC 4 | P1 | PARTIAL | "within the same one-hour bound": the only assertion is on one artifact, so it cannot fail. No measure at 3,030 images. | DW-194, DW-181 |

Risk: G4 and G5 are high. G9 is medium. G7 is low. Closed since the first run: G1, G2, G3, G6, G8, G10, G11, G12.

### Findings across stories

- **DW-181 is deferred, not solved.** Story 4.8 AC 4 calls a miss a blocking finding. Daniel's decision of 2026-12-21
  replaces the block with Story 4.15.
- **Real tools in CI (better than in the first run).** `reeval_equivalence.rs` runs the real Grype, `grype db diff` and
  the product's selection on two real DBs, cut to the records of 16 one-package SBOMs. Each feed source is still a stub,
  and no CI tier runs a signed bundle import in the built image (DW-158).
- **Most UI criteria rest on rendered fixtures.** No Playwright spec shows the exploited marker, the stale strip, the
  end-of-life line or the OSV source from served data.
- The errors of the `AC-to-test` tables (JSON field `tableErrors`) are as in the first run.

### Weak spots in criteria that are FULL

- **4.2 AC 2:** no Java and no Python-package finding changed between the two DBs, so those two rest on unit tests. A
  manual check on 14 real images and the full DBs found 677 changed findings and none that the selection misses; it used
  a Python copy of the key rules.
- **4.4 AC 2:** the real CVE List release layout is known from manual checks. The stub follows the code.
- **4.2 AC 4 (DW-145):** nothing shows while `grype db diff` runs when no older run waits.
- **4.5 AC 3:** in `fleet` mode a private Go module path reaches `api.osv.dev` unless `osv.exclude` names it. `ids` is
  the default.
- **4.11 AC 3:** a GitOps render without `lookup` makes a new signing key each time; the README warns.
- **4.11 AC 5 (DW-167, DW-168):** a database clock that goes back, or a person who can also delete the outside objects,
  gives `intact` for a removed tail.
- **4.13 AC 3 and AC 4 (DW-199, by reading):** a scan that commits during an OSV activation can miss the new snapshot until
  the next snapshot or scan.
- **4.10 AC 5 (DW-190):** a failed read of one bundle among several reads `untrusted`, not `failed`.

## Recommendations

1. **Story 4.15:** make the re-evaluation meet one hour, then run `mise run perf:reeval` one time on both paths. Record
   the OSV pass in `fleet` mode and the size of bundle B in the same run. This can close the four open gaps.
2. **Stories 5.2, 5.4 and 6.3** hold the clauses that moved there. Their traces must check them.
3. **DW-158:** a CI tier that imports a signed bundle with the built image.

## For Daniel

- **Decide if `main` moves.** The gate is CONCERNS. The known miss is DW-181 (hours in place of one hour at 3,030
  images).
- **DW-109 and DW-111 (from Epic 2)** are still open: the read p95 (findings 7.2 s against 500 ms) and the 18-hour gate
  of the first evaluation, on the same fleet.
- **Stray jj commits:** `zzptqnxw` is divergent, and `6eaddea22e23` and `e8df17aae95f` are local copies of
  pushed changes that edits after the push made. Their content is in `develop`. Only you can abandon them.
- **Subagent tool:** `pi-aio` starts `pi` by default, and Daniel now uses `pi-bolt`, so each subagent fails. Set
  `AIO_SUBAGENT_PI_BINARY=pi-bolt` in the shell that starts `pi-bolt` (`subagents/runner.ts`, `childAgentBinary`).
- **Linear:** Stories 4.12 to 4.15 and the changed stories are not published (the free issue limit).

The confirmations of the unattended decisions are in the first version of this report (`601a67fad4e3`) and in
`_bmad-output/implementation-artifacts/epic-4-unattended-decisions.md`.

## Next Actions

1. Daniel decides if `main` moves to the close commit and gets the epic tag.
2. The Epic 4 retrospective is optional.
3. Story 4.15 runs before, or with, the next work at the scale anchor.

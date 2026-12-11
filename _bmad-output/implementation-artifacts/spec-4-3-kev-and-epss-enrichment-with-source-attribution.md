---
title: 'Story 4.3: KEV and EPSS enrichment with source attribution'
type: 'feature'
created: '2026-12-11'
status: 'done'
baseline_commit: '3b43c8ba1f221ef310232adfe69142f553c70e4a'
route: 'dispatch'
risk: 'normal'
review_loop_iteration: 0
story_key: '4-3-kev-and-epss-enrichment-with-source-attribution'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-4-context.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Issues carry `kev: false` as a constant (`posture/issues/store.rs:17`), and no finding has an EPSS value or a CVSS score, so nobody can see which findings are exploited or likely to be.

**Approach:** A new `enrichment` module fetches the CISA KEV catalogue and the EPSS scores on a 6 h schedule in connected mode, validates each document and activates it as a new snapshot (source, version, retrieved_at) with a ledger entry, in one transaction. The issue reads join the current snapshots to findings on any alias at read time, so a new snapshot re-joins without re-matching SBOMs. The scan also keeps the Grype record's CVSS. Home and Software show the Actively exploited marker, and Home's issue overview shows the pill, the KEV tag and the technical-details block.

## Acceptance Criteria (from epics.md, Story 4.3)

**Given** connected mode
**When** the enrichment schedule fires (default every 6 h, Helm value, PROC2)
**Then** the `enrichment` module fetches the CISA KEV catalogue and EPSS scores, validates them, and stores each snapshot with source, source version/date and retrieved_at, appended to the evidence ledger (FR11, FR12, ARCH21).

**Given** a new enrichment snapshot
**When** it is applied
**Then** findings are re-joined to the new enrichment without re-matching SBOMs, matching KEV entries and EPSS scores on any alias of the finding's vulnerability (ARCH38), and each enrichment datum on a finding carries its source and retrieval time.

**Given** an issue in the UI (Home, Issues, Software detail)
**When** it is KEV-listed (the KEV catalogue lists any alias of its vulnerability, ARCH38)
**Then** list rows show "Actively exploited" as clay text with a pulse icon (never dropped when a row truncates), detail views show the Actively exploited pill with a grey "KEV" tag, and the technical-details block lists KEV, CVSS and the raw EPSS value with source and retrieval time; EPSS is never shown as a rating, tag, column or hover score (UX-DR9, FR12).

**Given** a fetch or validation failure
**When** enrichment runs
**Then** the previous snapshot stays active and the source is reported stale — never partially applied (ARCH20 R8).

**Given** air-gapped mode
**When** the schedule would fire
**Then** no outbound request is made; enrichment arrives only by bundle (NFR4).

## Boundaries & Constraints

**Always:**
- Sources: KEV `https://www.cisa.gov/sites/default/files/feeds/known_exploited_vulnerabilities.json` (`catalogVersion`, `dateReleased`, `count`, `vulnerabilities[].cveID`, `dateAdded`); EPSS `https://epss.empiricalsecurity.com/epss_scores-current.csv.gz` (302 to the dated file; line 1 `#model_version:<v>,score_date:<RFC 3339>`, then `cve,epss,percentile`; about 425,000 rows, 2.8 MB).
- Validation, else the whole document is refused: KEV `count` equals the number of entries and is above 0, each `cveID` matches `^CVE-\d{4}-\d{4,}$` and is unique, each `dateAdded` is a date, `catalogVersion` is not empty, `dateReleased` is a time; EPSS gunzips completely, has the comment line and the exact header, and each row has a unique CVE ID and two values in [0, 1]. Size caps before and after gunzip.
- A snapshot is new when its SHA-256 differs from the current snapshot of that source; else only the in-memory last check advances. Activation inserts the snapshot, its entries, the ledger entry (`enrichment.kev.activated` or `enrichment.epss.activated`, actor `system:enrichment`, payload: url, version, published, retrieved_at, checksum, entries; EPSS adds the model version) and deletes the older snapshot's entries in one transaction. Snapshot rows stay forever.
- The current snapshot of a source is its newest row. Reads join it on `= ANY(f.aliases)`. `kev` of an issue is true when any place's alias is listed; the details use every place of the issue (the highest EPSS value, the earliest KEV `dateAdded`).
- CVSS: each `cvss[]` entry of the Grype key record and its related records (`record`, optional `source`, `version`, `vector`, `base_score`), stored as `scan.findings.cvss jsonb`; NULL means scanned before this story and reads as not recorded yet. Its retrieval time is the Grype DB's `activated_at`, as for the issue sentence.
- Staleness (Story 4.7 refines it): a source is stale with the reason after a failed fetch or validation until the next success, and stale when it has no snapshot or its last successful check is more than 48 h old.
- Decided (unattended, recommended): the Issues list and its detail are Epic 5 and reuse this story's marker and block; the freshness strip gains the drawn KEV entry ("Exploited list" · KEV); EPSS staleness shows in the API freshness and caveats until Story 4.4 sets its strip label.

**Never:**
- No outbound request in air-gapped mode (no spawn); no bundle import (Stories 4.5 and 4.6).
- No re-match, scan job, finding write or history version on a new snapshot.
- No EPSS rating, tag, column, `title` or hover text; its raw value appears only in the technical-details block.
- No partial snapshot: a failure leaves the database and the current snapshot unchanged.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
| First fetch | no snapshot | KEV and EPSS snapshots, two ledger entries; issues join them | N/A |
| Unchanged | same SHA-256 | no row, no entry; last check advances | N/A |
| Alias join | key GHSA-x, alias CVE-y on KEV | issue `kev: true`, details name CVE-y's KEV and EPSS data | N/A |
| Bad document | KEV count mismatch, truncated gzip, EPSS 1.2 | nothing written; previous stays; feed stale with reason; caveat | logged with reason; retried with backoff |
| HTTP failure | 500 or timeout | as bad document | as above |
| Old finding | `cvss` NULL | block says CVSS not recorded yet | N/A |
| Air-gapped | `ARMOURY_AIR_GAPPED=true` | no request; feeds stale with no snapshot | N/A |

</frozen-after-approval>

## Code Map

- `control-plane/src/feeds/{schedule.rs,listing.rs,update.rs,mod.rs}` -- the pattern to copy: `update_every` (start, interval, `inventory::backoff`), `interval_from_env` via `postgres::parse_timeout`, `Source { http, url }` with a test-only URL env that warns, `error.without_url()`, in-memory `UpdateFailure`, `record()` with `evidence::append(&mut tx, &evidence::Fact {..})`, `retrieved_at` rounded to microseconds.
- `control-plane/src/main.rs:182-222` -- interval, `(!air_gapped).then(source)`, `tokio::spawn`; `main.rs:348` `grype_db_source()` builds the reqwest client (`no_proxy`, 10 s connect). Pass the enrichment handle to `posture::Posture::new` (l.236).
- `Cargo.toml` -- `reqwest =0.13.5` (rustls only), `flate2 =1.1.11`, `sha2`; no CSV crate: parse lines by hand.
- `control-plane/src/scan/grype.rs` (297 lines) -- `Record`, `Finding`: add CVSS; consider `grype/cvss.rs` for the size limit. `scan/store.rs:113` `done` -- insert, update and `IS DISTINCT FROM` lists gain `cvss`. Fixture `control-plane/tests/fixtures/grype-scan.json` has `cvss[]` (with and without `source`).
- `control-plane/src/posture/issues/{store.rs,mod.rs}` -- `listed()` `false AS kev` (l.17), `page()` lateral reads (add the details there, per page row only), `Row`; `FindingGroup::new` (`mod.rs:119`).
- `control-plane/src/posture/{mod.rs:123-139,freshness.rs,caveats.rs}` -- freshness list, `sources()`, caveat sentences; `posture/tests.rs` is 348 lines: put new tests in a new file.
- `control-plane/src/postgres/migrate.rs:181-243` -- `grant()` list; `control-plane/tests/grants.rs`.
- `api/openapi.yaml` -- `FindingGroup` (l.2036), `ProvenanceSource.name` (l.1795), `FreshnessFeed.feed` (l.1898); then `mise run gen:api`.
- `charts/armoury/charts/control-plane/{values.yaml:60-66,templates/deployment.yaml:62}` -- `feeds.updateInterval` pattern for `enrichment.updateInterval`.
- `control-plane/tests/{feed_updates.rs,scan_feeds.rs:115-157,blackbox/grype_listing.rs,blackbox/feed_stub.rs}` -- served stub, `served()` with a 1 s interval, `becomes_true`, the air-gapped request check; register files in `tests/database.rs`.
- `web/src/routes/(app)/NeedsAttention.svelte:58-68` (marker without `shrink-0`), `IssueOverview.svelte:43-84` (pill, source line pattern, facts), `software/IssueRows.svelte:19-27` (no marker); `web/src/lib/messages/issues.ts` (`exploited`, `SOURCE_TERMS`, `retrieved`); `web/src/lib/posture/posture.ts:158` `freshnessItems` (maps any non-vulnerability feed to packages: map by feed name).
- UX: DESIGN.md `:314-329` (exploited text 13 px, pill 14 px, kev-tag mono-small chip `text-2` `rounded.xs`), `:723` (technical details: mono 12 px, line-height 1.75, `text-2`, under a rule, sans 13 px 600 heading). Icon: lucide `Activity`.

## Tasks & Acceptance

**Execution:**
- [x] T1 `control-plane/migrations/0025_enrichment.sql` -- schema `enrichment`: `snapshots (id identity PK, source kev|epss, version, published, retrieved_at, checksum sha256 CHECK, entries, UNIQUE (source, checksum))`, `kev (snapshot_id FK, cve_id, date_added, PK)`, `epss (snapshot_id FK, cve_id, value numeric CHECK 0..1, PK)`; `scan.findings.cvss jsonb` and the same column on its history table; grants in `migrate.rs` (snapshots SELECT, INSERT; entries SELECT, INSERT, DELETE).
- [x] T2 `control-plane/src/enrichment/{mod.rs,kev.rs,epss.rs,store.rs,schedule.rs}` (new, tests beside) -- `Enrichment` (pool, per-source last check and failure), `Source` (client, two URLs, test overrides `ARMOURY_TEST_KEV_URL`, `ARMOURY_TEST_EPSS_URL`), parse and validate, activate, `update_every`, `interval_from_env` (`ARMOURY_ENRICHMENT_UPDATE_INTERVAL`, 6 h), one `thiserror` enum.
- [x] T3 `control-plane/src/main.rs`, chart values and deployment -- wire and spawn (not air-gapped); `enrichment.updateInterval: 6h`.
- [x] T4 `control-plane/src/scan/grype.rs`, `scan/store.rs` -- parse and store CVSS.
- [x] T5 `posture/issues/{store.rs,mod.rs}`, `api/openapi.yaml` -- `kev` from the current KEV snapshot; `FindingGroup.details` (`aliases`; optional `kev {added, version, retrieved_at}`; optional `epss {value, vulnerability_id, version, retrieved_at}`; optional `cvss[] {record, source?, version, vector, base_score, retrieved_at}`); `mise run gen:api`.
- [x] T6 `posture/{mod.rs,freshness.rs,caveats.rs}`, `api/openapi.yaml` -- freshness `kev`, `epss`; sources `kev`, `epss`; a caveat per stale source.
- [x] T7 web -- `lib/design/ExploitedText.svelte` (clay text, `Activity`, `shrink-0`) in `NeedsAttention.svelte` and `software/IssueRows.svelte`; `IssueOverview.svelte`: grey KEV tag beside the pill, `TechnicalDetails.svelte` (ID, aliases, KEV, each CVSS, raw EPSS, each with source and retrieval date); messages in `lib/messages/issues.ts`; `freshnessItems` KEV entry, no EPSS entry.
- [x] T8 tests in the AC-to-test table; served stub `tests/blackbox/enrichment_stub.rs` (publish, fail, tamper, request log).

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
| 1 Schedule, fetch, validate, store with source, version, retrieved_at, ledger | `control-plane/tests/enrichment_updates.rs::kev_and_epss_snapshots_are_stored_attributed_and_ledgered`; `enrichment_updates.rs::an_older_document_never_replaces_the_current_snapshot`; `control-plane/src/enrichment/kev/tests.rs::{a_valid_catalogue_keeps_its_version_release_and_entries, a_catalogue_that_fails_any_check_is_refused_whole}`; `enrichment/epss/tests.rs::{valid_scores_keep_the_model_the_date_and_each_raw_value, scores_that_fail_any_check_are_refused_whole, a_truncated_or_oversized_gzip_is_refused}`; `enrichment::schedule::tests::the_interval_needs_a_unit_and_is_never_zero`; `mise-tasks/check/chart-sbom.test.mjs::KEV and EPSS are fetched at the enrichment interval` | DB (served), unit, chart | pass |
| 2 Re-join without re-match, any alias, source and time per datum | `control-plane/tests/enrichment_issues.rs::a_new_snapshot_rejoins_issues_by_any_alias_without_a_scan` (two matching aliases: earliest KEV date, highest EPSS); `enrichment_issues.rs::a_kev_listed_issue_below_critical_needs_attention` (DW-113 G14; KEV first, cursor, `exploited`) | DB (served) | pass |
| 3 Marker, pill and KEV tag, technical details, no EPSS rating | `web/src/routes/(app)/needs-attention.test.ts::{an exploited issue says "Actively exploited" in its row…, a KEV-listed issue: the pill with a grey KEV tag, and the technical details with every source (Story 4.3)}`; `software/software-detail.test.ts::Issues: a KEV-listed issue says Actively exploited in clay with the pulse icon, never shrunk (Story 4.3)`; `web/src/lib/design/TechnicalDetails.test.ts` (3 tests); `scan::grype::tests::cvss_comes_from_the_own_record_then_the_related_ones`; `control-plane/tests/scan.rs::a_stored_sbom_gets_typed_findings_and_a_ledger_entry` (stored CVSS) | unit, DB | pass |
| 4 Failure keeps the previous snapshot, source stale | `control-plane/tests/enrichment_failures.rs::a_failed_or_invalid_fetch_keeps_the_previous_snapshot_and_is_stale`; `posture::freshness::tests::an_enrichment_source_is_stale_without_a_snapshot_after_a_failure_or_48_hours_or_7_days_air_gapped`; `posture::enrichment_tests::*`; `web/src/lib/posture/posture.test.ts::the strip draws KEV as the Exploited list…` | DB (served), unit | pass |
| 5 Air-gapped: no request | `control-plane/tests/enrichment_failures.rs::air_gapped_makes_no_enrichment_request` | DB (served) | pass |

## Deferred work in scope

- DW-113 (G14): this story adds the exploited data branch of the Needs-attention rule (AC 2 row); the G7 and licence branches stay with Stories 5.3 and 7.4.
- DW-93 (`main.rs` `RESCUE_AFTER`) and DW-96 (`scan/`): this story changes those files for other reasons; both keep their owners.

## Design Notes

- Read-time join is the re-join: a new snapshot changes what the next read sees, with no write to findings. ponytail: `listed()` hash-joins every finding's unnested aliases to the KEV entries on each read; the Story 2.13 materialised read model is the upgrade if p95 misses.
- CVSS is a content change: the first rescan of an artifact after this story records `cvss` and counts its findings as changed (history versions and `scan.reevaluated` lists), one time.

## Verification

**Commands:**
- `mise run check:test-db` -- expected: the enrichment, issues and scan DB tests pass.
- `mise run check` -- expected: green.

**Manual checks:**
- `mise run dev` after `dev:migrate`: two `enrichment.*.activated` entries from the real sources; `GET /api/v1/findings` shows `kev` and `details`; Check again on one software records CVSS; Home shows the marker, pill, tag and block.

## Spec Change Log

## Review Triage Log

Review pass 1 (2026-12-11), four layers on `anthropic/claude-fable-5-2` (blind, edge, verification gap, acceptance auditor), diff 204 kB (`3b43c8ba..@`). The implementation subagent's run had ended, so a new worker applied the patches.

| # | Layer | Finding | Verdict | Evidence / route |
| 1 | blind, edge, gap, auditor | A document older than the current snapshot (a stale cache, or a re-served earlier file) either becomes current or is refused as invalid, so the source turns stale although the current snapshot is newer | medium | `update.rs` compares only the current checksum; `store.rs` refuses a stored checksum with `Error::Invalid`. Patch: a document whose `published` is earlier than the current snapshot's, or whose checksum is already stored, is "not newer": nothing written, no failure, the last successful check does not advance; served test A, B, then A. |
| 2 | blind, edge | Two pods activate at once: the loser of the same document reports stale; two different documents leave both entry sets | low | Rolling update overlap. The same-document case falls into patch 1 (a stored checksum is "not newer"). The two-document case: reads filter on the newest id, the next activation deletes the rest. Rejected: low, rare, needs a lock. |
| 3 | blind, edge | The block says "not listed" and "no score" when no KEV or EPSS snapshot exists (air-gapped, before the first fetch) | medium | `TechnicalDetails.svelte` has no way to tell absence from "not listed". Patch: Home passes whether each snapshot exists (posture freshness `as_of`) and the block says that no data is loaded yet; no API change. |
| 4 | blind | `ProvenanceSource` says every checked artifact's issues join kev and epss, but the artifact detail lists no such source | low | `inventory/software/detail.rs` unchanged. Patch: scope the OpenAPI wording to the posture answer. |
| 5 | blind | The representative place can have NULL CVSS while another place has it | medium | `page()` orders by rank, then `ev.evaluated_at DESC`; a run-evaluated place reads the run's finish time. Patch: places with CVSS first after rank. |
| 6 | blind | CVSS stays NULL until a rescan, with no backfill | medium | By design (Design Notes), but unselected software keeps "not recorded yet" for a long time. Defer DW-149 (Story 4.4, which adds CNA CVSS beside it). |
| 7 | blind | The KEV join does not use the GIN index | maybe-false (low) | The worker measured 130 ms against 92 ms without the join on 39k findings. Rejected: low; the materialised read model of Story 2.13 is the named upgrade. |
| 8 | blind | 48 h staleness also in air-gapped mode, where a bundle may be 7 days old | low | No effect before Story 4.6, then wrong. Patch: 7 days air-gapped, as `vulnerability_db`. |
| 9 | blind | The raw documents are not kept; an auditor cannot check an entry against its bytes | medium | Decided in the plan (checksum, URL and version in the ledger). Defer DW-150 (Story 4.5, the bundle that needs the documents). |
| 10 | blind, auditor | The block shows the key ID, not the CVE ID | false | Architecture "Vulnerability IDs and aliases": the key ID is the CVE ID when there is one, and "the UI shows the key ID; the other aliases appear in the technical-details block". |
| 11 | blind, edge | `GzDecoder` reads only the first gzip member | low | `epss.rs:44`. Patch: `MultiGzDecoder` and a unit case. |
| 12 | blind, gap, auditor | No test reads the CVSS that a scan stores | medium | `tests/scan.rs` selects no `cvss`; `enrichment_issues.rs` writes it by SQL. Patch: assert the stored entry after a served scan. |
| 13 | blind, gap, auditor | "Earliest KEV date, highest EPSS value" never meets two matching aliases | low | One alias matches in the only test. Patch: a second CVE alias with a later date and a lower value. |
| 14 | gap | The last successful check advancing on an unchanged document is not seen through the schedule | low | Only the unit test builds a `Check`. Patch: assert the posture `as_of` passes the row's `retrieved_at`. |
| 15 | gap | KEV-first order, its cursor and `counts.exploited` are untested with a listed issue | medium | All issue tests have `kev_rank = 1`. Patch: a listed and an unlisted issue of one severity, `limit=1` and the cursor, a critical listed issue for the count. |
| 16 | gap | The "No EPSS scores are present" caveat is never asserted | low | Patch: assert `caveats[5]`. |
| 17 | gap | The selected KEV row colour is untested | low | Patch: render the KEV row selected and match `text-sage-hi`. |
| 18 | gap, blind, auditor | The download size cap is untested | low | The 64 MiB constants need a 64 MiB stub body; the Grype download has the same gap. Rejected: low. |
| 19 | blind | No test that the app login cannot update or delete snapshot rows | low | Grants are SELECT, INSERT. Rejected: low. |
| 20 | blind | The chart test lacks the zero pass-through case | low | The binary refuses zero (unit test). Rejected: low. |
| 21 | auditor | The ledger payload's `version` and `published` are not asserted | low | Patch: two assertions in the stored-snapshot test. |
| 22 | blind, auditor | `AGENTS.md` layout lacks `enrichment/`, the schema and `scan.findings.cvss` | low | Agent-context file. Defer DW-151 (the close stage, as Story 4.2's DW-147). |
| 23 | blind | The interval parser is copied a third time (ARCH25 third use) | medium | `feeds/schedule.rs`, `inventory/reenumerate.rs`, `enrichment/schedule.rs`. Patch: one shared reader beside `postgres::parse_timeout`. |
| 24 | blind, auditor | Files over 300 lines; `enrichment_updates.rs` (341) despite the change log | low | Patch: split `enrichment_updates.rs`. Rejected for `scan/grype.rs` (310), `needs-attention.test.ts` (326), `software-detail.test.ts` (306): warn level. |
| 25 | blind | Gunzip, hash and parse of EPSS run on an async worker | low | About 14 MB every 6 h. Patch: `spawn_blocking` for gunzip and parse. |
| 26 | blind | `details` is optional in the contract but always sent | low | Rejected: low; generated churn. |
| 27 | edge | A very long first line or field makes an unbounded failure reason, kept and served by every posture answer | medium | `epss.rs` quotes whole lines; KEV quotes whole IDs. Patch: quoted text cut at 120 characters. |
| 28 | edge | The first re-evaluation after the upgrade lists every finding as changed | false | Intended: Design Notes "CVSS is a content change ... one time". |
| 29 | edge | An interval above 48 h makes the source stale between checks | low | Chart default 6 h. Rejected: low. |
| 30 | auditor | The AC-to-test table names whole files and omits the interval and staleness tests | low | Rejected as a finding (spec edit); the table is Build's record and is completed at the end of Build. |

## Change Log

- Unattended: plan approved (CHECKPOINT 1, standing approval; risk `normal`: no authentication, authorisation, signing or tamper evidence). Spec about 3,500 tokens, inside the 4,000 target.
- Unattended: three plan choices take the recommended option (Boundaries "Decided"): the Issues list and its detail stay with Epic 5, which reuses this story's marker and block; the strip gains only the drawn KEV entry; CVSS comes from the Grype record in the scan output (Story 4.4 adds CNA CVSS beside it).
- Plan: Linear INF-52 moved to In Progress; the eight task issues stay `pending` in the manifest (save_issue: workspace free issue limit, request a6872ef3cb34a5eb), as Story 4.2's did.
- Build: the AC 2 tests live in `tests/enrichment_issues.rs` (not `enrichment_updates.rs`), split by behaviour to keep files under 300 lines.
- Build: the KEV join in `listed()` is a hash join of the unnested aliases (`kev_findings`), not one index probe per finding: on the dev fleet (39k findings) the probe plan crossed the JIT threshold and took about 1.2 s per query; the hash join takes about 130 ms (92 ms before the join).
- Build: EPSS values accept exponent notation (`4e-05`): the real feed writes 38 small percentiles that way, which the first plain-decimal check refused on the dev deployment. Found on `mise run dev`; unit test added.
- Build: existing tests corrected for the new contract: `tests/issues.rs` (the item has `details`), `tests/posture.rs` (freshness lists `kev` and `epss`; two more caveats with no snapshot), `posture/tests.rs` (sources and caveat counts), `needs-attention.test.ts` (the Overview text ends with the technical details; marker regex), `software-detail.test.ts` (ID class regex). The blackbox serve command points KEV and EPSS at closed ports, as the Grype listing.
- Build: `FindingGroup.details` is optional in the contract and always sent; EPSS staleness shows in the freshness and caveats only (no strip entry), as decided.
- Verified on `mise run dev` after `dev:migrate`: `enrichment.kev.activated` (2026.12.11, 1,826 entries) and `enrichment.epss.activated` (2026-12-11, 425,631 entries, the dated URL, model v2026.06.15) from the real sources; `GET /api/v1/findings` shows `kev` (86 exploited) and `details`; Check again on podinfo recorded CVSS (35 of 43 issues); Home shows the marker, pill, KEV tag, technical details and "Exploited list KEV" in the strip. `mise run e2e`: 55 passed.
- Checks: `check:web`, `check:rust`, `check:lob` (warnings only), `check:test-rust` green; `check:test-db` 214 of 215, the one failure `agent_reconnects::ten_clusters_reconnecting_at_once_keep_the_api_p95_below_1_s` (an `/api/v1/clusters` p95 under full-suite load; it passed alone, and this story does not touch that path).
- Unattended: review pass 1 (four layers on `anthropic/claude-fable-5-2`, 30 findings): 19 patched, 3 deferred (DW-149 to DW-151), 7 rejected, 2 false (Review Triage Log); no `intent_gap` or `bad_spec`. The implementation subagent's run had ended, so a new worker applied the patches.
- Review patch: a document published before the current snapshot, or one already stored, is "not newer": nothing written, no failure, and the last successful check does not advance (`an_older_document_never_replaces_the_current_snapshot`). The block says "no KEV data yet" and "no EPSS data yet" when Home's posture has no snapshot. `postgres::interval_setting` is the one interval reader of the feeds, re-enumeration and enrichment schedules. The AC 4 and 5 served tests moved to `tests/enrichment_failures.rs`.
- Gate after the patches: `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` exit 0 (Rust 339/339, Vitest 569/569 in 44 files, chart, `api`: generated code matches); `mise run check:test-db` exit 0, 216/216.
- Dev (`mise run dev`): the dev binary restarted at 22:31:37 UTC, after the last source edit (22:23:45), and the web build at 22:31:36; the dev copies of `enrichment/update.rs`, `posture/issues/store.rs` and `TechnicalDetails.svelte` have the local SHA-256. `GET /api/v1/posture`: `kev` and `epss` fresh, `as_of` 22:31:51 (the last unchanged check, later than the snapshots' retrieval at 21:18 and 21:36), sources `kev` 2026.12.11 and `epss` 2026-12-11. `GET /api/v1/findings?limit=3`: KEV-listed issues first (`CVE-2026-111497`, `kev: true`, KEV added 2026-10-27, EPSS 0.99987, each with version and retrieval time).
- Linear: INF-52 moved to In Review with its activity note (comment `a723e5de`); the eight task issues stay `pending` (workspace free issue limit).
- 2026-12-11 -- Close stage (unattended run, BMAD loop stage `close`) on `koqpoykl` (`4034b59d`). `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` exit 0 (Rust 339/339, Vitest 569/569 in 44 files, chart and `api`: generated code matches; nothing skipped; the variable only gives the workstation's unpinned `shellcheck` shim a version, as in the Story 4.2 close). Dev: `/readyz` 200; the 58 changed files outside `_bmad*` in the dev container have the same SHA-256 as the local files; the dev binary started at 22:31:37 UTC, after the last control-plane edit (22:31:29), and `web/build/index.html` was rebuilt at 22:34:27 UTC, after the last web edit (22:31:30). `mise run e2e` 55 of 55 (9.6 min). `develop` pushed to `4034b59d` (forward from `6c85ec3c`; the push gate's task tests 111/111).
- Unattended: DW-151 resolved in the closure change (the `AGENTS.md` layout names `src/enrichment/`, `scan/grype/cvss.rs`, the `enrichment` schema, `scan.findings.cvss` and the two design components). DW-149 (Story 4.4) and DW-150 (Story 4.5) keep their owners. DW-113 gets a progress line: the exploited data branch of G14 has its test; the licence and reviewed branches stay with Stories 5.3 and 7.4.
- 2026-12-11 -- CI: run 48895534775 (https://github.com/Infantry-Cloud/Armoury/actions/runs/48895534775/attempts/1) on `4034b59d`, attempt 1, read through the GitHub Actions MCP: `fast` (Rust 339/339, Vitest 44 files, tasks 111/111), `cluster` (`check:test-db` 216/216; VAL-7 passed in 324.4 s), `codeql` (actions, javascript and rust: no results), `e2e` (58/58, durability 1/1, air gap 1/1), `ci-gate` success at 23:46:39 UTC. Story closed: sprint status `done`, Linear INF-52 Done with its activity note. Deferred: DW-151 resolved; DW-149 (Story 4.4) and DW-150 (Story 4.5) open with owners; DW-113 G14 progress recorded.

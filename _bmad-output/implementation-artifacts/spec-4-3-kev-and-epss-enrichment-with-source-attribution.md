---
title: 'Story 4.3: KEV and EPSS enrichment with source attribution'
type: 'feature'
created: '2026-12-11'
status: 'ready-for-dev'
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
- [ ] T1 `control-plane/migrations/0025_enrichment.sql` -- schema `enrichment`: `snapshots (id identity PK, source kev|epss, version, published, retrieved_at, checksum sha256 CHECK, entries, UNIQUE (source, checksum))`, `kev (snapshot_id FK, cve_id, date_added, PK)`, `epss (snapshot_id FK, cve_id, value numeric CHECK 0..1, PK)`; `scan.findings.cvss jsonb` and the same column on its history table; grants in `migrate.rs` (snapshots SELECT, INSERT; entries SELECT, INSERT, DELETE).
- [ ] T2 `control-plane/src/enrichment/{mod.rs,kev.rs,epss.rs,store.rs,schedule.rs}` (new, tests beside) -- `Enrichment` (pool, per-source last check and failure), `Source` (client, two URLs, test overrides `ARMOURY_TEST_KEV_URL`, `ARMOURY_TEST_EPSS_URL`), parse and validate, activate, `update_every`, `interval_from_env` (`ARMOURY_ENRICHMENT_UPDATE_INTERVAL`, 6 h), one `thiserror` enum.
- [ ] T3 `control-plane/src/main.rs`, chart values and deployment -- wire and spawn (not air-gapped); `enrichment.updateInterval: 6h`.
- [ ] T4 `control-plane/src/scan/grype.rs`, `scan/store.rs` -- parse and store CVSS.
- [ ] T5 `posture/issues/{store.rs,mod.rs}`, `api/openapi.yaml` -- `kev` from the current KEV snapshot; `FindingGroup.details` (`aliases`; optional `kev {added, version, retrieved_at}`; optional `epss {value, vulnerability_id, version, retrieved_at}`; optional `cvss[] {record, source?, version, vector, base_score, retrieved_at}`); `mise run gen:api`.
- [ ] T6 `posture/{mod.rs,freshness.rs,caveats.rs}`, `api/openapi.yaml` -- freshness `kev`, `epss`; sources `kev`, `epss`; a caveat per stale source.
- [ ] T7 web -- `lib/design/ExploitedText.svelte` (clay text, `Activity`, `shrink-0`) in `NeedsAttention.svelte` and `software/IssueRows.svelte`; `IssueOverview.svelte`: grey KEV tag beside the pill, `TechnicalDetails.svelte` (ID, aliases, KEV, each CVSS, raw EPSS, each with source and retrieval date); messages in `lib/messages/issues.ts`; `freshnessItems` KEV entry, no EPSS entry.
- [ ] T8 tests in the AC-to-test table; served stub `tests/blackbox/enrichment_stub.rs` (publish, fail, tamper, request log).

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
| 1 Schedule, fetch, validate, store with source, version, retrieved_at, ledger | `control-plane/tests/enrichment_updates.rs::kev_and_epss_snapshots_are_stored_attributed_and_ledgered`; `control-plane/src/enrichment/kev/tests.rs`, `epss/tests.rs` (valid and refused documents) | DB (served), unit | |
| 2 Re-join without re-match, any alias, source and time per datum | `enrichment_updates.rs::a_new_snapshot_rejoins_issues_by_any_alias_without_a_scan`; `enrichment_updates.rs::a_kev_listed_issue_below_critical_needs_attention` (DW-113 G14) | DB (served) | |
| 3 Marker, pill and KEV tag, technical details, no EPSS rating | `web/src/routes/(app)/needs-attention.test.ts`, `software/software-detail.test.ts`, `web/src/lib/design/TechnicalDetails.test.ts`; `control-plane/src/scan/grype` CVSS parse test | unit | |
| 4 Failure keeps the previous snapshot, source stale | `enrichment_updates.rs::a_failed_or_invalid_fetch_keeps_the_previous_snapshot_and_is_stale` | DB (served) | |
| 5 Air-gapped: no request | `enrichment_updates.rs::air_gapped_makes_no_enrichment_request` | DB (served) | |

## Deferred work in scope

- DW-113 (G14): this story adds the exploited data branch of the Needs-attention rule (AC 2 row); the G7 and licence branches stay with Stories 5.3 and 7.4.
- DW-93 (`main.rs` `RESCUE_AFTER`) and DW-96 (`scan/`): this story changes those files for other reasons; both keep their owners.

## Design Notes

- Read-time join is the re-join: a new snapshot changes what the next read sees, with no write to findings. ponytail: one index probe per finding alias in `listed()`; the Story 2.13 materialised read model is the upgrade if p95 misses.
- CVSS is a content change: the first rescan of an artifact after this story records `cvss` and counts its findings as changed (history versions and `scan.reevaluated` lists), one time.

## Verification

**Commands:**
- `mise run check:test-db` -- expected: the enrichment, issues and scan DB tests pass.
- `mise run check` -- expected: green.

**Manual checks:**
- `mise run dev` after `dev:migrate`: two `enrichment.*.activated` entries from the real sources; `GET /api/v1/findings` shows `kev` and `details`; Check again on one software records CVSS; Home shows the marker, pill, tag and block.

## Spec Change Log

## Review Triage Log

## Change Log

- Unattended: plan approved (CHECKPOINT 1, standing approval; risk `normal`: no authentication, authorisation, signing or tamper evidence). Spec about 3,500 tokens, inside the 4,000 target.
- Unattended: three plan choices take the recommended option (Boundaries "Decided"): the Issues list and its detail stay with Epic 5, which reuses this story's marker and block; the strip gains only the drawn KEV entry; CVSS comes from the Grype record in the scan output (Story 4.4 adds CNA CVSS beside it).
- Plan: Linear INF-52 moved to In Progress; the eight task issues stay `pending` in the manifest (save_issue: workspace free issue limit, request a6872ef3cb34a5eb), as Story 4.2's did.

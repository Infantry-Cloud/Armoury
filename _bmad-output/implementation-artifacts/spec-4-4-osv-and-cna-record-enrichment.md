---
title: 'Story 4.4: OSV and CNA record enrichment'
type: 'feature'
created: '2026-12-12'
status: 'done'
baseline_commit: 'd2f598846a0449c0b7ffcf83c9a262267dfdb79e'
route: 'dispatch'
risk: 'normal'
review_loop_iteration: 0
story_key: '4-4-osv-and-cna-record-enrichment'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-4-context.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** An issue's description and CVSS come only from the Grype DB record, which for most CVEs copies NVD. Nobody sees the CNA's own CVSS and description or the OSV advisory, and a correction to either leaves no trace.

**Approach:** The `enrichment` module (Story 4.3) gains two sources on the same schedule: the CVE List v5 (a baseline, then the official end-of-day deltas) and OSV (fleet-scoped through the OSV API by default, or a full mirror). Each run validates whole, upserts the changed records with history (a correction is a superseding version) and writes one snapshot with its ledger entry. Issue reads join both on any alias, pick the sentence by the Q2 precedence, and the technical-details block and the freshness strip show every source with its own label.

## Acceptance Criteria (from epics.md, Story 4.4)

**Given** the open question Q2 (which description the issue sentence uses when more than one source has one — the Grype DB record, the CVE List CNA container or OSV; sprint-change-proposal-2026-11-07-readiness.md)
**When** this story is planned
**Then** the decision is recorded in `architecture.md` (Issues and review → Issue sentence) and approved by the user before implementation.

**Given** connected mode
**When** the enrichment schedule fires (default every 6 h, Helm value, PROC2)
**Then** the full CVE List v5 (CNA-supplied CVSS, descriptions, affected data) is mirrored — an initial full snapshot, then the official daily delta files — and validated and stored as versioned, source-attributed snapshots (FR11, FR12, ARCH21)
**And** OSV records are fetched in one of two configurable modes (PROC2): **fleet-scoped** (default — the CVEs/aliases in fleet findings plus advisories for packages in stored SBOMs, across every ecosystem those SBOMs contain, including OS distro packages) or **full mirror** (all OSV, ~2.7 GB), set via Helm values.
**And** CVE List and OSV records join to a finding on any alias of its vulnerability (ARCH38).

**Given** sources that disagree (for example CNA CVSS vs. Grype DB severity)
**When** a finding is displayed
**Then** each value is shown with its own source label; no source is silently overwritten by another.

**Given** Software detail and the Issues detail
**When** an issue renders
**Then** its technical-details block lists every source used with retrieval time (the vulnerability ID and its other aliases, KEV, CVSS, EPSS, source, check time), and the freshness strip gains an entry per enrichment source in plain words with the technical term small ("Exploited list KEV 6 Nov"; the labels for CNA, OSV and EPSS are not drawn in the spine — copy to confirm with UX) (UX-DR15).

**Given** a later enrichment correction
**When** it changes data already used by a finding
**Then** the change is recorded as a superseding enrichment version, so earlier evidence remains explainable (R10).

## Boundaries & Constraints

**Always:**
- Q2 is recorded in `architecture.md` (Issue sentence, "Q2 precedence"): CNA description, then Grype DB, then OSV `summary` else `details`; the label names the source that gave it.
- CVE List: release assets `https://github.com/CVEProject/cvelistV5/releases/download/cve_<D>_0000Z/<D>_all_CVEs_at_midnight.zip.zip` (about 700 MB; one deflated member `cves.zip`, about 770 MB, stored members `cves/<year>/<n>xxx/CVE-*.json`, about 445,000, plus `cves/delta.json` and `cves/deltaLog.json`, ignored) and `.../cve_<D>_at_end_of_day/<D>_delta_CVEs_at_end_of_day.zip` (about 5 MB, `deltaCves/CVE-*.json`). Version `D` means the state at 00:00 UTC on D: no snapshot takes today's baseline (404: the day before); then each run applies the end-of-day delta of the current version V, giving V+1, until today or a 404 (not published yet: success). A version more than 30 days old takes a new baseline.
- OSV: `ARMOURY_OSV_MODE` `fleet` (default) or `full` (Helm `enrichment.osv.mode`). Fleet: `POST https://api.osv.dev/v1/querybatch` (1,000 queries per request, follow `next_page_token`) with the distinct purls of current SBOM packages, qualifiers and subpath dropped, except `pkg:apk/alpine/<n>@<v>?distro=alpine-3.19.1` → `{name, ecosystem: "Alpine:v3.19", version}`; then `GET /v1/vulns/{id}` (8 at a time) for each returned ID whose `modified` differs from the stored record, each alias of current findings that no stored record's keys cover and that is not an in-memory miss (404), and each stored record not fetched for 7 days. Full: `https://osv-vulnerabilities.storage.googleapis.com/all.zip` to the scratch dir, every record whose `modified` differs.
- Validation, else the whole document or run is refused: CVE `dataType` `CVE_RECORD`, `cveMetadata.cveId` matches `^CVE-\d{4}-\d{4,}$` and the file name, `state` `PUBLISHED` (with `containers.cna`) or `REJECTED`; a baseline has at least 100,000 records; caps on each download, the inner zip and each record. OSV `id` not empty, `modified` RFC 3339, `aliases`, `upstream`, `severity[] {type, score}` and `affected[].package {ecosystem, name}` well typed.
- Records: `enrichment.cve_records` (CVE ID; state, assigner, `date_updated`, English description, CNA `cvssV*` entries `{version, vector, base_score}`, CNA `affected` as given) and `enrichment.osv_records` (ID; keys = ID ∪ `aliases` ∪ `upstream`, `modified`, summary, details, severity, affected package and ranges without `versions`), each with `snapshot_id` and `evidence.enable_history`. An upsert writes only content changes, so a correction is a superseding version and the history keeps the earlier one with its snapshot.
- One snapshot per document or run that writes: CVE source `cve_list`, version D, checksum of the downloaded file; OSV source `osv`, version and published the newest `modified` written, checksum over the written records in ID order. Insert, records and the ledger entry (`enrichment.cve_list.activated`, `enrichment.osv.activated`; url, version, published, retrieved_at, checksum, entries, kind or mode) are one transaction. A run with nothing to write only advances the last check.
- Reads: CVE record on `cve_id = ANY(aliases)`, `PUBLISHED`, key ID first; OSV record on `keys && aliases`, an alias ID first, NVD-derived `CVE-*` IDs last. Retrieval time of each datum is its record's snapshot `retrieved_at`.
- Freshness, sources and caveats gain `cve_list` and `osv` with the Story 4.3 rule (stale after a failure, without a snapshot, or 48 h old; 7 days air-gapped).
- Decided (unattended, recommended): strip labels "Exploit prediction" · EPSS, "CVE records" · CVE List, "Open source advisories" · OSV; the block stays on Home's issue overview and Epic 5's Issues detail reuses it (Software detail rows keep the marker only, Story 4.3); DW-149 is settled by the CNA and OSV CVSS at read time, with no backfill.

**Never:**
- No outbound request in air-gapped mode; no bundle (Stories 4.5, 4.6); no change to a finding, its key ID or its aliases; no re-match or scan job.
- No source value replaces another: Grype CVSS, CNA CVSS and OSV severity each keep their label.
- No partial apply: a failure leaves records, snapshots and the ledger unchanged.
- Armoury never reads the Grype SQLite schema.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
| First CVE run | no snapshot | baseline D, one snapshot and ledger entry; issues show the CNA sentence | N/A |
| Catch-up | version V, two deltas out | two snapshots V+1, V+2 in order | a 404 stops the run as a success |
| Correction | delta changes a CNA CVSS | record updated, history keeps the old one with its snapshot | N/A |
| Alias join | key GHSA-x, alias CVE-y | CNA record CVE-y and OSV GHSA-x in the block | N/A |
| Disagreement | Grype high, CNA 9.8 | both lines, each with its label | N/A |
| Bad document | wrong file name, bad `modified`, truncated zip, HTTP 500 | nothing written; source stale with reason; caveat | retried with backoff |
| Air-gapped | `ARMOURY_AIR_GAPPED=true` | no request; both sources stale with no snapshot | N/A |

</frozen-after-approval>

## Code Map

- `control-plane/src/enrichment/{mod.rs,update.rs,store.rs,schedule.rs}` -- `Feed` (add `CveList`, `Osv`; `checks` array per feed), `Source` (add URLs; test overrides warn as `ARMOURY_TEST_KEV_URL`), `download` (stream to a file for large ones, as `feeds/update.rs:129`), `follow` per feed, `Outcome`, ledger `evidence::append`. Bulk parse in `spawn_blocking`, batches through a bounded channel into the one transaction.
- `Cargo.toml` -- `zip =9.9.0` (deflate), `serde_json`, `futures`, `sha2`; tokio has no `fs` (use `std::fs`). Scratch: `std::env::temp_dir()` (chart `scratchSizeLimit` 20 Gi); memory limit 5 Gi.
- `control-plane/migrations/0026_*.sql` -- extend `enrichment.snapshots.source` CHECK (`cve_list`, `osv`; `entries > 0 OR source = 'cve_list'`), the two record tables, GIN on `osv_records.keys`; `postgres/migrate.rs:237-239` grants (records SELECT, INSERT, UPDATE).
- `inventory.sbom_packages (artifact_id, name, version, package_type, purl)` with `inventory.artifacts` (`removed_at IS NULL`); `scan.findings.aliases`.
- `control-plane/src/posture/issues/{store.rs:149-190 page(),mod.rs item() ~l.110,sentence.rs}` -- add `cv` and `ov` laterals after `x`; sentence precedence; `Row` fields.
- `api/openapi.yaml` -- `IssueSentence.source` (l.2010) add `cve_list`, `osv`; `IssueDetails` add `cna {cve_id, assigner, cvss[], version, retrieved_at}` and `osv {id, severity[] {type, score}, version, retrieved_at}`; `ProvenanceSource.name`, `FreshnessFeed.feed`; then `mise run gen:api`.
- `control-plane/src/posture/{mod.rs ENRICHED ~l.198,freshness.rs,caveats.rs}`; `posture/tests.rs` and `enrichment_tests.rs` counts.
- `control-plane/src/main.rs:187-232,382-404` -- wiring, `enrichment_source()`; chart `charts/armoury/charts/control-plane/{values.yaml:69,templates/deployment.yaml}`; `mise-tasks/check/chart-sbom.test.mjs`.
- `control-plane/tests/blackbox/{enrichment_stub.rs,mod.rs:56-58}`, `tests/enrichment_{updates,failures,issues}.rs`, `tests/database.rs`.
- Web: `web/src/lib/design/TechnicalDetails.svelte` (+ test), `web/src/routes/(app)/IssueOverview.svelte` (sentence label), `web/src/lib/messages/issues.ts` (`SOURCE_TERMS`, `technical`), `web/src/lib/posture/posture.ts:160` `FEED_WORDS`, `enrichmentLoaded`; messages in `lib/messages/home.ts`.

## Tasks & Acceptance

**Execution:**
- [x] T1 `control-plane/migrations/0026_cve_and_osv_records.sql`, `postgres/migrate.rs` -- schema and grants above.
- [x] T2 `control-plane/src/enrichment/cve.rs` (+ `cve/tests.rs`) -- baseline and delta URLs, the catch-up rule, zip reading, validation, record projection.
- [x] T3 `control-plane/src/enrichment/osv.rs` (+ `osv/tests.rs`, `osv/scope.rs` if needed) -- purl to query, querybatch, GETs, misses, full mirror zip, validation, projection.
- [x] T4 `enrichment/{mod.rs,update.rs,store.rs,schedule.rs}`, `main.rs`, chart -- feeds, record upserts with history, snapshots, ledger, `ARMOURY_OSV_MODE`, test URLs.
- [x] T5 `posture/issues/*`, `api/openapi.yaml`, `gen:api` -- laterals, sentence precedence, `details.cna`, `details.osv`.
- [x] T6 `posture/{mod.rs,freshness.rs,caveats.rs}` -- `cve_list`, `osv` freshness, sources, caveats.
- [x] T7 web -- block lines for CNA CVSS and OSV severity with source and retrieval date; sentence label per source; strip entries for EPSS, CVE List, OSV.
- [x] T8 tests in the AC-to-test table; stub serves releases, querybatch, vulns and `all.zip`.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
| 1 Q2 recorded and approved | Manual: `architecture.md` "Q2 precedence" paragraph; Change Log `Unattended: plan approved` | manual | pass (recorded 2026-12-12) |
| 2 CVE List baseline and deltas, OSV modes, alias join | `control-plane/tests/enrichment_records.rs::a_cve_baseline_then_daily_deltas_are_stored_attributed_and_ledgered`; `tests/enrichment_osv.rs::osv_fleet_scope_asks_for_sbom_packages_and_finding_aliases`; `::osv_full_mirror_stores_every_record`; `enrichment/cve/tests.rs`; `enrichment/osv/tests.rs`; `enrichment/osv/run.rs` (checksum); `enrichment/schedule.rs` (OSV mode); `tests/enrichment_failures.rs::a_refused_cve_list_or_osv_check_writes_nothing_and_is_stale`, `::air_gapped_makes_no_cve_list_or_osv_request`; `tests/feed_settings.rs` (bad `ARMOURY_OSV_MODE`); `tests/enrichment_catch_up.rs::two_deltas_catch_up_in_order_and_a_bad_delta_writes_nothing`; `tests/enrichment_record_issues.rs::cna_and_osv_join_on_any_alias_and_keep_their_own_labels` (alias join); `chart-sbom.test.mjs::the OSV mode is a Helm value` | DB (served), unit, chart | pass |
| 3 Each value with its own label | `tests/enrichment_record_issues.rs::cna_and_osv_join_on_any_alias_and_keep_their_own_labels`; `web/src/lib/design/TechnicalDetails.test.ts` | DB, unit | pass |
| 4 Block lists every source; strip entry per source | `TechnicalDetails.test.ts`; `needs-attention.test.ts` (sentence label, block); `web/src/lib/posture/posture.test.ts` (strip); `posture::enrichment_tests`; `tests/posture.rs` | unit, DB | pass |
| 5 Correction is a superseding version | `tests/enrichment_records.rs::a_corrected_record_supersedes_and_keeps_its_history`; `tests/enrichment_osv.rs::osv_fleet_scope_…` (OSV correction); `tests/enrichment_osv_refetch.rs::a_fleet_record_not_fetched_for_7_days_is_fetched_again_and_superseded` | DB (served) | pass |

## Deferred work in scope

- DW-149 (owner Story 4.4): settled by the read-time CNA and OSV CVSS (Boundaries "Decided"); resolve at close.
- DW-93 (`main.rs`), DW-96 (`scan/`), DW-113 (G14): files touched for other reasons; owners unchanged.

## Design Notes

- History is the superseding version: `enable_history` copies the old row on UPDATE, so an earlier issue view stays explainable from `*_history` and its snapshot id. ponytail: the OSV misses live in memory (a restart asks each uncovered alias once again); the full mirror downloads `all.zip` each run (about 3.3 GB) — `modified_id.csv` is the incremental upgrade.
- The baseline import is one transaction of about 445,000 upserts in batches; parse on a blocking thread, never hold the whole file in memory.

## Verification

**Commands:**
- `mise run check:test-db` -- expected: the enrichment, issues and posture DB tests pass.
- `mise run check` -- expected: green.

**Manual checks:**
- `mise run dev` after `dev:migrate`: `enrichment.cve_list.activated` (baseline, then a delta) and `enrichment.osv.activated` from the real sources; `GET /api/v1/findings` shows `details.cna`, `details.osv` and CNA sentences; Home shows the block lines and the three strip entries.

## Spec Change Log

## Review Triage Log

Review pass 1 (2026-12-12), four layers on `anthropic/claude-fable-5-2` (blind, edge, verification gap, acceptance auditor), diff 250 kB (`d2f59884..@`).

| # | Layer | Finding | Verdict | Evidence / route |
| 1 | blind, edge, auditor | A delta 404 for a day before yesterday ends the check as a success, so the CVE List stalls up to 30 days while fresh | medium | `cve/run.rs:47` breaks on any 404. Patch: a 404 counts as "not published yet" only for yesterday's delta; an older one fails the check (stale with the reason) until the 30-day rule takes a baseline. |
| 2 | blind, edge, auditor | One failed OSV GET does not stop the others, and one transient 429 or 5xx discards a whole fleet run | medium | `osv/fleet.rs:64-80` collects every future first. Patch: stop at the first failure (`try_collect`) and retry a GET twice on 429, 5xx or a timeout. |
| 3 | blind, edge | A withdrawn OSV record still joins issues and can give the sentence | medium | `osv.rs` `Raw` has no `withdrawn`; the `ov` lateral has no filter. Patch: migration 0027 adds `withdrawn timestamptz`; the join skips withdrawn records. |
| 4 | blind, edge, auditor | A stored record that now answers 404 is asked again on every check | low | `osv/run.rs:99` `stale` ignores misses; `fetched` is not set for it. Patch: a miss sets its fetch time. |
| 5 | edge | An alias miss is never asked again until a restart | low | In-memory misses (Design Notes). Patch: a miss expires after the 7-day re-fetch time. |
| 6 | blind, edge, gap | A fleet whose checks succeed but write no record shows OSV stale ("not here yet") forever | medium | `posture/freshness.rs:59-61` needs a snapshot. Patch: with no snapshot, the last successful check is the `as_of` of `osv`. |
| 7 | blind, auditor | Fleet scope skips Ubuntu, rpm, Wolfi and Chainguard packages (AC 2 "including OS distro packages") | medium | `osv.rs:24-27,160-193` allow-list. Checked on api.osv.dev 2026-12-12: an unknown purl type answers `{}`; only a malformed purl (bad escape, no type or name) fails the batch with 400. Patch: send every well-formed purl with a version (qualifiers dropped; Alpine mapped as before); skip only malformed purls, with a logged count. |
| 8 | blind | The CNA sentence can describe another CVE than the key ID | low | Under `--by-cve` the key is the CVE when one exists, and the lateral takes the key ID first. Rejected: rare, low. |
| 9 | blind, auditor | `Outcome::Unchanged` logs a URL as "N OSV records" under `checksum` | low | `osv/run.rs:183-186`. Patch: one neutral detail. |
| 10 | blind, edge | The strip lost its skip of an unknown feed name | low | `posture.ts:196-205`. Patch: keep the `flatMap` skip. |
| 11 | blind, auditor | The chart README names only KEV and EPSS hosts and no `enrichment.osv.mode` | medium | `charts/armoury/README.md:342-352`; with `networkPolicy.enabled` the new sources fail. Patch: the hosts, the mode, the scratch need and the ledger entries. |
| 12 | gap, auditor | No test sets a CNA and a Grype description together (Q2 order), or an OSV `details` without `summary` | medium | `tests/enrichment_record_issues.rs:116-139`. Patch: both cases. |
| 13 | gap | The key-ID-first and alias-ID-first orders are untested | medium | One `cve_records` row; both OSV rows are aliases. Patch: a second CVE alias with its own record; an OSV record that sorts first but is not an alias. |
| 14 | gap, blind, auditor | querybatch paging is untested | low | The stub never sends `next_page_token`. Patch: one paged answer. |
| 15 | gap, auditor | The 7-day re-fetch is untested | medium | No test reaches `REFETCH_AFTER`. Patch: a record fetched 8 days ago is fetched again and superseded. |
| 16 | gap, blind, auditor | No empty delta, no two-delta catch-up (matrix row), no bad delta after a good state | medium | Tests apply at most one delta. Patch: catch-up over two deltas (one empty, `entries = 0`), then a truncated delta that leaves records, snapshots and the ledger unchanged. |
| 17 | gap | The member size bound is untested | low | Patch: a `zip_members` unit test with a small limit. `INNER_LIMIT` and the download cap: rejected, low (constants that need large bodies). |
| 18 | gap | A removed artifact's purls and aliases are not shown out of scope | low | Patch: a removed artifact in the fleet fixture; assert it is not queried. |
| 19 | gap | The short-stream guard of `activate` is untested | low | Needs a test hook in the producer. Rejected: low. |
| 20 | auditor | A vacuous assertion (`rows` read before three checks) | low | `tests/enrichment_osv.rs:145`. Patch: read the snapshots again. |
| 21 | auditor | AC-to-test row 2 does not name the alias-join test | low | Spec edit; rejected as a finding. The table is Build's record and is completed at the end of Build. |
| 22 | blind, auditor | Full mirror never ran against the real `all.zip`; the size reads "about 1 GB" | medium | The size: patch to about 3.3 GB (HEAD 2026-12-12: 3,334,439,643 bytes). The real run: maybe-false (one odd record would refuse the mirror); defer DW-152. |
| 23 | blind | `en_US` descriptions are skipped | low | The CVE schema's language pattern admits `_`. Patch: accept `en_`. |
| 24 | edge | A string with U+0000 passes validation and Postgres refuses the batch, every check | medium | Postgres text and jsonb refuse NUL. Patch: remove U+0000 from record strings before the upsert. |
| 25 | edge | Paging that completes on round 100 is refused | low | `osv/fleet.rs:27-55`. Patch: return when nothing is pending. |
| 26 | edge, blind, auditor | The CVE tests fail across 00:00 UTC | low | Rare flake; the fix needs a controllable clock. Rejected: low. |
| 27 | blind, gap | `cve::cvss` comment says "newest version first" | low | Order is the CNA's. Patch: the comment. |
| 28 | blind, auditor | Stale comment `posture/store.rs:93`; `page()` doc comment of six lines | low | Patch: both comments. |
| 29 | blind, auditor | `records_stub.rs` (316) and `posture/mod.rs` (305) over 300 lines | low | Warn level. Patch only if the stub grows: its zip builders to their own file. |
| 30 | auditor | The 7-day re-fetch covers only records that join a finding in scope | false | Every other stored record in scope is a package advisory that querybatch lists again with its `modified`, so each in-scope record stays refreshed; out-of-scope records are outside fleet mode. |

## Change Log

- Unattended: plan approved (CHECKPOINT 1, standing approval; risk `normal`: no authentication, authorisation, signing or tamper evidence). Spec about 3,800 tokens, inside the 4,000 target; no Open Questions.
- Unattended: Q2 (AC 1) takes the recommended precedence, CNA, then Grype DB, then OSV, recorded in `architecture.md` (Issue sentence, "Q2 precedence", 2026-12-12). The strip labels, the block placement and DW-149 take the recommended options (Boundaries "Decided").
- Plan: Linear INF-53 moved to In Progress; the eight task issues stay `pending` in the manifest (save_issue: workspace free issue limit, request a688991deb699442), as for Stories 4.2 and 4.3.
- Build: the OSV tests moved to `tests/enrichment_osv.rs` and the issue join test to `tests/enrichment_record_issues.rs` (files under 300 lines); the record upserts are `enrichment/records/upsert.rs`, the fleet API calls `enrichment/osv/fleet.rs`.
- Build: the snapshot key is now `(source, version, checksum)`: two empty daily deltas are the same bytes. A CVE List snapshot's `entries` is the records in the document; an OSV snapshot's is the records written. Its checksum is SHA-256 over `<id> <record SHA-256>` lines in ID order.
- Build: a baseline is read twice on a blocking thread (validate and count, then stream batches over a bounded channel into the one transaction); the activation refuses a stream that ends short of the counted records. The ledger URL is the requested release URL, not GitHub's signed redirect.
- Build: fleet queries skip purls without a version and purl types OSV cannot map (one unmappable purl fails a whole querybatch; `PURL_TYPES` ponytail); `deb` only for `debian`. The 7-day re-fetch covers stored records that join a finding in scope, counted from the last fetch in memory else the record's snapshot retrieval, so a switch from `full` to `fleet` never re-fetches the whole mirror.
- Build: an ill-typed CNA `cvssV*` metric is not a score (skipped), and a `dateUpdated` without an offset is UTC; the validation list stays as the Boundaries give it, so one odd metric never refuses a baseline.
- Build: verification. `mise run check` green (with `MISE_SHELLCHECK_VERSION=0.12.0`: the local shellcheck shim has no version, an environment issue). `check:test-db`: the full run passed except tests that lost the test-DB port-forward (`PoolTimedOut`, `EOF`, start ticks timing out) and `tests/posture.rs` (two more caveats, fixed); those 50 tests passed in a filtered re-run.
- Build: `mise run dev` after `dev:migrate` (migration 26): `enrichment.osv.activated` (fleet, 624 records from api.osv.dev) and `enrichment.cve_list.activated` (baseline 2026-12-12, 445,440 records, one transaction, about 360 MB RSS); the first delta comes after today's end of day. `GET /api/v1/findings`: 1,994 of 2,000 issues have `details.cna` and a `cve_list` sentence, all 2,000 `details.osv`; the posture lists `cve_list` and `osv` fresh in freshness and sources.

- Review fix (row 1): a delta 404 is "not published yet" only for yesterday's delta; an older one fails the check with `the end-of-day delta of <D> is missing`, so the source is stale until the 30-day rule takes a baseline.
- Review fix (row 2): an OSV GET retries twice, 2 s apart, on 429, 5xx or a timeout (querybatch does not); `update::checked` splits the status check from `respond` for it.
- Review fix (row 3): migration 0027 adds `withdrawn` to `enrichment.osv_records` and its history; a malformed `withdrawn` refuses the record like `modified`.
- Review fix (rows 4, 5): misses keep their time and expire after `REFETCH_AFTER` (7 days); a miss also sets its last fetch, so a stored record that answers 404 waits 7 days too.
- Review fix (row 6): OSV with no snapshot dates from its last successful check; a stale source with an `as_of` and no failure now reads "last checked at", whatever its snapshot.
- Review fix (row 7): every well-formed purl with a version is a query (`PURL_TYPES` removed); a malformed one (type, empty name, bad percent escape or non-UTF-8) is skipped with a logged count. An `apk` purl without an Alpine `distro` goes as a purl.
- Review fix (row 24): U+0000 is removed while a record is read (`enrichment::from_json`; only when the bytes hold a `\u0000` escape), so text and jsonb columns never see it.
- Review fix (tests): the fleet test fails the stub until a check starts after the fixture commit, because a check reads packages and aliases apart; the catch-up test is `tests/enrichment_catch_up.rs`, the 7-day re-fetch `tests/enrichment_osv_refetch.rs`, the stub's zips `tests/blackbox/records_zip.rs` (files under 300 lines).
- Unattended: review pass 1 (four layers on `anthropic/claude-fable-5-2`, 30 findings): 22 patched, 1 deferred (DW-152, the full-mirror run against the real `all.zip`), 6 rejected, 1 false (Review Triage Log); no `intent_gap` or `bad_spec`. The implementation subagent's run had ended, so a new worker applied the patches.
- Review fix (gate): `check:lob` refused `tests/blackbox/mod.rs` at 501 lines; the closed-port enrichment URLs moved to `enrichment_stub::CLOSED`, which `serve_command` applies (490 lines).
- Gate after the patches: `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` exit 0 (Rust 354/354, Vitest 569/569 in 44 files, chart, `api`: generated code matches); `mise run check:test-db` exit 0, 225/225. An earlier `check:test-db` run lost the test-DB port-forward after the workstation slept (218 of 225 failed with `EOF`); the rerun passed whole.
- Dev (`mise run dev`, after `dev:migrate` to version 27): the dev binary started at 05:35:16 UTC, after the last source edit (04:45), and the dev copies of `enrichment/osv.rs`, `osv/fleet.rs`, `posture/freshness.rs` and `posture.ts` have the local SHA-256; `web/build` was rebuilt at 04:31:59, after the last web edit, and serves the "Open source advisories" chunk. `GET /api/v1/posture`: `cve_list` (2026-12-12) and `osv` fresh in freshness and sources. `GET /api/v1/findings?limit=100`: 100 of 100 sentences from `cve_list`; `details.cna` with the CNA's CVSS 4.0 (Google, 9.2) beside `details.osv` (ALPINE 5, CVE 15, GHSA 79, GO 1), each with its own version and retrieval time.
- Linear: INF-53 moved to In Review with its activity note (comment `6847e756`); the eight task issues stay `pending` (workspace free issue limit).
- 2026-12-12 -- Close stage (unattended run, BMAD loop stage `close`) on `wllsvkrm` (`7725ed6b`). `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` exit 0 (Rust 354/354, Vitest 569/569 in 44 files, chart and `api`: generated code matches; the variable only gives the workstation's unpinned `shellcheck` shim a version, as in the Story 4.2 and 4.3 closes). Dev: `/readyz` 200; the 58 changed files outside `_bmad*` in the dev container have the local SHA-256; the dev binary started at 06:55:48 UTC, after the last control-plane edit (06:55:46), and `web/build/index.html` was rebuilt at 06:58:48, after the last web edit (04:31:54).
- Close-stage e2e: run 1 failed `a11y.spec.ts:101` (`main` not visible in 5 s; 48 passed, 6 not run); the a11y spec alone then passed 9/9. Run 2 failed only `theme.spec.ts:58` (the admin button not visible after a UI sign-in; the last spec, after more than 20 sign-ins from this address in 15 minutes, `ARMOURY_SIGN_IN_ADDRESS_ATTEMPTS=20`). Run 3, after 16 minutes with no sign-in: `mise run e2e` 55 of 55 (10.4 min). `develop` pushed to `7725ed6b` (forward from `4034b59d`; the push gate's task tests 112/112).
- 2026-12-12 -- CI run 48950209286 (https://github.com/Infantry-Cloud/Armoury/actions/runs/48950209286) on `7725ed6b`, attempt 1, read through the GitHub Actions MCP: `fast` and `codeql` success; `cluster` failed (`check:test-db` 172 of 225: `agent_reconnects::ten_clusters_reconnecting_at_once_keep_the_api_p95_below_1_s` at p95 1.64 s, DW-129; then from 08:24 UTC `WouldBlock` and `PoolTimedOut` on every test-DB connection, 52 tests); `e2e` failed (56 of 58: both `agent.spec.ts` tests kept `reported: false` for 240 s, with the heartbeat and the agent's own row; the air-gap spec 1/1); `ci-gate` failure. A Renovate run on the same lab (48950566646) failed `cluster` at 08:17 UTC with "Disk quota exceeded" in `/cache/armoury/cargo-target`.
- Unattended: re-ran all jobs of run 48950209286 (`gh run rerun`, as in the Story 3.1 and 4.1 closes), not a new push. Attempt 2: `cluster`, `e2e` and `codeql` failed in `jdx/mise-action` within 20 s ("Failed to install core:rust@1.100.0: Disk quota exceeded (os error 122)" under `/cache/armoury/xdg/mise/`); `fast` success; `ci-gate` failure. This is DW-88 (the ARC runner cache volume is full); no repository change can fix it, and only Daniel can free the volume.
- Unattended: the close stage stops. The story stays `review` in `sprint-status.yaml` and In Review in Linear (no status change, so no activity note); DW-149 stays open until the close. DW-88 and DW-129 get progress lines; DW-153 records the unexplained agent e2e failure for the next CI run. `mise run clean` not run (the story is not closed).
- Unattended: the loop asked the stage to continue. The recommended option is a new CI result, so the failed jobs of run 48950209286 ran again (`gh run rerun --failed`, 09:10 UTC). Attempt 3: `e2e` and `cluster` failed in `jdx/mise-action` within 20 s with the same "Disk quota exceeded (os error 122)"; `codeql` queued. DW-88 still blocks; the stage stays stopped until Daniel frees the ARC cache volume.
- Unattended: the loop asked the stage to continue again. `codeql` of attempt 3 also failed (09:13 UTC), and no newer run exists, so no CI result can be green until the volume is freed. A fourth rerun would only repeat the quota error, so the recommended option is to stop and report. DW-153 got a hypothesis with evidence: the CVE List baseline uses about 1.4 GB of node disk in `/tmp` at a connected start (archive 697,325,616 bytes plus its inner archive), and an evicted control-plane Pod would explain `reported: false`. No product or test change, because the cause is not proven and no CI run can check a change now.
- Unattended: the loop asked the stage to continue a third time (09:14 UTC). Attempt 3 is complete: `fast` success; `e2e`, `cluster` and `codeql` failed on the disk quota; `ci-gate` failure at 09:14:03 UTC. No newer run exists. The recommended option stays: stop and report, with no new rerun, until Daniel frees the ARC cache volume (DW-88).
- 2026-12-12 -- Daniel asked for a rerun and for the cache to be freed. Attempt 4 (10:19 UTC) failed `codeql`, `e2e` and `cluster` on the same quota. After it ended, `/cache/armoury/cargo-target` (50G of the full 60G volume) was removed from the `arc-runners` namespace (DW-88): 11G used, 50G free. Attempt 5, all jobs, started at 10:25 UTC.
- 2026-12-12 -- CI run 48950209286, attempt 5: `fast` success; `codeql` success ("codeql: no results", 341 of 341 Rust files); `e2e` success (58/58, both `agent.spec.ts` tests in 14 s and 10 s; air gap 1/1), so the DW-153 failure did not repeat; `cluster` failed `check:test-db` 221 of 225 in 2,699 s (attempt 1: 1,160 s; median passing test 76 s, 163 slow). The four failures kept a registry connection `pending` past the test wait: `enumeration::a_prefix_of_many_pages_stops_at_its_end`, `enumeration::a_stopped_enumeration_resumes_at_its_cursor` (DW-119), `onboarding::a_deleted_repository_is_marked_at_the_end_of_the_run` and `onboarding_runs::a_cursor_without_a_run_restarts_from_the_first_page` (DW-98, Story 4.2 note). Story 4.4 changes no enumeration code; all four passed in attempt 1 and in the Build `check:test-db` (225/225).
- Unattended: re-ran the failed jobs of run 48950209286 (`gh run rerun --failed`, 11:21 UTC; attempt 6), as for the earlier load flakes; the Cargo cache is warm again after attempt 5.
- 2026-12-12 -- Attempt 6 (`cluster` only, no other CI run active): `check:test-db` 221 of 225 in 2,308 s, the same four tests with the connection still `pending` 60 s after its creation (the served log shows no enumeration in that minute, and a River fetch of 1.0 s). Same commit, slower lab: database-only tests took 3 to 4 times longer than in attempt 1 (`evidence_history::unchanged_write_creates_no_version` 18.1 s, then 57.3 s and 52.6 s; `preferences::every_role_changes_only_its_own_preferences` 22.8 s, then 60.8 s and 61.6 s; `migrate::migrate_prepares_the_database_once` 33.5 s, then 65.1 s and 58.8 s). The four tests passed in attempt 1 of this commit. Cause outside the repository, not proven: possibly the Ceph purge of the 50G removed at 10:24.
- Unattended: re-ran the failed `cluster` job once more (attempt 7). A longer `ENUMERATES_WITHIN` is not taken: the code is unchanged since attempt 1, so the wait is not the defect.
- 2026-12-12 -- Attempt 7 (12:09 to 12:53 UTC): the same four tests failed (221 of 225, median passing test 67 s). A local `check:test-db` on the same tree failed `a_prefix_of_many_pages_stops_at_its_end` and `a_stopped_enumeration_resumes_at_its_cursor` too (stopped after 86 tests, to free the lab), so the cause is the test-DB path, not the CI runner and not this story's code. Measured: the test database answers `CREATE DATABASE` in 135 ms and its sessions wait in `ClientRead`; a new connection through the port-forward takes 380 to 860 ms, and `kubectl get --raw /version` on the Okteto context 6 to 7 s (the ops cluster API 0.3 s).
- Unattended: DW-119 says to lengthen the wait when it fails again, so that is the recommended option, and it replaces the decision above. Change `umnpmmry`: `ENUMERATES_WITHIN` 60 s to 180 s (`tests/blackbox/connections.rs`; used only by positive waits in `wait_for_status` and `keyring_rotation.rs`, so a test still needs its status and only a failure takes longer). Then `mise run check`, e2e on the dev deployment, and a second push of `develop`.
- 2026-12-12 -- On `umnpmmry`: `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` exit 0 (Rust 354/354, Vitest 569/569, chart and `api`). Dev: `/readyz` 200; the dev copies of `tests/blackbox/connections.rs` and `src/main.rs` have the local SHA-256, and the dev binary restarted at 13:14:52 UTC. `mise run e2e` 55 of 55 (11.1 min). The local `check:test-db` is not run again: the lab path is still slow, and CI `cluster` runs it.
- 2026-12-12 -- `develop` pushed to `7097174a` (forward from `7725ed6b`; push gate task tests 112/112). CI run 48980174022 (https://github.com/Infantry-Cloud/Armoury/actions/runs/48980174022), attempt 1: `fast`, `codeql` and `e2e` success; `cluster` 224 of 225 (median passing test 69 s): three of the four tests now pass (133 to 250 s), and `onboarding_runs::a_cursor_without_a_run_restarts_from_the_first_page` failed later, at `tests/onboarding_runs.rs:105` (its second job run still `running` after the 60 s `NOTICED_WITHIN`); `ci-gate` failure.
- Unattended: the same DW-119 fix for the second wait. Change `mpmnwpus`: `NOTICED_WITHIN` 60 s to 180 s (`tests/blackbox/onboarding.rs`). All uses are positive waits, and 180 s stays well below the 15 min default interval, so the tests still show the 10 s test interval. Then the gate, e2e and a third push of `develop`.
- 2026-12-12 -- On `mpmnwpus`: `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` exit 0 (Rust 354/354, Vitest 569/569, chart and `api`). Dev: `/readyz` 200; the dev copy of `tests/blackbox/onboarding.rs` has the local SHA-256, and the dev binary restarted at 14:22:37 UTC, after the edit (14:22:35). `mise run e2e` 55 of 55 (11.5 min).
- 2026-12-12 -- `develop` pushed to `c41e7602` (forward from `7097174a`). CI run 48986622901 (https://github.com/Infantry-Cloud/Armoury/actions/runs/48986622901), attempt 1: `fast` and `codeql` success; `cluster` 224 of 225 (2,753 s, median passing test 80 s): the four enumeration and onboarding tests pass (175 to 249 s), and `agent_reconnects::ten_clusters_reconnecting_at_once_keep_the_api_p95_below_1_s` failed (p95 2.25 s, 1.21 s of it the idle test network; DW-129); `e2e` 53 passed, 1 failed, 4 not run: `a11y.spec.ts:203` found 2 polite live regions on `/` (the Checking band's status line beside the shell's; new DW-154), with the same product code that passed 58/58 on `7725ed6b`; air gap 1/1; `ci-gate` failure.
- Unattended: both failures are known or new flakes outside this story's code (DW-129, DW-154), so the recommended option is to re-run the failed jobs (`gh run rerun --failed`).
- 2026-12-12 -- Attempt 2 (15:32 UTC): `e2e` failed `a11y.spec.ts:203` again (2 polite regions, the Checking band still shown), so it repeats on the slow lab; `cluster` was still running when the fix started.
- Unattended: the DW-154 settle option, as a test correction (story-lifecycle "Tests": correct a wrong test, record why). The test assumed one polite status region on Home, but the Checking band (Story 2.9) has its own; the locator now adds `[aria-atomic="true"]`, which only the shell's `LiveRegion` has, so a missing or duplicated shell region still fails it. Change `olxtpnwl` also makes `theme.spec.ts` read the admin credential one time per run: a local full e2e on this patch failed it on its 90 s limit (three credential reads at 7 to 8 s per `kubectl` call) and `home.spec.ts` on its 30 s sign-in hook; alone, `home.spec.ts` passed 4/4 and the changed `theme.spec.ts` passed in 42 s. `a11y.spec.ts:203` passed in that run. `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` exit 0 (Rust 354/354, Vitest 569/569).
- 2026-12-12 -- Attempt 2 of run 48986622901 ended: `cluster` success at 16:28:50 UTC, so `check:test-db` is green with the 180 s waits; `e2e` failed as above. On `olxtpnwl`: `/readyz` 200; `mise run e2e` 55 of 55 (16:31 to 16:42 UTC; `a11y.spec.ts:203` 2.2 s, `theme.spec.ts` 28 s).
- 2026-12-12 -- `develop` pushed to `0c37fa17` (forward from `c41e7602`; push gate task tests 112/112). CI run 48999384455 (https://github.com/Infantry-Cloud/Armoury/actions/runs/48999384455), attempt 1, read through the GitHub Actions MCP: `fast` (Rust 354/354, Vitest 44 files, tasks 112/112, chart), `cluster` (`check:test-db` 225/225 in 2,758 s, 179 slow), `codeql` (actions, javascript and rust: no results), `e2e` (58/58; air gap 1/1; the second destructive spec 1/1), `ci-gate` success at 17:41:19 UTC. Story closed: sprint status `done`, Linear INF-53 Done with its activity note.
- Unattended: deferred work at the close. DW-149 resolved (the read-time CNA and OSV CVSS, no backfill). DW-153 resolved (the agent specs passed in every later CI `e2e` job). DW-119 and DW-154 resolved by changes `umnpmmry`, `mpmnwpus` and `olxtpnwl`. DW-88 (Daniel, the cache prune), DW-129 (`perf/scale-anchor/`) and DW-152 (Story 4.5) keep their owners with progress lines. `mise run clean` after the close.

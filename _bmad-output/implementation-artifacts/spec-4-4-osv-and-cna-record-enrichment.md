---
title: 'Story 4.4: OSV and CNA record enrichment'
type: 'feature'
created: '2026-12-12'
status: 'ready-for-dev'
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
- [ ] T1 `control-plane/migrations/0026_cve_and_osv_records.sql`, `postgres/migrate.rs` -- schema and grants above.
- [ ] T2 `control-plane/src/enrichment/cve.rs` (+ `cve/tests.rs`) -- baseline and delta URLs, the catch-up rule, zip reading, validation, record projection.
- [ ] T3 `control-plane/src/enrichment/osv.rs` (+ `osv/tests.rs`, `osv/scope.rs` if needed) -- purl to query, querybatch, GETs, misses, full mirror zip, validation, projection.
- [ ] T4 `enrichment/{mod.rs,update.rs,store.rs,schedule.rs}`, `main.rs`, chart -- feeds, record upserts with history, snapshots, ledger, `ARMOURY_OSV_MODE`, test URLs.
- [ ] T5 `posture/issues/*`, `api/openapi.yaml`, `gen:api` -- laterals, sentence precedence, `details.cna`, `details.osv`.
- [ ] T6 `posture/{mod.rs,freshness.rs,caveats.rs}` -- `cve_list`, `osv` freshness, sources, caveats.
- [ ] T7 web -- block lines for CNA CVSS and OSV severity with source and retrieval date; sentence label per source; strip entries for EPSS, CVE List, OSV.
- [ ] T8 tests in the AC-to-test table; stub serves releases, querybatch, vulns and `all.zip`.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
| 1 Q2 recorded and approved | Manual: `architecture.md` "Q2 precedence" paragraph; Change Log `Unattended: plan approved` | manual | |
| 2 CVE List baseline and deltas, OSV modes, alias join | `control-plane/tests/enrichment_records.rs::a_cve_baseline_then_daily_deltas_are_stored_attributed_and_ledgered`; `::osv_fleet_scope_asks_for_sbom_packages_and_finding_aliases`; `::osv_full_mirror_stores_every_record`; `enrichment/cve/tests.rs`; `enrichment/osv/tests.rs`; `tests/enrichment_failures.rs` (failure, air-gapped); `chart-sbom.test.mjs::the OSV mode is a Helm value` | DB (served), unit, chart | |
| 3 Each value with its own label | `tests/enrichment_issues.rs::cna_and_osv_join_on_any_alias_and_keep_their_own_labels`; `web/src/lib/design/TechnicalDetails.test.ts` | DB, unit | |
| 4 Block lists every source; strip entry per source | `TechnicalDetails.test.ts`; `needs-attention.test.ts` (sentence label); `web/src/lib/posture/posture.test.ts` (strip); `posture::enrichment_tests` | unit | |
| 5 Correction is a superseding version | `tests/enrichment_records.rs::a_corrected_record_supersedes_and_keeps_its_history` | DB (served) | |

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

## Change Log

- Unattended: plan approved (CHECKPOINT 1, standing approval; risk `normal`: no authentication, authorisation, signing or tamper evidence). Spec about 3,800 tokens, inside the 4,000 target; no Open Questions.
- Unattended: Q2 (AC 1) takes the recommended precedence, CNA, then Grype DB, then OSV, recorded in `architecture.md` (Issue sentence, "Q2 precedence", 2026-12-12). The strip labels, the block placement and DW-149 take the recommended options (Boundaries "Decided").
- Plan: Linear INF-53 moved to In Progress; the eight task issues stay `pending` in the manifest (save_issue: workspace free issue limit, request a688991deb699442), as for Stories 4.2 and 4.3.

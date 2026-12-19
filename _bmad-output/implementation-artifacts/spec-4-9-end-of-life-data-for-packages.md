---
title: 'Story 4.9: End-of-life data for packages'
type: 'feature'
created: '2026-12-19'
status: 'ready-for-dev'
route: 'dispatch'
risk: 'normal'
review_loop_iteration: 0
story_key: '4-9-end-of-life-data-for-packages'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-4-context.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Nothing tells a SecOps engineer which packages of a piece of software have reached their end of life (FR33), so upgrades are planned only after security fixes stop.

**Approach:** endoflife.date becomes one more `enrichment` source (`end_of_life`): fetched on the enrichment schedule, validated, stored as a ledgered snapshot, carried in the offline bundle, and joined at read time to each artifact's packages by exact purl. Software detail and its API show status, date and source; Settings → Sources lists the feed.

## Boundaries & Constraints

**Always:**
- The `architecture.md` amendment "End-of-life data → Decided 2026-12-19" is the rule set (source, licence, coverage, matching, staleness, names, bundle). Unattended decisions in it: D1 endoflife.date `products/full`; D2 match on purl type/namespace/name, longest cycle by version prefix; D3 OS releases not covered; D4 48 h / bundle threshold; D5 component `end_of_life` last and required, `format_version` 1; D6 (O15) not on the Home strip or in the posture.
- D7 API: each item of `GET /api/v1/artifacts/{id}/packages` (the detail's package list) gets required `end_of_life` {`status`: `past`|`supported`|`unknown`, `date`?, `release`? (`<product> <cycle>`), `version`? (snapshot), `retrieved_at`?}. `ArtifactPackageCounts` gets `past_end_of_life` and `no_end_of_life_data` (counted over the distinct packages; absent without an SBOM or a snapshot). The detail's `provenance` gets source `end_of_life` (version, `at` = retrieval) and a freshness entry `end_of_life`, with its caveat in `caveats` when stale and loaded.
- D8 Copy (O14), plain words, `text-2`/`text-3`, no severity colour:
  - Cell: "No package is past its end of life." (every package covered, none past); "2 packages are past their end of life." / "No package with end-of-life data is past its end of life.", then "180 have no end-of-life data." when any is unknown; "End-of-life data has not loaded yet." without a snapshot; the stale caveat below.
  - Tab row: "Past its end of life since 31 Oct 2024" · "End of life 31 Oct 2031" · "No end-of-life date announced" · "No end-of-life data", then "endoflife.date" small.
  - Feed name and caveat subject: "End-of-life data (endoflife.date)"; consequence "end-of-life dates may be out of date".
- Activation is one transaction with its ledger entry (`enrichment.end_of_life.activated`); an older `generated_at` is `NotNewer`; a failure keeps the previous snapshot and marks the feed stale.

**Never:** a stored per-package status or any SBOM re-match or scan job on activation; a name, CPE or fuzzy match; `supported` for an uncovered package; a finding, issue, Needs attention count or severity colour from end-of-life data; an outbound request when air-gapped.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Covered, past | `pkg:pypi/django@3.2.25`, cycle 3.2 `eolFrom` 2024-04-01 | `past`, date 2024-04-01, release "django 3.2" | — |
| Covered, supported | `pkg:deb/debian/python3.11@3.11.2-6` | `supported`, cycle 3.11, its date | — |
| No cycle | `pkg:pypi/django@9.0` with no cycle 9.0, or version `3.1` vs cycle `3.12` | `unknown` | — |
| Not covered | no purl, or a purl of no product | `unknown`, never `supported` | — |
| No snapshot | never loaded | every package `unknown`; cell "not loaded yet" | freshness stale, no caveat |
| Bad document | schema 2.x, bad date, `total` ≠ items, over 64 MiB | nothing written; feed stale with reason | backoff retry |

</frozen-after-approval>

## Code Map

- `control-plane/src/enrichment/{mod.rs,update.rs,store.rs,schedule.rs}` -- copy the KEV path: `Feed` (`name`, `index`, `[Check; 4]` → 5), `*_URL`, `Source` field, `Document` variant, `Entries` variant + insert/delete arm, `from_env` (`ARMOURY_TEST_END_OF_LIFE_URL`), `update_every` join arm. `kev.rs`/`kev/tests.rs` are the parser model.
- `control-plane/migrations/0026_cve_and_osv_records.sql` -- widen `snapshots_source_check` again (new `0029_end_of_life.sql`); grants in `src/postgres/migrate.rs` ~L240 (`SELECT, INSERT, DELETE`).
- `control-plane/src/inventory/sbom/keys.rs:147`, `enrichment/osv.rs:224` -- purl parsing models (private; write the matcher's own small parser).
- `control-plane/src/inventory/software/{mod.rs (301 lines),detail.rs,trail.rs:30-60}` -- `packages()`/`detail()`; keep the keyset order and distinct key; put new code in a new file. Software needs the `Enrichment` check (wire in `main.rs`).
- `control-plane/src/posture/{freshness.rs (Thresholds, limit, enrichment()),caveats.rs (FEEDS, words),sources.rs (:24, :51-57, :86-96)}` -- add the feed; do not touch `posture/mod.rs` `ENRICHED` (D6).
- `control-plane/src/feeds/bundle/{manifest.rs (NAMES, Component::check, positional scope pattern L109),sources/mod.rs (kev fetcher L122),create.rs (try_join, vec),import/{plan.rs ([_;5]),activate.rs (Prepared, outcomes, store::activate),mod.rs (ENRICHED)}}`; test `tests/manifest.rs:118` uses `"eol"` as the unknown name (keep it unknown).
- `api/openapi.yaml` -- `ProvenanceSource.name`, `FreshnessFeed.feed`, `FeedName`, `FeedBundleComponent.name`, `ArtifactPackage`, `ArtifactPackageCounts`; then `mise run gen:api`.
- `charts/armoury/charts/control-plane/{values.yaml,templates/deployment.yaml}` -- `freshness.staleAfter.endOfLife: 48h`; README names the source and its MIT licence.
- Web: `routes/(app)/software/{SoftwareOverview.svelte:50-64,SoftwareTabs.svelte:150-175}`, `lib/messages/{software.ts,sources.ts}`, `lib/posture/posture.ts` `FEED_WORDS`, `routes/(app)/settings/sources/`.
- Tests to extend: `tests/{enrichment_updates,enrichment_failures,feed_sources,software}.rs`, `tests/blackbox/{enrichment_stub.rs,bundle/{archive,sources,import}.rs}`, `tests/bundle_{create,import,import_refusals}.rs`, web `software-detail.test.ts`, `sources.test.ts`.
- Perf: `perf/reeval/{feed-gate.mjs (FEEDS),driver.mjs (D6 L184),measure.mjs,record.md}`, `mise-tasks/perf/reeval.test.mjs`.

## Tasks & Acceptance

**Execution:**
- [ ] T1 `control-plane/migrations/0029_end_of_life.sql`, `src/postgres/migrate.rs` -- table `enrichment.end_of_life(snapshot_id, purl, product, cycle, eol_from date NULL, is_eol)`, index `(snapshot_id, purl)`, widened CHECK, grants -- AC 2
- [ ] T2 `control-plane/src/enrichment/end_of_life/{mod.rs,matching.rs,tests.rs}` + the KEV-path files -- parse and validate (schema 1.x, `total`, dates, 64 MiB), keep products with purls; pure matcher (purl key, cycle, status at a date) -- AC 2, 3
- [ ] T3 `control-plane/src/enrichment/end_of_life/read.rs`, `src/inventory/software/end_of_life.rs`, `detail.rs`, `mod.rs`, `src/main.rs` -- current snapshot rows for an artifact's keys; annotate the page, counts, provenance source, freshness and caveat -- AC 3, 5, 6, 7
- [ ] T4 `posture/{freshness,caveats,sources}.rs`, chart values, deployment env, chart README -- threshold, words, Settings → Sources -- AC 7
- [ ] T5 `api/openapi.yaml` + `mise run gen:api` -- D7 -- AC 6
- [ ] T6 `feeds/bundle/{manifest.rs,sources/mod.rs,create.rs,import/*}` -- component `end_of_life` created, verified, compared and activated in the one transaction -- AC 4
- [ ] T7 web files of the Code Map + their tests -- D8 copy, no colour -- AC 5, 7
- [ ] T8 `control-plane/tests/end_of_life.rs` (declared in `tests/database.rs`) + the extended tests -- AC 2-7
- [ ] T9 perf files -- the gate proxies `end_of_life`; its re-join = first proxied request → first artifact-detail read whose `end_of_life` source `at` is from the open on; one full online `perf:reeval` run, row committed -- AC 8

**Open deferred work this story owns or touches:** DW-89 (owner 4.9; OS releases are out per D3, so the close moves it), DW-156 and DW-166 (this story changes `bundle create` and its tests; outside the ACs, the close moves them), DW-163 (new tests must not read the live UTC date near midnight), DW-181 (the full run will miss the delta gate again; not this story's gate), DW-173/DW-177 (`AGENTS.md` not edited).

**Acceptance Criteria:**
- Given the open end-of-life data decision (FR33, ARCH41), when this story is planned, then the end-of-life data source and its licence, what it covers (package ecosystems; whether runtimes and OS releases are included), how packages are matched to it (exact identifiers only), and its staleness threshold (PROC2 default) are recorded as an amendment to `architecture.md` and approved by the user before implementation.
- Given connected mode, when the enrichment schedule fires (default every 6 h, Helm value, PROC2), then the `enrichment` module fetches the end-of-life dataset, validates it and stores it as a versioned, source-attributed snapshot (source, version or date, retrieved_at), appended to the evidence ledger (FR33, FR12, ARCH21), and a fetch or validation failure keeps the previous snapshot active and reports the source stale; nothing is ever partially applied (ARCH20 R8).
- Given a new snapshot, when it is applied, then every package in every stored SBOM is re-joined to it through the package index without re-matching SBOMs, and each package records its end-of-life date and status — past end of life, supported or unknown — with source and retrieval time (FR33, FR7), and a package the data does not cover is "unknown", never "supported", proven by a test.
- Given air-gapped mode, when the schedule would fire, then no outbound request is made; the dataset arrives only as one more component of the offline bundle — this story extends the Story 4.5 manifest and the Story 4.6 import, so it is verified and activated together with the other components (FR10, NFR4, ARCH19, ARCH20).
- Given Software detail, when the Packages cell and the Packages tab render, then the cell carries one end-of-life line scoped to the data ("No package is past its end of life." only when every package is covered and none is past; otherwise the count past end of life and the count with no end-of-life data, in plain words — copy to confirm with UX, O14), and each package in the Packages tab shows its end-of-life date or that there is no end-of-life data, with the source small (UX-DR25), and end-of-life status is stated in words, has no severity colour, creates no issue and does not count toward Needs attention (O13).
- Given `GET /api/v1/artifacts/{id}`, when it responds, then each package carries its end-of-life status, date and source, and the source's version and age are in `provenance.sources` (ARCH14).
- Given Settings → Sources and the Story 4.7 freshness rules, when the source is past its threshold or its last update failed, then Settings → Sources lists it with version history, last success, last failure and reason, and the Software detail end-of-life line carries a scoped caveat; whether the source also appears on the Home freshness strip is set by UX before Build (O15) (UX-DR15, UX-DR28).
- Given the Story 4.8 scale-anchor fixtures, when an end-of-life re-join runs, then it completes within the one-hour enrichment re-join bound, and the result is appended to the committed performance record.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|----|-----------------------------|-------|--------|
| 1 | Manual: `architecture.md` "End-of-life data → Decided 2026-12-19" and the closed minor gap | review | |
| 2 | `enrichment/end_of_life/tests.rs::a_document_that_fails_any_check_is_refused_whole`; `tests/end_of_life.rs::a_snapshot_is_stored_attributed_and_ledgered`; `tests/enrichment_failures.rs::a_failed_or_invalid_fetch_keeps_the_previous_snapshot_and_is_stale` (extended) | unit + database | |
| 3 | `enrichment/end_of_life/tests.rs::a_package_matches_only_its_exact_purl_and_longest_cycle`; `tests/end_of_life.rs::a_new_snapshot_rejoins_every_package_without_a_scan` (incl. uncovered = `unknown`) | unit + database | |
| 4 | `tests/enrichment_failures.rs::air_gapped_makes_no_enrichment_request` (extended); `tests/bundle_create.rs::a_fleet_bundle_holds_every_feed_with_its_manifest`, `tests/bundle_import.rs::an_admin_import_activates_every_component_together` (extended); `bundle/tests/manifest.rs` | unit + database | |
| 5 | `web/src/routes/(app)/software/software-detail.test.ts` (cell lines, row words, no colour class); `tests/end_of_life.rs::end_of_life_makes_no_issue_and_no_needs_attention` | component + database | |
| 6 | `tests/end_of_life.rs::the_detail_and_packages_carry_status_date_source_and_provenance` | database | |
| 7 | `posture/caveats/tests.rs` (EOL words); `tests/feed_sources.rs` (EOL listed, failure reason); `tests/end_of_life.rs` (stale caveat); `settings/sources/sources.test.ts` | unit + database + component | |
| 8 | `mise-tasks/perf/reeval.test.mjs` (EOL re-join gate); full online `perf:reeval` row in `perf/reeval/record.md` | unit + manual run | |

## Implementation Notes

## Spec Change Log

- 2026-12-19 -- Unattended: one goal at the step-1 scope check (attributed end-of-life data for packages). The Epic 4 context was stale (`architecture.md` newer), so a subagent compiled it again.
- 2026-12-19 -- Unattended: the AC 1 decisions took the recommended options and are recorded as the `architecture.md` amendment "End-of-life data → Decided 2026-12-19" (D1-D6), approved with the plan under Daniel's standing approval. endoflife.date `products/full` was fetched on 2026-12-19 to check them: MIT, 3.1 MB, 490 products, 211 with purls, 9,574 cycles, ETag served. O14 copy (D8) and the API shape (D7) also took the recommended options; O15: not on the Home strip.
- 2026-12-19 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal` (no authentication, authorisation, signing or tamper-evidence change; `flow.json` does not list 4.9), so no ATDD stage. Spec about 3,500 tokens, inside the 4,000 target. Advisor (initial): on track; check the edits landed (2 files changed).
- 2026-12-19 -- Linear: drift gate `plan --check` reports only `no-baseline` for stories 4.12 and 4.13. INF-112 moved to In Progress (confirmed). Creating task T1 failed with the free issue limit (HTTP 400, request `a6c5f5f60b67e6ef`), so T1-T9 are `pending` in the manifest for Reconcile.

## Review Triage Log

## Verification

**Commands:**
- `mise run gen:api` then `mise run check` -- all steps pass
- `mise run check:test-db` -- the new and extended database tests pass
- `mise run perf:reeval` (online, full fleet, in the background) -- a row with the `end_of_life` re-join ≤ 1 h

**Manual checks:**
- Dev deployment: Settings → Sources lists "End-of-life data (endoflife.date)" with a version; a Software detail shows the cell line and per-package words.

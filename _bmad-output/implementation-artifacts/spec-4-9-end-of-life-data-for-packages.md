---
title: 'Story 4.9: End-of-life data for packages'
type: 'feature'
created: '2026-12-19'
status: 'done'
baseline_commit: 'b87ad0d689d5899fcef734498a9b101f5e7e390b'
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
- [x] T1 `control-plane/migrations/0029_end_of_life.sql`, `src/postgres/migrate.rs` -- table `enrichment.end_of_life(snapshot_id, purl, product, cycle, eol_from date NULL, is_eol)`, index `(snapshot_id, purl)`, widened CHECK, grants -- AC 2
- [x] T2 `control-plane/src/enrichment/end_of_life/{mod.rs,matching.rs,tests.rs}` + the KEV-path files -- parse and validate (schema 1.x, `total`, dates, 64 MiB), keep products with purls; pure matcher (purl key, cycle, status at a date) -- AC 2, 3
- [x] T3 `control-plane/src/enrichment/end_of_life/read.rs`, `src/inventory/software/end_of_life.rs`, `detail.rs`, `mod.rs`, `src/main.rs` -- current snapshot rows for an artifact's keys; annotate the page, counts, provenance source, freshness and caveat -- AC 3, 5, 6, 7
- [x] T4 `posture/{freshness,caveats,sources}.rs`, chart values, deployment env, chart README -- threshold, words, Settings → Sources -- AC 7
- [x] T5 `api/openapi.yaml` + `mise run gen:api` -- D7 -- AC 6
- [x] T6 `feeds/bundle/{manifest.rs,sources/mod.rs,create.rs,import/*}` -- component `end_of_life` created, verified, compared and activated in the one transaction -- AC 4
- [x] T7 web files of the Code Map + their tests -- D8 copy, no colour -- AC 5, 7
- [x] T8 `control-plane/tests/end_of_life.rs` (declared in `tests/database.rs`) + the extended tests -- AC 2-7
- [x] T9 perf files -- the gate proxies `end_of_life`; its re-join = first proxied request → first artifact-detail read whose `end_of_life` source `at` is from the open on; one full online `perf:reeval` run, row committed -- AC 8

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
| 1 | Manual: `architecture.md` "End-of-life data → Decided 2026-12-19" and the closed minor gap | review | present (lines 206-216, 635) |
| 2 | `enrichment/end_of_life/tests.rs::a_document_that_fails_any_check_is_refused_whole`; `tests/end_of_life.rs::a_snapshot_is_stored_attributed_and_ledgered`; `tests/enrichment_failures.rs::a_failed_or_invalid_fetch_keeps_the_previous_snapshot_and_is_stale` (extended) | unit + database | pass |
| 3 | `enrichment/end_of_life/tests.rs::a_package_matches_only_its_exact_purl_and_longest_cycle`; `tests/end_of_life.rs::a_new_snapshot_rejoins_every_package_without_a_scan` (incl. uncovered = `unknown`) | unit + database | pass |
| 4 | `tests/enrichment_failures.rs::air_gapped_makes_no_enrichment_request` (extended); `tests/bundle_create.rs::a_fleet_bundle_holds_every_feed_with_its_manifest`, `tests/bundle_import.rs::an_admin_import_activates_every_component_together` (extended); `bundle/tests/manifest.rs` | unit + database | pass |
| 5 | `web/src/routes/(app)/software/software-detail.test.ts` (cell lines, row words, no colour class); `tests/end_of_life.rs::end_of_life_makes_no_issue_and_no_needs_attention` | component + database | pass |
| 6 | `tests/end_of_life.rs::the_detail_and_packages_carry_status_date_source_and_provenance` | database | pass |
| 7 | `posture/caveats/tests.rs` (EOL words); `tests/feed_sources.rs` (EOL listed, failure reason); `tests/end_of_life.rs` (stale caveat); `settings/sources/sources.test.ts` | unit + database + component | pass |
| 8 | `mise-tasks/perf/reeval.test.mjs` (EOL re-join gate); full online `perf:reeval` row in `perf/reeval/record.md` | unit + manual run | unit pass; online row 2026-12-20T00:23Z: End of life re-join 0m 04s (≤ 1 h, met); the row reads `miss: delta, delta re-match, delta posture` for the Story 4.8 delta gate only (DW-181) |

## Implementation Notes

- T9 split: the implementer changes the perf files and their unit tests only and leaves T9 unchecked. The full online run lasts many hours, so the Build session runs it afterwards in the background.
- `mise run dev` runs in the Build session (started 2026-12-19 11:11Z); do not start a second one.

## Spec Change Log

- 2026-12-19 -- Unattended: one goal at the step-1 scope check (attributed end-of-life data for packages). The Epic 4 context was stale (`architecture.md` newer), so a subagent compiled it again.
- 2026-12-19 -- Unattended: the AC 1 decisions took the recommended options and are recorded as the `architecture.md` amendment "End-of-life data → Decided 2026-12-19" (D1-D6), approved with the plan under Daniel's standing approval. endoflife.date `products/full` was fetched on 2026-12-19 to check them: MIT, 3.1 MB, 490 products, 211 with purls, 9,574 cycles, ETag served. O14 copy (D8) and the API shape (D7) also took the recommended options; O15: not on the Home strip.
- 2026-12-19 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal` (no authentication, authorisation, signing or tamper-evidence change; `flow.json` does not list 4.9), so no ATDD stage. Spec about 3,500 tokens, inside the 4,000 target. Advisor (initial): on track; check the edits landed (2 files changed).
- 2026-12-19 -- Linear: drift gate `plan --check` reports only `no-baseline` for stories 4.12 and 4.13. INF-112 moved to In Progress (confirmed). Creating task T1 failed with the free issue limit (HTTP 400, request `a6c5f5f60b67e6ef`), so T1-T9 are `pending` in the manifest for Reconcile.
- 2026-12-19 -- Implementation (T1-T8 done, T9 perf files and unit tests only; the full online run stays with the Build session). Decisions inside the plan: (a) coverage keeps only the D2 purl types (npm, pypi, maven, golang, cargo, nuget, gem, composer, deb, rpm, apk, generic); a covered purl that does not read as `pkg:<type>/<name>` refuses the document whole; on the 2026-12-19 document this gives 8,535 rows. (b) Two products under one purl key: the longer cycle wins, then the product name in order. (c) `past` without a date reads "Past its end of life"; the caveat sentence uses "end-of-life data (endoflife.date)" in lower case after "The", the feed name stays "End-of-life data (endoflife.date)". (d) `FeedName`, `FreshnessFeed`, `ProvenanceSource` and `FeedBundleComponent` gain `end_of_life`; the posture never emits it (D6), so `FEED_WORDS` and `gapFeedMissing` get an entry only for the type. (e) The bundle import activates the component after OSV, so snapshots keep the manifest order; `armoury bundle create` file name `components/end_of_life/products-full.json`. (f) Test helpers split into `tests/blackbox/end_of_life.rs` (R7). Gates: `mise run check` pass (with `MISE_SHELLCHECK_VERSION=0.12.0`: the workstation's shellcheck shim has no version, outside this story); `check:test-db` 223 pass, the 43 others failed after the test database Pod's connection reset (57P01) and passed on a rerun of exactly those 43. Dev: after `mise run dev:migrate`, `/api/v1/feeds` lists `end_of_life` with version `2026-12-19T12:57:18Z` fetched from endoflife.date, and Software detail carries the counts, source and fresh entry.
- 2026-12-19 -- Review 1 (four layers on `anthropic/claude-fable-5-2`): 33 findings in 24 rows (Review Triage Log): 17 patched by a fresh worker (the step-03 subagent cannot be re-engaged), 6 rejected, 0 deferred, and V3/A1 (AC 8) left to T9. Patches: the air-gap e2e feed count (7), the release in the row and two README sentences (distro patches, bundle version), `purl_key` for an unencoded scoped npm name, `decode` hex only, `quoted()` reasons, the detail reads only `purl, version` after the snapshot, air-gapped detail judged by age only, no end-of-life caveat without an SBOM, the end-of-life wiring of `detail()` in `software/end_of_life.rs` (`mod.rs` 311 lines), new tests (age caveat air-gapped, undated `isEol`, distinct twin, no-SBOM source, an import refusal for a schema 2.0 document; web undated past row, `slate|sage` in the colour guard), OpenAPI and `values.yaml` wording.
- 2026-12-19 -- Checks after the review patches: `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` passed every step (`check: all steps passed`). `check:test-db`: 215 of 268 passed; the 53 others failed after the test database Pod ended its connections (57P01) and passed on a rerun of exactly those 53, except `agent_reconnects::ten_clusters_reconnecting_at_once_keep_the_api_p95_below_1_s` (p95 3.06 s, 1.84 s of it the idle test network; it reads only `/api/v1/clusters`, which this story does not touch, DW-129), which passed when run alone: all 268 database tests pass.
- 2026-12-19 -- Dev environment: `/readyz` 200 at schema 29; the dev Pod's `software/end_of_life.rs` and `end_of_life/matching.rs` equal the workstation's (md5), the binary (13:55:08Z) is newer than every Rust edit (13:54:48Z), and the served `web/build/index.html` equals the local build. Exercised: `/api/v1/feeds` lists `end_of_life` version `2026-12-19T12:57:18Z` from endoflife.date; `/api/v1/artifacts/{id}` carries `past_end_of_life`/`no_end_of_life_data`, the `end_of_life` source and a fresh entry; a headless browser on `/software?software=<id>` shows the cell "No package with end-of-life data is past its end of life. 68 have no end-of-life data." (the dev fleet is Cargo crates, which the dataset does not cover). The posture lists no `end_of_life` feed.
- 2026-12-19 -- T9: the full online `perf:reeval` run started at 15:33Z (namespace `armoury-perf-20261219153326-32586-15032`, image built from this change).
- 2026-12-20 -- T9 full online `perf:reeval` (3,030 images, revision `b87ad0d689d5`, 8 h 51 m): row 2026-12-20T00:23Z appended to `perf/reeval/record.md`. End-of-life re-join 0m 04s (first proxied request to the first artifact-detail read with the new snapshot), within the 1 h bound, so AC 8 is met. KEV 26 s, EPSS 37 s, CVE List 7m 25s, OSV 31 s. The row is `miss: delta, delta re-match, delta posture` (exit 1) because the Story 4.8 delta still misses NFR5 (diff 24m 39s, 2,828 of 3,030 selected, projected 18.6 h on this run's node): progress line on DW-181, not a defect of this story. Initial evaluation on A 4.3 h, read p95 posture 1.9 s, verification intact.
- 2026-12-20 -- Build complete: spec `done`, sprint status `review`. Final `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` after the record row and the DW-181 line: all steps passed. Advisor (final-check): confirm the gate, the perf row and the run constraints; all confirmed. Linear: INF-112 moved to In Review (confirmed) with its activity note (comment `08242d02`, marker `in-review:build-mxsxvmpt`), saved in the manifest; tasks T1-T9 stay `pending` for Reconcile. Not pushed: the loop's close stage runs `mise run e2e`, pushes `develop` and closes the story.
- 2026-12-20 -- Close stage (unattended run, BMAD loop stage `close`). Gate on `mxsxvmpt` (`f98dd8bc`): `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` passed every step (`check: all steps passed`; `api`: generated code matches `api/openapi.yaml`). Dev: `localhost:8080` refused, so this stage started `mise run dev`; it rebuilt the images and redeployed the chart (revision 75), `/api/v1/readyz` 200 at schema 29. The dev Pod's 68 story files under `control-plane/`, `web/src/` and `api/` equal the workstation's (md5), the served `web/build/index.html` equals the local build, and its binary (19 Dec 13:55:08Z, process started 20 Dec 00:32:08Z) is newer than every Rust source and migration edit (only test files are newer). `mise run e2e` on `localhost:8080`: 56/56.
- 2026-12-20 -- Deferred work: DW-89 moved to Story 8.1 (D3 leaves OS releases out; Grype's EOL-distro alert is a data-quality input). DW-156 and DW-166 moved to Story 10.2 (this story changed `bundle create` and its tests only for the `end_of_life` component; proxy settings and the TR43-TR48 gaps are outside its ACs). DW-181 keeps its Build progress line (owner Daniel).
- 2026-12-20 -- `develop` pushed to `f98dd8bc` (forward from `ab0303c4`; the push gate's fast checks passed, with `MISE_SHELLCHECK_VERSION=0.12.0` on this host). CI run 50561285516 (https://github.com/Infantry-Cloud/Armoury/actions/runs/50561285516), attempt 1: `fast` and `codeql` success; `cluster` 267/268, `agent_reconnects::ten_clusters_reconnecting_at_once_keep_the_api_p95_below_1_s` failed (p95 3.49 s, 2.01 s of it the idle test network, DW-129); `e2e` failed because its test container ran no command in 10 min (air-gap 3/3; new DW-182, the third time after the Story 4.7 and 4.8 closes). Neither touches this story's code. Unattended: re-run the failed jobs (`gh run rerun --failed`), as in the Story 4.7 and 4.8 closes.
- 2026-12-20 -- CI run 50561285516, attempt 2, on `f98dd8bc`, read through the GitHub Actions MCP: `fast` success, `codeql` success, `cluster` (`check:test-db` 268/268 in 3,083 s), `e2e` 59/59 with durability 1/1 and air-gap 3/3, `ci-gate` success at 02:57:22 UTC. Story `done` in sprint-status.yaml. Deferred work: DW-89 moved to Story 8.1; DW-156 and DW-166 moved to Story 10.2; DW-129 progress; DW-182 new (low). DW-181 (high, owner Daniel) stays open, so the Epic 4 trace must report it.
- 2026-12-20 -- Linear: INF-112 moved from In Review to Done (confirmed) with its activity note (comment `99b7da5e`, marker `done:f98dd8bc`), saved in the manifest. Tasks T1-T9 stay `pending` for Reconcile (free issue limit). Not the last story of Epic 4 (4.10 and 4.13 are in the backlog), so the epic stays as it is. This closure change goes out with the next push.

## Review Triage Log

Review 1 (2026-12-19): four layers on `anthropic/claude-fable-5-2` over `/tmp/story-4-9-review.patch` (the spec and the generated code left out). B = Blind Hunter, E = Edge Case Hunter, V = Verification Gap, A = Acceptance Auditor.

| # | Finding | Verdict | Evidence | Route |
|---|---------|---------|----------|-------|
| B1 | `web/e2e/airgap.spec.ts:191` expects 6 feeds; Sources now lists 7 | high | the count and comment are unchanged; `sources.rs` adds `end_of_life` before `bundle` | patch |
| B2 | A distro package is judged by its upstream cycle and the row hides `release` | medium | `end-of-life.ts` never renders `release`; `pkg:deb/debian/perl-base` maps to perl 5.36 | patch (show the release; README sentence) |
| B3 | `eolFrom <= today` is one day earlier than upstream `isEol` | low | one cycle in 8,300 differs; the amendment decides "on or before the read date" | reject |
| B4, E1 | `purl_key("pkg:npm/@scope/name")` is None, so one such upstream purl refuses the whole document | medium | `matching.rs:31` splits at the scope's `@` when there is no version | patch |
| B5, E4 | Each detail read loads every package row, also without a snapshot | low | `summary` loads `all_packages` (`SELECT *`) before it checks the snapshot | patch |
| B6, E5 | Air-gapped, a refused import makes every detail say the end-of-life "update failed" | medium | `import/mod.rs` marks every `ENRICHED` feed failed; `provenance` always writes the failure caveat | patch |
| B7 | AC 8 has no row; the driver does not log a missing artifact | low (log) | the fleet always has artifacts by the re-join phase; the row is T9 | reject (log); T9 runs in Build |
| B8, E7 | Bundles of another `armoury` version are refused with no operator guidance | low | D5 keeps `format_version` 1 and makes the component required; README has no note | patch (README sentence) |
| B9 | `enrichment.end_of_life` has no primary key; schema comment stale | low | the parser's set keeps rows unique and the index serves the read; 0029 already ran in dev | reject |
| B10 | Refusal reasons put raw upstream names uncut; `LIMIT` comment untrue | low | `mod.rs:113`, `:177` skip `quoted()` | patch |
| B11, A6 | `inventory/software/mod.rs` grew to 334 lines against the Code Map; test files above 300 | low | the Code Map says new code goes in a new file; test files only warn | patch (`mod.rs`); reject (tests) |
| B12, A7 | OpenAPI missing comma and a long line; `values.yaml` comment broken mid-parenthesis | low | `openapi.yaml:2032`, `:2120`; `values.yaml:78-80` | patch |
| E2 | Case or `_` differences in a PyPI name miss the match | false | Syft 1.57.2 writes `pkg:pypi/django` for `Django` (A, checked); exact match is the decided rule | reject |
| E3 | `decode` accepts `%+f` | low | `u8::from_str_radix` accepts a leading `+` | patch |
| E6 | A stale caveat reaches `caveats` of an artifact with no SBOM | low | `detail.rs:76` extends without checking the counts | patch |
| E8 | Per-package data is on `/packages`, not on the detail | false | D7 decides the package list is the detail's sub-resource | reject |
| E9 | A never-loaded failing source shows no caveat on detail | false | the matrix row "No snapshot" says stale, no caveat | reject |
| V1, A2 | The threshold-age caveat on detail is never exercised | medium | no test ages a snapshot or sets the threshold; a wrong key falls to 168 h | patch |
| V2 | An undated `isEol: true` cycle is tested only in the matcher | medium | no served or web fixture has one; 552 such cycles today | patch |
| V3, A1 | AC 8 has no committed row | known | T9 is the Build session's full run | T9 |
| V4 | No-SBOM artifact with a snapshot not asserted | low | no test reads an unchecked artifact with a snapshot | patch (cheap, with V1) |
| A3 | The import's end-of-life refusal is untested | medium | `prepare` arm for `end_of_life` has no test | patch |
| A4 | The no-colour guard misses `text-slate`/`sage` | low | `SEVERITY` regex in `software-detail.test.ts` | patch |
| A5 | Counting over distinct packages is not proven | low | `fleet()` has no twin row | patch |

## Verification

**Commands:**
- `mise run gen:api` then `mise run check` -- all steps pass
- `mise run check:test-db` -- the new and extended database tests pass
- `mise run perf:reeval` (online, full fleet, in the background) -- a row with the `end_of_life` re-join ≤ 1 h

**Manual checks:**
- Dev deployment: Settings → Sources lists "End-of-life data (endoflife.date)" with a version; a Software detail shows the cell line and per-package words.

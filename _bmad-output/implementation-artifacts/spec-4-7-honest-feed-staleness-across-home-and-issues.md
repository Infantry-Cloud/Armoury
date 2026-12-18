---
title: 'Story 4.7: Honest feed staleness across Home and Issues'
type: 'feature'
created: '2026-12-18'
status: 'done'
baseline_commit: '1d2ec17be6dc7aca7a9c26e36dea6547bb74382d'
route: 'dispatch'
risk: 'normal'
review_loop_iteration: 0
story_key: '4-7-honest-feed-staleness-across-home-and-issues'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-4-context.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** The posture already marks a feed stale with fixed thresholds (a `TODO(Story 4.7)` in `posture/freshness.rs`), but Home's summary line ignores it: it still says "Nothing needs you today." on old data, a never-loaded feed shows only "not here yet" on the strip, and Settings → Sources shows only the bundle import.

**Approach:** Make the thresholds Helm values. Give each stale feed one plain-words caveat that the posture writes once (in `freshness[].caveat` and in `provenance.caveats[]`) and Home appends to its summary line, with a scoped claim in place of "Nothing needs you today.". Show a never-loaded feed as a `feed_missing` coverage-gap row. Add `GET /api/v1/feeds` and a feed status section in Settings → Sources.

## Acceptance Criteria (from epics.md, Story 4.7)

**Given** per-feed freshness thresholds, configurable via Helm values (PROC2) — defaults: in connected mode each daily feed (Grype DB, KEV, EPSS, CVE List, OSV) is stale after 48 h; in air-gapped mode the active bundle is stale after 7 days
**When** a feed exceeds its threshold or its last update failed
**Then** its freshness-strip age turns amber with the age in words and an amber dot, the Home summary line gains a scoped caveat (for example "The exploited list (KEV) is 3 days old, so Actively exploited may be out of date." — copy to confirm with UX), "good shape" is never claimed on old data, and the posture API `provenance.caveats[]` carries the same text (NFR8, UX-DR30, ARCH14).

**Given** a feed that has never been loaded
**When** Home renders
**Then** it appears as a coverage-gap row naming the missing feed, not as an empty enrichment column.

**Given** the "Sources" link on the freshness strip
**When** it is clicked
**Then** it opens Settings → Sources, showing each feed's version history, last success, last failure and reason (UX-DR15).

## Boundaries & Constraints

**Always:**
- One source of truth for a stale-feed sentence: the control plane writes it; `freshness[i].caveat` and its `provenance.caveats[]` entry are the same string, and Home shows that string unchanged.
- Ages in words use the web rule (`shortDuration`): under 1 h "N min", under 48 h "N h", else "N days".
- Air-gapped: each feed uses the bundle threshold (as now). When the bundle is stale (age or failed import) its one caveat speaks for the feeds, and the feeds add none; when no bundle was ever imported, one `feed_missing` gap names the bundle and the feeds add no gap.
- A bad threshold value (zero, no unit, unreadable) refuses the start, like the other interval settings.
- `GET /api/v1/feeds` is read-only for every role (`x-armoury-role: auditor`), bounded (newest 10 versions per feed), and holds no secret, URL credential or package name.

**Never:**
- No new migration: history comes from `feeds.grype_databases`, `enrichment.snapshots` and `feeds.bundle_imports`; last success and last failure stay in process memory (a restart says "not since the start").
- No change to the strip's amber, dot and clock (already built, Story 2.9) beyond tests; no change to the `sbom_index` rule or to runtime cluster staleness.
- No DW-145 work (re-evaluation diff fallback): it is re-evaluation, outside these ACs.
- No Issues page summary: Issues is still the placeholder surface (Epic 5); its badge counts are unchanged.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior |
|----------|--------------|---------------------------|
| Stale by age | connected, KEV checked 3 days ago | strip amber "3 days ago"; caveat "The exploited list (KEV) is 3 days old, so Actively exploited may be out of date." in API and Home line |
| Failed update | connected, EPSS fresh but last check failed | caveat "The last update of the exploit prediction (EPSS) failed, so EPSS scores may be out of date."; reason only in `freshness[].reason` and Sources |
| Never loaded | connected, no CVE List snapshot | `feed_missing` gap `feed: cve_list`; Home gap row names "CVE records (CVE List)"; no age caveat for it |
| No DB, software waiting | `no_database` gap present | no extra `feed_missing` gap for `vulnerability_db` |
| Air-gapped, old bundle | bundle 9 days old | one caveat for the bundle; none per feed |
| Air-gapped, no bundle | none imported | one `feed_missing` gap `feed: bundle` |
| Nothing needs attention, stale feed | `needs_attention` 0, any caveat | line "Nothing needs you in the data we have." plus the caveats; AllClear heading the same |
| Threshold setting | `ARMOURY_STALE_AFTER_KEV=0h` | start refused with the setting name |

</frozen-after-approval>

## Code Map

- `control-plane/src/posture/freshness.rs` -- consts and per-feed rules; replace consts with `Thresholds` (one `Duration` per daily feed plus `bundle`), read in `Thresholds::from_env` with `postgres::interval_setting`.
- `control-plane/src/posture/caveats.rs` -- `stale_enrichment`/`failed_update` write technical sentences today; replace with plain words per feed; keep gap and older-DB caveats.
- `control-plane/src/posture/mod.rs` -- `answer()` builds freshness, gaps, caveats; `Posture::new` gains `Thresholds`; add `feed_missing` gaps after the state gaps.
- `control-plane/src/feeds/mod.rs` (`failure`, `set_failure`), `feeds/schedule.rs`, `feeds/bundle/import/mod.rs:196` -- the Grype DB/bundle failure; track `succeeded_at` and `last_failure` too.
- `control-plane/src/enrichment/mod.rs` `Check` and `enrichment/schedule.rs:119-140` -- add `last_failure`, never cleared by a success.
- `control-plane/src/posture/store.rs` -- query pattern for snapshots and `bundle_imports`; reuse for the history reads.
- `control-plane/src/posture/api.rs` -- handler pattern; `listFeeds` goes in the same `Posture` trait (tag `posture`).
- `control-plane/src/main.rs:300-400` -- wiring; read thresholds with the other settings.
- `api/openapi.yaml` -- `GapKind` (+`feed_missing`), `PostureGap.feed`, `FreshnessFeed.caveat`, new `/api/v1/feeds` and `FeedStatus` schemas; then `mise run gen:api`.
- `charts/armoury/charts/control-plane/{values.yaml,templates/deployment.yaml}`, `charts/armoury/README.md` -- `freshness.staleAfter.*` and `freshness.bundleStaleAfter`, env pattern of `ARMOURY_AGENT_STALE_AFTER`; `mise-tasks/check/chart.test.mjs` for the render test.
- `web/src/lib/posture/posture.ts` (`summaryLine`, `gapSentence`, `GAP_LINKS`, `FEED_WORDS`), `web/src/lib/issues/issues.ts` (`issuesLine`), `web/src/routes/(app)/{+page.svelte,AllClear.svelte}`, `web/src/lib/messages/{home,issues,sources}.ts`.
- `web/src/routes/(app)/settings/sources/{+page.svelte,sources.ts}` -- add the feed status section and its query; keep `ImportResult`.
- Tests to extend: `posture/freshness.rs`, `posture/enrichment_tests.rs`, `control-plane/tests/posture.rs`, `tests/posture_bundle.rs`, `web/src/lib/posture/posture.test.ts`, `web/src/routes/(app)/home.test.ts`, `settings/sources/sources.test.ts`.

## Tasks & Acceptance

**Execution:**
- [x] T1 `posture/freshness.rs`, `main.rs`, chart values, deployment, README, chart test -- per-feed thresholds as settings (`ARMOURY_STALE_AFTER_{VULNERABILITY_DB,KEV,EPSS,CVE_LIST,OSV}` 48h, `ARMOURY_BUNDLE_STALE_AFTER` 168h) -- AC 1 (PROC2).
- [x] T2 `api/openapi.yaml` + `gen:api` -- `feed_missing`, `PostureGap.feed`, `FreshnessFeed.caveat`, `GET /api/v1/feeds` -- contract first.
- [x] T3 `posture/caveats.rs` (+ a small age-words fn), `posture/mod.rs` -- plain stale caveats, the bundle rule, `feed_missing` gaps and their caveat -- AC 1, AC 2.
- [x] T4 `feeds/mod.rs`, `feeds/schedule.rs`, `feeds/bundle/import/mod.rs`, `enrichment/mod.rs`, `enrichment/schedule.rs` -- last success and last failure per feed -- AC 3.
- [x] T5 `posture/sources.rs` (+ store query), `posture/api.rs` -- `listFeeds`: per feed its 10 newest versions, last success, last failure and reason, air-gapped bundle imports -- AC 3.
- [x] T6 `web/src/lib/posture/posture.ts`, `issues/issues.ts`, `(app)/+page.svelte`, `AllClear.svelte`, `messages/home.ts`, `messages/issues.ts` -- summary line + caveats, scoped claim, `feed_missing` gap row linking to Sources -- AC 1, AC 2.
- [x] T7 `settings/sources/+page.svelte`, `sources.ts`, a `FeedStatus.svelte`, `messages/sources.ts` -- feed status section; DW-175 size check and message -- AC 3.
- [x] T8 tests per the AC-to-test table, written with each task.

**Open deferred work:** DW-145 (owner Story 4.7, medium; re-evaluation diff fallback): outside these ACs; move to Story 4.8 at close, which runs real delta re-evaluations. DW-175 (owner `settings/sources/`, low): fixed in T7.

**Acceptance Criteria:** as above (from epics.md).

## AC-to-test

| AC | Planned test | Level | Result |
|----|--------------|-------|--------|
| 1 thresholds as settings | `posture/freshness/tests.rs::thresholds_come_from_settings_and_refuse_a_bad_value`; `mise-tasks/check/chart-freshness.test.mjs` (env from values) | unit, chart | pass (unit, `check:chart`, node test) |
| 1 caveat text, failure, bundle rule | `posture/caveats/tests.rs` (each feed, age words, failure, air-gapped bundle); `posture/enrichment_tests.rs`, `posture/tests.rs`; `tests/feed_sources.rs::a_stale_feed_caveat_is_the_same_in_freshness_and_caveats` | unit, database | pass |
| 1 Home line, no claim on old data, amber strip | `web/src/lib/posture/posture.test.ts`, `lib/issues/issues.test.ts`; `web/src/routes/(app)/stale-feeds.test.ts` (caveat in the line, "Nothing needs you in the data we have.", amber dot) | unit, component | pass |
| 2 never-loaded feed gap | `posture/caveats/tests.rs::feed_missing_gaps_skip_a_db_without_scans_and_air_gapped_name_only_the_bundle`, `posture/tests.rs::no_db_with_software_waiting_adds_no_feed_missing_gap`; `stale-feeds.test.ts` (gap row names the feed, links Sources) | unit, component | pass |
| 3 Sources history, success, failure | `tests/feed_sources.rs::every_feed_lists_its_versions_last_success_and_last_failure`; `httpapi/route_test.rs` (role, every generated policy); `settings/sources/sources.test.ts`; `web/e2e/airgap.spec.ts` (feed status rows); `web/e2e/a11y.spec.ts` (a long failure reason reflows at 320px, close stage); manual: Sources link on dev | database, component, e2e, manual | database (with a connected read in `enrichment_failures.rs`, `feed_updates.rs` after review), route and component pass; dev: `/api/v1/feeds` and `/settings/sources` 200 (Change Log); `airgap.spec.ts` runs in the CI air-gapped tier |

## Implementation Notes

- Thresholds: `posture::freshness::Thresholds` (`from_env`, `limit(feed, air_gapped)`), read in `main.rs` with the other settings; Software detail takes the DB threshold too, so its Vulnerability data entry follows the same setting.
- Caveats: `posture/caveats.rs` writes each stale feed's sentence into `freshness[i].caveat` (`mark_stale`), then `caveats()` copies it into `provenance.caveats`, so they are one string. A failure wins over the age; `sbom_index` keeps its technical sentence and no `caveat`. `feed_missing` gaps sit after the state gaps, before `unreachable`; their caveat keeps the Story 4.3/4.4 "No … is present" text (DB: "No vulnerability database is present: <reason>").
- Process state: `feeds::Check` (moved from `enrichment`, re-exported) gains `last_failure`, set by `fail()` and never cleared; `Feeds` holds a DB check and a bundle check; an import success sets the bundle's `succeeded_at`, clears the DB and enrichment failures, and does not touch their `succeeded_at` (air-gapped enrichment ages stay the snapshot's).
- Home: `withCaveats` appends each `freshness[].caveat` to whichever summary line shows; `nothingNeedsYou` scopes the claim when a caveat or a `feed_missing` gap is present (AllClear heading the same).
- Sources: `GET /api/v1/feeds` (`posture/sources.rs`), versions from `feeds.grype_databases` (by activation, no `source` URL), `enrichment.snapshots` (by id) and `feeds.bundle_imports` (manifest digest, creation time), 10 each; `FeedStatus.svelte` above the import form.
- `tests/feed_sources.rs` imports bundles, so it joins the `db-load` nextest group (`.config/nextest.toml`).

## Spec Change Log

- 2026-12-18 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"); risk `normal` (no authentication, authorisation, signing or tamper evidence). Spec about 2,600 tokens, inside the 4,000 target. Unattended: copy for the stale caveats, the scoped claim and the gap row taken as in Design Notes (UX to confirm). Unattended: DW-145 stays outside these ACs and moves to Story 4.8 at close. The recompiled `epic-4-context.md` (architecture.md was newer) landed in the Story 4.6 close change `uzvwsttr`, because the compile ran before `jj new`.

- 2026-12-18 -- Build: `listFeeds` is tagged `sources` (trait `Sources`, handler still in `posture/api.rs`), not `posture`: `check/api.test.mjs` (ARCH14) requires `provenance` on every `posture`-tagged answer, and a settings status has none.
- 2026-12-18 -- Build: the bundle failure caveat reads "The last import of the offline update (feed bundle) failed, …" ("update of the offline update" read badly); UX to confirm with the other copy.
- 2026-12-18 -- Build: a never-loaded feed (a `feed_missing` gap) also scopes "Nothing needs you" to "in the data we have", not only a stale caveat: missing data is no ground for "today" either.
- 2026-12-18 -- Build: tests split by Locality of Behaviour instead of growing files near the limit: the render test in `mise-tasks/check/chart-freshness.test.mjs` (not `chart.test.mjs`, 434 lines), the Home tests in `routes/(app)/stale-feeds.test.ts` (not `home.test.ts`), the stale-caveat DB test in `tests/feed_sources.rs` (not `tests/posture.rs`); `posture/freshness.rs` tests moved to `freshness/tests.rs`. Existing DB tests that asserted the old technical stale sentences (`feed_updates`, `enrichment_failures`, `enrichment_catch_up`, `posture`) now assert the plain caveat and the `feed_missing` gap.

- 2026-12-18 -- Build verification: `check:test-db` 262 tests; the first run lost its database Pod at 05:11 (57P01, connection resets, 11 software tests) and failed `posture_runtime` on the new `feed_missing` gaps (test updated); a filtered rerun of the software, posture, `feed_sources` and p95 tests then passed 25/25. `check:rust`, `test-rust` (440), `web` (593), `chart`, `lob`, `pins`, `secrets`, `api` pass. `check:workflows` and its task test fail locally only: the `shellcheck` mise shim has no version set on this machine (no workflow changed). Not run: `mise run dev` was down (`localhost:8080` refused), so the manual dev checks and `mise run e2e` are left for the close stage.
- 2026-12-18 -- Build review patches (R1, R2, R4, R5, R7, R8, R10, R12, R16, R17, R20, R21), applied by a new worker because the first implementation run could not be resumed: `nothingNeedsYou` also scopes on a `no_database` gap; a never-loaded feed whose update failed adds "Its last update failed." to its gap caveat; `FeedStatus` keys versions by version and index; air-gapped, `GET /api/v1/feeds` reports the bundle's last success for the five feeds (their own `succeeded_at` unchanged); `feed_sources.rs` imports a newer bundle after the refusal; `enrichment_failures.rs` and `feed_updates.rs` read `/api/v1/feeds` connected; `gapSentence` falls back to `home.gapFeedMissingAny`; `lostAnswer` only for a thrown fetch or 502/503/504; `posture/tests.rs::each_feed_follows_its_own_threshold`; `tests/feed_settings.rs` refuses `ARMOURY_STALE_AFTER_KEV=0h` and `ARMOURY_BUNDLE_STALE_AFTER=7`; OpenAPI and chart README wording. R18 deferred as DW-177. Worker runs: web 44, posture unit 28, start refusal 1, database 9 (`feed_sources`, `enrichment_failures`, `feed_updates`), all passed.
- 2026-12-18 -- Gate: `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` passed every step (this host's `shellcheck` shim has no version, as in the Story 4.6 close): test-rust 442/442, Vitest 594/594, chart, lob (warnings only: `main.rs` 499, `posture/tests.rs` 431, `posture/mod.rs` 341), api (generated code matches).
- 2026-12-18 -- Dev (`mise run dev`, `/readyz` 200): `cargo watch` restarted on the patch ("feed freshness thresholds configured", defaults 48 h and 168 h; the chart env vars arrive with the next `okteto deploy`). The Pod's `web/build` holds "Feed status", "in the data we have" and the review fallback sentence. As the bootstrap admin: `GET /api/v1/feeds` 200, connected, five rows (no `bundle`), versions 10/5/5/7/3, each `last_success` from this start, no `last_failure`; without a session 401. `GET /api/v1/posture`: every feed fresh, no `caveat`, no `feed_missing` gap (all feeds loaded), caveats unchanged. `/settings/sources` 200. Not exercised on dev: a stale or failed feed (needs a short threshold in the Pod env or a failing source); the unit, component and database tests cover it.
- 2026-12-18 -- Database and task tests after the review patches: `check:test-tasks` 122/122. Full `check:test-db`: 248 of 262 passed in 3,585 s; 14 failed. `agent_reconnects::ten_clusters_reconnecting_at_once_keep_the_api_p95_below_1_s` failed at 37/262 with an idle network floor of 2.23 s (DW-129). Near the end, Postgres ended every connection ("terminating connection due to administrator command"), and 12 software tests and `val_3_age` failed on it, as in the first Build run. So the full `check:test-db` did not pass in one run. Every story database test (`feed_sources`, `enrichment_failures`, `feed_updates`, `posture`, `posture_runtime`, `posture_bundle`, `enrichment_catch_up`) passed in it. A filtered rerun (a copy of the task script with only the nextest filter narrowed) of those 19 tests (`software`, `software_check`, `software_deployment`, `software_deployment_history`, `val_3_age`, `agent_reconnects`) on a fresh run-unique Pod passed 19/19 in 255 s; the script deleted the Pod.
- 2026-12-18 -- Linear: INF-56 moved to In Review (confirmed) with its activity note (comment `1a6ba2d2`); tasks T1-T8 stay pending (Linear free issue limit, HTTP 400 at CHECKPOINT 1), for Reconcile. No push: the BMAD loop close stage pushes.
- 2026-12-18 -- Close stage (unattended run, BMAD loop stage `close`). Gate on `oonwxrwz` (`96a8754c`): `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` passed every step. Dev: `localhost:8080` refused, so this stage started `mise run dev`; it rebuilt the images and redeployed the chart (revision 70), `/readyz` 200. The Pod has the six new env vars (`ARMOURY_STALE_AFTER_*` 48h, `ARMOURY_BUNDLE_STALE_AFTER` 168h), and `cargo run` logged "feed freshness thresholds configured" with those values.
- 2026-12-18 -- Close stage, `mise run e2e` on `localhost:8080`: run 1 failed 1/55, `software.spec.ts` axe (tab contrast 2.74, DW-172); run 2 failed 1/55, `software.spec.ts` Not deployed hint axe (contrast 1.02, Light text on the Dark canvas). Cause: the spec did not stub `/api/v1/me/preferences`, so the admin's saved Dark switched the page after the first paint and axe read the 0.16 s colour transitions. Fix in change `soxkupql` (`b518248d`): the spec answers Light and the axe test asserts no `dark` class (a Dark stub fails it); DW-172 resolved. `mise run check` passed again. Run 3: 3 failures during an Okteto "Connection lost to your development container" (07:57 UTC; kubectl credentials and a hung `PUT` in the same minute), not counted. Run 4: 55/55.
- 2026-12-18 -- `develop` pushed to `b518248d` (forward from `8cee0796`). CI run 50254867934 (https://github.com/Infantry-Cloud/Armoury/actions/runs/50254867934): attempt 1 `fast`, `codeql` and `cluster` success; `e2e` failed because its test container did not start a command in 10 min (no Playwright output; air-gap 3/3). Unattended: re-run the failed jobs (`gh run rerun --failed`), as in the Story 4.5 close. Attempt 2 `e2e`: 52 passed, 1 failed, 5 did not run: `a11y.spec.ts:161` found a 122 px horizontal scroll on `/settings/sources` at 320px. A real defect of this story: a feed failure reason with a URL did not wrap (the dev instance had no failure, so the local runs passed). Reproduced on dev with a stubbed reason (107 px).
- 2026-12-18 -- Close stage fix, change `mosrnoyq` (`61c1f210`): `FeedStatus.svelte` breaks long words in the failure line; `a11y.spec.ts` "a feed failure reason with a long URL wraps on Settings → Sources at 320px" stubs a long reason (220 px without the fix, 0 with it). `mise run check` passed; `mise run e2e` 56/56 on the dev deployment that serves the fix. `develop` pushed to `61c1f210` (forward from `b518248d`).
- 2026-12-18 -- CI run 50270685587 (https://github.com/Infantry-Cloud/Armoury/actions/runs/50270685587), attempt 1, on `61c1f210`, read through the GitHub Actions MCP: `fast` (Rust 442/442, Vitest 47 files, tasks 122/122), `cluster` (`check:test-db` 262/262 in 3,116 s), `codeql` success, `e2e` 59/59 with durability 1/1 and air-gap 3/3, `ci-gate` success at 10:56:41 UTC. Story `done` in sprint-status.yaml. Deferred work: DW-172 resolved (close stage fix), DW-175 resolved (Build); DW-145 moved to Story 4.8; DW-177 (low) stays with its `AGENTS.md` owner.
- 2026-12-18 -- Linear: INF-56 moved from In Review to Done (confirmed) with its activity note (comment `c7603f74`, marker `done:61c1f210`), saved in the manifest. Tasks T1-T8 stay `pending` for Reconcile. Not the last story of Epic 4, so the epic stays as it is. This closure change goes out with the next push.

## Review Triage Log

Build review, pass 1 (2026-12-18; Blind Hunter, Edge Case Hunter, Verification Gap, Acceptance Auditor on `anthropic/claude-fable-5-2`; diff `1d2ec17b..@`).

| # | Finding (layers) | Verdict | Evidence | Route |
|---|------------------|---------|----------|-------|
| R1 | "Nothing needs you today." with no DB while a `no_database` gap suppresses the DB's `feed_missing` gap (all four) | medium | `missing_gaps` drops the DB gap when `no_database` exists; `nothingNeedsYou` keys only on `feed_missing` or a caveat; reachable after a Pod restart with earlier scans | patch: also scope on `no_database` |
| R2 | A never-loaded feed whose update failed loses the failure in `provenance.caveats` (blind, edge, auditor) | medium | `mark_stale` sends `as_of == None` to `missing` before the reason; `missing_caveat` ignores it | patch: the gap caveat adds that the last update failed |
| R3 | OSV "never loaded" from process memory after a restart (blind) | low | the first check runs at start; pre-existing Story 4.4 rule; fix needs persistent state | reject |
| R4 | `FeedStatus.svelte` keys versions by `version`, not unique (all four) | medium | `bundle_import.rs` re-imports the same bundle (two rows, one digest); snapshots unique on `(source, version, checksum)` | patch: key by index |
| R5 | Air-gapped, the five feeds show a last failure but never a last success (blind, edge, auditor) | medium | `mark(None)` sets `succeeded_at` only on the bundle check; feeds' `succeeded_at` also drives freshness age, so it must not change | patch: Sources takes the bundle's success for the feeds when air-gapped |
| R6 | A rejected upload leaves a standing caveat on fresh data (blind) | false | Story 4.6 AC 1 requires a rejected bundle to mark each feed stale with the reason; this story only words it | reject |
| R7 | `last_failure` kept after a later success has no test (blind, verification) | medium | `feed_sources.rs` stops after the refusal; no other reader of `last_failure` | patch: a good import after the refusal |
| R8 | `GET /api/v1/feeds` never exercised connected (blind, verification, auditor) | medium | `feed_sources.rs` serves air-gapped only; schedule `succeeded_at` / `fail` unobserved | patch: read it in `enrichment_failures.rs` and `feed_updates.rs` |
| R9 | Missing-feed caveat wording differs from the stale caveat wording (blind) | low | cosmetic API text; Home uses the web catalogue | reject |
| R10 | `gapSentence` fallback returns `undefined` for an unknown feed (blind, edge) | low | `gapFeedMissing[gap.feed ?? 'bundle']` covers only an absent feed; direct correction | patch |
| R11 | Home line unbounded with several stale feeds (blind) | false | the approved plan appends every caveat (Intent, matrix) | reject |
| R12 | `lostAnswer` shown for any answer without an envelope (blind, edge) | medium | an ingress 413 or a 401 reads "an import that started still finishes" | patch: only a thrown fetch or 502/503/504 |
| R13 | Sources has no stale flag; last success is memory-only (blind) | false | Boundaries: no migration, success and failure in memory | reject |
| R14 | Thresholds unbounded; `limit(&str)` falls back to the bundle (blind) | low | no named harm in use; refusal of zero exists | reject |
| R15 | `feed_missing` rows also on Software (blind, auditor) | false | `Gaps.svelte` is the shared coverage-gap list; a missing feed is a coverage gap there too | reject |
| R16 | OpenAPI `FeedStatus.versions` says "by retrieval"; code orders by id (blind) | low | `sources.rs` orders snapshots by `id DESC`; direct correction | patch |
| R17 | Chart README prose still says "after 7 days" (blind) | low | `charts/armoury/README.md:458`; direct correction | patch |
| R18 | AGENTS.md layout lacks `posture/sources.rs`, thresholds, `FeedStatus.svelte` (blind) | low | agent-context file | defer |
| R19 | `main.rs` at 499 lines (blind) | false | `check/lob` passes; no defect now | reject |
| R20 | Per-feed thresholds not observed past `Thresholds` (verification) | medium | every caller test uses defaults; a wiring that ignores `kev` passes | patch: a posture test with `kev` at 1 h |
| R21 | A bad threshold refusing the start untested at the binary (verification) | medium | sibling settings have `refuses_to_start` tests | patch |
| R22 | Air-gapped with no bundle, loaded stale feeds get no caveat (edge) | low | only reachable after switching a connected instance to air-gapped | reject |
| R23 | Stale `sbom_index` still allows "today" (edge) | false | Boundaries: no change to the `sbom_index` rule | reject |
| R24 | Software detail's stale DB entry has no `caveat` (edge) | low | the detail shows no summary line; no consumer reads it | reject |
| R25 | AC 2 gap row absent on Home before the first connection (auditor) | false | pre-existing empty state shows the two setup actions; nothing is checked | reject |
| R26 | Unattended copy and tag decisions differ from the plan (auditor) | low | recorded in the Change Log for UX to confirm | reject |
| R27 | AC-to-test row 3 omits the strip link test and leans on unrun checks (auditor) | low | spec-only fix | reject (spec edit); dev check runs in Step 5 |

## Design Notes

Copy (UX to confirm, epic "Copy still to confirm"): subject and consequence per feed — Grype DB "The vulnerability data (Grype DB) is … old, so new issues may be missing."; KEV "… so Actively exploited may be out of date."; EPSS "… so EPSS scores may be out of date."; CVE List "The CVE records (CVE List) are … old, so descriptions and CVSS scores may be out of date."; OSV "The open source advisories (OSV) are … old, so OSV advisories may be out of date."; bundle "The offline update (feed bundle) is … old, so issues and their details may be out of date.". Failure: "The last update of <subject> failed, so …". Gap row heading "Not here yet"; the reason stays out of Home.

`GET /api/v1/feeds` answer: `{ as_of, air_gapped, feeds: [{ feed, versions: [{ version, as_of }], last_success?, last_failure?: { at, reason } }] }`, feed order as the strip.

## Verification

**Commands:**
- `mise run check` -- expected: every step passes.
- `mise run check:test-db` (filtered to posture and feed tests) -- expected: pass.
- `mise run check:chart` -- expected: pass.

**Manual checks:**
- On `mise run dev`: `GET /api/v1/posture` and `/api/v1/feeds`; Home line with a short threshold (`ARMOURY_STALE_AFTER_KEV=1m` in the dev Pod), the Sources link opening the feed section.

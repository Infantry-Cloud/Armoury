---
title: 'Story 4.7: Honest feed staleness across Home and Issues'
type: 'feature'
created: '2026-12-18'
status: 'ready-for-dev'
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
- [ ] T1 `posture/freshness.rs`, `main.rs`, chart values, deployment, README, chart test -- per-feed thresholds as settings (`ARMOURY_STALE_AFTER_{VULNERABILITY_DB,KEV,EPSS,CVE_LIST,OSV}` 48h, `ARMOURY_BUNDLE_STALE_AFTER` 168h) -- AC 1 (PROC2).
- [ ] T2 `api/openapi.yaml` + `gen:api` -- `feed_missing`, `PostureGap.feed`, `FreshnessFeed.caveat`, `GET /api/v1/feeds` -- contract first.
- [ ] T3 `posture/caveats.rs` (+ a small age-words fn), `posture/mod.rs` -- plain stale caveats, the bundle rule, `feed_missing` gaps and their caveat -- AC 1, AC 2.
- [ ] T4 `feeds/mod.rs`, `feeds/schedule.rs`, `feeds/bundle/import/mod.rs`, `enrichment/mod.rs`, `enrichment/schedule.rs` -- last success and last failure per feed -- AC 3.
- [ ] T5 `posture/sources.rs` (+ store query), `posture/api.rs` -- `listFeeds`: per feed its 10 newest versions, last success, last failure and reason, air-gapped bundle imports -- AC 3.
- [ ] T6 `web/src/lib/posture/posture.ts`, `issues/issues.ts`, `(app)/+page.svelte`, `AllClear.svelte`, `messages/home.ts`, `messages/issues.ts` -- summary line + caveats, scoped claim, `feed_missing` gap row linking to Sources -- AC 1, AC 2.
- [ ] T7 `settings/sources/+page.svelte`, `sources.ts`, a `FeedStatus.svelte`, `messages/sources.ts` -- feed status section; DW-175 size check and message -- AC 3.
- [ ] T8 tests per the AC-to-test table, written with each task.

**Open deferred work:** DW-145 (owner Story 4.7, medium; re-evaluation diff fallback): outside these ACs; move to Story 4.8 at close, which runs real delta re-evaluations. DW-175 (owner `settings/sources/`, low): fixed in T7.

**Acceptance Criteria:** as above (from epics.md).

## AC-to-test

| AC | Planned test | Level | Result |
|----|--------------|-------|--------|
| 1 thresholds as settings | `posture/freshness.rs::thresholds_come_from_settings_and_refuse_a_bad_value`; `mise-tasks/check/chart.test.mjs` (env from values) | unit, chart | |
| 1 caveat text, failure, bundle rule | `posture/caveats.rs` tests (each feed, age words, failure, air-gapped bundle); `tests/posture.rs::a_stale_feed_caveat_is_the_same_in_freshness_and_caveats` | unit, database | |
| 1 Home line, no claim on old data, amber strip | `web/src/lib/posture/posture.test.ts`; `web/src/routes/(app)/home.test.ts` (caveat in the line, "Nothing needs you in the data we have.", amber dot) | unit, component | |
| 2 never-loaded feed gap | `posture` unit test of `feed_missing` gaps (connected, no-DB overlap, air-gapped); `home.test.ts` (gap row names the feed, links Sources) | unit, component | |
| 3 Sources history, success, failure | `tests/feed_sources.rs::every_feed_lists_its_versions_last_success_and_last_failure`; `httpapi/route_test.rs` (role); `settings/sources/sources.test.ts`; manual: Sources link on dev | database, component, manual | |

## Implementation Notes

## Spec Change Log

- 2026-12-18 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"); risk `normal` (no authentication, authorisation, signing or tamper evidence). Spec about 2,600 tokens, inside the 4,000 target. Unattended: copy for the stale caveats, the scoped claim and the gap row taken as in Design Notes (UX to confirm). Unattended: DW-145 stays outside these ACs and moves to Story 4.8 at close. The recompiled `epic-4-context.md` (architecture.md was newer) landed in the Story 4.6 close change `uzvwsttr`, because the compile ran before `jj new`.

## Review Triage Log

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

---
title: 'Story 2.9: Home summary — checking, coverage and freshness'
type: 'feature'
created: '2026-12-07'
status: 'ready-for-dev'
route: 'dispatch'
risk: 'normal'
review_loop_iteration: 0
story_key: '2-9-home-summary-checking-coverage-and-freshness'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-2-context.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Home says only "Registries are connected." Nothing tells the user how much is checked, what is not checked and why, or how old the data is, and no posture API exists.

**Approach:** A read-only `posture` capability answers `GET /api/v1/posture` with fleet counts, the checking state, the coverage gaps and the mandatory `provenance` block. Home renders it as the summary line, the Checking band, the "Across all software" band (Checked gauge, uniformity claim, gap rows) and the freshness strip; Software shows the same gap rows.

## Boundaries & Constraints

**Always:**
- In scope = artifacts with `removed_at IS NULL` and a connection (a deleted connection's rows are out; settles DW-92). Each is in one state, first match wins: `checked` (scan `done`), `failed` (SBOM `sbom_failed` or scan `scan_failed`), `unsupported` (SBOM `unsupported`), `no_database` (scan `no_database`), else `waiting`.
- `provenance` (shared schema `Provenance`, required): `sources[]` (`syft`, `grype`, `grype_db`: each distinct version among checked artifacts with its count and latest time; `grype_db` also the current DB), `coverage` (`in_scope`, `sbomd`, `scanned`, `failed`, `unsupported`, `waiting`), `freshness[]` (`vulnerability_db`, `sbom_index`: `as_of`, `stale`), `caveats[]` (plain technical sentences, empty when complete). The answer carries its server time `as_of`; the UI computes every age from it.
- Gaps (API `gaps[]`, kind + count + the source with most of them + up to 3 media types for `unsupported`): `waiting`, `failed`, `unsupported`, `no_database`, and one `unreachable` per `failing` connection (since `last_error_at`). Every gap row reads "Not checked yet N", names where, ends "Their issues are unknown, not absent.", has no dismiss or collapse control and links: `unreachable` → Settings → Connections, `no_database` → Settings → Sources, others → Software.
- Staleness: vulnerability data by its DB `built` time, stale after 48 h (7 days air-gapped, Story 4.7 defaults); packages by the oldest connection `last_success_at`, stale after 4 re-enumeration intervals. No current DB: stale, no age.
- The Checking band shows while `waiting > 0`: "Checking N more pieces of software…", the estimate from `scan.backlog()` `pipeline_estimate` in words (none when null), the bar "X of Y checked (Z%)" (Z rounded down), the keep-working line, `role="status"`, no transition under reduced motion. Home polls every 10 s only while it shows.
- Uniformity claim: under the Checked gauge (O18). One Syft and one Grype version: "All N pieces of software checked the same way — Syft vX · Grype vY", N = checked; more: name the versions, no "All".
- Copy in `web/src/lib/messages/` (a new `home.ts`); posture read role `auditor`; `x-armoury-role` declared.

**Never:** No migration, no writes, no issue counts or Needs attention (2.10), no Software list (2.11), no configurable thresholds or summary caveat (4.7), no data-quality reading, no spinner, toast or modal.

**Decisions (unattended, 2026-12-07):**
- O18: the claim sits under the Checked gauge in "Across all software"; recorded in EXPERIENCE.md Home.
- AC 5 one-liner: no non-browser way to connect a registry exists (the API needs a browser session; no CLI, Helm-declared connections or CI tokens yet). Keep the admin's lime "Connect a registry" link; the code block arrives with Story 3.2's agent one-liner (new DW entry).
- Gap row copy and summary line copy are proposed here, for UX to confirm. Before 2.10 the summary line is "X of N pieces of software checked." ("All N …" when equal; "No software found yet." at 0).
- Settings → Connections "Images found" becomes "Software found" (DW-103: OCI artifacts are not images).

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
| No connection | empty instance | `connections` 0; Home: title, "No sources are connected yet.", admin link | N/A |
| Checking | 10 in scope, 6 checked, 4 waiting, estimate 2 h | band "6 of 10 checked (60%)", "about 2 h left"; gauge "4 are waiting their turn" | estimate null: no words |
| Gaps | 1 `sbom_failed`, 2 `unsupported` (Helm), DB missing | three gap rows, media type small; strip: vulnerability data amber | N/A |
| Unreachable | connection `failing` with 5 artifacts | row naming its host, link to Connections; packages amber after 4 intervals | nothing removed |
| Deleted connection | artifacts with `connection_id` NULL | not counted anywhere | N/A |
| API failure | posture 500 | Loaded's inline error with Try again | no stale claim |

</frozen-after-approval>

## Code Map

- `api/openapi.yaml` -- `GET /api/v1/posture` (`getPosture`, tag `posture`, role `auditor`); schemas `Posture` (`as_of`, `connections`, `last_checked_at`, `checking {active, estimate_seconds}`, `gaps[]`, `provenance`), `Provenance`, `PostureGap`, `FreshnessFeed`. Then `mise run gen:api` (never edit generated code).
- `mise-tasks/check/api.test.mjs` -- contract: every operation tagged `posture`, `software`, `exposure` or `reports` (answer-bearing, ARCH14) has a 2xx JSON schema that requires `provenance` (`$ref` resolved); a spec without it fails.
- `control-plane/src/posture/{mod.rs,store.rs,freshness.rs,api.rs}` -- new capability: `Posture { pool, feeds: feeds::Feeds, sbom_index_stale_after }`; `store.rs` one counting query per part (states with `FILTER`, gaps by connection, versions, failing connections, `scan.backlog()`); `freshness.rs` the pure stale rule (+ unit tests); `api.rs` the generated trait. Reuse `feeds::Feeds::current()` (usable DB folder) and `feeds.grype_databases` (`built`, `activated_at`); `Feeds::air_gapped()`.
- `control-plane/src/httpapi/mod.rs`, `src/main.rs` -- `Api.posture` field; wiring (`Feeds` clone, `4 × reenumerate` interval).
- `control-plane/tests/posture.rs` -- served test: rows written as owner (connections, artifacts, sboms, scans, a DB row and folder), air-gapped server, `GET /api/v1/posture` as an auditor.
- `web/src/lib/posture/{posture.ts,posture.test.ts}` -- `loadPosture`, `postureKey`, pure word helpers (ages, estimate, percent, claim, gap sentences).
- `web/src/lib/design/{CheckingBand,GapRow,FreshnessStrip}.svelte` -- brand-layer components (architecture: `lib/design`).
- `web/src/routes/(app)/+page.svelte`, `AcrossAllSoftware.svelte`, `software/+page.svelte` -- Home and Software read posture through `Loaded` (skeleton only on cold load).
- `web/src/lib/messages/{home.ts,connections.ts,catalogue.ts}` -- copy; `catalogue.ts` is 285 lines, so Home copy gets its own file.
- `web/src/routes/(app)/surfaces.test.ts` -- split by surface (DW-58): Home tests to `home.test.ts`, Settings tests to `settings/settings.test.ts`, `Loaded`/`Surface`/`Sidebar` tests to `lib/design/*.test.ts`; the counted-cases table stays.
- `web/e2e/palette.spec.ts` -- one-lime count with the palette open on Home (DW-63).
- `_bmad-output/planning-artifacts/ux-designs/ux-Armoury-2026-11-06/EXPERIENCE.md` -- O18 line under Home; `AGENTS.md` -- `src/posture/` layout line.

## Tasks & Acceptance

**Execution:**
- [ ] T1 `api/openapi.yaml`, generated code, `mise-tasks/check/api.test.mjs` -- posture contract and the provenance contract test -- AC 1
- [ ] T2 `control-plane/src/posture/*`, `httpapi/mod.rs`, `main.rs` -- the posture answer -- AC 1, 3, 4
- [ ] T3 `control-plane/tests/posture.rs` -- served test of every matrix row's data -- AC 1, 3, 4
- [ ] T4 `web/src/lib/posture/*`, `lib/messages/home.ts`, `lib/design/{CheckingBand,GapRow,FreshnessStrip}.svelte` (+ tests) -- AC 2, 3, 4
- [ ] T5 `web/src/routes/(app)/+page.svelte`, `AcrossAllSoftware.svelte`, `software/+page.svelte`, the surfaces test split, `home.test.ts`, Connections label -- AC 2, 3, 4, 5
- [ ] T6 `web/e2e/palette.spec.ts`, EXPERIENCE.md O18, `AGENTS.md`, `deferred-work.md` -- DW-63, O18, DW entries

**Deferred work this story owns or touches:** owns DW-58 (split `surfaces.test.ts`), DW-63 (lime count with the palette), DW-92 (in-scope rule), DW-103 (unsupported gap row, Connections label). Touches DW-104 (posture counts states, not jobs), DW-89 (alerts stay with 4.9), DW-93 (`main.rs`, unchanged).

**Acceptance Criteria:**
- Given `GET /api/v1/posture`, when it responds, then it returns fleet counts plus the mandatory `provenance` block — sources with versions and retrieval times, coverage (in scope / SBOM'd / scanned / failed), per-feed freshness, and `caveats[]` when partial (FR16, ARCH14), and a contract test asserts every answer-bearing endpoint in `openapi.yaml` declares `provenance`.
- Given sources are connected and work is queued, when Home renders, then it shows the title "Home" with one plain summary line and "Last checked N min ago", and the Checking band — determinate progress ("3,176 of 3,847 checked (82%)"), an estimate in words ("about 2 h left") and "You can keep working: numbers update as each one finishes." — refreshed by polling the Home summary about every 10 s while backlog exists; it never blocks and is never a spinner or a modal (UX-DR13, NFR1, ARCH33), and the "Across all software" band shows Checked as a gauge with "N are waiting their turn"; skeletons appear only where data is missing; progress is a polite `role="status"` and updates in steps under reduced motion.
- Given coverage gaps (unscanned artifacts, failed SBOMs, unreachable registry or feed, no vulnerability DB), when Home and Software render, then each appears as a plain gap row where the missing data would be ("Not checked yet N"), naming the count and where ("including 212 in prod-eu-west") and saying "Their issues are unknown, not absent."; it is not dismissible or collapsible and links to its cause (FR5, UX-DR12, NFR8).
- Given the freshness strip, when Home renders, then it lists each source in plain words with its age ("Vulnerability data 41 min ago · Packages 38 min ago"), with the technical term (Grype DB, SBOM index) small in `text-3`; a source past its threshold turns amber with its age in words and an amber dot; a "Sources" link at the end opens Settings → Sources (UX-DR15), and the uniformity claim keeps its meaning in plain labels — "All N pieces of software checked the same way — Syft vX · Grype vY", where N is the checked count, not the discovered count; where it sits on Home is set by UX before Build (O18).
- Given no sources are connected, when Home renders, then it shows the title and the setup action "Connect a registry" with its copy-paste one-liner in a code block with Copy; no illustration (UX-DR29, UX-DR42; Story 3.2 adds the second action).

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
| 1 | `control-plane/tests/posture.rs::the_posture_counts_states_gaps_and_sources`; `posture/freshness.rs` tests; `mise-tasks/check/api.test.mjs` provenance contract | served + unit + contract | |
| 2 | `web/src/routes/(app)/home.test.ts` (summary, last checked, band, `role="status"`, gauge, reduced motion, no spinner); `lib/posture/posture.test.ts` (estimate, percent) | unit (SSR) | |
| 3 | `home.test.ts` gap rows (copy, links, no dismiss control) and Software; `tests/posture.rs` gap data and DW-92 | unit + served | |
| 4 | `home.test.ts` freshness strip (amber, dot, `text-3` term, Sources link) and claim; `posture.test.ts` claim and ages | unit | |
| 5 | `home.test.ts` empty Home (title, admin link, no illustration); one-liner code block: deferred (DW) | unit | |

## Implementation Notes

## Spec Change Log

- 2026-12-07 -- Unattended: kept all goals at the step-1 scope check (one user goal: the Home summary).
- 2026-12-07 -- Unattended: intent gaps took the recommended option and are recorded under Decisions (O18 placement, the AC 5 one-liner deferred, gap and summary copy, the Connections label).
- 2026-12-07 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal` (no auth, crypto or tamper-evidence change; `flow.json` does not list 2.9), so no ATDD stage. Spec about 3,100 tokens, inside the 4,000 target.
- 2026-12-07 -- Linear: tasks T1-T6 published as INF-253 to INF-258 under INF-39 (Todo, Epic 2 milestone); INF-39 moved to In Progress; `plan --check` exit 0 before and after.

## Review Triage Log

## Verification

**Commands:**
- `mise run check:test-rust`, `mise run check:test-tasks`, `mise run check:web` -- pass
- `mise run check:test-db` -- `posture.rs` and existing tests pass
- `mise run check` -- exit 0

**Manual checks:**
- Dev (`mise run dev`, 7 connections): `GET /api/v1/posture` counts match SQL; Home shows the band or the gauge, the `unsupported` row (podinfo signatures, Helm charts), the strip and the claim; Software shows the gap rows.

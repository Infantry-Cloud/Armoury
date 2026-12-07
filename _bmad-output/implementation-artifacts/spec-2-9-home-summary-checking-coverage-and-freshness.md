---
title: 'Story 2.9: Home summary — checking, coverage and freshness'
type: 'feature'
created: '2026-12-07'
status: 'done'
baseline_commit: '21bf6a5218661f7bb5849707db458b53406c0f33'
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
- [x] T1 `api/openapi.yaml`, generated code, `mise-tasks/check/api.test.mjs` -- posture contract and the provenance contract test -- AC 1
- [x] T2 `control-plane/src/posture/*`, `httpapi/mod.rs`, `main.rs` -- the posture answer -- AC 1, 3, 4
- [x] T3 `control-plane/tests/posture.rs` -- served test of every matrix row's data -- AC 1, 3, 4
- [x] T4 `web/src/lib/posture/*`, `lib/messages/home.ts`, `lib/design/{CheckingBand,GapRow,FreshnessStrip}.svelte` (+ tests) -- AC 2, 3, 4
- [x] T5 `web/src/routes/(app)/+page.svelte`, `AcrossAllSoftware.svelte`, `software/+page.svelte`, the surfaces test split, `home.test.ts`, Connections label -- AC 2, 3, 4, 5
- [x] T6 `web/e2e/palette.spec.ts`, EXPERIENCE.md O18, `AGENTS.md`, `deferred-work.md` -- DW-63, O18, DW entries

**Deferred work this story owns or touches:** owns DW-58 (split `surfaces.test.ts`), DW-63 (lime count with the palette), DW-92 (in-scope rule), DW-103 (unsupported gap row, Connections label). Touches DW-104 (posture counts states, not jobs), DW-89 (alerts stay with 4.9), DW-93 (`main.rs`, unchanged).

**Acceptance Criteria:**
- Given `GET /api/v1/posture`, when it responds, then it returns fleet counts plus the mandatory `provenance` block — sources with versions and retrieval times, coverage (in scope / SBOM'd / scanned / failed), per-feed freshness, and `caveats[]` when partial (FR16, ARCH14), and a contract test asserts every answer-bearing endpoint in `openapi.yaml` declares `provenance`.
- Given sources are connected and work is queued, when Home renders, then it shows the title "Home" with one plain summary line and "Last checked N min ago", and the Checking band — determinate progress ("3,176 of 3,847 checked (82%)"), an estimate in words ("about 2 h left") and "You can keep working: numbers update as each one finishes." — refreshed by polling the Home summary about every 10 s while backlog exists; it never blocks and is never a spinner or a modal (UX-DR13, NFR1, ARCH33), and the "Across all software" band shows Checked as a gauge with "N are waiting their turn"; skeletons appear only where data is missing; progress is a polite `role="status"` and updates in steps under reduced motion.
- Given coverage gaps (unscanned artifacts, failed SBOMs, unreachable registry or feed, no vulnerability DB), when Home and Software render, then each appears as a plain gap row where the missing data would be ("Not checked yet N"), naming the count and where ("including 212 in prod-eu-west") and saying "Their issues are unknown, not absent."; it is not dismissible or collapsible and links to its cause (FR5, UX-DR12, NFR8).
- Given the freshness strip, when Home renders, then it lists each source in plain words with its age ("Vulnerability data 41 min ago · Packages 38 min ago"), with the technical term (Grype DB, SBOM index) small in `text-3`; a source past its threshold turns amber with its age in words and an amber dot; a "Sources" link at the end opens Settings → Sources (UX-DR15), and the uniformity claim keeps its meaning in plain labels — "All N pieces of software checked the same way — Syft vX · Grype vY", where N is the checked count, not the discovered count; where it sits on Home is set by UX before Build (O18).
- Given no sources are connected, when Home renders, then it shows the title and the setup action "Connect a registry" with its copy-paste one-liner in a code block with Copy; no illustration (UX-DR29, UX-DR42; Story 3.2 adds the second action).

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
| 1 | `control-plane/tests/posture.rs::the_posture_counts_states_gaps_and_sources`; `posture/freshness.rs` tests; `mise-tasks/check/api.test.mjs` provenance contract | served + unit + contract | pass (test-db 124/124 after the review patches; posture unit 6/6; `check:test-tasks` 77/77) |
| 2 | `web/src/routes/(app)/home.test.ts` (summary, last checked, band, `role="status"`, gauge, reduced motion, no spinner); `lib/posture/posture.test.ts` (estimate, percent, polling); `web/e2e/home.spec.ts` (polls while checking, not when idle) | unit (SSR) + e2e | pass (`check:web` 439 unit; `home.spec.ts` and `palette.spec.ts` 22/22 on dev) |
| 3 | `home.test.ts` gap rows (copy, links, no dismiss control) and Software; `tests/posture.rs` gap data and DW-92 | unit + served | pass |
| 4 | `home.test.ts` freshness strip (amber, dot, `text-3` term, Sources link) and claim; `posture.test.ts` claim and ages | unit | pass |
| 5 | `home.test.ts` empty Home (title, admin link, no illustration); one-liner code block: deferred (DW) | unit | pass; one-liner deferred to DW-107 (Story 3.2) |

## Implementation Notes

- `Coverage` also carries `no_database`, so the six states add up to `in_scope`; `Checking.estimate_seconds` is absent when idle or when `scan.backlog()` has no estimate or 0.
- `provenance.sources[].at`: the latest SBOM (syft) or scan (grype), or the DB's `activated_at` (grype_db, its retrieval time); the current DB is listed with count 0 when no checked artifact used it.
- The posture reads run in one `REPEATABLE READ, READ ONLY` transaction; `as_of` is the database `now()`.
- `sbom_index` with no `last_success_at` anywhere is not stale (nothing read yet); the gap rows and caveats carry the failing connections.
- `lib/design` components take app-root paths, as `Sidebar.svelte` does; `lib/design/rendered.ts` holds the HTML test helpers (third use, DW-58 split).

## Spec Change Log

- 2026-12-07 -- Unattended: kept all goals at the step-1 scope check (one user goal: the Home summary).
- 2026-12-07 -- Unattended: intent gaps took the recommended option and are recorded under Decisions (O18 placement, the AC 5 one-liner deferred, gap and summary copy, the Connections label).
- 2026-12-07 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal` (no auth, crypto or tamper-evidence change; `flow.json` does not list 2.9), so no ATDD stage. Spec about 3,100 tokens, inside the 4,000 target.
- 2026-12-07 -- Linear: tasks T1-T6 published as INF-253 to INF-258 under INF-39 (Todo, Epic 2 milestone); INF-39 moved to In Progress; `plan --check` exit 0 before and after.

- 2026-12-07 -- Build: dev deployment (7 connections) answers `GET /api/v1/posture` with 472 in scope, 401 checked, 71 `unsupported` (ghcr.io: cosign, notary, referrers index); SQL on `armoury-postgres-age-0` gives 472 / 401 / 71 and 7 connections, and 121 artifacts without a connection that posture leaves out (DW-92). Home shows the summary, last check, gauge 84 %, the claim, the gap row and the strip; Software shows the gap row. `mise run e2e` 44 passed (with the DW-63 lime count). Gate: `mise run check` exit 0, `check:test-db` 124/124, `check:web` exit 0.
- 2026-12-07 -- Implementation note: `Coverage` gained `no_database`, so the states add up to `in_scope` (additive to the Always list).
- 2026-12-07 -- Process note: the implementation subagent started its own `mise run dev`, which deactivated the dev loop that Build had started ("deactivated by another 'okteto up' command"); the deployment kept serving on `localhost:8080`.
- 2026-12-07 -- Review 1: 34 findings (triage log). Patched rows 1-3, 5-9, 11-14, 16, 18, 19, 23, 25-30, 34 (a second worker, since the first cannot be resumed). Deferred: row 4 (new DW-108), row 15 (DW-59). DW-107 raised to medium. Row 1 reads the frozen `no_database` state as "no current DB" (with a DB present the scan only waits for its snooze); row 7 follows AC 2 ("while backlog exists") over the narrower Always line; row 6 changed a unit test's expectation (an older-DB scan now has a caveat).
- 2026-12-07 -- After the review patches: `mise run check` exit 0 (api in sync); `check:test-tasks` 77/77; `check:test-db` 124/124 (585 s, 10 slow). Dev (`localhost:8080/api/v1/readyz` 200): the served web chunk holds the patched copy ("Checking progress", "last tried"); `GET /api/v1/posture` as the admin gave 7 connections, 472 in scope, 401 checked, 71 `unsupported` (ghcr.io; cosign, notary, empty media types as the top 3), no `waiting`, both sources fresh, and the new caveat "162 artifacts were scanned with an older vulnerability database than the current one."
- 2026-12-07 -- Build done: spec `done`, sprint status `review`. Linear: INF-39 and INF-253 to INF-258 to In Review with activity notes. Not pushed: the loop's close stage runs `mise run e2e`, pushes `develop` and closes the story.
- 2026-12-07 -- Close stage: the dev loop was running (`/readyz` and `/api/v1/readyz` 200). The served `index.html` equals `web/build/index.html` (no web source newer than the build), the pod holds the synced `posture/*.rs`, and `target/debug/armoury` (22:01:18 UTC) is newer than the last Rust edit (22:01:04), so the deployment serves the final patch.
- 2026-12-07 -- Close checks on the final code (`zvxotxnz`, `dd6a1f0225ca`): `mise run check` exit 0 (test-rust 199/199, web 439/439, api in sync); `mise run e2e` 46/46 (6.9 min), including both `home.spec.ts` cases.
- 2026-12-07 -- Push: `jj push --bookmark develop` (fast checks, test-tasks 77/77) moved `develop` from `d644dd736d42` to `dd6a1f0225ca`.
- 2026-12-07 -- CI run 47935698322 on `dd6a1f0225ca`, attempt 1: `fast`, `cluster`, `codeql`, `e2e` and `ci-gate` succeeded. https://github.com/Infantry-Cloud/Armoury/actions/runs/47935698322
- 2026-12-07 -- Closed (closure record `nkkyptxk`): `sprint-status.yaml` `done`; Linear INF-39 and INF-253 to INF-258 Done with activity notes (marker `done:dd6a1f02`); `plan --check` exit 0. DW-58, DW-63, DW-92 and DW-103 were resolved at Build; no open entry has Story 2.9 as owner. Not pushed: the closure record goes out with the next push.

### Closure (2026-12-07)

Closed under `_bmad/custom/story-lifecycle.md` step 6 (plan `xylttomy`, implementation `zvxotxnz`, closure record `nkkyptxk`).

- Review: Build review layers (four layers on `anthropic/claude-fable-5-2`; 34 findings: 23 patched, rows 4 and 15 deferred, 9 rejected or false). Risk `normal`, so no Code Review or TEA test review stage. No required finding is open.
- Local gate on the final code (`dd6a1f0225ca`): `mise run check` exit 0; `check:test-db` 124/124 (Build); `mise run e2e` 46/46 on the dev deployment (`/readyz` 200).
- Push: `develop` moved from `d644dd736d42` to `dd6a1f0225ca`.
- CI: run 47935698322 (`dd6a1f0225ca`) green on attempt 1, `ci-gate` with CodeQL. https://github.com/Infantry-Cloud/Armoury/actions/runs/47935698322
- Deferred work: DW-58, DW-63, DW-92 and DW-103 resolved. No open entry has Story 2.9 as owner. Open from this story with other owners: DW-107 (medium, Story 3.2, the empty-Home one-liner, an unattended decision), DW-108 (medium, Story 2.11, the unreachable gap row wording); extended: DW-59.

## Review Triage Log

Review 1 (2026-12-07, `anthropic/claude-fable-5-2`: Blind Hunter (BH), Edge Case Hunter (ECH), Verification Gap (VG), Acceptance Auditor (AA)) on `21bf6a52..@`. No intent gap or bad spec, so no loopback. The implementation subagent cannot be resumed, so a second worker applied the patch rows.

| # | Finding (layers) | Verdict | Route and evidence |
| 1 | With a current DB, `no_database` scans (connected scans snooze up to 1 h) still show the "no vulnerability data" gap and caveat (BH, ECH) | medium | patch: with a current DB they count as `waiting` (`posture/mod.rs`); served test before and after the DB folder exists |
| 2 | "Failing for X" uses `last_error_at`, which each retry resets (BH, ECH) | medium | patch: "last tried <age>" (`enumerate/record.rs:228` sets `now()` on every failure) |
| 3 | Every failure code reads "cannot reach" (BH) | low | patch: "cannot read from <host>" |
| 4 | The `unreachable` gap counts checked software under "Not checked yet … unknown, not absent" and overlaps the state gaps (BH, ECH) | medium | defer: the frozen rule sets every gap row's heading and ending; DW-108 (Story 2.11, with UX) |
| 5 | A failing connection with no artifacts reads "Not checked yet 0 … its 0 pieces" (ECH, VG) | low | patch: no count at 0; "cannot read from <host> yet, so what it holds is not known" |
| 6 | Checked artifacts scanned with an older DB give no caveat (BH) | medium | patch: one caveat when a non-current `grype_db` source has a count; unit tests both ways |
| 7 | Home stops polling during a first enumeration (connections, nothing in scope); idle ages freeze (BH, ECH) | medium | patch for the first enumeration (AC 2: "while backlog exists"); idle part rejected: the architecture polls only while work exists, and focus refetches |
| 8 | A stale source is signalled by colour only (BH) | medium | patch: clock icon and `sr-only` "out of date" (UX-DR34 g) |
| 9 | The progressbar has no name; `role="status"` on the whole band re-reads it each poll (BH) | low | patch: `aria-label` "Checking progress"; `role="status"` on the progress line |
| 10 | `PostureGap.source` is optional, and the client breaks without it (BH, ECH) | false | the server sets `source` on every gap: state gaps come from at least one part, `unreachable` from its connection (`posture/mod.rs` `gaps`) |
| 11 | On Software, rows link to Software (BH) | low | patch: `Gaps` `here` prop drops the self-link |
| 12 | The DW-63 lime test passes vacuously (BH) | low | patch: positive control and the count on Settings → Connections (exactly 1) |
| 13 | Home's polling wiring and the page-to-API path have no test (BH, VG, AA) | medium | patch: `web/e2e/home.spec.ts` (stubbed posture: a second request while checking, none when idle) |
| 14 | Served test misses a done SBOM without a scan, a non-current DB, connected staleness (BH) | low | patch for the first; the other two are unit tests (`posture/tests.rs`, `freshness.rs`) |
| 15 | Rust tests leave feeds folders behind; the lazy `Feeds` test constructor is in three places (BH) | low | defer: DW-59 progress |
| 16 | `surfaces.homeConnected` is unused (BH, ECH, VG, AA) | low | patch: deleted |
| 17 | `softwareFound` duplicates `pieces()` (BH) | low | reject: two per-surface catalogue files, two uses |
| 18 | `estimateWords` gives "about 60 min left" and "about 48 h left" (BH, ECH) | low | patch: round, then pick the unit |
| 19 | `tests/posture.rs` is 302 lines (BH, AA) | low | patch: row helpers to `tests/blackbox/posture.rs` |
| 20 | Sprint status `in-progress` beside spec `in-review` (BH) | false | Build step 5 sets the sprint status with the spec's final status |
| 21 | DW-92 and DW-103 resolved with residue (BH) | low | reject: DW-103's resolution names its residue; orphan rows are out of every posture count |
| 22 | The AC 5 one-liner needs Daniel's sign-off (BH, ECH, AA) | low | reject as a code change: unattended decision; DW-107 (now medium) goes to the epic decision report |
| 23 | A connection save or delete does not invalidate the posture query (ECH) | low | patch: also invalidate `postureKey` |
| 24 | The contract test finds answer-bearing operations by tag only (ECH) | low | reject: the spec defines answer-bearing by those tags (Code Map) |
| 25 | The served test never reads a positive estimate (VG, AA) | low | patch: River rows in queue `test`; `estimate_seconds` 899-901 |
| 26 | "Up to 3 media types, most common first" tested with one type (VG) | low | patch: four types with distinct counts |
| 27 | Removed artifacts under a failing connection not tested (VG) | low | patch |
| 28 | `last_checked_at`, `since`, `sources[].at`, `sbom_index.as_of` asserted only as strings (VG, AA) | low | patch: each against `as_of` within 30 s, `activated_at` exactly |
| 29 | The contract's "shared Provenance schema" branch has no failing case (VG) | low | patch: an inline `provenance` case |
| 30 | The stale-source unit test only renders the no-DB case (AA) | low | patch: stale `sbom_index` "2 h ago" in the amber item |
| 31 | The reduced-motion test reads `theme.css` text (AA) | low | reject: the `guards.test.ts` pattern; a browser check adds cost for one CSS rule |
| 32 | A failed background poll keeps old numbers (AA) | low | reject: `Loaded` keeps data on a failed refetch by the Story 1.9 rule |
| 33 | `Coverage.no_database` has no Change Log line (AA) | low | reject as a code change: Change Log line added |
| 34 | The gap source tie-break can flip between polls (ECH) | low | patch: then by `connection_id` |

## Verification

**Commands:**
- `mise run check:test-rust`, `mise run check:test-tasks`, `mise run check:web` -- pass
- `mise run check:test-db` -- `posture.rs` and existing tests pass
- `mise run check` -- exit 0

**Manual checks:**
- Dev (`mise run dev`, 7 connections): `GET /api/v1/posture` counts match SQL; Home shows the band or the gauge, the `unsupported` row (podinfo signatures, Helm charts), the strip and the claim; Software shows the gap rows.

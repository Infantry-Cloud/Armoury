---
title: 'Story 2.10: Home — Needs attention and open issues by severity'
type: 'feature'
created: '2026-12-07'
status: 'done'
baseline_commit: 'f68ebe54b19319b844a6246aa6956c63c16d682a'
route: 'dispatch'
risk: 'normal'
review_loop_iteration: 0
story_key: '2-10-home-needs-attention-and-open-issues-by-severity'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-2-context.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Home shows coverage but no issues: nothing says what needs attention today, how many issues are open by severity, or what one issue is, and no API returns finding groups.

**Approach:** A read-only finding-group read model in `posture` answers `GET /api/v1/findings` (groups with place counts, fleet-wide counts, cursor pages) and adds a 30-day open-issue trend to the posture answer. Home renders Needs attention rows, the Open issues summary, the selected issue's Overview and the trend; the sidebar Issues item shows the Needs-attention badge.

## Boundaries & Constraints

**Always:**
- Scope = findings of in-scope artifacts (`removed_at IS NULL`, `connection_id IS NOT NULL`; the Story 2.9 rule). An issue (finding group) = key ID (`vulnerability_id`) + package type, name and version; purl qualifiers (arch, distro) never split an issue. Places = distinct artifacts. Group severity = the highest among its places; its description, fix and DB come from one representative place: highest severity, then latest `evaluated_at`, then `artifact_id`.
- Needs attention is computed in SQL only: any place `untriaged` AND (`kev` OR critical), plus untriaged licence violations. Until Epic 4/5/7: `kev` false, every group `untriaged`, no licence groups, so the rule yields the critical groups; the code keeps the rule's shape, not a shortcut.
- `GET /api/v1/findings` (`listFindings`, tag `findings`, `x-armoury-role: auditor`): query `cursor` (opaque, from `next_cursor`), `limit` 1–100 (default 25), `needs_attention` (bool). Items: `id` (opaque, stable), `vulnerability_id`, `package {name, version, type, purl?}`, `group` (`licence|critical|high|medium|low|negligible|unrated`), `kev`, `places`, `first_place {name, version?}`, `triage_status`, `needs_attention`, `sentence?` (`text`, `source` = `grype_db`, `retrieved_at`), `fix {state, versions[]}`. `page`: `total` (of the filtered list), `next_cursor`, `counts` (`groups` per group, `exploited`, `statuses` per locked status, `open`, `needs_attention`) — counts are fleet-wide, never changed by `needs_attention`. Order: group rank, `kev` first, places descending, then key ID, name, version, type (deterministic; Epic 5 replaces it). Keyset cursor, never offset; an unreadable cursor is 400 `invalid_request`.
- Posture gains `issues_trend[]` (`at`, `open`): points at `as_of` minus 30…0 days, from the findings and `scan.findings_history` valid at each point on artifacts in scope then; points before the first recorded finding are left out; the last point is `as_of` and equals `counts.open`.
- Home list column: **Needs attention N** with the first 10 rows (title package + version; line 2 severity word + marker · Actively exploited when `kev` · `first_place`; right column "N places"), a "N more need attention" row to Issues when more; then **Open issues N** summary rows: Licences (hidden at 0), Critical (with "N actively exploited" only when N > 0), High, Medium, Low, Negligible and Not rated yet (last two hidden at 0); then "N not reviewed yet · N reviewed · See all" (See all → `/issues`). Rows select by `?issue=<id>`; with none or an unknown id, the first row is selected (`aria-current`).
- Detail column: the selected issue, then "Across all software", then the freshness strip. A tab bar with only **Overview** (Exposure: Story 6.3; How to fix, Details: Open item 14). Overview: title, the sentence and its source label, severity word + marker, a definition list: Vulnerability (key ID, mono), Found in, The fix, Review status (Not reviewed yet chip).
- "Across all software" adds Open issues: count, a 56px sparkline with start and end values and the label "Open issues went from X to Y over N days", and a delta chip ("247 fewer", "12 more", "No change"); one point: the count only.
- All clear (Needs attention 0 and checked > 0): in the detail column "Nothing needs you today.", "That covers the N pieces of software we've checked; M are still waiting their turn." (no second clause at M = 0), stats "0 Need attention · N Open · Z% Checked", the severity line (non-zero groups), grey "See open issues"; no badge; no lime action.
- Summary line: "N need(s) attention today. M not reviewed yet."; at 0 with checked > 0 "Nothing needs you today."; nothing checked yet: the Story 2.9 line.
- Sidebar Issues badge (expanded and rail) = `counts.needs_attention`, none at 0, accessible name "Issues, N need attention"; Home and the layout share one query key, so Home's poll (while checking) refreshes it.
- Copy in `web/src/lib/messages/` (new `issues.ts`); counts and rules from the server, never summed in the SPA.

**Never:** No migration, no writes, no decisions or Review/Review all (5.3, 5.4), no Exposure, How to fix or Details tab, no Issues surface list (Epic 5), no KEV or licence data, no J/K keys, no lime action on Home, no spinner, toast or modal.

**Decisions (unattended, 2026-12-07):**
- Q2 (AC 1): Epic 2 has one source, the Grype DB record (precedence with CNA and OSV: Story 4.4). The sentence is cut on the server: the description up to and including the first `.`, `!` or `?` followed by whitespace or the end, else the whole text; only outer whitespace is trimmed. Label beside it, small in `text-3`: "Vulnerability data · Grype DB · retrieved <date>", the retrieval time = `activated_at` of the DB the representative scan used. Ceiling: an abbreviation ("e.g. ") ends the sentence early. Recorded in architecture.md (Issue sentence) and EXPERIENCE.md (Home → Overview).
- Q4 (AC 2): the proposed markers are confirmed: Negligible lights no bar (unlit bars `slate-dot`), Not rated yet draws four empty bars with a 1px dashed `text-3` edge, word in `text-3`. Recorded in DESIGN.md (Components → Severity).
- Open item 18: Open issues summary rows are not links until Epic 5 decides; See all and "N more" open Issues.
- Fix words: `fixed` "Fixed in V" (versions joined with "or"), `not-fixed` "No fix yet", `wont-fix` "Will not be fixed", other "Not known".

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| One issue, many places | CVE-1 in log4j-core 2.17.0 on 3 artifacts, one removed | 1 group, places 2, critical, needs attention | N/A |
| Mixed severities | same key on 2 places, `high` and `critical` | group `critical`, sentence and fix from the critical place | N/A |
| Orphans | findings on an artifact with `connection_id` NULL | not counted anywhere | N/A |
| Paging | 30 groups, limit 25 | 25 items, `total` 30, `next_cursor`; next page 5, no cursor | bad cursor: 400 |
| No description | description NULL | no `sentence`; Overview shows none | N/A |
| Nothing critical | only high and low groups, 6 checked, 2 waiting | All clear, scope sentence with "2 are still waiting", no badge | N/A |
| New instance | first finding 2 days ago | trend from that day to now, "over 2 days" | N/A |
| API failure | findings 500 | the list column's inline error with Try again; badge absent | no stale claim |

</frozen-after-approval>

## Code Map

- `api/openapi.yaml` -- `GET /api/v1/findings` (`listFindings`; copy `listConnections` L343 for `cursor`/`limit`/400/401; `cursor` maxLength 2048); schemas `FindingGroup`, `FindingGroupList`, `FindingGroupPage` (`Page` L876 fields + `counts`), `FindingCounts`, `SeverityGroup`, `TriageStatus` (locked enum `untriaged|not_affected|mitigated|accepted|fix_planned`), `IssueSentence`, `TrendPoint`; `Posture` (L1121) gains required `issues_trend`. Then `mise run gen:api`.
- `control-plane/src/posture/issues/{mod.rs,store.rs,api.rs,sentence.rs}` -- new: `Issues { pool }`, the group SQL (scope CTE as `posture/store.rs` `SCOPE` L8, `GROUP BY` then `DISTINCT ON` for the representative, join `feeds.grype_databases` for `activated_at`), keyset by row comparison `(rank, kev_rank, -places, vulnerability_id, name, version, type) > (...)`, cursor = JSON of that tuple; `sentence.rs` the pure cut (+ unit tests); `api.rs` the generated `findings` trait. Reuse the `Error`/`time()` pattern of `posture/mod.rs`; mind the 300-line rule (`mod.rs` is 268).
- `control-plane/src/posture/trend.rs` -- the trend query (`generate_series`, `scan.findings` UNION ALL `scan.findings_history` by `valid_from`/`valid_to`, `count(DISTINCT (key))`); called from `posture::answer` in the same read-only transaction. The app login has SELECT on history tables (`postgres/migrate.rs` L231).
- `control-plane/src/httpapi/mod.rs`, `src/main.rs` -- `Api.issues` field and wiring (`main.rs` is 320 lines: add one line only).
- `control-plane/tests/issues.rs` + `tests/blackbox/findings.rs` -- served test; row helpers reuse `tests/blackbox/posture.rs` (`connection`, `artifact`, `scan`) plus a `finding` insert and a `findings_history` insert as owner with past times. Do not grow `tests/posture.rs` (295).
- `web/src/lib/issues/{issues.ts,issues.test.ts}` -- `loadFindings`, `needsAttentionKey`, word helpers (fix, delta, summary line, place counts).
- `web/src/lib/design/{SeverityMarker,Sparkline}.svelte` (+ tests) -- the marker (Critical 4 … Low 1, Negligible 0, Not rated yet dashed) and the sparkline (forest-ink, 56px, start/end values).
- `web/src/routes/(app)/{+page.svelte,NeedsAttention.svelte,OpenIssues.svelte,IssueOverview.svelte,AllClear.svelte,AcrossAllSoftware.svelte}` -- Home; `+page.svelte` reads both queries through `Loaded`, the findings query polls with posture's `pollInterval`.
- `web/src/routes/(app)/+layout.svelte`, `web/src/lib/design/{nav.ts,Sidebar.svelte}` -- `badge` on the Issues item (expanded and rail).
- `web/src/routes/(app)/issues/+page.svelte` -- drop the "no badge until then" comment only.
- `web/src/lib/messages/{issues.ts,home.ts}` -- copy; `catalogue.ts` (284) is not grown.
- `web/src/routes/(app)/needs-attention.test.ts` -- new Home tests (`home.test.ts` is 283); `home.test.ts` L259 "no lime action" test stays (now "before Story 5.4").
- `web/e2e/home.spec.ts` -- stubbed findings: click a row → detail and `?issue=`; badge count.
- Planning docs: `architecture.md` (Issue sentence), `EXPERIENCE.md` (Home → Overview), `DESIGN.md` (Components → Severity) -- Q2 and Q4 records (planning stage).

## Tasks & Acceptance

**Execution:**
- [x] T1 `api/openapi.yaml`, generated code -- the findings contract and `issues_trend` -- AC 3, 4
- [x] T2 `control-plane/src/posture/issues/*`, `posture/trend.rs`, `posture/mod.rs`, `httpapi/mod.rs`, `main.rs` -- groups, counts, cursor, sentence, trend -- AC 1, 3, 4, 5
- [x] T3 `control-plane/tests/issues.rs`, `tests/blackbox/findings.rs` -- served test of every matrix row's data and the trend -- AC 3, 4, 5
- [x] T4 `web/src/lib/issues/*`, `lib/messages/issues.ts`, `lib/design/{SeverityMarker,Sparkline}.svelte` (+ tests) -- AC 2, 3, 4
- [x] T5 Home components, `+page.svelte`, `+layout.svelte`, `nav.ts`, `Sidebar.svelte`, `needs-attention.test.ts`, `Sidebar.test.ts` -- AC 3, 4, 5
- [x] T6 `web/e2e/home.spec.ts`, `AGENTS.md` (posture line), `deferred-work.md` -- e2e and records

**Deferred work this story owns or touches:** owns none. Touches DW-73 (the trend reads history without an index; owner Story 9.1: add progress), DW-59 (`control-plane/tests/`: shared row helpers), DW-89 (no change).

**Acceptance Criteria:**
- Given the open question Q2 (how the issue sentence is cut from the Grype DB description and how its source is labelled beside it; sprint-change-proposal-2026-11-07-readiness.md), when this story is planned, then the decision is recorded in `architecture.md` (Issues and review → Issue sentence) and EXPERIENCE.md (Home → Overview) and approved by the user before implementation.
- Given the open question Q4 (the Negligible and Not rated yet severity markers, proposed in DESIGN.md but not drawn in the mock: confirm or redraw; sprint-change-proposal-2026-11-07-readiness.md), when this story is planned, then the decision is recorded in DESIGN.md (Components → Severity) and approved by the user before implementation.
- Given scanned findings, when Home renders, then the list column shows **Needs attention N** — issues (one vulnerability or licence in one package version, across all its places; UX-DR39) that are Not reviewed yet in any place AND Actively exploited or Critical, plus every Not-reviewed-yet licence violation (never a licence warning, D8) — as standard rows (name + version · severity · Actively exploited · where; right column places, "14 places"), then **Open issues N** as summary rows: Licences first (hidden at 0), then Critical (with "N actively exploited"), High, Medium, Low, Negligible and Not rated yet (the last two hidden at 0) with counts, then "N not reviewed yet · N reviewed · See all" (UX-DR22, UX-DR38); and until Epic 4 loads the exploited list and Epic 5 records reviews, every issue is Not reviewed yet and none is marked Actively exploited; the rule is applied unchanged and computed on the server (ARCH38); and the sidebar Issues item shows a badge with the Needs-attention count, and no badge at 0; it counts decisions due, never new findings.
- Given the selected issue, when the detail column renders, then it shows tabs Overview · Exposure · How to fix · Details; Overview holds the title, the first sentence of the advisory description from the vulnerability record, unchanged, with its source (FR12; no rewrite; no sentence when there is no description), severity as a word + 4-step marker (UX-DR9), Vulnerability (the key ID in mono: the CVE ID when the vulnerability has one, else the original ID such as a GHSA ID; ARCH38), Found in, The fix and Review status (Not reviewed yet until Epic 5); the Exposure tab arrives with Story 6.3, and How to fix and Details wait for UX (EXPERIENCE Open item 14); and the findings API returns finding groups (ARCH38) with place counts and per-group counts, cursor-paginated with a total (ARCH13); and the "Across all software" band adds Open issues (last 30 days, sparkline, delta chip such as "247 fewer") computed from history (ARCH32).
- Given nothing that needs attention, over partial coverage, when Home renders, then it reads "Nothing needs you today." with the scope sentence ("That covers the N pieces of software we've checked; M are still waiting their turn."), shows no Issues badge, and the view's one lime action follows EXPERIENCE (Review all N from Story 5.4; Audit report from Story 9.5) (UX-DR45).

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|----|----|----|----|
| 1 | Manual: `architecture.md` Issue sentence and `EXPERIENCE.md` Home → Overview carry the Q2 decision; `posture/issues/sentence.rs` unit tests (the cut) | doc + unit | pass (records present; `sentence::tests` green) |
| 2 | Manual: `DESIGN.md` Components → Severity carries the Q4 decision; `lib/design/SeverityMarker.test.ts` (negligible, unrated) | doc + unit | pass |
| 3 | `control-plane/tests/issues.rs::the_findings_list_groups_places_and_counts`; `needs-attention.test.ts` (rows, summary order, hidden at 0, reviewed line, no exploited text); `Sidebar.test.ts` (badge, none at 0) | served + unit | pass (test-db filtered run; check:web) |
| 4 | `tests/issues.rs` (paging, total, cursor 400, sentence and source); `tests/issues_trend.rs::the_trend_counts_issues_from_history`; `needs-attention.test.ts` (Overview, one tab, band trend); `issues.test.ts` (fix, delta); `web/e2e/home.spec.ts` (row selects the detail) | served + unit + e2e | pass (`check:test-db` 126/126; `mise run e2e` on dev, `home.spec.ts` 3/3) |
| 5 | `needs-attention.test.ts` (All clear, scope sentence, no lime); `Sidebar.test.ts` (no badge at 0) | unit | pass |

## Implementation Notes

- The Build session already runs `mise run dev` (`localhost:8080`): do not start a second `okteto up`; use jj only, never git; do not push.

## Spec Change Log

- 2026-12-07 -- Unattended: kept all goals at the step-1 scope check (one user goal: the issues on Home).
- 2026-12-07 -- Unattended: Q2 and Q4 (AC 1, AC 2) took the recommended option and are recorded in `architecture.md`, `EXPERIENCE.md` and `DESIGN.md` and under Decisions; Open item 18 (summary rows not links) and the fix words also took the recommended option.
- 2026-12-07 -- Unattended: kept the full spec (about 3,300 words-based tokens, 4,100 by characters; at the 4,000 target edge, one goal).
- 2026-12-07 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal` (no auth, crypto or tamper-evidence change; `flow.json` does not list 2.10), so no ATDD stage.
- 2026-12-07 -- Linear: tasks T1-T6 published as INF-259 to INF-264 under INF-40 (Todo, Epic 2 milestone); INF-40 moved to In Progress; `plan --check` exit 0 before and after.
- 2026-12-07 -- Build (unattended): `FindingCounts` gains `reviewed` (issues with no place Not reviewed yet), so the "N reviewed" figure comes from the server and the SPA sums nothing; `exploited` counts the critical issues that are actively exploited (it shows on the Critical row only).
- 2026-12-07 -- Build (unattended): `first_place` is the first place by repository name, then version, then artifact ID; its version is the package version, else the lowest tag. `package.purl` is the representative's purl without qualifiers or subpath.
- 2026-12-07 -- Build: the trend test moved to `control-plane/tests/issues_trend.rs` and the shared served-store and row helpers to `tests/blackbox/findings.rs` (300-line rule). `reenumerated_at_start` now has one home in `tests/blackbox/onboarding.rs`; this was its third use, so it counts as DW-59 progress. The Home test fixtures moved to `web/src/routes/(app)/home-fixtures.ts`, so `home.test.ts` shrank from 283 to 230 lines.
- 2026-12-07 -- Build: two Story 2.9 assertions in `home.test.ts` changed with the frozen summary rule. Once software is checked and the issues answer, the line reads "Nothing needs you today."; the 2.9 line stays while the issues load (asserted) and before anything is checked (`needs-attention.test.ts`). The "no lime action" test now names Story 5.4.
- 2026-12-07 -- Build: All clear has no sprout illustration. The lime tints may only live in `lib/design/AllClear*.svelte` (lime guard), and the spec does not list the illustration.
- 2026-12-07 -- Build, dev check: the first findings SQL took more than 30 s on the `mise run dev` data (38,005 findings, 12,543 issues) because it joined the representative and first place over every group. It was reworked: per-page-row lateral lookups, grouping by place before issue, and a trend that folds each issue's covered days into a bit mask. On the slow dev Postgres, findings now take about 1.5 s and posture about 1 s. Recorded as DW-109 (owner Story 2.13), with progress added to DW-73.
- 2026-12-07 -- Build: `web/e2e/a11y.spec.ts` (rail test) now finds the Issues link by a name that may carry the badge count. The spec gives that name as "Issues, N need attention", so the exact name 'Issues' fails whenever something needs attention. The tooltip check stays exact.
- 2026-12-07 -- Build, dev check: `GET /api/v1/findings` counts match SQL over `scan.findings` (12,543 open; critical 1,152, high 5,691, medium 4,960, low 710, unrated 30; needs attention 1,152). The posture trend gives 11,986 → 12,543 over the last day, and its last point equals `counts.open`. `web/e2e/home.spec.ts` passes against the deployment.
- 2026-12-07 -- Review 1: 29 findings (triage log). Patched rows 1-4, 6-12, 15, 17, 18, 22-28 (a second worker; the first cannot be re-engaged). Deferred row 21 (new DW-110, Story 2.11 with UX). Rejected rows 5, 13, 16, 20, 29; rows 14 and 19 false. Row 22: the new 2-place medium sorts after OpenSSL (also 2 places, lower key ID) and before every 1-place medium, which still shows "most places first".
- 2026-12-07 -- Patch worker: the findings poll began only when the posture answered first (`refetchInterval` was a callback that read `posture.data` without tracking it); it is now `refetchInterval: pollInterval(posture.data)` in the reactive options. The new e2e count of findings calls found it.
- 2026-12-07 -- After the review patches: `mise run check` exit 0 (test-rust 201/201, web 476/476, api in sync); `mise run check:test-db` 126/126 (587 s), including `issues` and `issues_trend`. `mise run e2e` on dev: 46 passed, 1 failed: `shell.spec.ts` looked up the Issues link by the exact name "Issues", and on dev 1,152 issues need attention, so the name is "Issues, 1,152 need attention". The test now stubs an empty findings answer (the badge is `home.spec.ts`'s subject) and passes; `check:web` exit 0 after that edit.
- 2026-12-07 -- Dev (`localhost:8080/readyz` 200; `web/build` newer than every web source): as the admin, `GET /api/v1/findings?needs_attention=true&limit=10` answered in 457 ms with 12,543 open (critical 1,152, high 5,691, medium 4,960, low 710, unrated 30), needs attention 1,152 and total 1,152; the first row is CVE-2022-37434 in zlib 1.2.11-r3 on 24 places, first place stefanprodan/podinfo 4.0.0, with its cut sentence, source `grype_db` and fix "1.2.11-r4". `GET /api/v1/posture` (765 ms) gave the trend 12,050 → 12,543, last point equal to `counts.open`. A forged cursor with `places` `i64::MIN` and one with a NUL both gave 400 `invalid_request`, so the pod serves the patched binary.
- 2026-12-07 -- Final `mise run e2e` on dev, after the `shell.spec.ts` edit: 46 passed, 1 failed. `theme.spec.ts` was refused sign-in with "Too many sign-in attempts" (the 20-in-15-minutes address limit, after two full runs and the API probes). It passed 1/1 alone after a 15-minute wait. `shell.spec.ts` passed in this run.
- 2026-12-07 -- Build done: spec `done`, sprint status `review`. Linear: INF-40 and INF-259 to INF-264 to In Review with activity notes. Not pushed: the loop's close stage runs `mise run e2e`, pushes `develop` and closes the story.
- 2026-12-08 -- Close stage: the dev loop was running (`/readyz` 200). The pod's `control-plane/src` and `migrations` equal the local files (sha256), and `target/debug/armoury` (00:45:39 UTC) is newer than every Rust source in the pod. The pod's `web/build` equals the local build, which is newer than every web source, and the served `index.html` equals `web/build/index.html`. No migration in this story. So the deployment serves the final patch.
- 2026-12-08 -- Close checks on the final code (`txlmxsqs`, `e5319c9a3e8f`): `mise run check` exit 0 (test-rust 201/201, web 476/476, api in sync); `mise run e2e` 47/47 (8.0 min), including `home.spec.ts`, `shell.spec.ts` and `theme.spec.ts`.
- 2026-12-08 -- Push: `jj push --bookmark develop` (fast checks, test-tasks 77/77) moved `develop` from `dd6a1f0225ca` to `e5319c9a3e8f`.
- 2026-12-08 -- CI run 47965632453 on `e5319c9a3e8f`, attempt 1: `fast`, `cluster`, `codeql`, `e2e` and `ci-gate` succeeded. https://github.com/Infantry-Cloud/Armoury/actions/runs/47965632453
- 2026-12-08 -- Closed (closure record `xrqtmvtt`): `sprint-status.yaml` `done`; Linear INF-40 and INF-259 to INF-264 Done with activity notes (marker `done:e5319c9a`); `plan --check` exit 0. No open deferred entry has Story 2.10 as owner, so no entry changed. Not pushed: the closure record goes out with the next push.

### Closure (2026-12-08)

Closed under `_bmad/custom/story-lifecycle.md` step 6 (plan `xkurvvlt`, implementation `txlmxsqs`, closure record `xrqtmvtt`).

- Review: Build review layers (four layers on `anthropic/claude-fable-5-2`; 29 findings: 21 patched, row 21 deferred, 7 rejected or false). Risk `normal`, so no Code Review or TEA test review stage. No required finding is open.
- Local gate on the final code (`e5319c9a3e8f`): `mise run check` exit 0; `check:test-db` 126/126 (Build); `mise run e2e` 47/47 on the dev deployment (`/readyz` 200).
- Push: `develop` moved from `dd6a1f0225ca` to `e5319c9a3e8f`.
- CI: run 47965632453 (`e5319c9a3e8f`) green on attempt 1, `ci-gate` with CodeQL. https://github.com/Infantry-Cloud/Armoury/actions/runs/47965632453
- Deferred work: no open entry has Story 2.10 as owner. Open from this story with other owners: DW-109 (medium, Story 2.13, the per-request cost of the issue reads), DW-110 (medium, Story 2.11, the stacked Home detail column); progress added to DW-59 and DW-73.

## Review Triage Log

Review 1 (2026-12-07, `anthropic/claude-fable-5-2`: Blind Hunter (BH), Edge Case Hunter (ECH), Verification Gap (VG), Acceptance Auditor (AA)) on `f68ebe54..@` (generated code left out of the diff file). No intent gap or bad spec, so no loopback. The implementation worker cannot be re-engaged, so a second worker applies the patch rows.

| # | Finding (layers) | Verdict | Route and evidence |
|---|---|---|---|
| 1 | `home.spec.ts` "everything checked" stubs only posture and asserts the 2.9 line; the real findings answer changes it, so it passes only by a race (BH, ECH, VG, AA) | medium | patch: `stub()` also routes `FINDINGS` with a fixed empty answer; assert "Nothing needs you today." |
| 2 | A failed background findings poll keeps stale rows, summary and Overview but hides All clear, the trend and the badge (BH, ECH, AA) | medium | patch: one rule, as `Loaded` (keep data on a failed refetch): drop the three `!findings.isError` guards; unit test with error plus data |
| 3 | A forged cursor with `places` `i64::MIN` overflows on negation; a NUL in a string gives 500, not 400 (BH, ECH, AA) | low | patch: `decode` refuses negative `places`, ranks outside 0..=6 and NUL; unit cases |
| 4 | The trend reads every history partition; versions closed > 31 days ago cannot change a point (BH, ECH) | medium | patch: `valid_to > now() - 31 days` on both history arms (partition pruning on `valid_to`); `first` stays unfiltered |
| 5 | The issue key (type, name, version) merges Maven packages with the same artifactId and version but another groupId (BH) | low | reject: the frozen rule sets the key; rare (same artifactId, version and key ID); Story 5.3 attaches decisions and can revisit it |
| 6 | The representative ties on one artifact with two package IDs, so purl, sentence and fix can change between polls (BH, ECH) | low | patch: `f.package_id` as the last sort key |
| 7 | On a cold load the summary shows the 2.9 line, then the issues line; `Surface` announces both (BH) | low | patch: no summary while software is checked and the findings call is pending (Surface: absent while not known) |
| 8 | No served test of a finding older than 30 days (31 points, the cap), or of `limit` 0 and 101 giving 400 (BH, VG, AA) | low | patch: a `-40 days` finding in `issues_trend.rs`; the two limits in `issues.rs` |
| 9 | No axe pass over the new Home states; the rail badge (1100 px) is not asserted (BH, AA) | low | patch: in the stubbed `home.spec.ts` test, at 1100 px assert the rail link name and `[data-badge]`, and run axe on the stubbed Home |
| 10 | The source label ignores `sentence.source` (BH) | low | patch: a `Record<source, term>` in `messages/issues.ts` |
| 11 | The badge query runs the full findings read on every surface and focus; DW-109 names only Home's poll (BH, AA) | low | patch: DW-109 detail |
| 12 | `SeverityMarker` retypes the severity enum by hand (BH) | low | patch: `Exclude<SeverityGroup, 'licence'>` (AGENTS.md: never copy a boundary shape) |
| 13 | The licence-or-marker branch is written three times (BH) | low | reject: three short template branches with different markup; no named harm |
| 14 | Negligible and Not rated yet bars do not turn sage-hi when selected (BH) | false | only Needs attention rows are selected, and they are critical or exploited |
| 15 | OpenAPI says "first tag", the SQL takes the lowest tag (BH) | low | patch: "lowest tag" in `api/openapi.yaml` (then `gen:api`) |
| 16 | The band's count (findings call) and the sparkline end (posture call) can differ between polls (BH) | low | reject: both reach the same number at the next poll; the served test asserts the last point equals `counts.open` |
| 17 | `severityLine` uses `toLocaleString('en-GB')` and not `number()` (BH) | low | patch: `number()` |
| 18 | `sprint-status.yaml` `last_updated` lost its `MM-DD-YYYY HH:MM` format; the DW-59 progress line is out of date order (BH) | low | patch: restore the format; move the line to the end of DW-59 |
| 19 | Spec `in-review` against sprint status `in-progress` (BH) | false | Build step 5 sets the sprint status with the spec's final status |
| 20 | The last full page carries a `next_cursor` that leads to an empty page (ECH) | low | reject: the keyset pattern of `listConnections`; Home reads no cursor |
| 21 | Below 1024 px the detail column (All clear, "Across all software") never shows on Home without `?issue=` (ECH) | medium | defer: the Story 2.9 `Surface` rule hides the detail column when nothing is open; the 2.9 band has the same gap; DW-110 |
| 22 | "Most places first" is not observed by the served test (VG) | low | patch: a 2-place medium whose key ID sorts after 1-place ones, asserted first among the mediums |
| 23 | `loadFindings` request parameters are not asserted (VG) | low | patch: `issues.test.ts` with a stub fetch (`needs_attention=true&limit=10`, `ApiError` on non-200) |
| 24 | The findings poll while checking is not verified (VG) | low | patch: count `FINDINGS` calls in the "asks again" e2e test (at least 2) |
| 25 | The representative's latest-scan tie-break is not observed (VG, AA) | low | patch: equal-severity places with different fixes; the newer scan's fix wins |
| 26 | `first_place.version` from the package version is untested (VG) | low | patch: an artifact with `version` set |
| 27 | Home's `open` and `current` for the stacked layout have no assertion (VG) | low | patch: Back with `?issue=`, none without |
| 28 | `SeverityMarker.heading` is unused (VG) | low | patch: delete the prop |
| 29 | `counts.reviewed` added and `exploited` narrowed to critical, against the frozen `counts` list (AA) | low | reject: unattended Build decisions in the Change Log; the fix edits the spec; the epic decision report lists them |

## Verification

**Commands:**
- `mise run gen:api` -- generated code in sync
- `mise run check:test-rust`, `mise run check:web`, `mise run check:test-db` -- pass
- `mise run check` -- exit 0

**Manual checks:**
- Dev (`mise run dev`): `GET /api/v1/findings` counts match SQL over `scan.findings`; Home shows Needs attention rows, the Open issues summary, the selected issue's Overview, the trend and the badge.

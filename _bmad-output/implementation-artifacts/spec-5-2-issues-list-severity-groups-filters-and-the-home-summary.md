---
title: 'Story 5.2: Issues list — severity groups, filters and the Home summary'
type: 'feature'
created: '2026-12-24'
status: 'done'
route: 'dispatch'
risk: 'normal'
baseline_commit: '672294a92a76b3c21c1de1c6a899da6d919db723'
review_loop_iteration: 0
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Issues (`/issues`) is an empty page. Home shows the first 10 issues that need attention, and nothing shows the other 12,000. Nobody can filter, search or open an issue from Software.

**Approach:** `GET /api/v1/findings` gains the filters and the counts beside them, in SQL over the ranked relation of Story 5.1. The Issues surface lists 25 issues a page by severity group, with its filters in the URL and the issue overview of Home in the detail column. The decisions N4, N9 and Q5 and the "N more" rows are in `EXPERIENCE.md` (Issues) and `architecture.md` ("Issues filters and counts").

## Acceptance Criteria (from epics.md, Story 5.2)

1. **Given** the open question N4 (whether the Issues search field also matches any alias, and which story builds vulnerability-ID results in the ⌘K Issues group; sprint-change-proposal-2026-11-07-aliases.md) **When** this story is planned **Then** the decision is recorded in `EXPERIENCE.md` (Issues) and `epics.md` and approved by the user before implementation. (Decided 2026-12-24: the search matches the package name, its version and any alias; Story 6.3 builds the vulnerability-ID results in the ⌘K Issues group.)
2. **Given** the open question N9 (whether the other review-status counts and the group counts follow the type filter and search (the Needs attention count is fleet-wide); sprint-change-proposal-2026-11-07-aliases.md) **When** this story is planned **Then** the decision is recorded in `EXPERIENCE.md` (Issues) and `architecture.md` (ARCH38) and approved by the user before implementation. (Decided 2026-12-24: the status counts follow the type filter and the search, the type counts follow the search, and the group counts follow every filter.)
3. **Given** the open question Q5 (the URL value of the Needs attention filter option, and whether Review all N clears the type filter and search; the walk order is already decided — `needs_attention=true` keeps the Issues order, architecture.md → Issues and review; sprint-change-proposal-2026-11-07-readiness.md) **When** this story is planned **Then** the decision is recorded in EXPERIENCE.md (Issues → Filters) and approved by the user before implementation. (Decided 2026-12-24: `review=needs-attention`; Review all N clears the type filter and the search.)
4. **Given** the Issues surface **When** it loads **Then** the list column shows "Issues" and a summary line ("3 need attention today. 312 not reviewed yet."); issues (one vulnerability or licence in one package version, across its places — UX-DR39) grouped Licences (hidden at 0), Critical, High, Medium, Low, Negligible (hidden at 0) and Not rated yet (hidden at 0), each with its count; standard rows (name + version · severity · Actively exploited · where; right column the review-status chip, and "Mixed · N of M" once Story 5.8 adds per-software decisions); "N more High" rows for long groups; the pager "1–25 of 312 · page 1 of 13" (25 per page, never infinite scroll); and coverage-gap rows in place (UX-DR9, UX-DR11, UX-DR26, ARCH38) **And** the order is stated above the list in words: "Actively exploited sorts first in each group"; EPSS is never shown. **And** an issue that only OSV reports shows that source, as its Software row does (added 2026-12-22; Story 4.13).
5. **Given** the filters — the type segmented control All · Vulnerabilities · Licences with counts ("Licences 0" stays visible), the Review status filter listing **Needs attention** — the issues counted as Needs attention (`needs_attention=true`, ARCH38), with that count — above the five statuses with counts (default Not reviewed yet) and the search field ("Find a package or vulnerability", `/`) **When** applied **Then** they narrow the list server-side with the grouping and order preserved, and the active scope is stated above the list; a Mixed issue matches every status any of its places has (decided 2026-11-07; ARCH38); counts count issues, not places; the Needs attention option's count is always the fleet-wide Needs-attention number, whatever the type filter and search (UX-DR38) **And** at 0 it reads "No issues are waiting for review." with the coverage scope and the grey Show all statuses; a search with no match reads "No issues match "<text>" with these filters." with the grey Clear search (UX-DR45).
6. **Given** Home's Open issues summary and Needs attention from Story 2.10 **When** this story lands **Then** they use the same groups, order and counts, and the Needs-attention count is the same number on Home, in the Issues summary and on the sidebar badge (UX-DR38).
7. **Given** the keyboard **When** the user presses `J`/`K` or clicks a row **Then** the next or previous issue is selected (`aria-current`), announced, and fills the detail column (tabs Review · Exposure · History, "1 of 3 · J K" at the bar's end) while the list keeps its place; every row action is reachable without a pointer; the Exposure and History tabs are not drawn (EXPERIENCE Open item 15).
8. **Given** an issue row on Software detail (added 2026-12-21, sprint-change-proposal-2026-12-21-epic-4-trace.md) **When** the user opens it **Then** it opens that issue in the Issues detail, with the Actively exploited pill, the KEV tag and the technical-details block (UX to confirm the link).

## Boundaries & Constraints

**Always:** The planning amendments are the design. The server filters, groups, orders and counts; the SPA never sums or sorts rows. The filters use the ranked relation that the list, the cursor and the position share. The Needs-attention number, the summary line and the badge read one cache entry, so they cannot differ on one screen. Every zero names what was checked. The state of the list (filters, group, issue) is in the URL; a filter change starts at page 1. `q` is a bound literal, never a pattern.

**Never:** No review panel, no decision and no status write (Stories 5.3, 5.4), so no lime Review all N yet. No Mixed chip (5.8). No licence finding (Epic 7) and no claim that licences were checked. No Exposure or History tab without content. No vulnerability-ID results in ⌘K (6.3). No export (`x`). No read model or migration for DW-109. No new dependency. No hand edit of generated code or `AGENTS.md`. EPSS never shows in a row.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
| Alias search | `q=ghsa-jfh8` on an issue keyed CVE | the issue, with its key ID | N/A |
| Package search | `log4j-core 2.17`, `LOG4J-CORE@2.17` | both find log4j-core 2.17.0 | N/A |
| Literal search | `q=%` or `_` | only issues with that character | N/A |
| Search and paging | a cursor with the same filters | the next page, no repeat, no gap | N/A |
| Blank search | `q=` or spaces | no filter | N/A |
| Bad filter | unknown `status`, `group` or `kind`; `q` above 200 characters or with NUL | N/A | 400 `invalid_request` |
| Counts | `kind=vulnerability`, `status=mitigated`, `q=x` | `counts` fleet-wide; `matching` as the amendment says; `groups` add up to the total without `group` | N/A |
| Unknown URL value | `?review=foo&group=bar` | the default filters | N/A |
| Deep link | `?issue=` not on the page | its detail by ID; no row is current; `J` selects the first row | gone (404): the first row |
| `J` on row 25, `K` on row 1 | more pages | the next page's first row; the previous page's last row | at either end: nothing |
| Empty | default filter; search; other status; Licences | the four sentences of `EXPERIENCE.md` with their action | N/A |
| Nothing checked yet | 0 checked | the Home summary line and the gap rows; no list, no zero | N/A |

</frozen-after-approval>

## Code Map

- `api/openapi.yaml:593` (`listFindings`; add `kind`, `status`, `group`, `q`), `:2849` (`FindingGroupPage`; add required `matching`: `MatchingCounts { groups, kinds { all, vulnerability, licence }, statuses }`); new enum `FindingKind`. Then `mise run gen:api`.
- `control-plane/src/posture/issues/store.rs` -- `listed(artifact)` is the ranked relation; `read` takes the filters as a new struct. Add `matches` there: the alias test in `alias_lists` (one test for each distinct list), the name test in `grouped`, both with `strpos(lower(..), lower($q)) > 0`. The row filter is one SQL fragment that the counts and `page()` share. `read_one` passes `NULL`. The file has 238 lines: move `Counts` with its SQL to `counts.rs`.
- `control-plane/src/posture/issues/{mod,api}.rs` -- `page()` and the handler take the filter struct; NUL in `q` gives 400. `decode`, `item` and `GROUPS` do not change.
- `web/src/lib/issues/filters.ts` (new) -- the URL grammar: parse, build an href, the query key and the call; the scope and empty sentences. `lib/issues/issues.ts` keeps Home's calls (`needsAttentionKey`, `findingKey`, `loadFinding`, `issuesLine`, `nothingNeedsYou`).
- `web/src/lib/issues/{IssueRow,IssueOverview}.svelte` -- one row shape: this is its third use, after `routes/(app)/NeedsAttention.svelte` and `software/IssueRows.svelte`. The overview moves from `routes/(app)/IssueOverview.svelte` with its tab name and the bar's end as props. `lib/design/StatusChip.svelte` (third use): the five drawn icons of UX-DR9, `sel-chip` on a selected row.
- `web/src/routes/(app)/issues/{+page.ts,+page.svelte,IssueFilters.svelte,IssueGroups.svelte}` -- the surface. Reuse `Surface` (new width prop, `w-list-width-issues`), `Loaded`, `Pager` (`visited` becomes bindable, so `J`/`K` can turn the page), `Gaps`, `Kbd`, `SeverityMarker`, `useRegistry` with `list.next`, `list.previous`, `list.search` (as `settings/+layout.svelte`), `keepPage`. The type filter has the markup of the segmented control in `settings/personal/+page.svelte`: third use, so it moves to `lib/design/Segmented.svelte`. The Review status filter is a native `<select>`.
- `web/src/routes/(app)/{NeedsAttention,OpenIssues,AllClear}.svelte` -- links: "N more need attention" to `?review=needs-attention`, a group row to `?review=all&group=`, See all and See open issues to `?review=all`.
- `web/src/routes/(app)/software/IssueRows.svelte` -- each row links to `/issues?review=all&issue=<id>`.
- Tests to reuse: `control-plane/tests/{issues,issue_order,osv_findings}.rs`, `blackbox/{findings,enrichment_rows}.rs`; `web/src/routes/(app)/{home-fixtures.ts,query-harness.svelte,needs-attention.test.ts,surfaces.test.ts}`; `web/e2e/home.spec.ts` (stubs), `a11y.spec.ts:239` and `palette.spec.ts:363` (both use the empty Issues page and must change).

## Tasks & Acceptance

**Execution:**
- [x] T1 `EXPERIENCE.md`, `architecture.md`, `epics.md` -- the decisions N4, N9, Q5 and the "N more" rows -- AC 1 to 3.
- [x] T2 `api/openapi.yaml`, `mise run gen:api`, `control-plane/src/posture/issues/{store,counts,mod,api}.rs`, `control-plane/tests/issue_filters.rs` (new, in `tests/database.rs`) -- the filters and the counts beside them -- AC 4, 5.
- [x] T3 `web/src/lib/issues/`, `web/src/lib/design/{StatusChip,Segmented,Pager,Surface}.svelte`, `web/src/lib/messages/issues.ts` -- the URL grammar, the shared row, chip and overview -- AC 4, 5.
- [x] T4 `web/src/routes/(app)/issues/` with its tests -- the list, the filters, the empty states, the keys, the detail -- AC 4, 5, 7.
- [x] T5 `web/src/routes/(app)/{NeedsAttention,OpenIssues,AllClear}.svelte`, `software/IssueRows.svelte` and tests -- the links from Home and Software -- AC 6, 8.
- [x] T6 `web/e2e/issues.spec.ts` (new), `a11y.spec.ts`, `palette.spec.ts` -- the surface in a browser with stubs, axe on it -- AC 4 to 8.

**Deferred work this story owns or touches:**
- DW-193 (owner: Stories 5.2 and 5.4, medium): the Issues detail shows the pill, the KEV tag and the block, and a Software row opens it. This story does its part; the rest is Story 5.4.
- DW-109 (owner: Daniel, high): the same reads. Record the list times before and after: before, 1.3 to 1.5 s for 12,952 issues on the dev database.
- DW-169 (`check:test-db` deadline): one more test file. DW-102 (slow e2e loads): one more spec. DW-177: the layout gains files.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
| 1 | `EXPERIENCE.md` Issues "Search" and `epics.md` 5.2, 6.3 (read); Change Log `Unattended: plan approved` | manual | recorded (plan) |
| 2 | `EXPERIENCE.md` Issues "Counts" and `architecture.md` "Issues filters and counts" (read) | manual | recorded (plan) |
| 3 | `EXPERIENCE.md` Issues "URL" (read) | manual | recorded (plan) |
| 4 | `routes/(app)/issues/issues-list.test.ts` (summary, groups, rows, more rows, pager, gaps, order words, OSV line); `tests/issue_filters.rs` (group counts) | web unit; served binary + test DB | web unit passed (gate); test DB passed (29 related tests) |
| 5 | `tests/issue_filters.rs::the_filters_narrow_the_list_and_its_counts`; `lib/issues/filters.test.ts` (URL grammar); `issues-list.test.ts` (filters, scope, each empty state) | served binary + test DB; web unit | web unit passed (gate); test DB passed (29 related tests) |
| 6 | `needs-attention.test.ts` (links, one number); `e2e/issues.spec.ts` (Home, summary, option and badge agree) | web unit; e2e | passed (gate; full e2e on dev) |
| 7 | `e2e/issues.spec.ts` (J, K, click, announcement, page crossing, the list keeps its place, `/`); `issues-list.test.ts` (tabs, position) | e2e; web unit | passed (gate; full e2e on dev) |
| 8 | `software/IssueRows.test.ts` (link); `e2e/issues.spec.ts` (a Software row opens the pill, the KEV tag and the block) | web unit; e2e | passed (gate; full e2e on dev) |

## Implementation Notes

- **List times (DW-109):** on the dev deployment (12,952 issues, end to end over a slow link), after: 1.0 to 1.6 s for 12 reads of the default list, with one 4.0 s outlier in an earlier run; 0.6 to 1.1 s for a filtered one. Before: 1.3 to 1.5 s. The read still ranks the fleet two times.
- **Quick `J` presses:** each navigation reads the session (`routes/+layout.ts`), which waited behind the slow detail reads, so 26 presses moved 7 rows. The page now selects at once and the URL follows, and a superseded list or detail read is aborted (`abortable`). `e2e/issues.spec.ts` has a test with late answers.
- **Row:** a third line holds the key ID (EXPERIENCE "The row still shows the key ID"); "where" is the place, or "14 places" when there is more than one, as drawn.
- **Statuses and licences:** `status` is fixed to `untriaged` in SQL until Story 5.3 and no licence finding exists before Epic 7, so no test has a row with another status or kind. The filters and counts for them are only tested at 0.

## Spec Change Log

- 2026-12-24 -- Unattended: N4, N9 and Q5 are decided and recorded in the planning files (AC 1 to 3), under Daniel's standing approval. The search matches any alias; the ⌘K Issues results go to Story 6.3, because the palette has no server search before it. The type counts follow the drawn screen: they do not follow the review status.
- 2026-12-24 -- Unattended: choices that the planning files left open. (a) "N more High" and "Show all 169 Low" open the group alone (`group=`): on the dev data 1,165 Critical issues are 47 pages before the first High one. (b) An "All statuses" option, because Show all statuses needs a value. (c) Only the Review tab shows; Exposure and History come with their content, as on Home. (d) The Licences type says that licences are not checked yet, as a coverage-scoped zero would be false. (e) `J`/`K` cross the pages.
- 2026-12-24 -- Unattended: a Software issue row opens `/issues?review=all&issue=<id>` ("UX to confirm the link").
- 2026-12-24 -- Unattended: risk `normal`. No authentication, authorisation, signing or tamper-evidence change; the read keeps the auditor role.

- 2026-12-24 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). The spec is about 3,900 tokens, inside the 4,000-token target; no split.
- 2026-12-24 -- Linear: INF-59 is In Progress. Creating the task issues failed with the free issue limit; T1-T6 (`task:story:5:5.2:t1`..`t6`) are `pending` in the manifest for Reconcile.
- 2026-12-24 -- Build: small choices. The Licences type offers Show all statuses, which also leaves the type, and its scope line has no "0 issues". Another type closes the open group. An empty search also names what was checked. The gap rows come after the pager. From 1024 px the detail stays in view beside the list.
- 2026-12-24 -- Build: `web/e2e/shell.spec.ts` (not in the plan) stubbed a findings answer without the now required `matching`, so Issues failed there; the stub follows the contract.
- 2026-12-24 -- Build verification: `mise run check` passed with `MISE_SHELLCHECK_VERSION=0.12.0` (DW-136). 29 database tests passed on a test Pod (`issue_*`, `issues*`, `osv_findings`, `software*`), not the whole `check:test-db`. `mise run e2e` was not run as one command: against `localhost:8080` first paints and the sign-in hook passed their limits at times (one `kubectl` call took 10 s), also on Software. The non-destructive specs each passed with the same build served locally and `/api` proxied to the dev deployment. The close stage must run `mise run e2e`.
- 2026-12-24 -- Unattended: the key ID stays as the third line of an Issues row (the build added it); `EXPERIENCE.md` Rows says so. The OSV line of an Issues row now shows only when no other source found the issue (AC 4).
- 2026-12-24 -- Build review pass 1 (Review Triage Log): patched E1 to E5, V1 to V4, V6, A1, A2, A4, B1 to B5, B7, and parts of B6 and B11. Deferred: V5/A3/B9 (DW-206). Rejected: A5, B8, B12, with evidence in the log. Unattended: the Licences type now offers "Show all types", and `J`/`K` add no history entry; `EXPERIENCE.md` says so.
- 2026-12-24 -- Build verification on the final patch: `MISE_SHELLCHECK_VERSION=0.12.0 mise run check`: `check: all steps passed` (493 Rust, 674 web tests). `mise run e2e` against `localhost:8080`: 68 of 68 passed in one run (16.3 min), the 10 tests of `issues.spec.ts` included. The dev Pod served the patch: one SHA-256 over `control-plane/src`, `control-plane/migrations`, `web/build` and the Cargo files equals the workstation's. On its data (12,952 issues), the list, `q=ghsa-jfh8` (33 issues keyed CVE-2021-44228), `q=log4j-core@2.17` (13) and the Licences type show what `EXPERIENCE.md` says; the default list took 1.4 to 1.7 s.
- 2026-12-24 -- The 29 database tests ran before the review; after them only a description in `api/openapi.yaml` and its generated comments changed on the server side. The full `check:test-db` did not run on the workstation (DW-169); CI runs it at the close.
- 2026-12-24 -- Before that run, the workstation lost its network for a time: one full e2e run reached a 25 min limit of the session, and two runs of `issues.spec.ts` stopped in the sign-in hook (TLS handshake timeout, 30 s hook). No test limit changed.
- 2026-12-24 -- Build: `mise run check:test-tasks` (not a part of `mise run check`) was red at the end: `okteto.yaml` names each spec that `ci:e2e` runs, and `issues.spec.ts` was not there. The build added it to `okteto.yaml`, and the step and the whole `mise run check` then passed again. The new line runs for the first time in CI at the close.
- 2026-12-24 -- Linear (Build end): INF-59 is In Review, with its note. T1-T6 stay `pending` for Reconcile (free issue limit). Build ends: spec `done`, sprint status `review`; the loop runs the close stage next (no push). The session stops its `mise run dev`, so the close stage must start it.
- 2026-12-24 (close) -- `localhost:8080` did not answer: the Build session had stopped `mise run dev`. The stage stopped and reported it. Unattended: the loop then said to continue with the recommended option, so the agent started `mise run dev`. The path `/readyz` of the lifecycle is answered by the web app, so the agent also checked `/api/v1/readyz`: `{"status":"ready","schema_version":33}` (DW-207).
- 2026-12-24 (close) -- `mise run e2e` run 1 from the workstation: 63 passed, 3 failed, 2 did not run. `issues.spec.ts` "stacked, / closes the open issue" was a race in the test helper `open()`: a late preferences answer of the page before counted as the new page's, so `/` came before the single keys were on. Delays on both answers reproduced it each time. Fixed: the helper waits after the commit of the navigation. The product code did not change. The fix is in the Build change, which was not pushed yet.
- 2026-12-24 (close) -- `mise run e2e` run 2, with the fix: 34 passed, 5 failed, 29 did not run; the 10 tests of `issues.spec.ts` passed. The failures were three 30 s sign-in hooks, one 90 s test limit and one 5 s render bound, while one `kubectl` call took 6 to 14 s over the relay (DW-102). So there is **no green `mise run e2e` from the workstation** on the final patch.
- 2026-12-24 (close) -- Unattended: as at the Story 5.1 close, the e2e result of record is a browser inside the cluster against the same dev deployment (`okteto test` with a temporary manifest outside the repository, the image of `okteto.yaml`, the specs that `mise run e2e` selects). 68 of 68 passed (10.0 min). A first attempt lost its build service connection after 14 passes, and Okteto started it again. No test limit or deployment changed. One SHA-256 over `control-plane/src`, `control-plane/migrations`, `web/build` and the Cargo files was equal in the Pod and on the workstation.
- 2026-12-24 (close) -- `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` on the final patch: `check: all steps passed` (493 Rust, 674 web tests); `check:test-tasks` 134 of 134. `develop` pushed one time, forward from `e398514b` to `f0ae09e0`.
- 2026-12-24 (close) -- CI run 51572353561 (https://github.com/Infantry-Cloud/Armoury/actions/runs/51572353561) on `f0ae09e0`, attempt 1, read through the GitHub Actions MCP: `fast`, `codeql`, `cluster` (`check:test-db` 309 of 309, `issue_filters` included; VAL-7 in 374 s), `e2e` (71, 1, 3; the 10 tests of `issues.spec.ts` included) and `ci-gate` success (11:44:10Z). The `build` run 51572353631 passed too.
- 2026-12-24 (close) -- Story closed: sprint status `done`. Review: the Build review layers (pass 1); the story is not high risk. Deferred work: DW-193 moves to Story 5.4 alone, because Story 5.2 delivered its part; DW-207 is new; this story owns no open entry. DW-102, DW-109 (Daniel), DW-124, DW-169, DW-177 and DW-206 keep their owners.
- 2026-12-24 (close) -- Linear: INF-59 is Done, with its activity note. T1-T6 stay `pending` for Reconcile (free issue limit). The drift gate shows no step that needs Daniel; the content refresh of 11 items stays for Reconcile. The epic INF-17 stays In Progress.
- 2026-12-26 -- Epic 5 end: `issues.spec.ts` now also shows that the Findings list keeps its scroll place after a click, `J` and `K` (Portfolio item 164). The product did not change.

## Review Triage Log

Review pass 1 (2026-12-24), four layers on `anthropic/claude-fable-5-2` over the diff from `672294a9` to `@`: Blind Hunter (B1-B12; its first two starts failed with a connection error, a new start completed), Edge Case Hunter (E1-E5), Verification Gap (V1-V6), Acceptance Auditor (A1-A5). The step-03 subagent cannot be continued by the subagent tool, so the session made the patches itself.

| ID | Finding | Verdict | Evidence | Route |
|---|---|---|---|---|
| E1 | A gone `?issue=` on an empty list shows a 404 error beside the empty sentence | medium | the error branch did not exclude `gone` | patch: `&& !gone`, with a test |
| E2 | A filter change before the last navigation ends drops the earlier change | medium | `apply` spread the filters of the URL, and each navigation waits for the session read | patch: `ahead` holds the filters and the issue; e2e test with a late session |
| E3 | A list that shrank leaves a page past its end | low | an empty page 2 with a pager "26–25 of 20" | patch: back to page 1, with an e2e test |
| E4 | `select()` alone does not have to move the focus | low | the HTML standard does not require it | patch: `focus()` first |
| E5 | Below 1024px, `/` does nothing while an issue is open | medium | the list column is hidden, and AC 5 gives the key | patch: `/` closes the issue first, with an e2e test |
| V1 | No test shows that a superseded read stops | medium | pre-verified | patch: unit test of `abortable` and `settled` |
| V2 | No test shows that another type closes the open group | medium | pre-verified | patch: e2e |
| V3 | No test shows that typing adds no history | medium | pre-verified | patch: e2e |
| V4 | A failed read (not 404) of a linked issue has no test | medium | pre-verified | patch: a 500 case |
| V5 | The status and kind filters are only tested at 0 | medium | pre-verified: SQL fixes the status and the kind until Story 5.3 and Epic 7 | defer: DW-206 |
| V6 | The comment about asking again is wrong with `staleTime` | low | true | patch |
| A1 | Issues hides Critical to Low at 0, Home shows them | medium | AC 4 hides only three groups, AC 6 asks for the same groups | patch: one rule, `shownAt`, for both |
| A2 | No test fails when the summary stops reading the shared entry | medium | every fixture had the same number in both entries | patch: a list entry with another number |
| A3 | The status filter has no positive test | medium | the same as V5 | defer (V5); the web test now sends every status |
| A4 | "passed (build)" says more than what ran | medium | true | patch: the table names what ran |
| A5 | One test asserts the shape of the query key | low | a missing filter in the key shows the wrong rows, so the test has a use; harmless | reject |
| B1 | The search field and the list can differ after a slow navigation | medium | the same root cause as E2 | patch (E2) |
| B2 | A type or status change in the 400 ms pause is lost | medium | the same as E2 | patch (E2) |
| B3 | An aborted read still runs in Postgres | low | true; the comment said more | patch: the comment; recorded in DW-109 |
| B4 | A held `J` starts one detail read for each repeat | medium | each read ranks the fleet | patch: the detail waits 250 ms, so only the row where the keys stop is read; e2e |
| B5 | Each key press adds a history entry, and Back over a page breaks the walk | medium | `goto` without `replaceState` | patch: a key replaces the entry; e2e |
| B6 | A page turn reads the selected issue again | low | with `J`/`K` it is fixed (no read while the page lands); with the pager it is one read, and the detail stays on the screen | patch for the keys; reject the rest |
| B7 | "Show all statuses" on the Licences type names another action | low | the link left the type | patch: "Show all types", which keeps the status |
| B8 | A new review status would give an empty list | low | the enum is locked (ARCH15), and DW-206 tests each status with data | reject |
| B9 | The untested branches are not in the ledger | medium | the same as V5 | defer (V5) |
| B10 | The AC table says more than what ran | medium | the same as A4 | patch (A4) |
| B11 | Stale descriptions; one 400 message for two causes | low | three descriptions were stale; the message names both causes | patch: the descriptions; reject the message |
| B12 | The server does not trim `q` | low | the contract says "a literal part", and a space can be a part of "name version" | reject |

## Design Notes

- **One number:** the summary line and the Needs attention option read `needsAttentionKey`, the entry of Home and the badge, with Home's poll. The rows and the other counts read the list's own entry.
- **Loading:** `keepPage` keeps the page only for the same filters. A filter change shows skeleton rows, never old rows under a new scope line; the filters keep their last counts.
- **Detail off the page:** each read of one issue ranks the fleet (DW-109). Store that answer under `findingKey(issue)` too, so the overview does not ask again.
- **Groups on a page:** in the order of `GROUP_WORDS`, each group with a count above 0 shows its rows and then "N more" (its count less its rows here), or only the "Show all" row. The group that is open alone has no "N more" row: its pager is there.
- **Page crossing:** `J` at the last row moves the pager, then selects the first row when that page is loaded; `K` does the reverse. The position is "offset + index + 1 of total", absent when the issue is not on the page.
- **Announcement:** name, version and vulnerability ID, because two issues in a row can share the first two.

## Verification

**Commands:**
- `mise run check` -- expected: all steps passed.
- `cargo nextest run --profile ci-db` for `issue_filters`, `issues`, `issue_*`, `osv_findings`, `software` on a test Pod -- expected: passed.
- `mise run e2e` and the surface on the dev deployment (12,952 issues) -- expected: groups, filters, search, keys and links work on real data.

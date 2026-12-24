---
title: 'Story 5.4: Review panel in the Issues detail column'
type: 'feature'
created: '2026-12-24'
status: 'done'
route: 'dispatch'
risk: 'normal'
baseline_commit: 'e027b06966548a1f9a5b23f3481370262b009119'
review_loop_iteration: 0
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/web/README.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** The decision API exists (Story 5.3), but nobody can review an issue in the web app. The Review tab of Issues shows an issue and no controls.

**Approach:** Add the review panel to the Review tab: two questions, "Why?", Save and next, Decide later. Save and next walks the current filter. Review buttons on Home, in Software and in ⌘K lead there. The rules are in `EXPERIENCE.md` (Issues, Review flow, Review action) and `architecture.md` ("Triage decisions"), decided on 2026-12-24.

## Acceptance Criteria (from epics.md, Story 5.4)

1. **Given** the open question Q5 (the URL value of the Needs attention filter option, and whether Review all N clears the type filter and search; the walk order is already decided — `needs_attention=true` keeps the Issues order) **When** this story is planned **Then** the decision is recorded in EXPERIENCE.md (Issues → Filters) and approved by the user before implementation. (Decided 2026-12-24 in Story 5.2: `review=needs-attention`; Review all N clears the type filter and the search.)
2. **Given** the Issues list **When** an issue is selected **Then** its Review tab shows the summary (title, severity, Actively exploited pill + KEV tag), the places count with "See the map", What to do, the review status, the review panel and the technical-details block (the vulnerability ID and its other aliases, KEV, CVSS, EPSS, source and check time, plus the order explanation from Story 5.1); decision history is on the History tab (not drawn, EXPERIENCE Open item 15) (FR8, FR12, FR13, UX-DR16).
3. **Given** the review panel **When** the analyst answers "Does this vulnerability impact us?" (No, not impacted → Not impacted; Yes → "What will we do?": Fix it → Fix planned; Reduce the risk → Mitigated; Accept the risk → Risk accepted), each option showing the status chip it produces, and fills "Why? (shown in the audit report)" where required (every status except Fix planned) **Then** Save and next ⌘↵ (lime, disabled at 0.45 until a question is answered) records the decision for All places (Story 5.3), updates the row's chip in place and selects the next issue in the current filter; Decide later moves on without recording; the hint reads "Saved with your name in the audit trail." **And** status can never be changed inline in a list — only in the review panel. **And** the panel has no scope control and no chip shows Mixed in this story; "Only this software" and "Mixed · N of M" arrive in Story 5.8 (UX-DR16, UX-DR39).
4. **Given** a save that fails **When** the API returns an error **Then** an inline error line in the panel names the problem ("Your decision wasn't saved: Armoury can't reach its database.") with Try again, announced with `role="alert"`; Save and next does not advance; the chosen options and "Why?" text stay filled in; no toast appears (UX-DR41).
5. **Given** the "Review" palette action and the Review buttons on Home, the Exposure inspector and Software **When** used **Then** they open the issue in Issues on its Review tab (decided 2026-11-07), and Home's lime "Review all N" opens Issues with the Review status filter set to Needs attention (Story 5.2), so Save and next walks only the issues that need attention (UX-DR6, UX-DR11, UX-DR22).
6. **Given** an auditor **When** they open an issue **Then** the summary, technical details and history show, and the review panel is absent (UX-DR31).

## Boundaries & Constraints

**Always:** Counts come from the server; the web app never sums rows. Every string is in the message catalogue, in British English with ’. A gated control is absent below `analyst`, never disabled. One lime action per view. A decision is sent only by the person's own Save and next or Try again. The reason goes to the server as typed.

**Never:** No scope control, no Mixed (5.8), no History or Exposure tab (5.5, 6.3), no Exposure inspector (6.3), no licence wording (7.4), no vendor claims (5.7). No toast, modal or drawer. No list query per keystroke. No new dependency, no migration, no change in `auth/`. No hand edit of generated code or `AGENTS.md`.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|---|---|---|---|
| Save | a complete answer, ⌘↵ (also from "Why?") or the button | one POST with `status`, `justification` (when typed) and `supersedes`; the row's chip changes in place; the next issue is selected, its title has the focus | N/A |
| Not answered | none, or "Yes" alone | Save and next disabled; ⌘↵ sends nothing | N/A |
| Reason missing | Not impacted, Mitigated or Risk accepted, "Why?" blank | nothing sent; the field says so and has the focus | N/A |
| Last row of a page | saved or skipped | the page is read again and its first issue not shown before is selected; with none, the next page; at the end of the list the panel stays | N/A |
| Save fails | 5xx, 401 or no answer | the panel stays with its values; "Your decision wasn’t saved: …" with Try again; database words when `/api/v1/readyz` gives 503 for the database | `role="alert"` |
| Issue gone | 404 | "… this issue is no longer open." | as above |
| Someone decided first | `supersedes` is not the current decision | API 409 `decision_changed`, nothing stored; the panel shows the new status and "Changed by Marta 5 min ago. Review again."; the next save supersedes it | `role="alert"`, no Try again |
| Same decision already stored | 409, and the current decision is this user's with the same status and reason (the first answer was lost) | counts as saved | N/A |
| Move during a save | row click, J, filter, another surface | happens after the save | dropped when the save fails |
| `supersedes` | absent; `null`; an ID; `"x"` or `7` | no check; "I saw none"; checked; 422 `invalid_decision` | nothing stored on 409 and 422 |

</frozen-after-approval>

## Code Map

Backend:
- `api/openapi.yaml` -- `TriageDecisionInput` (l. 2455) gains optional `supersedes` (`type: string`, `format: uuid`, `nullable: true`); `recordDecision` gains 409 (`decision_changed`); `FindingDetail` (l. 2826) gains required `checked_at` (date-time). Then `mise run gen:api` (Okteto; writes three generated places).
- `control-plane/src/triage/{api,mod,store}.rs` -- `FIELDS` and the 422 text name the new field; `New` carries `seen: Option<Option<Uuid>>`; `store::record` compares it after `hold_chain` with the first of `attached` and returns an enum (recorded, no issue, changed).
- `control-plane/src/posture/issues/{store,mod}.rs` -- `read_one` (not the list, DW-109) reads `min(ev.evaluated_at)` over the issue's places in scope from `scan.evaluations` in its snapshot; `detail` maps it with `posture::optional_time` or its like.
- `control-plane/tests/{decisions,decision_refusals,issue_detail}.rs`, `tests/blackbox/{decisions,enrichment_rows}.rs` -- helpers `one_issue`, `issue_id`, `Server::decide`, `stored`, `recorded`.

Web, reuse as is:
- `lib/issues/issues.ts` (`findingKey`, `loadFinding`, `needsAttentionKey`, `fixWords`, `abortable`), `lib/issues/filters.ts` (`issuesQuery`, `issuesKey`), `lib/design/{StatusChip,InlineError,Kbd,Pager}.svelte`, `lib/messages/home.ts` (`ageWords`, `pieces`), `lib/command/registry.ts` (`permits`, `useRegistry`, `registerActions`). `keymap.ts` already binds ⌘↵ to `review.save-next` (role `analyst`), also inside text fields.
- `lib/design/lime` guard and `routes/(app)/surfaces.test.ts` count one `bg-primary` per view and list each surface's controls by role.

Web, change:
- `routes/(app)/issues/+page.svelte` (313 lines) -- holds the URL state, the list query, `step`, the page turn (`trail.land`) and the detail. Move the walk out (Design Notes); keep the file under 300 lines.
- `lib/issues/IssueOverview.svelte` -- one tab for Home and Issues; `tab` prop. `lib/design/TechnicalDetails.svelte` -- the block; `order` comes from the detail read.
- `lib/envelope.ts` -- `ApiError.status` is enough to tell 401, 404 and 409 apart.
- `routes/(app)/{+page,OpenIssues}.svelte`, `routes/(app)/software/{+page,SoftwareTabs,SoftwareOverview}.svelte`.
- A database outage: `auth::session` fails closed, so the POST answers 401 after 10 s, not 500. So on 401, 5xx and no answer the panel asks the public `GET /api/v1/readyz`. `control-plane/src/health/mod.rs` answers `not_ready` for every cause: give `Error::DatabaseUnavailable` the code `database_unavailable` (contract, `tests/readiness.rs`), and keep `not_ready` for the others.
- Form fields: native radios styled as rings (`appearance-none`, 18px, `border-text-3`, checked `border-5 border-forest-ink`), option row and note field per DESIGN.md `review-option`, `review-note-field`. Opacity guard: only `disabled:opacity-45`.

## Tasks & Acceptance

**Execution:**
- [x] T1 `EXPERIENCE.md`, `architecture.md`, `epic-5-context.md` -- the rules of the walk, the conflict, the entry points and `checked_at` -- AC 1, 2, 3, 5.
- [x] T2 `api/openapi.yaml`, `mise run gen:api`, `src/triage/`, `src/posture/issues/`, `src/health/`, their tests; `enrichment_rows.rs` (DW-211) -- 409, `checked_at`, the database code -- AC 2, 3, 4.
- [x] T3 `web/src/lib/messages/review.ts`, `web/src/lib/issues/review.ts` + `review.test.ts` -- the words, the answers and the status each gives, the call, the failure words, the decided row -- AC 3, 4.
- [x] T4 `web/src/lib/issues/ReviewPanel.svelte`, `IssueOverview.svelte`, `TechnicalDetails.svelte` -- the panel, the Review tab's facts with See the map, who decided and why, the check time -- AC 2, 3, 4, 6.
- [x] T5 `web/src/routes/(app)/issues/{+page.svelte,walk.svelte.ts}`, `lib/issues/filters.ts` (`groupRows`) -- the held rows, the walk, moves that wait -- AC 3, 4.
- [x] T6 Home (Review, Review all N), Software Issues cell (Review), the ⌘K action `review.open` -- AC 5, 6.
- [x] T7 `web/e2e/issues.spec.ts` or a new `review.spec.ts` (stubbed answers, as `issues.spec.ts`), `home`, `software`, `surfaces` tests -- AC 2 to 6 and the matrix.

**Deferred work this story owns or touches:**
- DW-208 (owner: this story, medium): settled by `supersedes` and 409.
- DW-193 (owner: this story, medium): the pill, the tag and the block with its check time beside the panel.
- DW-211 (owner: this story, low): write the test's OSV snapshots and their finished passes so that the follower cannot start between two of them.
- DW-109 (Daniel, high): each save reads the list and the Needs attention entry again; record the times.
- DW-102, DW-136, DW-169, DW-177: touched, owners unchanged.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|---|---|---|---|
| 1 | manual: `EXPERIENCE.md` Issues → URL (Q5); `web/src/lib/issues/filters.test.ts` (`needs-attention`) | doc; web unit | passed |
| 2 | `issues-list.test.ts` "the Review tab …", "the panel stands between …"; `control-plane/tests/issue_detail.rs::the_check_time_is_that_of_the_place_checked_longest_ago` | web unit; served binary + test DB | passed |
| 3 | `review.test.ts` (answers, status, reason); `web/e2e/review.spec.ts` (save, chip in place, next, Decide later, page end); `decision_refusals.rs::a_decision_on_a_changed_issue_stores_nothing`, `decisions.rs::of_decisions_at_once_that_saw_none_only_the_first_is_stored` | web unit; e2e (stub); test DB | passed |
| 4 | `review.test.ts` (failure words); `review.spec.ts` (values stay, Try again, no advance, conflict) | web unit; e2e (stub) | passed |
| 5 | `needs-attention.test.ts`, `software-detail.test.ts`, `review.spec.ts` (palette, Review all N) | web unit; e2e (stub) | passed; the Exposure inspector is Story 6.3 |
| 6 | `surfaces.test.ts`, `issues-list.test.ts` (auditor) | web unit | passed; the History tab is Story 5.5 |

## Implementation Notes

- **Files.** `lib/issues/review.ts` has the answers, the call, the failure words and the cache writes (`showIssue`); `ReviewPanel.svelte` the form; `routes/(app)/issues/walk.svelte.ts` the walk; `save-gate.ts` the moves that wait for a save (split out to keep `walk` under 300 lines).
- **The decision that the reader saw** is taken at the first input, not at the save: a poll that brings another person's decision under a half-filled form then gives the 409 and its words.
- **A landing is dropped** when the reader answers, clicks a row or goes Back while the page turns or is read again, so no row is selected over that.
- **`readyz`** gives `database_unavailable` for the database only; its two test files expect that code when the message names the database.
- **`InlineError`** (shared) now wraps, because its Try again left the band at 320px.
- **`e2e/a11y.spec.ts`**: the keyboard sweep counts a radio group as one Tab stop, as browsers do; the arrow keys reach the other options.
- **Software's Review** looks for the first issue not reviewed yet among the issues that the cell shows (5), not over the whole software (`ponytail:` in `SoftwareOverview.svelte`).

## Spec Change Log

- 2026-12-24 -- Unattended: choices that the planning files left open, recorded in `EXPERIENCE.md` and `architecture.md`. (a) Open item 30 (DW-208): the second save stores nothing and says who changed the issue. (b) A saved row stays with its chip until the page is done. (c) A move during a save waits for it. (d) Home's Review opens with the Needs attention filter. (e) The Software Issues cell has one Review button. (f) "See the map" links to the Exposure URL as drawn; Exposure says "Nothing here yet." until Story 6.3. (g) The check time is the oldest of the issue's places.
- 2026-12-24 -- Unattended: the History tab comes with Story 5.5, whose AC lists it (EXPERIENCE, Story 5.2 decision). Until then the Review tab shows the decision that applies with its author, day and reason, also to an auditor. The Exposure inspector and its Review button come with Story 6.3.
- 2026-12-24 -- Unattended: risk `normal`. The story uses the existing role check and ledger function and changes neither.
- 2026-12-24 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). The spec is about 3,750 tokens, inside the 4,000-token target; no split.
- 2026-12-24 -- Linear: INF-61 is In Progress. Creating a task issue failed with the free issue limit; T1-T7 (`task:story:5:5.4:t1`..`t7`) are `pending` in the manifest for Reconcile.
- 2026-12-24 -- Build, dev deployment (`localhost:8080`, real data, 12,951 issues not reviewed yet): one Fix planned saved with ⌘↵ in the browser. The chip changed after 0.2 s and the next issue was selected; after 2.5 s the scope line, the summary (1,191 need attention, 12,950 not reviewed yet), the badge and Home agreed. A second client with `supersedes: null` got 409 `decision_changed`, with `"x"` 422, and one decision is stored. That decision (`01a2a8f5-b49a-74cb-9ecb-acee3296a726`, CVE-2026-111497) stays in the dev ledger.
- 2026-12-24 -- Build, DW-109: each save cost one POST (0.18 s), the list (2.2 s), the Needs attention entry (1.8 s) and the next issue's detail (1.0 s).
- 2026-12-24 -- Build, checks: `mise run check` passed; 16 filtered `test-db` tests passed (not the full step). `mise run e2e` as it is did not pass here: the link to the lab was slow (100 to 400 ms a request), so specs failed at their 5 s limit, `smoke` among them. With `web/build` served locally and `/api` proxied to the dev deployment, every spec passed; `a11y` needed a 40 s expect limit for the real reads. Run `mise run e2e` again on a normal link before the close.
- 2026-12-24 -- Unattended: `anthropic/claude-fable-5-2` was rate limited (429) in three tries over 35 minutes, so the four review layers ran on the session model, as the team policy says. The advisor failed for the same reason, so no other model has reviewed this story.
- 2026-12-24 -- Build review pass 1 (Review Triage Log): 21 rows patched, 6 rejected with evidence, none deferred. New rules in `EXPERIENCE.md`: the pager's Next on a reviewed page, the walk after an issue off the page, the words of "Fix it" without a known update, "Saving…". `keepPage`, `nextPage` and `previousPage` moved from `Pager.svelte` to `lib/design/pager.ts`. `okteto.yaml` now runs `review.spec.ts` in CI. The patches had no second review pass.
- 2026-12-24 -- Verification on the review patches: 26 of 26 database tests passed (decisions, issues, readiness, roles; not the full `check:test-db`, DW-169). `mise run e2e` from the workstation, before the patches: **red**, 48 passed, 7 failed, 21 did not run (DW-102). With the browser inside the cluster against the dev deployment, on the patches: 76 passed, 1 failed, 3 did not run. The failure was a fault of the new test (its filter dropped the decided row); after the fix all 12 tests of `review.spec.ts` passed there. So each of the 80 tests passed, but not in one run. The close stage must run `mise run e2e`.
- 2026-12-24 -- Verification, final patch: `MISE_SHELLCHECK_VERSION=0.12.0 mise run check`: all steps passed (DW-136). Two runs before it failed: `review.spec.ts` was above 500 lines (split into `review-server.ts`), and a `cargo fmt --all` had changed generated code (generated again). `/api/v1/readyz` answers `ready`, and the served `index.html` equals `web/build`.
- 2026-12-24 -- For Daniel: the implementation subagent printed the workstation's kubeconfig, so an OIDC client secret is in a local session file (DW-212). Change that secret.
- 2026-12-24 -- Linear: INF-61 is In Review, with its note. Build ends: spec `done`, sprint status `review`; the loop runs the close stage next (no push). The session stops its `mise run dev`, so the close stage must start it.
- 2026-12-24 (close) -- `localhost:8080` did not answer at the start, because the Build session had stopped `mise run dev`. Unattended: the agent started it, as the Build record asks. `/api/v1/readyz` then answered `{"status":"ready","schema_version":34}` (DW-207). One SHA-256 over `control-plane/src`, `control-plane/migrations`, `web/build` and the Cargo files was equal in the Pod and on the workstation, before the e2e runs.
- 2026-12-24 (close) -- `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` on the final patch: `check: all steps passed`.
- 2026-12-24 (close) -- `mise run e2e` from the workstation: **red**, 55 passed, 9 failed, 16 did not run (DW-102: eight 5 s limits and one 30 s sign-in hook on a slow link). The 12 tests of `review.spec.ts` passed in it. So there is **no green `mise run e2e` from the workstation** on the final patch.
- 2026-12-24 (close) -- Unattended: as at the closes of Stories 5.1 to 5.3, the e2e result of record is a browser inside the cluster against the same dev deployment (`okteto test` with a temporary manifest and a copy of `web/` outside the repository). 80 of 80 passed (8.2 min). No test, limit or deployment changed.
- 2026-12-24 (close) -- `develop` pushed one time, forward from `5fd137ae` to `8eb0b433`; the push gate passed (`check:test-tasks` 134 of 134).
- 2026-12-24 (close) -- CI run 51664857598 (https://github.com/Infantry-Cloud/Armoury/actions/runs/51664857598) on `8eb0b433`, attempt 1, read through the GitHub Actions MCP: `fast`, `codeql`, `cluster` (`check:test-db` 324 of 324; VAL-7 in 305 s), `e2e` (83, 1, 3) and `ci-gate` success (21:19:53Z). The `build` run 51664857345 passed too.
- 2026-12-24 (close) -- Story closed: sprint status `done`. Review: the Build review layers (pass 1); the story is not high risk. DW-193, DW-208 and DW-211 are `resolved`, so this story owns no open entry. DW-109 and DW-212 (Daniel, both high), DW-102, DW-124, DW-136, DW-169, DW-177 and DW-207 keep their owners.
- 2026-12-24 (close) -- Linear: INF-61 is Done, with its activity note. T1-T7 stay `pending` for Reconcile (free issue limit). The epic INF-17 stays In Progress.
- 2026-12-24 (close) -- Daniel asked during this stage to change the label "Issues" to "Findings". It is not part of this story: it has its own change and its own record, `_bmad-output/planning-artifacts/sprint-change-proposal-2026-12-24-findings-label.md`. This spec keeps the old word.

## Review Triage Log

Review pass 1 (2026-12-24), four layers over the diff from `e027b069` to `@`: Blind Hunter (B1-B15), Edge Case Hunter (E1-E8), Verification Gap (V1-V6), Acceptance Auditor (A1-A5). `anthropic/claude-fable-5-2` answered 429 (rate limit) in three tries over 35 minutes, so the layers ran on the session model, as the team policy says. The step-03 subagent cannot be continued, so the session made the patches itself.

| ID | Finding | Verdict | Evidence | Route |
|---|---|---|---|---|
| B1, E1 | After reviews on a page, the pager's Next skips issues that were never shown | high | `next_cursor` is that of the page read again, whose last rows are not on the screen | patch: Next on a reviewed page reads the page again, as `J` does |
| B2 | The pager says "26–25 of 25" on a reviewed last page | medium | the pager counted the new answer, the list shows the held rows | patch: the pager counts the held page |
| B3, E4 | A POST that never ends blocks every move | medium | the gate opens only when the save settles, and the call had no limit | patch: 30 s; a second try is safe |
| B4 | A running save has no visible sign | medium | only `aria-busy` changed while moves wait | patch: "Saving…" |
| B5 | The radios change while the save runs, and the change is lost | medium | only the text field was read-only | patch: the answers stay as sent |
| B6 | A 404 on a refetch of an issue off the page drops the half-written review | low | the issue is closed then, and a save would give 404 | reject |
| B7, A2 | From Software, Save and next goes to the first issue of the fleet | medium | the link had every status, and an issue off the page has no place in the list | patch: the link has the Not reviewed yet filter for such an issue; the rule for an issue off the page is in EXPERIENCE, with a test |
| B8 | Try again shows for a 404 and a 422 | low | true; AC 4 and the matrix ask for Try again on a failed save | reject |
| B9 | After a 404 or a lost answer the lists stay old | medium | only a conflict asked for them again | patch |
| B10, E5, V6 | A search typed during a save that fails stays in the field without effect | low | true; Enter applies it, as the search compares with the active filter. It needs a search in the second of a save that then fails | reject |
| B11 | `J` and `K` do nothing on a radio button | medium | `isEditable` matched each `input`; EXPERIENCE excludes text fields only | patch, with a test |
| B12 | The limit of 4,000 characters shows only after the save | low | the server names it and the text stays; `maxlength` would cut a paste without a word | reject |
| B13 | "Fix it" reads "Not known." or "Will not be fixed." | medium | many issues have no fix | patch: own words, in EXPERIENCE |
| B14, V2 | No test sends decisions with the same `supersedes` at once | medium | pre-verified | patch: one 201 and three 409 |
| B15 | The readiness tests derive the code from the message | low | each test also asserts its message, so a wrong code fails in each scenario | reject |
| E2, A1 | On `/issues` the first answer navigates, and in an outage that leads to the sign-in page | high | the root loader reads `/api/v1/me`, which gives 401 without the database | patch: the issue is named without a navigation; a test with `/me` at 401 |
| E3 | The naming navigation can replace the advance | medium | `beforeNavigate` runs after the gate starts | patch (E2) |
| E6 | ⌘K Review does nothing below 1024px while the list shows | medium | the panel is hidden there | patch: it opens the detail, with a test |
| E7 | A landing goes on when the reader comes back to the first filters | low | true; one line | patch |
| E8 | A save that ends after signing out navigates | low | signing out does not wait | patch |
| V1 | No test shows that `supersedes` is what the reader saw at the first answer | medium | pre-verified | patch: the conflict test reads the list again before the save, and the stub answers 409 by itself |
| V3 | No test goes Back during a save | medium | pre-verified | patch |
| V4 | No test acts while the next page loads | medium | pre-verified | patch |
| V5, A3 | No test reaches page 2 after a reviewed page with no new row | medium | pre-verified | patch |
| A4 | No test reads the chips of the second question | low | true | patch |
| A5 | The AC table says "passed" for AC 5 and AC 6 without the parts of other stories | low | the parts are in the Change Log | reject as a finding; the table names them now |
| S1 | Found by the session: `okteto.yaml` lists the CI specs by name, without `review.spec.ts` | high | CI would never run it | patch |

## Design Notes

**The walk (`walk.svelte.ts`).** It owns `place` (the trail and `land`) and `held`: the rows and the total of the page, taken when the person first answers a question or saves. While `held` belongs to the shown page, the rows are the held ones, each replaced by the fresh row of the same ID when the last answer has it; so polls and refetches move nothing. A first answer also puts the issue in the URL when the URL names none, so a poll cannot swap the issue under the form.
- After a save: set the decided row in `held` and in the cached list and detail entries, then invalidate the list and `needsAttentionKey`. Do not wait for them.
- `step(1)` past the last row with `held` set: `land = 'beyond'`. When the list is not fetching any more, select the first row that `held` does not have and drop `held`; with none, turn the page by `next_cursor` as today; with no next page, stay.
- `groupRows` gets the rows and the IDs that are still in the answer: "N more" counts only rows that still match, and a group with a row always shows. `IssueEmpty` can stand above held rows.
- Position: the index in the held rows, of the held total.

**A move during a save.** `go()` and `beforeNavigate` store the last move and run it after the save in place of the advance.

**The panel** is keyed by the issue ID, owns its answers and the mutation, and registers `review.save-next` and `review.open` while it exists, so both are absent for an auditor. After an advance the overview scrolls to its top and its `h2` (`tabindex="-1"`) takes the focus, so `J` and `K` still work.

## Verification

**Commands:**
- `mise run check` (`MISE_SHELLCHECK_VERSION=0.12.0`, DW-136) -- expected: all steps passed.
- `decision*` and `issue_detail` on a test Pod (`mise run check:test-db`, or `cargo nextest` with a filter as Story 5.3 did) -- expected: passed.
- `mise run e2e` (or the changed specs) against `mise run dev` -- expected: passed.
- On the dev deployment: save one decision in the browser on a real issue -- expected: the chip, the counts, Home and the badge agree; a second client with the old `supersedes` gets 409.

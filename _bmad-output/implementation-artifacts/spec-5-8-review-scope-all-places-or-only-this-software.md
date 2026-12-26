---
title: 'Story 5.8: Review scope — all places or only this software'
type: 'feature'
created: '2026-12-26'
status: 'done'
route: 'dispatch'
risk: 'normal'
baseline_commit: 'c06f3defefc48be95b78765c3811787b26f0a882'
review_loop_iteration: 0
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/web/README.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Every review decision covers all places of a finding. An analyst cannot say that one piece of software is different, for example that it does not use the vulnerable code.

**Approach:** A decision gets a scope: All N places (the default) or Only this software. The software's own decision overrides the finding-wide one for that software and survives later All places decisions. The findings API, the counts, the filters and the VEX export use the effective status of each place, and the chip reads Mixed when places differ. The rules are in `architecture.md` "Triage decisions → Scope"; the screens are in `EXPERIENCE.md` "Findings → Review scope". Both were decided in this plan.

## Acceptance Criteria (from epics.md, Story 5.8)

1. **Given** the decision API from Story 5.3, where every decision covers All places **When** an analyst records a decision **Then** they can choose **Only this software** (scope `artifact`: one piece of software, pre-filled when Review was opened from it) instead of the default **All N places** (D6, Story 5.3: this vulnerability or licence in this package version, across every piece of software that has it, including software found later) **And** the decision is stored and appended to the ledger exactly as in Story 5.3.
2. **Given** a fleet-wide decision and a per-artifact decision on the same finding **When** the current status is computed **Then** the per-artifact decision overrides the fleet-wide one for that artifact, and superseding an All-places decision leaves per-software decisions in place, and the panel says how many keep theirs ("2 places keep their own status"; decided, ARCH38; EXPERIENCE Open item 9 resolved).
3. **Given** the review panel from Story 5.4 **When** it opens on a finding **Then** it shows the decision that applies now and its source in plain words (for example "All places — Priya, 3 Nov" or "Only this software — differs from the other places"; copy to confirm with UX) (UX-DR16) **And** the scope segmented control above the questions offers "All N places" (default) and "Only this software" (which reveals a select of the places), with the number of places the choice changes now; a failed save keeps the chosen scope with the other answers (UX-DR41) **And** the findings API and VEX export (Story 5.6) use the resulting current status per place; the row's chip shows that status, or "Mixed · N of M" when N > 0 (finding-wide status = the latest All places decision, or Not reviewed yet when there is none; N = places whose own per-software decision differs from it; M = the place count; accessible name "Mixed: 3 of 14 places have a different status"; when N equals M the chip reads "Mixed" with no count, accessible name "All M places have their own status"); a finding stays Not reviewed yet and in Needs attention while any place is Not reviewed yet (UX-DR38, UX-DR39, ARCH38).

## Boundaries & Constraints

**Always:** `architecture.md` "Scope" is the contract. The server computes every count, `mixed` and the state after a save. Decisions stay insert-only, one row with one ledger entry in one transaction under the chain lock. A finding stays Not reviewed yet, and in Needs attention, while any place is Not reviewed yet.

**Never:** No stored status, no `mixed` column. No edit or delete of a decision, and no way to remove a software's own decision (a new one replaces it). No decision for several chosen places, for a repository or for later versions of one piece of software. No inline status change in a list. No change of the ranking, the trend, the vendor claims or the role rules.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|---|---|---|---|
| Own decision | 3 places, All = `accepted`, then software 2 = `not_affected` | Group `accepted`, `mixed` 1, `own_decisions` 1; it matches the filters `accepted` and `not_affected`; VEX states each | N/A |
| Later All places | then All = `fix_planned` | Software 2 stays `not_affected`; the entry supersedes the first All decision, not the own one | N/A |
| Own first | No All decision, software 1 = `mitigated` | Group `untriaged`, `mixed` 1, still Needs attention; matches `untriaged` and `mitigated` | N/A |
| Every place its own | each place has a decision, no All | `mixed` = places; no place Not reviewed yet, so no Needs attention; chip "Mixed" without a count | N/A |
| Same status | own = the finding-wide status | `mixed` 0, `own_decisions` 1; the chip is the status | N/A |
| Own again | second decision for the same software | Supersedes its first one only | N/A |
| Found later | new software gets the finding | The finding-wide status, or `untriaged` | N/A |
| Key ID changes, finding comes back | as in Story 5.3 | The own decision stays with its software | N/A |
| Software goes | removed, or resolved there | It counts nowhere; its decision stays in History | N/A |
| Bad scope | `artifact` without `artifact_id`; `artifact_id` with `all_places` or without a scope; not a UUID | Nothing stored | 422 `invalid_decision` |
| Not a place | software without the finding, or gone while the save waits | Nothing stored | 422 `invalid_decision`, "This software does not have the finding now." |
| Someone decided first | another decision in the same scope; another scope | 409, nothing stored; stored | 409 `decision_changed` |
| `artifact_id` filter | list of software 2 | `artifact_status`; status filter and `matching` by that status | N/A |
| Failed save | any | Scope, software, answers and "Why?" stay | inline error |

</frozen-after-approval>

## Code Map

Server (`control-plane/src/`):

- `migrations/0037_decision_scope.sql`: `triage.decisions.artifact_id uuid REFERENCES inventory.artifacts` (no code deletes an artifact), `scope IN ('all_places', 'artifact')`, `(scope = 'artifact') = (artifact_id IS NOT NULL)`; the same column in `decisions_history` (pattern: `0025`). Existing rows are `all_places` and do not change. Grants are for the whole table.
- `triage/store.rs`: `decided()` gives one row for each issue key and `artifact_id` (NULL = finding-wide); a shared join gives `wide` and `own` for a place, used by `posture/issues/store.rs` `listed()` and `triage/vex/store.rs` (join `triage.decisions` on `coalesce(own, wide)`; `named` needs distinct keys). `current()` takes `all_places` only. `attached()` and `subjects()` keep every scope. `record()`: `supersedes` within the scope, the place check under the lock, the software in the payload. New `triage/places.rs`: the places of an issue with own and effective status, and the fold that a save answers. Keep files under 300 lines.
- `triage/mod.rs` `New`, `triage/api.rs` `FIELDS` and its messages; the new read `listFindingPlaces` is a generated route.
- `posture/issues/{store,counts,row,mod}.rs`: `mixed`, `own_decisions`, `artifact_status`, `decided`. With `artifact_id`, `STATUS` and the `matching` statuses read `artifact_status`; the fleet counts never do.
- `evidence/trail/{store,mod}.rs`: `AuditDecision.software` from the payload. Every read that names a place uses `a.repository` and `coalesce(a.version, lowest tag)`.
- `api/openapi.yaml`, then `mise run gen:api`. `FindingDetail.decisions` holds both scopes, so its description changes. Item 127: write "finding group" for "issue" there and in the chart README.

Tests: `tests/decisions.rs`, `decision_attachment.rs`, `decision_refusals.rs` (its `scope: artifact` rows change meaning), `vex_export.rs`, `issue_filters.rs`; helpers in `tests/blackbox/decisions.rs` (`decided` unwraps the new answer). New files go in `tests/database.rs`. `roles.rs` for the new read.

Web (`web/src/`):

- `lib/design/StatusChip.svelte` (Layers icon, visible text and a hidden accessible name), `lib/issues/IssueRow.svelte`, `IssueOverview.svelte` (facts), new `lib/issues/OwnDecisions.svelte`.
- `lib/issues/ReviewPanel.svelte`, new `ReviewScope.svelte` (control, select, two lines), `review.ts` (`saveDecision`, `decided`, `isOwn`, 409 for each scope), new `places.ts` (the call and its key). The panel sends `supersedes` of the chosen scope as the reader saw it. `lib/design/Segmented.svelte`; the select as in `IssueFilters.svelte`.
- `software=` in `issuesQuery` and `findings/+page.ts`; `software/{IssueRows,SoftwareOverview,SoftwareTabs}.svelte`; `walk.svelte.ts` drops it when it moves to another finding.
- `lib/issues/vex.ts` `reviewedCount` goes; the blocks read `page.counts.decided` and `page.matching.decided` (item 143). Words in `lib/messages/{review,catalogue,trail}.ts`; `lib/trail/TrailRows.svelte`, `EntryDetail.svelte`.
- `web/e2e/review-server.ts` (scoped decisions, places), `review.spec.ts`.

## Tasks & Acceptance

**Execution:**

- [x] T1 `architecture.md`, `EXPERIENCE.md` -- the scope rules, the panel, Open item 17 (done in the plan).
- [x] T2 `api/openapi.yaml`, `mise run gen:api`, `charts/armoury/README.md`, `values.yaml` -- the contract, and "finding group" (item 127).
- [x] T3 `control-plane/migrations/0037_decision_scope.sql` -- the column and the checks.
- [x] T4 `control-plane/src/triage/`, `evidence/trail/` -- record, places, VEX, the name in the trail.
- [x] T5 `control-plane/src/posture/issues/` -- mixed, effective statuses, counts.
- [x] T6 `control-plane/tests/` -- every row of the matrix on the served binary; new `decision_scope.rs`; a Mixed issue in `issue_filters.rs` (item 105).
- [x] T7 `web/src/` -- chip, facts, scope control, save, Software, words, unit tests.
- [x] T8 `web/e2e/` -- both scopes, a failed save, pre-filled software, the Mixed chip, axe and reflow.
- [x] T9 `AGENTS.md` layout.

## AC-to-test

| AC | Planned test | Level | Result |
|---|---|---|---|
| 1 | `decision_scope.rs` (stored, ledger entry, supersedes), `decision_refusals.rs`; `review.test.ts` (what a save sends); `review-scope.spec.ts` (choose, pre-filled) | DB, web, e2e | pass |
| 2 | `decision_scope.rs` (override, later All places); `review-scope.test.ts` ("2 places keep their own status") | DB, web | pass |
| 3 | `decision_scope.rs`, `issue_filters.rs` (mixed, filters, counts, Needs attention), `vex_export.rs` (status of each place); `review-scope.test.ts`, `status-chip.test.ts` (words, accessible names); `review-scope.spec.ts` (failed save keeps the scope), `review.spec.ts` (axe, reflow) | DB, web, e2e | pass |

**Open Portfolio items:** 143 and 127 are resolved here. 105: the Mixed part is done here, then it moves to Story 7.4 (licence rows). On touched files and not changed: 52 (finding reads, Daniel).

## Implementation Notes

- Migration `0037_decision_scope.sql` is written and checked; do not edit it again. The Build session applied it to the dev database with `mise run dev:migrate`.
- `triage/record.rs` is new: the write moved out of `store.rs`, which passed 300 lines. The scope e2e tests are in `review-scope.spec.ts`, because `review.spec.ts` passed 500.
- The panel resets to All places after a save at the end of the list. After a `decision_changed` for one piece of software it reads the finding and its places again.
- Join cost, measured once on a test database with 3,000 pieces of software, 40,000 findings and 3,000 decisions: the counts take 0.47 s and the first page 0.51 s, with hash joins.

## Spec Change Log

- 2026-12-26 -- Unattended: `supersedes` and its check stay in one scope. An own decision overrides the finding-wide one and does not supersede it.
- 2026-12-26 -- Unattended: Only this software means one artifact (digest or package version); a later version has the finding-wide status.
- 2026-12-26 -- Unattended: with `artifact_id`, the status filter, its counts and the Software rows read the status at that software (closes item 143 without overlapping counts).
- 2026-12-26 -- Unattended: a save answers with the finding's state after it, so the Mixed chip never comes from a rule in the web app.
- 2026-12-26 -- Unattended: the layout and the words of the scope control and of "the decision that applies now" are decided in `EXPERIENCE.md`; Daniel confirms.
- 2026-12-26 -- Unattended: risk `normal`. The story uses the existing role check and ledger append and changes neither.
- 2026-12-26 -- Unattended: `epic-5-context.md` is used as it is; the newer planning changes are those of Stories 5.5 to 5.7 and this plan.
- 2026-12-26 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"), Portfolio request 21, answered by the loop. The spec is about 3,400 tokens, inside the target.
- 2026-12-26 -- Build: for software without its own decision, the panel shows the All places decision, because that one applies there (AC 3). The plan said "No decision yet."; `EXPERIENCE.md` is corrected.
- 2026-12-26 -- Build review pass 1 (Review Triage Log): 21 rows, of which 17 patched and 1 deferred (Portfolio item 160).
- 2026-12-26 -- Dev deployment (`localhost:8080`, schema 37), on a finding of the real fleet in 6 places (CVE-2021-22924 in curl 7.69.1-r1), as planned under "Manual checks": the own decision from a `software=` link gives "Mixed · 1 of 6", `decided` goes from 2 to 3 and `reviewed` stays; a later All places decision leaves it; the list and the VEX file of that software say `not_affected` and those of another one `accepted`; software without the finding gives 422; History names the software; the chain is intact. Light at 1440px, Dark at 1440px and 900px. The two decisions stay in that database.
- 2026-12-26 -- Database tests on the patched code: 145 of 145 (decisions, scope, findings, VEX, vendor VEX, trail, evidence, roles, grants, migrations, enrichment, OSV, software). The full `check:test-db` did not run to its end: 30 of 355 tests took about 12 min on the busy workstation, so it was stopped with no failure. CI runs all of them.
- 2026-12-26 -- `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` on the final code: all steps passed (DW-136; 526 Rust and 822 Vitest tests).
- 2026-12-26 -- `mise run e2e` on the final code: not green. 111 passed, 1 failed and 2 did not run. `software.spec.ts:304` did not find the Software detail in 5 s at a load of about 16 on the workstation. Run again alone, `software.spec.ts` passed 8 of 8, the two others among them. The close stage runs the full `e2e` again.
- 2026-12-26 -- The advisor call before the end failed (rate limit), so it gave no advice.
- 2026-12-26 -- Portfolio: items 127 and 143 resolved; item 105 moved to Story 7.4 with only its licence rows open.
- 2026-12-26 -- Build ends: spec `done`, Portfolio `review`. `mise run dev` ends with this session, so the close stage must start it. No push.
- 2026-12-26 -- Close stage (unattended run). `localhost:8080` answered 200 at the start through a `kubectl port-forward` of another terminal, but the server of the Build session stopped at 09:17:36. This stage started `mise run dev`, as the Build record asks.
- 2026-12-26 -- Close stage, patch `0958dfe5`: `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` passed (DW-136; 526 Rust and 822 Vitest tests). `/api/v1/readyz` answered 200 (schema 37), and the 1,051 source, contract, migration and web files in the Pod equal the workstation's (SHA-256). `mise run e2e`: 114 of 114 in 16.1 min.
- 2026-12-26 -- Unattended: the close stage ended the dev container with `okteto down` before each push, as at the Story 5.7 close. `develop` was pushed to `0958dfe5`.
- 2026-12-26 -- CI run https://github.com/Infantry-Cloud/Armoury/actions/runs/51931565024 on `0958dfe5`: `ci-gate` red. `fast`, `codeql` and `cluster` passed (355 of 355 database tests, VAL-7), and so did the 117 smoke tests of `e2e`. The durability spec (VAL-10) got 429 at its sign-in: the smoke run had made 20 sign-in attempts in 10 minutes, the limit of one address for 15 minutes, and `review-scope.spec.ts` had added one of them. A defect of this story's tests, not of the product, and a rerun would not fix it.
- 2026-12-26 -- Unattended: the spec files that open a page as the bootstrap admin share one session for each worker (`web/e2e/session.ts`, change `uvltsmtv`). No assertion and no limit changed. The local `e2e` run now makes 10 attempts.
- 2026-12-26 -- The next `mise run e2e` gave 104 passed, 1 failed and 9 not run: the first hook of `a11y.spec.ts` passed its 30 s limit, because one `kubectl` call took 6 to 9 s. The hook now has the 120 s that the hooks of `evidence.spec.ts` and `focus.spec.ts` have.
- 2026-12-26 -- Final patch `3c907d04` (tested as `fce7711e`, only its description changed): `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` passed (526 Rust and 822 Vitest tests), the 1,051 files in the Pod equal the workstation's, and `mise run e2e` gave 114 of 114 in 13.2 min. Unattended: a second push of `develop` (`jj-vcs.md` "Story close", step 5).
- 2026-12-26 -- CI run https://github.com/Infantry-Cloud/Armoury/actions/runs/51943315301 on `3c907d04`: `ci-gate` green. `fast` and `codeql` passed; `cluster`: 355 of 355 database tests and VAL-7; `e2e`: 117, durability 1, air-gap 3. The story owns no open Portfolio item (127 and 143 resolved, 105 with Story 7.4, 160 with its files as the owner). Story closed in Portfolio.
- 2026-12-26 -- Trace stage (Epic 5). Unattended: `anthropic/claude-fable-5-2` was rate limited (429), so the reviewers of the trace ran on the session model, as the team policy says. The advisor failed for the same reason.
- 2026-12-26 -- Trace stage. Unattended: the agent started `mise run dev`, because `localhost:8080` did not answer, and ended it with `okteto down` before the push. `/api/v1/readyz` answered 200 (schema 37), 935 files in the Pod equal the workstation's, and `mise run e2e` gave 114 of 114.
- 2026-12-26 -- Trace stage. Unattended: Story 5.6 AC 4 is PARTIAL and the Epic 5 gate is FAIL (Portfolio decision 132). One registry behind two connections, with an own decision for one copy, gives two statuses for one product in the OpenVEX file (item 163). The two reviewers differed; the stricter rating was taken. Items 164 and 165 hold the two P1 gaps. `main` gets no commands.
- 2026-12-26 -- Trace stage: `develop` pushed one time to `cdf56e83` (documents only). CI run https://github.com/Infantry-Cloud/Armoury/actions/runs/51958965103, attempt 1: `ci-gate` red, because one audit trail test lost a race (Portfolio item 166). Unattended: no rerun, no second push and no test change; `epic_end` stays `pending` (request 23).
- 2026-12-26 -- Trace stage, second run. Unattended: the recommended option of request 23 was taken: items 163, 164 and 166 are fixed in one change (`pwuwutyy`, Change Log of Story 5.6), and the affected criteria were rated again. The gate is PASS (P0 17 of 17, P1 18 of 19). Item 165 stays open for Daniel.

## Review Triage Log

Pass 1, 2026-12-26: four layers on `anthropic/claude-fable-5-2`, over the diff from `c06f3defefc4` without generated code and planning files. The implementation subagent could not be continued, so the Build session applied the patches.

| Finding | Claim | Verdict | Evidence and route |
|---|---|---|---|
| Blind 1, Auditor 1 | `okteto.yaml` does not name `review-scope.spec.ts`, so CI never runs it and `check:test-tasks` fails | high | real. Patched; `mise-tasks/ci/e2e.test.mjs` passes |
| Blind 2 | `needs-attention.test.ts` has 500 lines, the limit | low | rejected: the check passes, and the next change there splits it |
| Blind 3 | Four files pass 300 lines | low | rejected: guidance below 500; a split would only follow a line count |
| Blind 4 | `decided()` joins every place with every own decision of a finding | medium | real: places x decisions rows. Patched: each alias list of an issue joins once. On the dev data with 3,000 decisions 141 ms in place of 386 ms, with 2 decisions 31 ms in place of 3 ms |
| Blind 5 | The Audit trail tab of a piece of software does not list the own decision about it | low | real, and outside the ACs: the tab reads the subject `artifact:<id>` (Story 5.5). Deferred: Portfolio item 160 |
| Blind 6, Auditor 2 | No test shows that the list lets an own decision override an All places one | medium | real. Patched in `decision_scope.rs` (both status filters, counts, `artifact_status`) |
| Blind 7, Gap 5 | The checks of migration 0037 and the history column have no test | low | real. Patched in `decision_scope.rs` |
| Blind 8, Gap 4, Auditor 4 | `EntryDetail` names the software without a test, and a long name can overflow | low | real. Patched |
| Blind 9 | The name with its version is joined in a third place | low | real. Patched: `places.ts` uses `title()`; `trail.ts` keeps its own, because `software.ts` imports it |
| Blind 10 | An artifact without a version or tag shows its short digest in Software and not in the select | low | rejected: the words of a place are those of `first_place` since Story 2.10, and two equal names show their fingerprint |
| Blind 11 | `counts.rs` repeats the placeholder `$2` | low | real. Patched: the function is beside the filters in `store.rs` |
| Blind 12, Edge 2 | `supersedes` can come from places that are read again | medium | real: a false "Changed by" your own name. Patched: Save waits while they are read |
| Blind 13 | "It differs from the other places." can be false | medium | real when each place has its own decision. Patched: "It differs from the status for all places." |
| Blind 14 | The layout lines of `AGENTS.md` are too long | low | real. Patched |
| Edge 1 | Save during the first read of the places asks for software that is already chosen | low | real. Patched with Edge 2 |
| Edge 3 | The reads after a 409 have no time limit, and moves wait for them | medium | real. Patched: 30 s, as for the save |
| Edge 4 | "Only this software" stands over an empty list until the places are read | low | real. Patched: "Loading…" |
| Gap 1, Auditor 3 | No test shows the status of the software on its rows | medium | real. Patched in `IssueRows.test.ts` |
| Gap 2 | No test for places that cannot be read | medium | real. Patched in `review-scope.spec.ts` |
| Gap 3 | No test shows that the places are read again after a save | medium | real. Patched in `review.test.ts` |
| Gap 6 | `evidence.spec.ts` expects the old words of the VEX block | medium | real. Patched |

## Design Notes

```text
place status = own decision of the software, else the All places decision, else untriaged
mixed        = count(own status <> finding-wide status)
filter/status = any place has it;  with artifact_id = that software has it
All places changes now = places - own_decisions;  Only this software = 1
```

Contract names:

```text
TriageDecisionInput    + artifact_id?
TriageDecision         + artifact_id?, software? (FindingPlace: the name and version now)
RecordedDecision (201) { decision: TriageDecision,
                         finding: { triage_status, places, mixed, own_decisions, reviewed } }
FindingGroup           + mixed, own_decisions, artifact_status? (only with the artifact_id filter)
FindingPlaceReview     { artifact_id, name, version?, digest, triage_status, decision? (its own) }
FindingCounts, MatchingCounts + decided;   AuditDecision + software? (its name and version as recorded)
```

The web app derives only `needs_attention` after a save: as before the save and not `reviewed`. After a 409 it reads the finding and, for Only this software, its places again. The other sessions of the same person are no other person: a second try after a lost answer counts as saved in both scopes (`isOwn`).

A finding with a decision at one place only has a VEX statement but is not `reviewed`, so the VEX block needs `decided`.

## Verification

**Commands:**

- `mise run gen:api`, `mise run check:rust`, `mise run check:web`, `mise run check:lob` -- expected: pass.
- `mise run check:test-db` with the decision, finding, VEX, trail, role, grant and migration tests -- expected: pass.
- `mise run dev:migrate`, `mise run check`, `mise run e2e` -- expected: pass.

**Manual checks:**

- On `localhost:8080`, Light and Dark, 1440px and 900px: an own decision from Software, the Mixed chip, an All places decision that leaves it, the VEX file and the audit trail.

**Who runs what:** the implementer does T2 to T9 and proves them with the first two command lines (a part of the database tests: `cargo nextest` takes the filter, see `mise-tasks/check/test-db`). `mise run dev` runs for the Build session: use it to look, never stop it or start a second one. The Build session owns `dev:migrate`, the full `e2e` run, `mise run check`, the manual checks and Portfolio. Use jj read-only, never git. Once migration 0037 is written and checked, tell so in the report and do not edit it again.

---
title: 'Story 5.9: The interface says "Finding"'
type: 'feature'
created: '2026-12-24'
status: 'ready-for-dev'
route: 'dispatch'
risk: 'normal'
review_loop_iteration: 0
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/web/README.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Armoury says "Issue" where the PRD, the API and Infra say "Finding". A person who uses both products must translate.

**Approach:** Keep the unreviewed draft of this story (jj change `mxwymtvv`, an ancestor of `@`), close its gaps, and review the full product range from its parent `okzryvvv` (`582d644eedd2`). Source: `sprint-change-proposal-2026-12-24.md`, approved by Daniel on 2026-12-24 (Portfolio decision 71).

## Acceptance Criteria (from epics.md, Story 5.9)

1. **Given** any page, in both themes, for each role **When** it renders **Then** the sidebar, page title, summary, filters, tabs, group and empty sentences, buttons, ⌘K palette, keyboard map, announcements and accessible names say "Finding" or "Findings" and never "Issue" for this thing; sentences use lower case ("3 findings") (UX-DR33, UX-DR47) **And** the sentences that the server writes for the screen say the same (caveats, order explanation, refusals) **And** "GitHub issue", the verb in "issues their tokens" and the OIDC "issuer" do not change.
2. **Given** the same data before and after the change **When** Home, Findings and Software render **Then** the rows, numbers, filters, order, groups and review flow are the same (UX-DR11, UX-DR16, UX-DR39).
3. **Given** an old link to `/issues` with any query **When** a signed-in person opens it **Then** the browser shows `/findings` with the same query, and Back does not return to `/issues` **And** the parameters keep their names (`review`, `type`, `q`, `group`, `issue`, and `tab=issues` in Software).
4. **Given** single-key shortcuts are on **When** the person presses `g` and then `f` **Then** Findings opens, and the nav letters and the keyboard map show `f` **And** `g` and then `i` does nothing (UX-DR7).
5. **Given** the glossary in the app, in EXPERIENCE.md and in the PRD **When** a person reads "Finding" **Then** it says: one vulnerability or licence in one package version, across all its places; the API calls this row a finding group, and there a finding is one match in one place.
6. **Given** the message catalogue **When** a string uses "Issue" or "Issues" as a label **Then** the copy test fails; it reads every catalogue file, including `policy.ts` and `review.ts`.
7. **Given** the API contract and the database **When** this story is done **Then** `api/openapi.yaml`, the generated code and the migrations are unchanged.

## Boundaries & Constraints

**Always:** Only words, one address and one key letter change. Sentences use lower case ("3 findings"). A count for each place says "places", never "findings". The copy test names each exception word for word.

**Never:** No rename of internal code (`lib/issues`, `Issue*.svelte`, `data-issue-*`, message keys, `row-y-issues`), of API fields, codes, URL parameters or `tab=issues`. No change to `api/openapi.yaml`, generated code or migrations. No change to look, focus or underlines (Story 5.10). No edit of stored evidence or of closed specs.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|---|---|---|---|
| Old link, every parameter | `/issues?review=all&type=vulnerabilities&q=pkg&group=high&issue=i4` | `/findings` with the same query, byte for byte | N/A |
| Old link, no query | `/issues` | `/findings` | N/A |
| Back after an old link | Home, then an old link, then Back | Home; `/issues` is not in the history | N/A |
| Old shortcut | `g`, then `i` | Nothing: the page and the focus stay | N/A |
| Label in the catalogue | "Issues", "One Issue" | The copy test fails | N/A |
| Not the label | "GitHub issue", "issues their tokens", "OIDC issuer" | The copy test passes | N/A |

</frozen-after-approval>

## Code Map

Done in the draft, to review and not to redo:

- `web/src/lib/messages/*.ts` -- the visible words. `web/src/lib/design/nav.ts` -- address `/findings`, key `f`; the palette ID `go.findings` follows from it.
- `web/src/routes/(app)/findings/` -- the moved surface. `web/src/routes/(app)/issues/+page.ts` -- only the redirect (308, `url.search` kept).
- `control-plane/src/posture/caveats.rs`, `posture/issues/api.rs`, `ranking/mod.rs`, `triage/api.rs` -- the server sentences. `posture/mod.rs` "an issue rank" and two `tracing` lines go to the log only and stay.
- `prd.md`, `EXPERIENCE.md`, `DESIGN.md`, `architecture.md`, `epics.md`, `web/README.md` -- done by Correct Course and `xplkmqrk`.

Gaps that are still open:

- `web/src/lib/messages/connections.ts:55` -- the draft wrote "creates their tokens"; the verb "issues" must come back.
- `web/src/lib/messages/catalogue.test.ts` `catalogueStrings()` -- a fixed list without `policy.ts` and `review.ts`; "Issues" is retired without exceptions, so the verb fails.
- `web/src/lib/messages/catalogue.ts` `GLOSSARY` -- "Findings / finding" does not name the finding group. The list has no screen yet (Help is not built), as before this story.
- `web/src/lib/messages/software.ts:147` -- "No findings found in it." repeats a word.
- `web/e2e/issues.spec.ts` "the old address /issues …" -- two of five parameters, and no Back. No test shows that `g` then `i` does nothing.
- `AGENTS.md:109` -- "the Issues badge".

## Tasks & Acceptance

**Execution:**
- [ ] T1 `web/src/lib/messages/connections.ts` -- put "issues their tokens" back -- AC 1.
- [ ] T2 `web/src/lib/messages/catalogue.test.ts` -- read every `.ts` file of the folder except tests and the guard, so a new file cannot be missed; allow the two exact phrases; add the cases of the matrix -- AC 6.
- [ ] T3 `web/src/lib/messages/catalogue.ts` -- the glossary term says what AC 5 says; a test holds it -- AC 5.
- [ ] T4 `web/src/lib/messages/software.ts` -- "No findings in it." -- AC 1.
- [ ] T5 `web/e2e/issues.spec.ts`, `web/src/lib/command/keymap.test.ts` or `web/e2e/palette.spec.ts` -- the five parameters, Back, and `g` then `i` -- AC 3, AC 4.
- [ ] T6 `AGENTS.md` -- the word at line 109 -- keeps the layout true.
- [ ] T7 Search the web app, the server sentences and the rendered pages on the dev deployment for a visible "issue" that is left -- AC 1.
- [ ] T8 Run the Rust tests of the changed sentences, which the draft never ran (`check:test-db`, filtered), and the browser tests -- AC 1, AC 2.

**Deferred work:** Portfolio has no open item that this story owns. Open items in files that it touches keep their owners: DW-109 (findings read speed, Daniel), DW-206 (5.8), DW-102 (slow first page load in e2e), DW-177 and DW-173 (`AGENTS.md` layout). None is changed here.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|---|---|---|---|
| 1 | `catalogue.test.ts` "no catalogue string holds a retired label …"; the surface tests (`surfaces.test.ts`, `home.test.ts`, `software-detail.test.ts`); `posture/caveats/tests.rs`, `ranking/mod.rs` tests, `tests/issue_detail.rs`; T7 on the dev deployment, both themes | web unit; Rust unit; served binary + test DB; manual | |
| 2 | `needs-attention.test.ts`, `issues-list.test.ts`, `reviewed-issues.test.ts`, `software.test.ts`, `web/e2e/review.spec.ts`: same data and numbers as before, only words differ in the diff | web unit; e2e (stub) | |
| 3 | `web/e2e/issues.spec.ts` "the old address /issues …" | e2e (stub) | |
| 4 | `web/e2e/palette.spec.ts` "g then f …", `g` then `i`; `nav.test.ts` (keyboard map letters) | e2e; web unit | |
| 5 | `catalogue.test.ts` (glossary term); manual: `EXPERIENCE.md` Glossary, `prd.md` Glossary | web unit; doc | |
| 6 | `catalogue.test.ts` "the copy test fails …", the file list | web unit | |
| 7 | `jj diff --from 582d644eedd2 --to @` of `api`, `control-plane/migrations` and the generated folders is empty; `check:api` | manual; gate | |

## Implementation Notes

## Spec Change Log

- 2026-12-24 -- Unattended: risk `normal`. The story changes words, one address and one key; it touches no sign-in, role, signature or ledger rule.
- 2026-12-24 -- Unattended: the draft `mxwymtvv` stays as the start (proposal, decision 1). `baseline_commit` is the parent of the implementation change, as jj-vcs.md asks; the review reads the product files from `582d644eedd2`, so it also covers the draft.
- 2026-12-24 -- Unattended: "No findings found in it." becomes "No findings in it.", because the word change made it repeat itself.
- 2026-12-24 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"), Portfolio request 5, answered by the loop. The spec is about 2,300 tokens, inside the target.

## Review Triage Log

## Verification

**Commands:**
- `mise run check` -- expected: all steps pass.
- `mise run check:test-db` filtered to the changed sentences -- expected: pass.
- `mise run e2e`, at least `issues`, `palette`, `review`, `home`, `shell`, `a11y` -- expected: pass.

**Manual checks:**
- On `localhost:8080`: Home, Findings, Software (each tab), Settings panels, ⌘K and the keyboard map, in Light and Dark, show no "Issue" for this thing.

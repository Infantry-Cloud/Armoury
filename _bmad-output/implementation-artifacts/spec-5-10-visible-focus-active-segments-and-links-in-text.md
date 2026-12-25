---
title: 'Story 5.10: Visible focus, active segments and links in text'
type: 'feature'
created: '2026-12-25'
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

**Problem:** A person who uses the keyboard or has low vision cannot always see the focus, the active choice or a link. The lime ring falls outside the forest fill (1.19:1 in Light), the sidebar cuts off the ring of a nav item, the active segment and tab have 2.06:1 in Dark, and two links in text have an underline only on hover.

**Approach:** Put the ring inside full-width rows, tabs, segments and nav items. Give the active segment and tab a thin `forest-2` edge in Dark. Underline the two links. Source: `sprint-change-proposal-2026-12-24.md` section 6.2, approved by Daniel (Portfolio decision 72).

## Acceptance Criteria (from epics.md, Story 5.10)

1. **Given** a full-width row, a tab, a segment or a nav item, in Light and Dark **When** it has the keyboard focus **Then** its 2px ring is inside the item (offset -2px) and complete on all four sides **And** the ring has 3:1 or more against the fill: lime on forest and on ink, ink on the lime nav item, the focus colour on other items (UX-DR34) **And** this covers finding rows, software rows, Home summary rows, "N more" rows, the Settings panel list, detail tabs, segmented controls, the sidebar and the icon rail **And** every other control keeps its ring 2px outside.
2. **Given** a segmented control or a detail tab in Dark **When** it is active **Then** it has a 1px inner edge in `forest-2` (3:1 or more on canvas); in Light nothing changes.
3. **Given** a link that shares a sentence or a line with text ("See all" on Home, "See the map" in the Review tab) **When** it renders **Then** it is always underlined **And** a link that stands alone ("See them in Software", "Show all groups", "Sources") does not change.
4. **Given** the browser tests **When** they run in both themes **Then** they read the computed ring colour and offset of each kind of item, the edge in Dark and the underline **And** the contrast test has the pairs ink on lime and `forest-2` on canvas (Dark) **And** colours, sizes, spacing and layout are otherwise the same.

## Boundaries & Constraints

**Always:** Only classes that set the outline offset or colour, the inner edge in Dark and the underline change. Use the tokens of `theme.css`. Each new check must fail when its class is removed.

**Never:** No new token and no change to `theme.css` (the default stays 2px outside). No change to words, data, routes, the API or the server. No change to the open row in Dark (2.15:1 on paper: seen in the proposal, not agreed). No change to the links that stand alone, to buttons, the pager, the search button, the user menu, the "Not deployed" hint or the technical-details summary.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|---|---|---|---|
| Item that is not selected | Focus on a row, tab, segment, panel or summary row | Ring in the focus colour, offset -2px | N/A |
| Selected item on forest | Focus on the open row, tab, segment or panel | Lime ring, offset -2px | N/A |
| Nav item, sidebar and rail | Focus on an item that is not active | Lime ring on ink, offset -2px, not cut off | N/A |
| Active nav item | Focus on the lime item | Ink ring, although the sidebar rule sets lime | N/A |
| Active segment or tab | Dark / Light | 1px inner `forest-2` edge / no edge | N/A |
| Other control | Focus on See all, a pager button, Search or the user menu | Offset 2px | N/A |

</frozen-after-approval>

## Code Map

Ring inside (`-outline-offset-2`): 11 places in 10 components under `web/src/`.

- `lib/issues/IssueRow.svelte` -- finding rows of Home, Findings and Software.
- `lib/issues/IssueOverview.svelte` -- the one tab, Overview or Review (`#issue-tab`, always active); also the link "See the map".
- `lib/design/Segmented.svelte` -- every segmented control (Findings type filter, Settings → Personal).
- `lib/design/Sidebar.svelte` -- `item` (sidebar) and `railItem` (icon rail). The wrapper has `[&_*:focus-visible]:outline-lime`, which wins over a plain class: the active item needs `focus-visible:outline-ink!`.
- `routes/(app)/software/SoftwareTabs.svelte`, `software/SoftwareList.svelte` -- the four tabs and the software rows.
- `routes/(app)/settings/+layout.svelte` -- the panel list.
- `routes/(app)/OpenIssues.svelte` -- the Home summary rows; also the link "See all".
- `routes/(app)/NeedsAttention.svelte`, `findings/IssueGroups.svelte` -- the "N more" rows.

Edge in Dark (`dark:inset-ring dark:inset-ring-forest-2`): `IssueOverview`, `Segmented`, `SoftwareTabs`, on the active item only.

Reuse, do not change:

- `lib/theme/theme.css` -- `:focus-visible` (2px, offset 2px, `--focus`) and `@custom-variant dark`.
- `lib/theme/guards.ts`, `lime.ts` -- the lime ring is allowed only in a class string with `bg-ink` or `bg-forest`; the current strings already comply.
- `web/e2e/session.ts` (`signInAdmin`, `signOut`), `web/e2e/review-server.ts` (`serve`, `reset`: 27 findings with a posture). `software.spec.ts` keeps its own stubs.
- Links that stand alone: `GapRow.svelte`, `FreshnessStrip.svelte`, `findings/+page.svelte` "Show all groups". The other links are buttons with a fill.

## Tasks & Acceptance

**Execution:**
- [ ] T1 The 10 components -- ring inside; `focus-visible:outline-ink!` on the active nav item -- AC 1.
- [ ] T2 `IssueOverview`, `Segmented`, `SoftwareTabs` -- the edge in Dark -- AC 2.
- [ ] T3 `OpenIssues`, `IssueOverview` -- `underline` in place of `hover:underline` on the two links -- AC 3.
- [ ] T4 `lib/theme/contrast.test.ts` -- non-text pairs `ink` on `lime`, `lime` on `ink` and `ink-2`, `focus` on `row-hover`, and `forest-2` on `canvas` -- AC 4.
- [ ] T5 `web/e2e/focus.spec.ts` (new; every answer is a stub) -- for Light and Dark, each kind of item of AC 1, selected and not selected: computed ring width, colour and offset, and that no scrolling or clipping ancestor cuts the ring; the edge of each active tab and segment; the two underlines and the three links that do not change; other controls at 2px outside -- AC 1 to 4.
- [ ] T6 `web/README.md` -- one short section: which items have the ring inside, and the link rule, so that Stories 5.5 to 5.8 follow it.

**Deferred work:** Portfolio has no open item that this story owns. Items in files that it touches keep their owners: DW-102 (slow first page load in e2e) and DW-59 (test helpers copied, not shared). None is changed here.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|---|---|---|---|
| 1 | `web/e2e/focus.spec.ts` (each kind of item, both themes; other controls); `contrast.test.ts` "… reaches 3:1 …"; manual look on the dev deployment | e2e (stub); web unit; manual | |
| 2 | `web/e2e/focus.spec.ts` (edge in Dark, none in Light); `contrast.test.ts` `forest-2` on `canvas` | e2e (stub); web unit | |
| 3 | `web/e2e/focus.spec.ts` (underlines) | e2e (stub) | |
| 4 | The two files above; the diff of the components for "otherwise the same" | e2e (stub); web unit; diff | |

## Implementation Notes

## Spec Change Log

- 2026-12-25 -- Unattended: risk `normal`, as the proposal says. The story changes CSS classes only; it touches no sign-in, role, signature or ledger rule.
- 2026-12-25 -- Unattended: the full spec and the plan approval are used, although the change is small, because `portfolio-tracker.md` asks for an approved plan for each story.
- 2026-12-25 -- Unattended: `epic-5-context.md` is used as it is. `EXPERIENCE.md` is newer only by the sentence about the "OCI artifacts" phrase of Story 5.9.
- 2026-12-25 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"), Portfolio request 10, answered by the loop. The spec is about 2,700 tokens, inside the target.

## Review Triage Log

## Verification

**Commands:**
- `mise run check:web` -- expected: unit tests, guards, `svelte-check`, ESLint and Prettier pass.
- `mise run check` -- expected: all steps pass.
- `mise run e2e`, at least `focus`, `a11y`, `issues`, `review`, `home`, `software`, `shell`, `palette`, `theme` -- expected: pass.

**Manual checks:**
- On `localhost:8080`, in Light and Dark: Tab through Home, Findings, Software, Settings, the sidebar and the rail at 1100px. The ring is complete; the active segment and tab have an edge in Dark only.

**Who runs what:** the implementer does T1 to T6 with `mise run check:web` as the proof. The Build session owns `mise run dev`, the browser runs and `mise run check`. Use jj read-only, never git.

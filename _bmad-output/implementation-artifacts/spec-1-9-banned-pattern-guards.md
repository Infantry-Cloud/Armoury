---
title: 'Story 1.9: Banned-pattern guards'
type: 'feature'
created: '2026-12-04'
status: 'done'
baseline_commit: 'cf499b4fd0babf1a53a7f36790b489e02a2db468'
route: 'dispatch'
risk: 'normal'
review_loop_iteration: 0
story_key: '1-9-banned-pattern-guards'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-1-context.md'
  - '{project-root}/_bmad-output/planning-artifacts/ux-designs/ux-Armoury-2026-11-06/DESIGN.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** The UX-DR36 bans that Story 1.5 and 1.7 did not cover (one modal, no toast, one lime action, lime only in its jobs, no density toggle, no grade in a list row, no celebratory animation) live only in DESIGN.md, so a later surface can break them and `mise run check` stays green.

**Approach:** Extend the existing web/src scanner (`lib/theme/guards.ts`) with the new rules, add one shared `Overlay` component for the ⌘K dialog with a one-modal claim, count lime fills in every server-rendered view, and write the frontend guide that lists every ban and its check. Frontend only.

## Boundaries & Constraints

**Always:**
- Every new rule runs in the existing `guards.test.ts` scan of all of `web/src` (no opt-in), and each rule has a sample that it reports and a clean sample that it does not.
- Overlay: `lib/design/Overlay.svelte` is the only file that imports `$lib/components/ui/dialog`; only `lib/command/Palette.svelte` (and the overlay test harness) imports `Overlay`. It claims a one-modal slot that `(app)/+layout.svelte` provides through context (the `announcer.ts` pattern); a second `Overlay` under the same slot throws, and an `Overlay` without a slot throws. No `side` or drawer variant.
- Drawer and stacked-modal rule: bits-ui `Dialog` / `AlertDialog` imports outside `lib/components/ui/dialog/`, any `ui/sheet`, `ui/drawer` or `ui/alert-dialog` import, and `vaul-svelte` fail.
- Toast rule: `svelte-sonner`, `ui/sonner`, `ui/toast`, `<Toaster` and `toast(` / `toast.` calls fail. Failures keep using `InlineError` (UX-DR41).
- Lime rule: every lime reference (`*-lime`, `*-lime-hover`, `*-lime-wash`, `*-lime-ring`, `*-primary`, `*-sidebar-primary`, `*-sidebar-ring`, `var(--lime…)`, `var(--primary)`) must match one job in a jobs table in `lib/theme/lime.ts`: the one primary action (`bg-primary`, `hover:bg-lime-hover`, anywhere); the active nav item, the Issues badge and the logo (`bg-lime`, `text-lime`, `fill-lime`, Sidebar only); the focus ring (a focus variant of `outline-lime` / `ring-lime` in a class string that also holds `bg-ink` or `bg-forest`); text selection (`selection:` variant); the selected map node and its centre dot (`*Map*.svelte` files); and the all-clear tints (`lime-wash`, `lime-ring` in `AllClear*.svelte` files). Anything else fails.
- One lime action per view: a test counts the lime fills (`bg-primary`, `bg-lime` without a variant) in the server render of every surface case in `surfaces.test.ts` and of the sign-in page, and fails above one. The sidebar render has exactly one (the active nav item).
- Density rule: the word `density` or a quoted `Compact` label fails. Grade rule: a file that renders a list row (`role="row"`, `<tr`, or a `*Row.svelte` name) and mentions a grade or data quality fails. Animation rule: `animate-*` other than `animate-pulse` and `animate-none`, the tw-animate-css enter and exit utilities (`fade-`, `zoom-`, `spin-`, `slide-` `in`/`out`), `@keyframes` outside theme.css, `confetti`, `svelte/transition` and `svelte/animate` imports, and Svelte `transition:` / `in:` / `out:` / `animate:` directives fail (closes the Story 1.7 deferred item).
- The frontend guide `web/README.md` lists all twenty UX-DR36 bans, each with its check (the guard rule or test) or "review" where no mechanical check exists yet, plus the lime jobs and the one-modal rule.

**Never:**
- No new dependency, no DOM test environment, no API or server change, no visual change to any surface.
- Do not duplicate the Story 1.5 and 1.7 rules (colours, sizes, weights, opacity, motion setting, copy).

**Decisions (unattended, 2026-12-04):**
- The sidebar logo stays lime: the approved final mock draws `#logo` in `--lime`, but DESIGN.md "Accent and selection" does not list it. The jobs table names it as a sidebar job, marked for Daniel to confirm.
- The one-modal proof is a server-render component test of the slot claim (two Overlays throw, one renders); the static rules keep every other file away from the dialog primitive.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Second modal | two `Overlay` under one slot | render throws "one modal" | N/A |
| No slot | `Overlay` without the layout context | render throws | N/A |
| Drawer | `import … from 'vaul-svelte'` in a route | guard reports it | N/A |
| Toast | `toast.error('Save failed')` | guard reports it | N/A |
| Two primaries | a surface renders two `bg-primary` buttons | view count test fails | N/A |
| Lime chip | `class="bg-lime"` in a route | guard reports "lime outside its agreed jobs" | N/A |
| Focus ring | `focus-visible:outline-lime` with `bg-forest` | allowed | N/A |
| Celebration | `animate-bounce`, `transition:fade` | guard reports it | N/A |
| Rail prop | `UserMenu` prop `compact` | allowed (no density) | N/A |

</frozen-after-approval>

## Code Map

- `web/src/lib/theme/guards.ts` -- the per-file rule scanner (`RULES`, `scan`, `scanSources`); add the rules here, pass `file` to `allowed`, and add an exempt-files option. Keep under 400 lines; the lime jobs go to a new `lib/theme/lime.ts`.
- `web/src/lib/theme/guards.test.ts` -- the reported and clean sample tables; build every banned sample with `j(...)` so this file passes the scan.
- `web/src/lib/command/Palette.svelte:139` -- `<Dialog.Root bind:open>` / `<Dialog.Content onCloseAutoFocus={closed}>` / `<Dialog.Title class="sr-only">`; replace with `<Overlay bind:open label={palette.title} onCloseAutoFocus={closed}>`. Keep the behaviour identical (e2e `palette.spec.ts` must pass unchanged).
- `web/src/lib/components/ui/dialog/` -- Root, Content (portal, scrim, shadow), Title; reuse as is.
- `web/src/lib/design/announcer.ts` -- the context pattern for `overlay.ts` (`provideModalSlot`, `claimModalSlot`).
- `web/src/routes/(app)/+layout.svelte` -- provides the slot next to the announcer and registry.
- `web/src/routes/(app)/surfaces.test.ts` -- `CASES`, `renderCase`, the Sidebar render (line ~307); add the per-view lime count. `routes/sign-in/+page.svelte:76` holds the one `bg-primary` today.
- `web/src/lib/design/Sidebar.svelte:33,85,99,138` and `settings/+layout.svelte:51`, `settings/personal/+page.svelte:82` -- today's lime uses; all must pass the jobs table unchanged.
- `web/src/lib/design/UserMenu.svelte:13` -- the `compact` rail prop, which the density rule must not report.
- `web/src/lib/design/README.md`, `lib/theme/README.md` -- name the new files.
- `_bmad-output/implementation-artifacts/deferred-work.md:160` -- the Svelte transition item this story closes.

## Tasks & Acceptance

**Execution:**
- [x] T1 new `web/src/lib/design/overlay.ts`, `Overlay.svelte`, `overlay-harness.svelte`, `overlay.test.ts`; `lib/command/Palette.svelte`; `routes/(app)/+layout.svelte` -- the one shared overlay with the slot claim; the palette uses it; server-render tests for one, two and no slot -- AC 1
- [x] T2 `web/src/lib/theme/guards.ts`, `guards.test.ts` -- modal and drawer, toast, density, grade-in-row and animation rules, with reported and clean samples -- AC 1, 2, 3
- [x] T3 new `web/src/lib/theme/lime.ts` (+ `lime.test.ts`); `guards.ts` -- the lime jobs table, the lime rule and the `limeFills(html)` count -- AC 3
- [x] T4 `web/src/routes/(app)/surfaces.test.ts` -- at most one lime fill per surface case and on sign-in; exactly one in the sidebar -- AC 3
- [x] T5 new `web/README.md`; `lib/design/README.md`, `lib/theme/README.md`; `deferred-work.md` -- the frontend guide (every UX-DR36 ban and its check), file notes, and the transition item marked done -- AC 1

**Acceptance Criteria:**

**Given** the banned UI patterns (UX-DR36)
**When** the frontend guide and shared components are set up
**Then** the guide lists every banned pattern, and one shared overlay component allows one modal — the ⌘K dialog — and no drawer or stacked modal, proven by a component test.

**Given** the shadcn `Toast`
**When** a component uses it
**Then** it is never used — not as an alert, not for new findings and not for a failed save or start (failures use the inline error in the panel where the action was taken, UX-DR41) — and a lint/test enforces this.

**Given** any surface
**When** `mise run check` runs
**Then** a lint/test fails on more than one lime primary action per view (besides the active nav item; while an error band shows, its Try again is the one lime action and the list column's primary turns grey), on lime used outside its agreed jobs (active nav, the one primary action, selected map node including the centre dot of a moved Exposure map, Issues badge, text selection, the focus ring on the sidebar, on forest selection and in dark, and the all-clear tints `lime-wash` and `lime-ring`; DESIGN.md → Accent and selection), on a Compact density toggle, on a data-quality grade in a list row, or on celebratory animation classes.

## Implementation Notes

## Spec Change Log

- 2026-12-04 -- Build planning (change `otmrqsyl`, `docs(story-1.9)`). The epic 1 context was stale (EXPERIENCE.md changed in the Story 1.8 plan), so it was compiled again. Continuity from Story 1.8 (`done`): the palette `Dialog`, the announcer context pattern, `surfaces.test.ts` server renders and the guard suite. Risk `normal`: no authentication, authorisation, signing or tamper evidence.
- 2026-12-04 -- Unattended: the lime logo is kept and named as a sidebar job, marked for Daniel to confirm (see Decisions).
- 2026-12-04 -- Unattended: no Open Questions remain; the logo and the test approach are under Decisions.
- 2026-12-04 -- Unattended: kept the full spec above the 1,600-token target (about 2,800 tokens; recommended, as in Stories 1.7 and 1.8). Reason: the ACs come from `epics.md` as one story, and a split changes story scope, which needs Correct Course. Risk: a long spec for the implementation context.
- 2026-12-04 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue", the first option). Status `ready-for-dev`.
- 2026-12-04 -- Linear: tasks T1-T5 published under INF-97 (INF-181 to INF-185, Todo); INF-97 moved to In Progress. The local drift gate (`plan --check`) exits 3 for stories 1.1, 1.2, 2.12, 3.2 and 10.1 (block refresh only, no identity step), as in Stories 1.7 and 1.8.
- 2026-12-04 -- Build (change `yxyznkmm`): T1-T5 done. Overlay claims the slot at mount and releases it in an effect teardown, so a server render holds the claim across the whole tree (two Overlays throw). The density rule name is joined at run time in `guards.test.ts` (the word itself is banned). `copy-guard.test.ts` used `bg-lime` as a clean class sample; it now uses `bg-forest` (same intent, passes the lime rule).
- 2026-12-04 -- Verification: `mise run check:web` exit 0 (Vitest 405 passed, svelte-check 0/0); `mise run check` exit 0 (`check: all steps passed`). `mise run e2e` 40 passed (palette 19 unchanged) against the dev container with the new `web/build` copied in (`kubectl cp --no-preserve=true`, explicit context and namespace). A planted second `bg-primary` on Home fails `the view has one lime action at most`. The Build review layers have not run yet.
- 2026-12-04 -- Build review (iteration 0): 20 findings; 13 patched, 6 rejected, 1 deferred (see the Review Triage Log). No intent gap or bad spec, so no loopback. The tool cannot re-engage the build worker, so the patches were applied in this session.
- 2026-12-04 -- Review patch: the lime map and all-clear jobs are anchored to `lib/exposure/`, `routes/(app)/exposure/` and `lib/design/` paths (the frozen `*Map*.svelte` wording also matched `KeyboardMap.svelte`). The sign-in lime count moved to `routes/sign-in/view.test.ts`.
- 2026-12-04 -- Verification after the review patches: `mise run check` exit 0 (`check: all steps passed`; Vitest 406 passed in 22 files; svelte-check clean). The patches change tests, guard rules and docs only, so the earlier `mise run e2e` result (40 passed) still covers the shipped `Overlay`, `Palette` and layout code.
- 2026-12-04 -- Linear: INF-181 to INF-185 and INF-97 moved to In Review, each with an activity note (cycle `yxyznkmm`). Spec `done` and sprint status `review`; the loop close stage pushes `develop` and closes the story after a green `ci-gate`.
- 2026-12-04 -- Closed (change `korzurmu`): CI run 47335848167 green for `a94d510f`; sprint status and Linear INF-97 with INF-181 to INF-185 set to `done`. CodeQL run 47335848050 is red with the 25 known Story 1.3/1.4 results only. Last Epic 1 story: `epic-1` `done` locally, INF-13 In Review; the `main` move is blocked by CodeQL. See "Closure".

## Review Triage Log

Build review, iteration 0 (layers: blind hunter BH, edge-case hunter EC, verification gap VG, acceptance auditor AA; model `anthropic/claude-fable-5-2`).

| # | Finding | Verdict | Route | Evidence |
| --- | --- | --- | --- | --- |
| 1 | The lime jobs match the file's base name: `KeyboardMap.svelte` passes as a map file; any `Sidebar.svelte` or `AllClear*.svelte` anywhere is exempt (BH, EC, AA) | medium | patch | Probed: `bg-lime` in `lib/command/KeyboardMap.svelte` scanned clean. Anchor full paths: `lib/design/Sidebar.svelte`, `lib/design/AllClear*`, map files under `lib/exposure/` or `routes/(app)/exposure/`. |
| 2 | The lime rule misses `var(--color-lime)`, `var(--sidebar-primary)`, `var(--lime, x)`, `bg-(--lime)`, `ring-offset-lime`, `inset-ring-lime` and the shadow prefixes (BH, EC, VG, AA) | medium | patch | All resolve to lime in `theme.css`; the Boundaries say every lime reference must match a job. Match the custom-property names and the extra prefixes. |
| 3 | `zoom-in` in a lucide icon import or `cursor: zoom-in` is reported as celebratory animation (BH) | low | patch | Repo imports icons by that path; the Exposure zoom controls will hit it. Direct lookbehind fix. |
| 4 | Motion through the CSS `animation` property, `element.animate()` and `svelte/motion` passes; the deferred note overstated the fix (BH, EC, AA) | medium | patch | The Web Animations API and `svelte/motion` bypass the reduced-motion rule, as the directives do. Three alternatives added; deferred note reworded. |
| 5 | A native `<dialog>`, `showModal()`, `role="dialog"`, `aria-modal`, a namespace `bits-ui` import, a relative `../dialog` import, `provideModalSlot()` outside the layout or an `overlay-harness` import makes a second modal unreported (BH, EC, VG, AA) | medium | patch | None occurs today, but each skips the slot claim; one rule each, exempting the dialog primitive and the slot providers. |
| 6 | The toast rule names libraries only: `<Toast>`, `showToast()`, `toasts.push()` and `new Notification()` pass (BH, EC) | medium | patch | AC 2 needs a lint that toasts are never used. Ban the word, as the density rule does; nothing in `web/src` uses it. |
| 7 | The density rule misses `Compact mode` and `densities`; `\bdensity\b` reports comments (BH, EC, AA) | low | patch | Direct pattern change: `densit(y\|ies)` and a case-sensitive `Compact`; the lower-case rail prop still passes. Comments that say "density" are rare and rewordable. |
| 8 | The grade rule misses `<li>` / `role="listitem"` rows and compound names (`GradeBadge`, `qualityGrade`) (BH, EC, AA) | medium | patch | Probed clean before; triggers and a case-sensitive `Grade` added, `Upgrade` and `degraded` still pass. |
| 9 | A file with any table row that names data quality fails without a grade (EC, AA) | low | reject | The recorded per-file ceiling (`ponytail:` comment now names it); it fails loudly, and the upgrade path is per-list render checks. |
| 10 | The focus-ring job needs `bg-ink` / `bg-forest` in the same quoted string, so `cn('bg-forest', 'focus-visible:outline-lime')` is reported (BH, EC) | low | reject | A false report, not a miss; today's uses pass, and the fix needs attribute parsing. |
| 11 | No test ties `CASES` to the route files, so a new page skips the lime count; the count ran for admin only; the settings error page was never counted (BH, VG, AA) | medium | patch | One glob test lists every `(app)` `+page` and `+error`; the count runs for both roles and on the error page. |
| 12 | An error band with a grey Try again beside a lime primary passes (EC) | false | reject | No error band exists yet; `InlineError` is not the band. When a band lands with its lime Try again, the count fails on a second lime primary. |
| 13 | The sign-in count sits in the `(app)` surfaces file with a file-wide `$app/state` mock (BH) | low | patch | The mock would give any later `(app)` surface the wrong URL; moved to `routes/sign-in/view.test.ts`. |
| 14 | The Overlay tests assert only a string; release and the layout's `provideModalSlot()` call are not unit-tested (BH, AA) | low | reject | `svelte/server` never renders the portal or runs effects, so neither can be seen there; `palette.spec.ts` (CI e2e) opens the palette through the layout. |
| 15 | Sprint status `in-progress` while the spec is `in-review` (BH) | false | reject | Step 5 sets the sprint status to `review`; the review was still running. |
| 16 | The deferred-work entry says "resolved" and "not banned" at once (BH) | low | patch | Reworded in the same edit as #4. |
| 17 | The guide overclaims red fills, omits the dark focus ring and `::selection`, and names base-name job files (BH, AA) | low | patch | Direct wording fixes in `web/README.md`. |
| 18 | `AGENTS.md` does not name `web/README.md` (BH) | low | defer | The fix edits an agent-context file; recorded in `deferred-work.md`. |
| 19 | No reported sample for `ui/drawer`, `ui/sonner`, `spin-in`, `animate-[…]`; few near-miss clean samples (AA) | low | patch | Samples added with the rule changes. |
| 20 | `limeFills` would count a `bg-lime` selected map node as an action (AA) | maybe-false | reject | Only if the node uses an HTML `bg-lime` fill; an SVG node uses `fill-lime`, which the count ignores. Settle in the Exposure map story. |

### Closure (2026-12-04)

Closed under `_bmad/custom/story-lifecycle.md` step 5, in the unattended loop (change `korzurmu`).

- Review: Build review layers (20 findings: 13 patched, 6 rejected, 1 deferred to `deferred-work.md`). Risk `normal`, so no separate Code Review. No required finding is open.
- Local gate: `mise run check` exit 0 on the final patch `a94d510f` (2026-12-04, close stage; `check: all steps passed`).
- Push: `jj push --bookmark develop` moved `develop` forward from `bdb632e4` to `a94d510f` (with the Story 1.8 closure record `nnnqxnww` and the Story 1.9 plan `otmrqsyl`); the pre-push fast checks passed (40 of 40).
- CI: run 47335848167 on `develop` commit `a94d510f26ef`: `fast`, `cluster`, `e2e` and `ci-gate` succeeded (2026-12-04T12:50Z). https://github.com/Infantry-Cloud/Armoury/actions/runs/47335848167
- CodeQL: run 47335848050 failed with 25 results, all the known Story 1.3/1.4 Rust results in `control-plane/src/auth`, `httpapi/tests.rs` and `control-plane/tests` (`deferred-work.md`). Story 1.9 changes only `web/` and adds no result. CodeQL is outside `ci-gate`, so the story does not wait; the red run blocks the Epic 1 `main` move.
- Linear: INF-97 and INF-181 to INF-185 moved to Done, each with an activity note (cycle `a94d510f`).
- Epic end: Story 1.9 is the last Epic 1 story. `epic-1` is `done` in sprint status and INF-13 moved to In Review with an activity note. The closure record goes out with one more `develop` push; `main` stays put until a green `codeql` run.

## Design Notes

- The error-band rule needs no special case: the count runs on each rendered view, so a surface case that renders its error band with a lime Try again and a lime list primary fails. Later stories add their error-band state to `CASES`.
- Lime jobs as data (one place to read and extend):
  ```ts
  { job: 'focus ring on ink or forest', token: /^(?:focus-visible:|\[&_\*:focus-visible\]:)(?:outline|ring)-lime$/,
    where: (_file, classes) => /(?:^|\s)bg-(?:ink|forest)(?:\s|$)/.test(classes) }
  ```
- `ponytail:` the grade rule works per file, so a row that imports a grade component from another file escapes it. Upgrade path: the list surface's server-render case asserts no grade inside its rows.

## Verification

**Commands:**
- `mise run check:web` -- expected: exit 0 (guards, lime, overlay and surfaces tests; svelte-check; ESLint; build)
- `mise run check` -- expected: exit 0
- `mise run e2e` (against `mise run dev`, the new `web/build` copied in) -- expected: `palette.spec.ts` and the rest pass unchanged

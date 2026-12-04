---
title: 'Story 1.7: Accessibility, message catalogue and responsive baseline'
type: 'feature'
created: '2026-12-04'
status: 'done'
baseline_commit: '135e590c9f465a8b58d7e80607d1f146cffd64ee'
route: 'dispatch'
risk: 'normal'
review_loop_iteration: 0
story_key: '1-7-accessibility-message-catalogue-and-responsive-baseline'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-1-context.md'
  - '{project-root}/_bmad-output/planning-artifacts/ux-designs/ux-Armoury-2026-11-06/EXPERIENCE.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** The Story 1.6 shell has no automated accessibility check, no route-change announcement, no shared motion setting and no layout below 1280px. Its copy is hard-coded in components, so nothing stops a retired label or an American spelling from shipping.

**Approach:** Move every user-facing string into one message catalogue (`lib/messages`) with the glossary and the review statuses, and guard it with a Vitest scanner. Add one global motion rule, a polite live region, the icon rail and the stacked layout. Add one Playwright spec that discovers every `(app)` route from the file system and runs axe, a keyboard sweep and the reflow checks on each.

## Boundaries & Constraints

**Always:**
- Catalogue: one plain TypeScript module, British English, no i18n library. Messages with values are functions that return whole sentences (`pageTitle(label)`, `surfaceAnnouncement(title, summary)`); no component joins sentence parts. It holds the EXPERIENCE Glossary (plain label → technical term) and the review statuses keyed by the locked enums: `untriaged` Not reviewed yet, `not_affected` Not impacted, `fix_planned` Fix planned, `mitigated` Mitigated, `accepted` Risk accepted.
- Copy test: no catalogue string contains a UX-DR47 retired label (whole word or phrase, any case); "Running" fails only as a whole string (a group or status label), so "Not seen running…" passes. A short list of American spellings fails (License, Color, Behavior, Organization, -ize verbs in the list, Catalog, Canceled, Center).
- Hard-coded string guard: `.svelte` template text with a letter, static values of user-facing attributes and props (`aria-*` text, `title`, `alt`, `placeholder`, `label`, `summary`, `message`), SVG `<text>`, and copy-like string literals in scripts and in non-test `.ts` files fail outside the catalogue.
- Motion: one rule set in `theme.css`. Interactive elements get 0.16 s colour, background and border transitions; under `prefers-reduced-motion: reduce` every animation and transition is off (so progress moves in steps). The Story 1.5 guard bans `motion-safe:`, `motion-reduce:` and `prefers-reduced-motion` anywhere else; the Skeleton pulses with plain `animate-pulse`.
- Live region: the `(app)` layout holds one visually hidden `role="status"` `aria-live="polite"` region. Each `Surface` writes `surfaceAnnouncement(title, summary)` into it, for example "Issues — Nothing here yet.".
- Responsive: ≥ 1280px the Story 1.6 sidebar. 1024–1279px and below: a 72px icon rail (the same icons, active item lime, the label as the accessible name and as a shadcn `Tooltip` on hover and on focus, search as a ⌘K icon button, the user menu as the avatar). Below 1024px the list and detail columns stack: with an item open (a Settings panel), only the detail shows with a `forest-ink` Back button; Back shows the list at its scroll place with the selection still marked, at the same URL.
- `<html lang="en-GB">`. The focus ring, `aria-current` and `aria-pressed` stay as Story 1.6 built them.
- The e2e spec signs in once through the API. Routes come from `src/routes/(app)/**/+page.svelte`; a dynamic segment needs listed sample values, or the spec fails. Each route: axe (`wcag2a`, `wcag2aa`, `wcag21a`, `wcag21aa`, `wcag22aa`) with no violation in Light and Dark; at 1440, 1100, 900 and 320 px wide and at 1280 px with 200% text, no horizontal page scroll, and `Tab` reaches every visible control in DOM order with a 2px focus outline.

**Never:**
- No ⌘K palette or keyboard map (Story 1.8), no banned-pattern guards beyond motion (Story 1.9), no new API operation or server change.
- No per-component reduced-motion check, no `tabindex` above 0, no hover-only affordance.
- No axe exclusion or disabled rule to make the spec pass.

**Decisions (unattended, 2026-12-04):**
- The rail is 72px (`w-18`): EXPERIENCE Open item 33 leaves its width untokenised.
- Back is a button that changes the layout, not the URL; a navigation to `/settings` would lose the selection.
- The script-literal check is a heuristic (a literal that starts with a capital and a lower-case letter). Ceiling: a lower-case copy fragment in a script escapes it; template text and attributes are checked exactly.
- "200% text" is the root font size at 200% (every type size is in `rem`).

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| New route | a later story adds `(app)/x/+page.svelte` | the a11y spec checks `/x` with no edit | a new `[param]` without samples fails the spec |
| New violation | a page gains an image without `alt` | axe fails `mise run e2e` and CI | N/A |
| Navigation | Home → Issues | the status region reads "Issues — Nothing here yet." | N/A |
| Reduced motion | `reducedMotion: 'reduce'` | nav link transition `0s`; Skeleton not animated | N/A |
| 1100px | any route | icon rail; focus on Issues shows the tooltip "Issues" | `Esc` closes it |
| 900px | `/settings/access` | only Access and Back; Back shows the list, Access current, same URL | N/A |
| Hard-coded copy | `<p>Hello</p>` in a component | the copy guard test fails | N/A |
| Retired label | catalogue value "Findings" | the copy test fails | N/A |

</frozen-after-approval>

## Code Map

- `web/src/lib/design/Sidebar.svelte`, `UserMenu.svelte`, `nav.ts`, `Surface.svelte`, `InlineError.svelte`, `Loaded.svelte`, `user.ts` -- the shell; labels, aria names, the search button, the user menu and the tab title move to the catalogue; Sidebar gains the rail (`MediaQuery` from `svelte/reactivity`, `max-width: 1279px`), Surface gains `open` and the stacked layout. Keep props-only (no `$app/*`).
- `web/src/routes/(app)/+layout.svelte` -- add the live region and the announcer context; sign-out error copy moves.
- `web/src/routes/(app)/**` -- every surface, `settings/+layout.svelte` (pass `open` = path is not `/settings`, from `+layout.ts`), `Panel.svelte`, `+error.svelte`, `[panel]/+page.ts`, `panels.ts`, `personal/+page.svelte`, `access/+page.svelte`, `access/config.ts` (`duration`, `roleRows` words through catalogue functions).
- `web/src/routes/sign-in/+page.svelte`, `web/src/lib/auth/session.ts`, `web/src/lib/envelope.ts` (`NO_ANSWER`) -- copy moves; behaviour unchanged.
- `web/src/lib/components/ui/skeleton/skeleton.svelte` -- drop `motion-safe:`; `ui/tooltip/` is new (shadcn).
- `web/src/lib/theme/theme.css` -- add the motion section; `guards.ts`/`guards.test.ts` -- add the motion rule and samples (keep the `j()` join trick).
- `web/src/app.html` -- `lang="en-GB"`.
- `web/src/routes/(app)/surfaces.test.ts`, `src/lib/auth/session.test.ts`, `src/lib/envelope.test.ts`, `e2e/*.spec.ts` -- literal expectations may stay; update any that change.
- `web/e2e/shell.spec.ts` -- the sign-in and preferences API pattern to reuse; `e2e/cluster.ts` -- `SESSION_COOKIE`, `bootstrapAdmin`.
- `okteto.yaml:80` -- the CI e2e spec list; add `e2e/a11y.spec.ts`.
- `AGENTS.md` layout -- add `messages` to `web/src/lib/{…}`.

## Tasks & Acceptance

**Execution:**
- [x] T1 `web/package.json`, `package-lock.json`, `web/src/lib/components/ui/tooltip/` -- add `@axe-core/playwright` `4.14.1` (exact); `npx shadcn-svelte@1.8.1 add tooltip`, keep the parts used, restyle to tokens (`ink-2`, `on-ink`, `text-13`, `rounded-sm`, no shadow, no motion) -- primitives
- [x] T2 new `web/src/lib/messages/catalogue.ts`, `catalogue.test.ts` -- the catalogue, glossary and review statuses; the retired-label, Running and spelling tests; the five statuses in enum order -- UX-DR33, UX-DR47
- [x] T3 new `web/src/lib/messages/copy-guard.ts`, `copy-guard.test.ts` -- the scanner (`svelte/compiler` `parse` for templates, `typescript` for literals); samples that fail and pass; `web/src` has no violation -- the hard-coded string lint
- [x] T4 every file in the Code Map that holds copy -- read strings from the catalogue; `app.html` `en-GB`; AGENTS.md layout -- one catalogue
- [x] T5 `theme.css`, `skeleton.svelte`, `guards.ts`, `guards.test.ts` -- the global motion rules and the guard -- reduced motion
- [x] T6 new `web/src/lib/design/announcer.ts`, `LiveRegion.svelte`; `Surface.svelte`, `(app)/+layout.svelte` -- the announcer context and the polite region -- live region
- [x] T7 `Sidebar.svelte`, `UserMenu.svelte`, `Surface.svelte`, `settings/+layout.svelte`, `+layout.ts`; `surfaces.test.ts` -- the rail with tooltips, the stacked layout with Back; component tests for the stacked Surface (open and closed) -- responsive
- [x] T8 new `web/e2e/a11y.spec.ts`, `web/e2e/routes.ts`; `okteto.yaml` -- route discovery; axe in both themes (theme restored in `finally`) plus a seeded violation that axe must find; keyboard sweep and focus outline; live region; reduced motion; the widths and 200% text; the 1100px tooltip on focus and `Esc`; the 900px Back -- e2e

**Acceptance Criteria:**

**Given** the shell from Story 1.6
**When** automated accessibility checks (axe, through the Playwright setup from Story 1.1) run in `mise run e2e` and CI
**Then** there are no WCAG 2.2 AA violations on any shell route, and a newly introduced violation fails the gate (UX-DR34)
**And** the check is wired so later stories' routes are included automatically, not opt-in.

**Given** keyboard-only use
**When** the user tabs through the shell
**Then** every control is reachable with a visible focus ring, tab order follows reading order, and no affordance is hover-only; selected rows use `aria-current`, segmented controls use `aria-pressed`, and field edges meet 3:1 at rest (UX-DR34, UX-DR36).

**Given** navigation between surfaces
**When** the route changes
**Then** a polite `aria-live` region announces the surface by title and summary ("Issues — 3 need attention today").

**Given** `prefers-reduced-motion: reduce`
**When** any transition would run
**Then** it is suppressed or reduced globally, via one shared motion setting rather than per-component checks; normal motion is quiet (0.16 s colour and background transitions, skeleton pulse) and progress updates in steps when reduced.

**Given** UI copy
**When** a component renders text
**Then** the string comes from an externalised message catalogue, with no concatenated sentences and no text baked into SVG; a lint/test fails on hard-coded user-facing strings in components (UX-DR33)
**And** the plain-label glossary (EXPERIENCE Glossary) and the five review-status labels — Not reviewed yet, Not impacted, Fix planned, Mitigated, Risk accepted — are defined once in the catalogue; UI copy is British English ("Licences"); a lint/test fails on any retired label from UX-DR47, with "Running" banned only as a group or status label (EXPERIENCE Open item 35).

**Given** viewport widths ≥ 1280px, 1024–1279px and < 1024px
**When** the shell renders
**Then** it shows respectively: the full sidebar with three columns; the icon rail (icons only, labels as tooltips on hover and focus and as accessible names, the search field as a ⌘K icon button, the user menu as the avatar) with list and detail side by side; and the icon rail with list and detail stacked in one column, where opening an item shows its detail with a Back link that returns to the list at the same place and selection, at the same URL — every layout fully operable (UX-DR35)
**And** a Playwright test checks every shell route at 1440, 1100 and 900 px wide, at 320 CSS px (400% zoom at 1280) and with 200% text: there is no horizontal page scroll (only the Exposure map and wide tables scroll inside their own area), and every control is visible and reachable by keyboard.

## Implementation Notes

## Spec Change Log

- 2026-12-04 -- Build planning (change `lozsymky`, `docs(story-1.7)`). The epic 1 context is current (no planning artifact is newer). Continuity from Story 1.6 (`done`): the shell, `Surface`, `Loaded`, the guards and the e2e sign-in pattern. Risk `normal`: no authentication, authorisation, signing or tamper evidence.
- 2026-12-04 -- Unattended: kept all goals at the multi-goal check and the full spec above the 1,600-token target (recommended). Reason: the ACs come from `epics.md` as one story, and a split changes story scope, which needs Correct Course.
- 2026-12-04 -- Unattended: no Open Questions. The rail width, the Back behaviour, the heuristic ceiling and the 200% text method are recorded under Decisions.
- 2026-12-04 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue", the first option). Status `ready-for-dev`.
- 2026-12-04 -- Linear: tasks T1-T8 published under INF-29 (INF-165 to INF-172, Todo); INF-29 moved to In Progress. The local drift gate (`plan --check`) exits 3 for stories 1.1, 1.2, 2.12, 3.2 and 10.1 (block refresh only, no identity step), as in Story 1.6.
- 2026-12-04 -- Build: the rail breakpoint is `(width < 80rem)` rather than `max-width: 1279px` (the same at the default 16px), and the e2e "200% text" sets the browser's default font size to 32px through CDP `Page.setFontSizes` (the root font size at 200%, per Decisions). Reason: with the root font set by a style, media queries keep the 16px base, so at 1280px the 252px sidebar clipped its rem-sized labels; in rem the rail and the stacked layout respond to text size as a reader's text-size setting does. The reflow test also fails on content cut off inside a box.
- 2026-12-04 -- Build: the axe check waits for running CSS transitions to end, since the theme arrives after the first paint and the 0.16 s colour transition otherwise gives axe mid-fade contrast (seen once in Dark). No rule is excluded or disabled.
- 2026-12-04 -- Build: `Surface` hides the list or the detail below 1024px with `max-lg:` classes (server-rendered tests can assert them); Back restores the list's scroll place and focuses its `aria-current` item. The settings unit cases now list `button:Back` for an open panel. The tooltip content gets `role="tooltip"` (bits-ui sets none) and skips `cn()`, whose merge drops `text-13` beside `text-on-ink`.
- 2026-12-04 -- Verification: `mise run check` exit 0 (`check: all steps passed`; Vitest 250 passed); `mise run e2e` 20 passed (a11y 8, install, shell, sign-in, smoke, theme) against the dev container with the new `web/build` copied in (`kubectl cp`, explicit context and namespace).
- 2026-12-04 -- Build review (iteration 0): 28 findings; 20 patched, 2 deferred (plus one Rust test flake seen during verification), 8 rejected (see the Review Triage Log). No intent gap or bad spec, so no loopback. The tool cannot re-engage the build worker, so Build applied the patches.
- 2026-12-04 -- Review patch: on a Settings panel change the live region says "Settings — <panel>" (the `current` prop of `Surface`), because the surface title and summary do not change and nothing else announced the panel; `/settings` itself still says the title and summary.
- 2026-12-04 -- Review patch: the copy guard also flags an acronym-, number- or capital-led phrase, a template part with an English function word, any literal in a user-facing attribute's expression, and copy-like static text on any component prop or `value`. `lib/theme/guards.ts` is skipped as a test-only rule file (its rule names are test output). Ceiling unchanged otherwise: a lower-case script fragment without a function word, and a `+` join in a template, still escape.
- 2026-12-04 -- Verification after the review patches: `mise run check` exit 0 (`check: all steps passed`; Vitest 271 passed) after one rerun: the first run failed once in `check:test-rust` with a connection reset in a Story 1.3 sign-in test (no Rust change here; deferred). `mise run e2e` 21 passed (a11y 9, install, shell, sign-in, smoke, theme) against the dev container with the new `web/build` copied in (`kubectl cp`, explicit context and namespace).
- 2026-12-04 -- Linear: INF-165 to INF-172 and INF-29 moved to In Review, each with an activity note (cycle `uwnrpvlp`). Spec `done` and sprint status `review`; the loop close stage pushes `develop` and closes the story after a green `ci-gate`.
- 2026-12-04 -- Close stage: CodeQL run 47310444816 still reported `js/incomplete-multi-character-sanitization` in the `text` helper of `surfaces.test.ts`: the Story 1.6 one-pass regex (`mrowspol`) did not satisfy the query. Change `ttzomkrw` splits the HTML on `<` instead of a regex replace; a local JavaScript CodeQL analysis gives no result; `mise run check` exit 0 (Vitest 271 passed).
- 2026-12-04 -- Closed (change `ooppzyqq`): CI run 47310444701 green for `f4e2ccd4`; sprint status and Linear INF-29 with INF-165 to INF-172 set to `done`. CodeQL run 47310444816 is red with 26 results: the 25 known Story 1.3/1.4 results and the test-helper result, fixed in change `ttzomkrw`. See "Closure".

## Review Triage Log

Build review, iteration 0 (layers: blind hunter BH, edge-case hunter EC, verification gap VG, acceptance auditor AA; model `anthropic/claude-fable-5-2`).

| # | Finding | Verdict | Route | Evidence |
| --- | --- | --- | --- | --- |
| 1 | axe runs only at 1280px, so the rail, tooltips, Back and the stacked layout are never analysed (BH, EC, VG, AA) | medium | patch | The theme test now runs axe at 1280, 1100 and 900 px in Light and Dark (78 runs, all clean). |
| 2 | The copy guard misses copy led by an acronym, a number or a value (`OIDC users whose…`, `${n} failed sign-ins in…`) (BH, EC, AA) | medium | patch | `PHRASE` and a function-word rule for template parts; new failing samples, and allowed samples for class lists and `${method} ${path}`. |
| 3 | Static props outside the listed names, `value`, and literals inside a user-facing attribute expression escape (BH, EC, AA) | medium | patch | Component props and `value` are checked for copy-like text; every literal in a user-facing attribute's expression is checked; new samples. |
| 4 | Snippet parameter defaults escape the guard (BH, EC) | low | reject | Rare, and the fix walks a new AST shape; within the recorded heuristic ceiling. |
| 5 | `new Error('…')` literals are exempt as logs (BH) | low | reject | `errorMessage` shows only `ApiError` messages, which come from the server; an `Error` message never reaches the UI today. |
| 6 | SvelteKit's own assertive title announcer also speaks, so navigation is announced twice (BH, AA) | low | reject | The framework announcer cannot be configured off; the frozen spec requires the polite title-and-summary region. |
| 7 | A change between Settings panels is not announced (BH, EC, AA) | medium | patch | `Surface` takes `current`; the Settings layout passes the panel label; e2e expects "Settings — Access". |
| 8 | The "content cut off" check fails on allowed scroll areas and on `truncate` (BH, EC, AA) | medium | patch | Only `hidden`/`clip` overflow without an ellipsis fails now. |
| 9 | `cn()` drops the type size in the Story 1.6 dropdown primitives (BH) | medium | defer | Pre-existing in Story 1.6 primitives; `deferred-work.md`. |
| 10 | The five review statuses and three nav labels are repeated as literals in `GLOSSARY` (BH, AA) | low | patch | `GLOSSARY` reads `REVIEW_STATUSES.*` and `shell.*`; the test checks all five. |
| 11 | The licence pattern bans the British verbs "licensed"/"licensing"; retired singulars pass (BH, AA) | low | patch | `/\blicenses?\b/i`; "Finding" and "Artifact" added; samples both ways. |
| 12 | A modified or middle click on a list link flips the stacked view (BH, EC, AA) | low | patch | `opening()` returns on a non-primary or modified click. |
| 13 | Rail tooltips add an `aria-describedby` that repeats the accessible name (BH) | low | patch | The nav triggers drop it; e2e asserts no description. |
| 14 | The motion guard misses `prefersReducedMotion`, `not-motion-*` and Svelte transition directives; the theme.css comment is wrong (BH, EC) | low | patch + defer | Guard and samples extended, comment corrected; the directives (Web Animations) go to Story 1.9 in `deferred-work.md`. |
| 15 | The `[panel]` samples are a hand copy, so a new folderless panel is skipped (BH, EC, AA) | medium | patch | `settings/layout.test.ts` fails unless the samples plus the panel folders equal `PANELS`. |
| 16 | `/sign-in` and an unknown panel get no a11y check; a mixed `x-[id]` segment times out (BH, AA) | false | reject | The AC covers shell routes; `/sign-in` is outside the shell. The unknown panel and mixed segments are not routes today. |
| 17 | After Back, opening the same panel from the user menu keeps the list shown (EC, AA) | medium | patch | The Settings layout counts navigations (`afterNavigate`) and `Surface` resets on each; e2e covers it at 900px. |
| 18 | A surface with content but no list hides it when stacked (EC) | low | patch | The detail hides only when a list exists. |
| 19 | The sidebar remounts when the width crosses 80rem, so focus drops (EC) | low | reject | Needs a resize while the sidebar holds focus; the fix merges two layouts into one tree. |
| 20 | "1 failed sign-ins" and "1 attempts"; unit words outside the catalogue (EC, AA) | low | patch | Singular forms in `usernameLimit`/`addressLimit`; unit words in `UNIT_WORDS`; unit tests. |
| 21 | The Settings load's `open` is never executed by a test (VG) | medium | patch | `settings/layout.test.ts` runs the load for `/settings`, `/settings/`, `/settings/access` and `/settings/nope`. |
| 22 | The rail's sign-out alert and compact user menu run in no test (VG) | medium | patch | The 1100px e2e opens the avatar menu, fails sign-out and expects the alert in view. |
| 23 | The 200% text pass never checks that the size took effect (VG, AA) | medium | patch | Each layout asserts the root font size (16px or 32px). |
| 24 | Back's scroll place and its `h1` fallback are not asserted (VG, AA) | medium | patch | New 900×300 test compares `scrollY`; Back from `/settings/nope` focuses the `h1`. |
| 25 | Side by side at 1100px and the rail at 900px are unasserted; unit tests read class names (AA) | low | patch | e2e asserts both; the class-name unit tests stay (the e2e proves the behaviour). |
| 26 | The glossary exemption applies to any property called `term` (AA) | low | patch | Scoped to the `GLOSSARY` declaration. |
| 27 | The rail search button shows a magnifier, not "⌘K" (AA) | maybe-false | reject | DESIGN.md reads "the search field reduced to a ⌘K icon button": the button opens ⌘K (Story 1.8) and its tooltip shows the key. If wrong it is only cosmetic. |
| 28 | A `+` join in a template and the static `app.html` title escape the guard (AA) | low | reject | Within the recorded heuristic ceiling; `app.html` holds only the pre-hydration fallback title. |

### Closure (2026-12-04)

Closed under `_bmad/custom/story-lifecycle.md` step 5, in the unattended loop (change `ooppzyqq`).

- Review: Build review layers (28 findings: 20 patched, 2 deferred, 8 rejected). Risk `normal`, so no separate Code Review. No required finding is open; the deferred items are in `deferred-work.md`.
- Local gate: `mise run check` exit 0 on the final patch `f4e2ccd4` (2026-12-04, close stage), and again on the CodeQL fix `ttzomkrw` (Vitest 271 passed).
- Push: `jj push --bookmark develop` moved `develop` forward from `ee35fec0` to `f4e2ccd4` (with the Story 1.6 CodeQL fix `mrowspol` and closure record `nkrrqxzq`); the pre-push fast checks passed (40 of 40).
- CI: run 47310444701 on `develop` commit `f4e2ccd41885`: `fast`, `cluster`, `e2e` and `ci-gate` succeeded (2026-12-04T10:04Z). https://github.com/Infantry-Cloud/Armoury/actions/runs/47310444701
- CodeQL: run 47310444816 failed with 26 results. 25 are the known Story 1.3/1.4 results in `auth` and its tests (`deferred-work.md`). One is `js/incomplete-multi-character-sanitization` at `web/src/routes/(app)/surfaces.test.ts:124`, which `mrowspol` did not remove. Change `ttzomkrw` removes it (local JavaScript CodeQL analysis: no result); the next `develop` push confirms it. CodeQL is outside `ci-gate`, so the story does not wait; the red run blocks the epic end.

## Design Notes

- The announcer is a context object made in `(app)/+layout.svelte` (`setAnnouncer`), so `lib/design` stays free of `$app/*` and `svelte/server` tests render `Surface` without it (`getAnnouncer()` may be undefined).
- Copy-like literal: `/^[A-Z][a-z’']*(?:[\s,.:;!?…—-]|$)/`, ignoring import and export sources, property keys, type positions and the arguments of `console.*` and `new Error(...)` (logs only). `'ApiError'`, `'GET'` and `'flex …'` pass; `'Sign-out did not work.'` and `'Light'` fail.
- Route discovery: strip `(group)` segments; `[panel]` samples are the panels without their own folder (`connections`, `sources`, `policy`, `signals`).
- Keyboard sweep: from `body`, press `Tab` until focus leaves the page or repeats; the reached list must equal the visible focusable elements in DOM order.

## Verification

**Commands:**
- `mise run check` -- expected: exit 0 (Vitest with the catalogue, copy-guard and guard tests; svelte-check; ESLint; build)
- `mise run e2e` (against `mise run dev`, the new `web/build` copied into the dev container) -- expected: `a11y.spec.ts`, `shell.spec.ts`, `sign-in.spec.ts`, `theme.spec.ts` and `smoke.spec.ts` pass

---
title: 'Story 1.8: Command palette and keyboard map'
type: 'feature'
created: '2026-12-04'
status: 'done'
baseline_commit: 'fa0f4b1995749a57c74869021c92ecc07ffc98f1'
route: 'dispatch'
risk: 'normal'
review_loop_iteration: 0
story_key: '1-8-command-palette-and-keyboard-map'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-1-context.md'
  - '{project-root}/_bmad-output/planning-artifacts/ux-designs/ux-Armoury-2026-11-06/EXPERIENCE.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** The shell's "Search or jump to…" button is inert and there is no keyboard map, so nothing is reachable from the keyboard, and the Settings → Personal shortcut switch (Story 1.5) controls nothing.

**Approach:** One action registry and one fixed keymap in `lib/command`; a shadcn `Command` palette in a 660px `Dialog` and one global key handler, both mounted in the `(app)` layout and both reading the registry; the palette's Keyboard shortcuts view and Settings → Personal render the same keymap. Frontend only.

## Boundaries & Constraints

**Always:**
- Registry: a context object made in `(app)/+layout.svelte` (like the announcer). An action is `{ id, label, group: 'issues' | 'software' | 'exposure' | 'actions', keywords?, run }`. Components add actions with `registerActions([...])`, which returns the unregister function (call it on destroy). Base actions: "Go to <surface>" for the seven nav items, "Switch theme…" and "Keyboard shortcuts".
- Keymap: one fixed list (v1, no custom bindings) of `{ keys, label, section: 'go' | 'lists' | 'actions', action? }`: `g h/s/i/e/r/t/p` → the seven "Go to" actions; `J` / `K` → `list.next` / `list.previous`; `/` → `list.search`; `⌘↵` → `review.save-next`; `x` → `view.export`; `?` → `palette.shortcuts`; `⌘K` and `Esc` are palette keys with no action. A key runs only an action that is registered, so every working shortcut has a palette entry; until a surface registers `list.search`, `review.save-next` or `view.export`, those keys do nothing.
- The Settings layout registers `list.next` / `list.previous` ("Next panel" / "Previous panel"): they open the next or previous panel, and stop at either end.
- Key handler (one `keydown` listener on `window`): `⌘K` / `Ctrl+K` toggles the palette everywhere, also in text fields; `⌘↵` / `Ctrl+↵` always runs `review.save-next` when registered. Single-key bindings are ignored when the target is an `input`, `textarea`, `select` or `contenteditable` element, during IME composition, with Ctrl, Meta or Alt held, while the palette is open, and unless the stored `single_key_shortcuts` is true (off until the preferences load). After `g`, a 1.5 s window takes one letter; any other key or the timeout cancels it. While the window is open, each nav item shows its letter in a `kbd` cap (`aria-hidden`), in the sidebar and the rail.
- Palette (DESIGN.md `command-palette`, `kbd`): 660px, canvas, `rounded-lg`, scrim, its shadow; an input row at 17px with a search icon and an `esc` cap; group headings at 13px 600 with counts; rows at 15px with the matched text underlined; active row forest / on-forest; the footer on paper with "↑ ↓ move · ↵ open · esc close" and "Also finds CVE IDs, package@version and fingerprints". It opens from `⌘K`, both sidebar search buttons and `?` (on the Keyboard shortcuts view). `Esc`, the scrim and a run action close it, and focus returns to the element that held it before. It runs an action only on `↵` or a click.
- Search is a pure function, not the `Command` filter (`shouldFilter={false}`): a label prefix ranks above a word start, a word start above a substring, a substring above a keyword match; groups are ordered by their best result, ties in the order Issues · Software · Exposure · Actions; an empty query lists every action in that order. No fuzzy matching.
- A polite live region inside the dialog says the result count ("4 results", "1 result") or the no-match sentence.
- No match: "No matches. Try a CVE ID, package@version or fingerprint." and then the common actions: Go to Issues, Go to Software, Go to Exposure, Switch theme….
- "Switch theme…" shows Light and Dark in the same dialog, the current one marked. A choice saves through `savePreferences` in the mutation scope `preferences` (as Personal does), updates the preferences query and closes the palette. A failed save keeps the palette open with `InlineError` and Try again.
- Keyboard shortcuts view and the Personal list: the EXPERIENCE.md layout (Go to · Lists · Actions; label left, Plex Mono caps right; the footer about Settings → Personal). Typing in the input returns to search. Personal shows the same groups under its switch.
- Every string in `lib/messages/catalogue.ts`.

**Never:**
- No second modal, drawer or toast; no Recent group; no custom bindings; no `t` or `e` binding; no CVE, `package@version` or fingerprint routing (Story 6.3); no API, server or migration change.

**Decisions (unattended, 2026-12-04):**
- EXPERIENCE Open item 13 was still open, and the AC requires it settled before Build. Set in EXPERIENCE.md (Interaction Primitives) with the recommended values, marked for Daniel to confirm: `g h` Home, `g s` Software, `g i` Issues, `g e` Exposure, `g r` Reports, `g t` Settings, `g p` Help; `t` and `e` unbound; the view layout above.
- The letter caps are `aria-hidden`: `aria-keyshortcuts` cannot express a key sequence.
- Shortcuts are off until the preferences load, so a user who turned them off never gets one.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Open in a field | focus in a text field, `Ctrl+K` | the palette opens | N/A |
| Go to | `g` then `i` on Home | Issues opens; letters show after `g`, then hide | N/A |
| Timeout | `g`, 2 s, `i` | nothing navigates; letters hidden | N/A |
| Switch off | shortcuts Off, `g` `i`, `?` | nothing; `⌘K` still opens | N/A |
| Search | type `iss` | Go to Issues first, "Iss" underlined; "1 result" announced | N/A |
| No match | type `zzz` | no-match sentence plus the four common actions | N/A |
| Theme | Switch theme… → Dark | Dark applies, persists, palette closes | save fails: inline error, Try again, palette stays open |
| Shortcuts view | `?` on any surface | the palette opens on Keyboard shortcuts; typing searches | N/A |
| Close | `Esc` after opening from the sidebar button | palette closes, focus on that button | N/A |
| List keys | `J` on `/settings/access` | `/settings/signals` opens; `K` on `/settings/connections` does nothing | N/A |

</frozen-after-approval>

## Code Map

- `web/src/routes/(app)/+layout.svelte` -- the only component that navigates: make the registry context, the base actions (`goto(resolve(href))`), the palette open state and the `keydown` listener; read `single_key_shortcuts` from the preferences query (`preferencesKey`, `loadPreferences`, shared cache with the root layout).
- `web/src/lib/design/Sidebar.svelte` -- both search buttons (full and rail, the `ponytail: inert` comments) get an `onSearch` prop; a `keyHints` prop shows the letters. Keep props-only (no `$app/*`).
- `web/src/lib/design/nav.ts` -- add the `g` letter to each `NavItem`; `nav.test.ts` checks the seven letters are unique.
- `web/src/lib/design/announcer.ts` -- the context pattern to copy for the registry.
- `web/src/routes/(app)/settings/+layout.svelte`, `panels.ts` -- register the panel actions; `PANELS` gives the order.
- `web/src/routes/(app)/settings/personal/+page.svelte` -- render the keymap under the shortcut switch; its save mutation (scope `preferences`) is the pattern for the theme page.
- `web/src/lib/theme/preferences.ts` -- `savePreferences` applies the theme; reuse, do not duplicate.
- `web/src/lib/messages/catalogue.ts` -- add a `palette` and a `keys` block; the copy guard (`copy-guard.ts`) scans the new files.
- `web/src/lib/components/ui/` -- shadcn primitives only; `tooltip/` shows the restyle pattern (tokens, no shadow, no motion classes).
- `web/src/lib/command/README.md` -- the folder exists with only this file.
- `web/e2e/theme.spec.ts`, `e2e/cluster.ts` -- the sign-in and preferences API pattern (restore the admin's preferences in `finally`); `e2e/a11y.spec.ts` checks routes only, so the new spec runs axe on the open palette.
- `okteto.yaml:80` -- the CI e2e spec list.

## Tasks & Acceptance

**Execution:**
- [x] T1 `web/src/lib/components/ui/command/`, `ui/dialog/` -- `npx shadcn-svelte@1.8.1 add command dialog`; keep the parts used; restyle to the palette tokens -- primitives
- [x] T2 new `web/src/lib/command/keymap.ts`, `search.ts`, `registry.ts` and their `*.test.ts` -- the keymap, the key guard and `g` window (fake timers), search ranking and match ranges, registration and unregistration; a test that every keymap binding resolves only to a registered action that the palette lists -- logic
- [x] T3 `web/src/lib/messages/catalogue.ts` -- palette, keymap and Personal copy -- one catalogue
- [x] T4 new `web/src/lib/command/Palette.svelte`, `KeyboardMap.svelte`; `(app)/+layout.svelte` -- the dialog, its pages (search, theme, shortcuts), the live region and the key handler -- the palette
- [x] T5 `Sidebar.svelte`, `nav.ts`, `nav.test.ts` -- search buttons open the palette; letter caps -- sidebar
- [x] T6 `settings/+layout.svelte`, `personal/+page.svelte`, `surfaces.test.ts` -- panel actions; the map on Personal; component tests for the letter caps and the Personal map -- surfaces
- [x] T7 new `web/e2e/palette.spec.ts`; `okteto.yaml` -- open from `⌘K` in a field, the button and `?`; focus return; search, underline and announcement; no match; theme switch (restored in `finally`); `g` navigation, timeout and the switch off; `J`/`K` in Settings; axe on the open palette in both themes -- e2e
- [x] T8 `web/src/lib/command/README.md` -- one paragraph: how a later story registers an action -- docs

**Acceptance Criteria:**

**Given** any surface
**When** the user presses `⌘K` / `Ctrl+K`
**Then** the shadcn `Command` palette opens as a 660px dialog with results grouped Issues · Software · Exposure · Actions (first result = best match); `↵` opens, `Esc` closes and returns focus; it traps focus, dims the page and never navigates on its own; results announce via polite `aria-live` (UX-DR6); a Recent group is not drawn (EXPERIENCE Open item 20)
**And** it offers navigation to every surface and "Switch theme…" (Light / Dark)
**And** the sidebar "Search or jump to…" field (Story 1.6) opens the same palette; typing a CVE ID, `package@version` or fingerprint routes to an Exposure answer once Story 6.3 lands; until then it shows the normal palette.

**Given** palette actions
**When** a later story adds an action
**Then** it registers into one palette action registry (composition, ARCH25), and a test asserts every registered keyboard shortcut also has a palette entry.

**Given** no match
**When** the user types an unknown term
**Then** the palette shows "No matches. Try a CVE ID, package@version or fingerprint." plus common actions.

**Given** the keyboard map
**When** the user presses `g` + a surface letter, `J`/`K`, `/`, `⌘↵`, `x`, `?` or `Esc`
**Then** they navigate (letters show beside each nav item after `G`), move through the list, focus the list search, save and go to the next issue, export, open the ⌘K palette on its Keyboard shortcuts view (the same dialog, no new modal), or close the topmost layer, and the same map is listed in Settings → Personal (UX-DR6, UX-DR7)
**And** the `g` letters for the renamed surfaces, any new meanings for `t` and `e`, and the layout of the palette's Keyboard shortcuts view are set in EXPERIENCE.md before this story starts Build (EXPERIENCE Open item 13)
**And** single-key shortcuts never fire while focus is in a text field, and a switch in Settings → Personal turns them off (persisted in `user_preferences`, WCAG 2.1.4); `⌘K` and `⌘↵` stay on.
**And** the bindings are fixed for v1; there is no custom key-binding setting (UX-DR7).

## Implementation Notes

## Spec Change Log

- 2026-12-04 -- Build planning (change `loklplqp`, `docs(story-1.8)`). The epic 1 context is current (no planning artifact is newer). Continuity from Story 1.7 (`done`): the catalogue and copy guard, the announcer context, the rail, `Surface`, the a11y e2e and the preferences e2e pattern. Risk `normal`: no authentication, authorisation, signing or tamper evidence.
- 2026-12-04 -- Unattended: EXPERIENCE Open item 13 settled in EXPERIENCE.md in this planning change (recommended values, marked for Daniel to confirm), because the AC requires it before Build. See Decisions.
- 2026-12-04 -- Unattended: no Open Questions remain; the open item, the letter caps and the shortcut default are under Decisions.
- 2026-12-04 -- Unattended: kept the full spec above the 1,600-token target (about 3,400 tokens; recommended, as in Story 1.7). Reason: the ACs come from `epics.md` as one story, and a split changes story scope, which needs Correct Course. Risk: a long spec for the implementation context.
- 2026-12-04 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue", the first option). Status `ready-for-dev`.
- 2026-12-04 -- Linear: tasks T1-T8 published under INF-30 (INF-173 to INF-180, Todo); INF-30 moved to In Progress. The local drift gate (`plan --check`) exits 3 for stories 1.1, 1.2, 2.12, 3.2 and 10.1 (block refresh only, no identity step), as in Story 1.7.
- 2026-12-04 -- Build: `shadcn-svelte@1.8.1 add command dialog` also changed `@lucide/svelte` (1.76.0 → 1.87.0) and `tailwind-variants` (4.0.2 → 3.3.1) and added `button`, `input`, `input-group` and `textarea`; the version changes and the unused primitives were reverted, and the kept Command and Dialog parts restyled to the palette tokens (no motion, the one product shadow). The Command list wraps its items in `Command.Viewport`, which the input's `aria-controls` names (axe `aria-required-attr` otherwise).
- 2026-12-04 -- Unattended: `J` with no Settings panel open (`/settings`) opens the first panel; `K` there does nothing. Letters match in either case (`J` or `j`).
- 2026-12-04 -- Unattended: the no-match common actions sit under a "Common actions" heading with its count; "Switch theme…" has the keywords Light and Dark; the theme page marks the current theme with a check and "Current". The Keyboard shortcuts view keeps an empty, hidden list for the input's `aria-controls`, and its map is a focusable named region so the keyboard can scroll it (axe `scrollable-region-focusable`).
- 2026-12-04 -- Verification: `mise run check` exit 0 (`check: all steps passed`; Vitest 301 passed). `mise run e2e` 31 passed (palette 10, a11y 9, install, shell, sign-in, smoke, theme) against the dev container with the new `web/build` copied in (`kubectl cp`, explicit context and namespace). The Build review layers have not run yet.
- 2026-12-04 -- Build review (iteration 0): 25 findings; 18 patched (one in part), 7 rejected, none deferred (see the Review Triage Log). No intent gap or bad spec, so no loopback. The tool cannot re-engage the build worker, so a fresh worker applied the patches from the triage list.
- 2026-12-04 -- Review patch: the theme save closes the palette through the `mutate` call's `onSuccess` with a close counter, and `closed()` reads `queryClient.isMutating` rather than `save.isPending`, which lags a timer tick behind `mutate` (an Esc right after a choice read `idle` and cut the palette off from the save). A new `lib/design/Kbd.svelte` holds the DESIGN.md `kbd` style for the three cap sites (third use).
- 2026-12-04 -- Verification after the review patches: `mise run check` exit 0 (`check: all steps passed`; Vitest 308 passed). `mise run e2e` 40 passed (palette 19, a11y 9, install, shell, sign-in, smoke, theme) against the dev container with the new `web/build` copied in (`kubectl cp --no-preserve=true`, explicit context and namespace).
- 2026-12-04 -- Linear: INF-173 to INF-180 and INF-30 moved to In Review, each with an activity note (cycle `koplmknw`). Spec `done` and sprint status `review`; the loop close stage pushes `develop` and closes the story after a green `ci-gate`.
- 2026-12-04 -- Closed (change `nnnqxnww`): CI run 47325459934 green for `bdb632e4`; sprint status and Linear INF-30 with INF-173 to INF-180 set to `done`. CodeQL run 47325460005 is red with the 25 known Story 1.3/1.4 results only. See "Closure".

## Review Triage Log

Build review, iteration 0 (layers: blind hunter BH, edge-case hunter EC, verification gap VG, acceptance auditor AA; model `anthropic/claude-fable-5-2`).

| # | Finding | Verdict | Route | Evidence |
| --- | --- | --- | --- | --- |
| 1 | After "Switch theme…" or "Keyboard shortcuts" is run from the palette, a close drops focus to `body` (BH, EC, VG, AA) | high | patch | `select()` closes, then `showPalette` sees `paletteOpen` false and stores the palette input as `returnTo`; three reviewers reproduced it on `localhost:8080`. |
| 2 | A mouse click on a page action leaves the input unfocused, so typing does not return to search (BH) | medium | patch | Probed: no active row and typing leaves the input empty; the dialog does not remount, so nothing autofocuses. |
| 3 | A held `⌘K` toggles on every auto-repeat (BH, EC) | low | patch | `KeyEvent` has no `repeat`; reproduced. The fix is a direct guard. |
| 4 | `Ctrl+Shift+K` (Firefox Web Console) is captured (BH) | low | patch | Only Alt is excluded; one condition fixes it. |
| 5 | `⌘↵` in the open palette would also run Save and next behind it once registered (BH, EC) | medium | patch | bits-ui Enter ignores modifiers; the handler does not check `paletteOpen()`. |
| 6 | A failed save error shows again on the next visit to the theme page (BH, AA) | low | patch | `save.reset()` runs only on close; probed. Direct reset on leaving the page. |
| 7 | A shadowed action id is lost when the newer owner unmounts (BH, EC) | low | reject | No two components register the same id today; the fix adds a per-id stack. |
| 8 | Key behaviour is derived from the display caps in the catalogue (BH) | low | reject | A caps edit fails the keymap tests, which pin the keys; separating them adds a field to every binding. |
| 9 | The shortcuts view footer says "↑ ↓ move · ↵ open", and the input reports an expanded hidden list (BH) | low | patch + reject | Footer: show only "esc close" on that page (direct). The hidden list is the recorded axe workaround; axe is clean. |
| 10 | The Personal hint says "⌘K and ⌘↵ always work" before ⌘↵ has an action; ⌘ shown on Windows (BH) | low | reject | The hint states the AC rule (they stay on with the switch off); DESIGN.md writes the keys as ⌘. |
| 11 | Group counts are part of the group's accessible name ("Actions 9") (BH) | low | reject | The count is useful to a screen-reader user; no rule broken. |
| 12 | Match ranges misalign when lower-casing changes the label length (BH, EC) | low | patch | Real for data labels in later stories; a one-line check gives no range then. |
| 13 | e2e misses focus return after page actions, the rail button, ⌘K and scrim close, the shortcut default during load, group headings, the plural announcement and the focus trap (BH, VG, AA) | medium | patch | VG gaps pre-verified; AA confirmed the trap comment has no assertion. |
| 14 | The key-cap style is repeated in three places and adds `border-b-2`; map rows lack the row-title weight (BH, AA) | low | patch | Third use (ARCH25): one `Kbd` in `lib/design` with the DESIGN.md `kbd` token; `font-semibold` on the row label. |
| 15 | Sprint status `in-progress` while the spec is `in-review` (BH) | false | reject | Step 5 sets the sprint status to `review`; the review was still running. |
| 16 | A keydown without a string `key` (Chrome autofill) throws (EC) | low | patch | Reproduced with a keyless event; a one-line type guard. |
| 17 | On a non-Latin layout `⌘K` gives another `key` and never opens the palette (EC) | medium | patch | `event.code === 'KeyK'` as a fallback for the one modified letter. |
| 18 | `g s` navigates while the user menu is open (EC) | low | patch | Reproduced; add `[role=menu]` and `[role=listbox]` to the guard selector. |
| 19 | Esc during a theme save, reopen, then success closes the reopened palette (EC) | low | patch | Reproduced with a delayed PUT; close through the `mutate` call's own `onSuccess`. |
| 20 | Esc during a theme save that then fails shows no error anywhere (EC) | medium | patch | Reproduced; keep the mutation state while pending so the reopened theme page shows it. |
| 21 | A disconnected opener (rail swap) gets no focus fallback (EC) | low | reject | Needs a resize across 80rem with the palette open; the fix adds a fallback branch. |
| 22 | The `g` hints stay behind the scrim when the palette opens by mouse (EC) | low | patch | Reproduced; close the window in `showPalette`. |
| 23 | The e2e `read()` does not check the status (EC) | low | patch | A failed GET would PUT the error envelope in `afterAll`. |
| 24 | The text-field guard is tested with a stub that ignores the selector (AA) | medium | patch | Removing `textarea` from the selector fails nothing; e2e keys in real fields. |
| 25 | The "palette lists it" test half is tautological; Settings action lifecycle untested (AA, VG) | low | patch | e2e: "Next panel" listed on Settings, gone after leaving, `J` inert. |

### Closure (2026-12-04)

Closed under `_bmad/custom/story-lifecycle.md` step 5, in the unattended loop (change `nnnqxnww`).

- Review: Build review layers (25 findings: 18 patched, 7 rejected, none deferred). Risk `normal`, so no separate Code Review. No required finding is open.
- Local gate: `mise run check` exit 0 on the final patch `bdb632e4` (2026-12-04, close stage; Vitest 308 passed).
- Push: `jj push --bookmark develop` moved `develop` forward from `f4e2ccd4` to `bdb632e4` (with the Story 1.7 CodeQL fix `ttzomkrw` and closure record `ooppzyqq`); the pre-push fast checks passed (40 of 40).
- CI: run 47325459934 on `develop` commit `bdb632e4d1f5`: `fast`, `cluster`, `e2e` and `ci-gate` succeeded (2026-12-04T11:41Z). https://github.com/Infantry-Cloud/Armoury/actions/runs/47325459934
- CodeQL: run 47325460005 failed with 25 results, all the known Story 1.3/1.4 Rust results in `auth` and its tests (`deferred-work.md`). The Story 1.6 JavaScript result is gone, so `ttzomkrw` is confirmed. Story 1.8 adds no result. CodeQL is outside `ci-gate`, so the story does not wait; the red run blocks the epic end.
- Linear: INF-30 and INF-173 to INF-180 moved to Done, each with an activity note (cycle `bdb632e4`).

## Design Notes

- Score per action: label prefix 3, word start 2, substring 1, keyword 0.5, else excluded; the match range comes from the label hit. `search('iss')` → `[{ group: 'actions', items: [{ id: 'go.issues', range: [6, 9] }] }]` for the label "Go to Issues".
- The `g` window is a small state machine in `keymap.ts` (`idle` → `pending(deadline)`), driven by the layout's listener with `setTimeout`, so tests need no DOM.

## Verification

**Commands:**
- `mise run check` -- expected: exit 0 (Vitest with the keymap, search, registry and copy-guard tests; svelte-check; ESLint; build)
- `mise run e2e` (against `mise run dev`, the new `web/build` copied into the dev container) -- expected: `palette.spec.ts`, `a11y.spec.ts`, `shell.spec.ts`, `theme.spec.ts` and the rest pass

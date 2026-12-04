---
title: 'Story 1.8: Command palette and keyboard map'
type: 'feature'
created: '2026-12-04'
status: 'ready-for-dev'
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
- [ ] T1 `web/src/lib/components/ui/command/`, `ui/dialog/` -- `npx shadcn-svelte@1.8.1 add command dialog`; keep the parts used; restyle to the palette tokens -- primitives
- [ ] T2 new `web/src/lib/command/keymap.ts`, `search.ts`, `registry.ts` and their `*.test.ts` -- the keymap, the key guard and `g` window (fake timers), search ranking and match ranges, registration and unregistration; a test that every keymap binding resolves only to a registered action that the palette lists -- logic
- [ ] T3 `web/src/lib/messages/catalogue.ts` -- palette, keymap and Personal copy -- one catalogue
- [ ] T4 new `web/src/lib/command/Palette.svelte`, `KeyboardMap.svelte`; `(app)/+layout.svelte` -- the dialog, its pages (search, theme, shortcuts), the live region and the key handler -- the palette
- [ ] T5 `Sidebar.svelte`, `nav.ts`, `nav.test.ts` -- search buttons open the palette; letter caps -- sidebar
- [ ] T6 `settings/+layout.svelte`, `personal/+page.svelte`, `surfaces.test.ts` -- panel actions; the map on Personal; component tests for the letter caps and the Personal map -- surfaces
- [ ] T7 new `web/e2e/palette.spec.ts`; `okteto.yaml` -- open from `⌘K` in a field, the button and `?`; focus return; search, underline and announcement; no match; theme switch (restored in `finally`); `g` navigation, timeout and the switch off; `J`/`K` in Settings; axe on the open palette in both themes -- e2e
- [ ] T8 `web/src/lib/command/README.md` -- one paragraph: how a later story registers an action -- docs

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

## Review Triage Log

## Design Notes

- Score per action: label prefix 3, word start 2, substring 1, keyword 0.5, else excluded; the match range comes from the label hit. `search('iss')` → `[{ group: 'actions', items: [{ id: 'go.issues', range: [6, 9] }] }]` for the label "Go to Issues".
- The `g` window is a small state machine in `keymap.ts` (`idle` → `pending(deadline)`), driven by the layout's listener with `setTimeout`, so tests need no DOM.

## Verification

**Commands:**
- `mise run check` -- expected: exit 0 (Vitest with the keymap, search, registry and copy-guard tests; svelte-check; ESLint; build)
- `mise run e2e` (against `mise run dev`, the new `web/build` copied into the dev container) -- expected: `palette.spec.ts`, `a11y.spec.ts`, `shell.spec.ts`, `theme.spec.ts` and the rest pass

---
title: 'Story 1.6: App shell, sidebar navigation and the empty Home page'
type: 'feature'
created: '2026-12-04'
status: 'done'
baseline_commit: 'b59c813258c8aababbecb6e9d2eb560d0a2bf194'
route: 'dispatch'
risk: 'normal'
review_loop_iteration: 0
story_key: '1-6-app-shell-sidebar-navigation-and-the-empty-home-page'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-1-context.md'
  - '{project-root}/_bmad-output/planning-artifacts/ux-designs/ux-Armoury-2026-11-06/DESIGN.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** After sign-in the user sees a placeholder page with a Sign out button. There is no sidebar, no surface routes, no Settings, no theme picker, no server-state cache and no loading or error pattern for later surfaces to reuse.

**Approach:** A `(app)` route group wraps every signed-in route in one shell (`lib/design/`): the black sidebar with the nav and the user menu, and a three-column `Surface` layout. Home, Software, Issues, Exposure, Reports and Help are static empty surfaces. Settings has a panel list; Personal and Access load through TanStack `svelte-query`, show a `Skeleton` on a cold load and the envelope `message` on an error.

## Boundaries & Constraints

**Always:**
- Sidebar per DESIGN.md `sidebar`, `nav-item`, `sidebar-search`, `user-menu`: 252px `ink`; the logo and the `wordmark`; the "Search or jump to… ⌘K" button; Home · Software · Issues · Exposure · Reports, a divider, Settings · Help (20px lucide icon + label, 54px); the active item `lime` / `ink` / 600 with `aria-current="page"`, mirroring the route; hover `ink-2`; focus ring lime on the sidebar. No top nav, no `<header>`.
- Routes: `/`, `/software`, `/issues`, `/exposure`, `/reports`, `/help`, `/settings`, `/settings/<panel>`. Home is active only on `/`; any other item is active on its path and below it.
- Each surface: list column (`paper`, `list-width`, `list-gutter`, 1px `rule` right) with the page title (30/600) equal to the nav label and one summary line; then the detail column (`canvas`). The tab title is `<label> · Armoury`.
- User menu: avatar (initials, `forest-3` → `forest`, `on-forest`), the username in `on-ink`, the role label in `side-muted`; a shadcn `DropdownMenu` with the name and role, **Personal settings** (to `/settings/personal`) and **Sign out**. A failed sign-out shows an alert in the sidebar foot.
- Settings list: Connections, Sources, Policy, Access, Signals, Personal, in that order, each a link to `/settings/<panel>`, the current one `forest` / `on-forest` with `aria-current="page"`. An unknown panel is a 404.
- Personal: a Light / Dark segmented control (`aria-pressed`) that saves through `PUT /api/v1/me/preferences` and applies at once; the single-key shortcut switch, saved the same way. Access: the read-only `GET /api/v1/auth/config` (bootstrap admin, session lifetimes, sign-in limits, OIDC settings or "off") and the users and roles (bootstrap admin is Admin; the OIDC claim values of each role), with a line that Helm values change it.
- Server state: one `QueryClient` in the root layout (`retry: false`; a query-cache `onError` logs each failed query). The preferences query (key with the username) drives the theme for the whole app; a save writes the cache. Sign-out clears the cache.
- A failed load or save renders the envelope `message` (a fallback in plain words when there is none) in an `InlineError` (`clay-wash`, `clay` icon, `role="alert"`, a small Try again). A failed save keeps the user's choice on screen.
- Components in `lib/design/` and the surface pages take data as props and never import `$app/*`; only `(app)/+layout.svelte` reads the route and navigates. Every new file opens with a purpose comment and passes the Story 1.5 guards.

**Never:**
- No ⌘K palette, keyboard map or shortcut list (Story 1.8), no icon rail, live region, message catalogue or axe check (Story 1.7), no banned-pattern guards (Story 1.9), no Issues badge (no posture API yet).
- No new API operation and no server change. No user list beyond the auth configuration.
- No shadow, drawer, toast or bare spinner. No shadcn primitive beyond the parts of `dropdown-menu` and `skeleton` that the shell uses.

**Decisions (unattended, 2026-12-04):**
- The summary line is the calm empty line: Home "No sources are connected yet."; Software, Issues, Exposure and Reports "Nothing here yet."; Help "Help is coming."; Settings "How Armoury is set up, and your own preferences."; a panel without content "Nothing here yet." Story 1.7 moves the strings into the catalogue.
- No control in this story needs a role above auditor: the theme and shortcut switches and Sign out are the user's own (Story 1.5). The auditor component test renders every surface and panel for an auditor and an admin, and asserts the same controls and no `disabled` or `aria-disabled` control. Later stories add their gated controls to it.
- The search button has no action until Story 1.8 wires the palette. Ceiling: a button that does nothing for one story.
- The shortcut list waits for Story 1.8 (EXPERIENCE Open item 13 still sets the letters); the switch persists now and takes effect in 1.8.
- `/settings` shows the panel list and an empty detail column; it does not redirect.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Nav | admin opens `/issues` | "Issues" title; only Issues has `aria-current` | N/A |
| Sub-route | `/settings/access` | Settings item active; Access row current | N/A |
| Theme save | Dark on Personal | `html.dark` at once, no reload; a reload stays Dark | N/A |
| Save fails | `PUT` answers 500 with an envelope | Dark stays pressed, theme unchanged, inline error with the envelope message and Try again | Try again repeats the save |
| Slow load | Access, `auth/config` delayed | `Skeleton` blocks shaped like the rows | N/A |
| Load fails | `auth/config` 500 `{error:{message}}` | that message in an inline error; no spinner | Try again refetches |
| No envelope | network failure or non-JSON | "The server did not answer. Try again." | N/A |
| Auditor | `/api/v1/me` role `auditor` | same sidebar and surfaces; no disabled control | N/A |
| Menu keys | focus on the user menu, `Enter` | menu opens; arrows move; `Esc` closes and focus returns to the trigger | N/A |
| Sign out | menu → Sign out | `/sign-in`, cache cleared, Light | 500: alert in the sidebar foot |
| Unknown panel | `/settings/nope` | 404 | N/A |

</frozen-after-approval>

## Code Map

- `web/src/routes/+layout.svelte` -- today applies `data.preferences.theme` in an `$effect`. Becomes: `QueryClientProvider`, the preferences query (enabled with `data.user`), theme from `themeFor(signedIn, preferences)`; keep `./layout.css`.
- `web/src/routes/+layout.ts` -- keep the session guard; drop the preferences load (it moves to the query). `layout.test.ts` loses its two preferences tests and expects `{ user }`.
- `web/src/routes/+page.svelte` -- the placeholder; move to `(app)/+page.svelte` as Home. Its sign-out logic moves to `(app)/+layout.svelte`.
- `web/src/lib/theme/preferences.ts` -- reuse `loadPreferences`, `savePreferences`, `applyTheme`; add `preferencesKey(username)` and `themeFor(signedIn, preferences)`; throw `ApiError` (below) so the envelope message survives.
- `web/src/lib/auth/session.ts` -- reuse `signOut`, the `User` type; unchanged.
- `web/src/lib/design/README.md`, `web/src/lib/components/ui/cn.ts` -- the brand-layer home and the `cn` helper that shadcn parts import.
- `web/src/lib/theme/theme.css` -- the token utilities to use: `bg-ink`, `bg-ink-2`, `border-ink-line`, `text-side-text`, `text-side-muted`, `text-on-ink`, `bg-lime`, `text-ink`, `bg-paper`, `bg-canvas`, `border-rule`, `bg-forest`, `text-on-forest`, `bg-row-hover`, `bg-chip`, `bg-clay-wash`, `text-clay`, `text-text-2`, `w-sidebar-width`, `w-list-width`, `px-list-gutter`, `h-nav-item-height`, `h-button-height-sm`, `text-12`…`text-40`, `wordmark`. Do not edit.
- `web/src/lib/theme/guards.ts` -- scans all of `web/src` (with `lib/components/ui`): no `text-sm`, `rounded-xl`, palette colours, opacity below 1 except `disabled:opacity-45`, no `shadow` rule here but keep primitives shadow-free.
- `api/openapi.yaml` -- `getAuthConfig` and the `AuthConfig` schemas exist; `web/src/lib/api/schema.d.ts` has their types. No change.
- `web/e2e/sign-in.spec.ts:60`, `web/e2e/theme.spec.ts:33,82,120` -- click a visible "Sign out" button; change to open the user menu, then the `menuitem`.
- `okteto.yaml:80` -- the CI e2e spec list; add `e2e/shell.spec.ts`.
- Mock reference: `_bmad-output/planning-artifacts/ux-designs/ux-Armoury-2026-11-06/mockups/greenhouse-final.html` (`.side`, `.brand`, `.s-search`, `.me`, `#logo` symbol; icons home, box, eye, target, doc, sliders, help).

## Tasks & Acceptance

**Execution:**
- [x] T1 `web/package.json`, `package-lock.json`, `web/src/lib/components/ui/dropdown-menu/`, `ui/skeleton/` -- add `@tanstack/svelte-query` `6.4.7` and `bits-ui` (exact); `npx shadcn-svelte@1.8.1 add dropdown-menu skeleton`; keep only the parts used (root, trigger, content, item, label, separator; skeleton); restyle to tokens (`canvas`, `rule` border, `text-14`, `rounded-sm`, no shadow) -- primitives
- [x] T2 new `web/src/lib/envelope.ts`, `envelope.test.ts` -- `ApiError` (status + message), `apiError(method, path, error, response)` (envelope `message` or "The server answered <status>."), `errorMessage(unknown)` (ApiError message, else "The server did not answer. Try again."); use it in `preferences.ts` -- envelope message (third use: two preference calls and the auth config)
- [x] T3 `web/src/lib/theme/preferences.ts`, `preferences.test.ts`, `web/src/routes/+layout.svelte`, `+layout.ts`, `layout.test.ts` -- the query client, the preferences query, `themeFor` (signed out: light; data: its theme; none: keep) with unit tests -- server state
- [x] T4 new `web/src/lib/design/nav.ts`, `nav.test.ts`, `Sidebar.svelte`, `UserMenu.svelte`, `user.ts` (`initials`, `roleLabel`), `Surface.svelte`, `InlineError.svelte`, `Loaded.svelte` (props: a query result, a `skeleton` and a `children(data)` snippet; Skeleton while pending, `InlineError` with `refetch` on error) -- the shell; tests: `isActive` for `/`, a sub-route and a prefix trap (`/settingsx`), `initials`
- [x] T5 new `web/src/routes/(app)/+layout.svelte`, `(app)/+page.svelte` (Home), `software/`, `issues/`, `exposure/`, `reports/`, `help/` `+page.svelte` -- shell wiring (`page.url.pathname`, sign-out: `signOut`, `queryClient.clear()`, `goto('/sign-in', { invalidateAll: true })`) and the static surfaces
- [x] T6 new `web/src/routes/(app)/settings/+layout.svelte`, `+page.svelte`, `[panel]/+page.ts`, `[panel]/+page.svelte`, `personal/+page.svelte`, `access/+page.svelte`, `access/config.ts`, `config.test.ts` -- panel list, 404 for unknown panels, Personal (theme and shortcut switches, mutation, inline error, kept choice), Access (`loadAuthConfig`, seconds in words, role mapping); test the formatting
- [x] T7 new `web/src/routes/(app)/surfaces.test.ts`, `query-harness.svelte` -- `svelte/server` `render` of every surface and panel (seeded `QueryClient`) for auditor and admin: titles equal labels, one summary line, same controls, no `disabled`/`aria-disabled`; `Loaded` shows a skeleton when pending and the message on error; the Sidebar marks exactly one `aria-current`
- [x] T8 new `web/e2e/shell.spec.ts`; `sign-in.spec.ts`, `theme.spec.ts`, `okteto.yaml` -- one sign-in: nav order and active item on each route, no `banner`; user menu by keyboard (Enter, ArrowDown, Esc returns focus) and Personal settings; Personal Dark applies without reload and persists, restored in `finally`; a 500 on save keeps Dark pressed and shows the message; Access shows the admin username and OIDC off; delayed and failing `auth/config` (route) show the skeleton and the message; `/api/v1/me` routed to an auditor shows every surface with no disabled control; a 500 sign-out shows the alert; then sign-out to `/sign-in` -- e2e

**Acceptance Criteria:**

**Given** a signed-in user
**When** the app loads
**Then** a 252px black sidebar shows the wordmark, the "Search or jump to… ⌘K" field, the nav Home · Software · Issues · Exposure · Reports, a divider, then Settings · Help (20px icon + label, 54px items), with the active item lime (ink text, weight 600) mirroring the route, and the user menu at the foot; there is no top nav and no page header (UX-DR5, UX-DR43)
**And** every surface uses the three-column master-detail layout (sidebar · list column · tabbed detail column) with the page title equal to the sidebar label and one summary line under it (UX-DR37); surfaces without content yet show a calm "nothing here yet" line — no eyebrow, heading block, accent rule or illustration
**And** the user menu shows the signed-in name and role and opens Personal settings (Settings → Personal) and Sign out (Story 1.3); `Enter`/`Space` opens it, arrows move, and `Esc` closes it and returns focus; Help opens a placeholder until its screen is designed (EXPERIENCE Open item 24, O17) (UX-DR4, UX-DR5, UX-DR43, UX-DR44).

**Given** nothing is connected
**When** Home loads
**Then** it shows the title "Home" and states that no sources are connected yet (UX-DR29 base; setup actions arrive with Stories 2.2 and 3.2).

**Given** Settings
**When** it opens
**Then** it shows a panel list in the list column, grouped as Connections, Sources, Policy, Access, Signals and Personal, each panel on its own route `/settings/<panel>` (UX-DR28)
**And** this story fills Settings → Personal (the Light / Dark theme switch, which applies instantly and persists, Story 1.5; the keyboard shortcut list and the switch that turns single-key shortcuts off, wired in Story 1.8) and Settings → Access (the read-only resolved auth configuration and the users/roles view); later stories add their panels to the same list.

**Given** an auditor session
**When** any surface renders
**Then** mutation controls are absent from the DOM rather than disabled (UX-DR31), proven by a component test.

**Given** the web app structure
**When** the shell is built
**Then** server state uses TanStack `svelte-query` over the generated TS client, local state uses Svelte 5 runes, surface components live with their routes, and only shared shadcn-svelte primitives live in `lib/components/ui` (ARCH26, ARCH12).

**Given** a slow or failing API
**When** a surface loads
**Then** a layout-mirroring `Skeleton` appears during the cold load and errors render the envelope `message` — never a bare spinner (UX-DR32).

## Implementation Notes

## Spec Change Log

- 2026-12-04 -- Build planning (change `rpxzwuyn`, `docs(story-1.6)`). The epic 1 context is current (no planning artifact is newer). Continuity from Story 1.5 (`done`): the tokens, `preferences.ts`, the guards and the deferred shadcn variables (not needed: the sidebar is a brand component, not the shadcn `Sidebar`). Risk `normal`: no authentication, authorisation, signing or tamper evidence; the server RBAC is unchanged and hidden controls are presentation only.
- 2026-12-04 -- Unattended: kept the full spec (above the 1,600-token target). Reason: the ACs come from `epics.md`, and a split changes story scope, which needs Correct Course.
- 2026-12-04 -- Unattended: no Open Questions. The empty-surface copy, the auditor test scope, the inert search button, the shortcut list deferral and `/settings` without a redirect are recorded under Decisions.
- 2026-12-04 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue", the first option). Status `ready-for-dev`.
- 2026-12-04 -- Linear: tasks T1-T8 published under INF-28 (INF-157 to INF-164, Todo); INF-28 moved to In Progress. The local drift gate (`plan --check`) exits 3 for stories 1.1, 1.2, 2.12, 3.2 and 10.1 (block refresh only, no identity step), as in Story 1.5.
- 2026-12-04 -- Build: added `(app)/settings/+layout.ts` (the current panel from `url`), `settings/panels.ts` and `settings/Panel.svelte`, so the Settings layout marks its panel without reading `$app` state.
- 2026-12-04 -- Build: `svelte/no-navigation-without-resolve` is disabled inline on the sidebar, user-menu and panel links: `lib/design` and the surfaces never import `$app/paths`, and the app has no base path (a `ponytail:` note names the upgrade).
- 2026-12-04 -- Build: `preferences.test.ts` expects the new envelope wording ("The server answered 502.", the envelope message on a 400) instead of the bare status code.
- 2026-12-04 -- Build: verified with `mise run check` (all steps passed) and `mise run e2e` (12 passed, including `shell.spec.ts`) against the dev container with `web/build` copied in (`kubectl cp`, explicit context and namespace).
- 2026-12-04 -- Build review (iteration 0): 28 findings; 19 patched, 1 deferred, 8 rejected (see the Review Triage Log). No intent gap or bad spec, so no loopback. The tool cannot re-engage the build worker, so Build applied the patches.
- 2026-12-04 -- Review patch: a body without an envelope message now gives "The server did not answer. Try again." (the frozen matrix row "No envelope") instead of "The server answered <status>." from task T2; the status stays on `ApiError` for the logs. `envelope.test.ts` and `preferences.test.ts` follow the matrix.
- 2026-12-04 -- Review patch: `bits-ui` 2.22.0 pulls its peer `@internationalized/date` 3.12.4, pinned exactly in `web/package.json` (no source imports it).
- 2026-12-04 -- Verification after the review patches: `mise run check` exit 0 (Vitest 189 passed, svelte-check 0 errors, `check: all steps passed`); `mise run e2e` 12 passed against the dev container with the new `web/build` copied in (`kubectl cp`, explicit context and namespace).
- 2026-12-04 -- Linear: INF-157 to INF-164 and INF-28 moved to In Review, each with an activity note (cycle `smvnzwst`). Spec `done` and sprint status `review`; the loop close stage pushes `develop` and closes the story after a green `ci-gate`.
- 2026-12-04 -- Close stage: CodeQL run 47295008515 found a new `js/incomplete-multi-character-sanitization` in the `text` helper of `surfaces.test.ts` (the separate `<!--` replace). Change `mrowspol` strips comments and tags in one `<[^>]*>` pass; `mise run check` exit 0 (Vitest 189 of 189).
- 2026-12-04 -- Closed (change `nkrrqxzq`): CI run 47295008276 green for `ee35fec0`; sprint status and Linear INF-28 with INF-157 to INF-164 set to `done`. CodeQL run 47295008515 is red with 26 results: the 25 known Story 1.3/1.4 results and the new test-helper result, fixed in change `mrowspol`. See "Closure".

## Review Triage Log

Build review, iteration 0 (layers: blind hunter BH, edge-case hunter EC, verification gap VG, acceptance auditor AA; model `anthropic/claude-fable-5-2`).

| # | Finding | Verdict | Route | Evidence |
| --- | --- | --- | --- | --- |
| 1 | `/settings/nope` renders SvelteKit's default error page without the shell (BH, EC, AA) | medium | patch | No `+error.svelte` under `(app)`. Added `settings/+error.svelte` (a "Not found" panel under the panel list); component and e2e assert the shell stays. |
| 2 | A failed background refetch replaces loaded data with the error (BH, EC) | medium | patch | TanStack sets `isError` with data kept; `refetchOnWindowFocus` is on. `Loaded` now shows the error only without data; new `Loaded` test. |
| 3 | Two quick switch clicks send parallel full-replacement PUTs that can land out of order (BH, EC) | medium | patch | Mutation `scope: { id: 'preferences' }` serialises them; the pressed option sends nothing. |
| 4 | Personal is blank when preferences answer `null` (401) (BH, EC, VG, AA) | low | patch | `{#if stored}` had no else; now an inline "Your session has ended. Sign in again." |
| 5 | Failed saves are not logged, though the NOTE says every failure is (BH, EC) | low | patch | Added a `MutationCache` `onError`. |
| 6 | Try again cancels an in-flight refetch on each click (EC) | low | patch | `refetch({ cancelRefetch: false })`. |
| 7 | A browser that reports offline pauses every query and save (EC) | low | patch | `networkMode: 'always'` for queries and mutations. |
| 8 | `duration` drops all but the two largest parts (93,599 s reads "1 day 1 hour") (BH) | low | patch | Every non-zero part kept; test updated to the exact words. |
| 9 | A non-JSON error shows "The server answered 502." against the frozen matrix row (AA) | medium | patch | `apiError` falls back to `NO_ANSWER`; T2's wording yields to the frozen matrix (Spec Change Log). |
| 10 | The auditor component test compares two identical renders (AA) | medium | patch | Each case now lists its exact controls, for auditor and admin; a new control fails until listed. |
| 11 | No test reads the summary lines (AA) | medium | patch | Each case asserts its summary text. |
| 12 | The single-key shortcut switch is asserted nowhere (VG, AA) | medium | patch | Component test asserts On pressed; e2e clicks Off and reads `single_key_shortcuts: false` with Dark kept. |
| 13 | The OIDC rows and sign-in limit sentences are never rendered with distinct data (VG) | medium | patch | New component case with OIDC on and distinct window and block values. |
| 14 | The auditor e2e check can pass before Personal and Access render (BH) | medium | patch | Waits for `[aria-busy="true"]` to reach 0 first. |
| 15 | The Home URL assertion matches any URL; Home was never reached by a click (BH) | low | patch | Anchored pattern; Home is clicked last. |
| 16 | Space, the arrow movement and the sidebar sizes are unasserted (AA) | low | patch | e2e: Space opens, ArrowDown moves focus to another item, sidebar 252 px, items 54 px, active lime and 600. |
| 17 | `theme.spec.ts` uses a bits-ui attribute selector (BH) | low | patch | Role locator with the username. |
| 18 | `theme.spec.ts` checks Light before the preferences answer arrives (AA) | low | patch | Waits for the preferences response after the reload. |
| 19 | `session.ts` keeps its own copy of the no-answer string (BH) | low | patch | Imports `NO_ANSWER` from `envelope.ts`. The other `session.ts` errors are not shown to users; unchanged. |
| 20 | Nothing tests that sign-out clears the cache (BH, VG, AA) | low | defer | Nothing leaks today (preferences keyed by user; `auth/config` is the same for every role). A proof needs a second sign-in against the address limit. `deferred-work.md`. |
| 21 | The whole shell paints Light before a Dark answer (BH) | low | reject | Before, the page was the blank light canvas for the same wait; the `ponytail:` note still describes the flash and its upgrade path. |
| 22 | The sign-out alert has no Try again and stays after navigation (BH, EC) | low | reject | Rare (sign-out failure); the menu offers Sign out again. A fix adds navigation hooks. |
| 23 | Sign-out during an in-flight PUT can turn the sign-in page Dark (EC) | low | reject | Needs a save and a sign-out within one request; the fix changes `savePreferences` and its Story 1.5 test. |
| 24 | `shell.spec.ts` is one long test (BH) | low | reject | One sign-in per run by design (address limit); Playwright names the failing line. |
| 25 | The new peer dependency is not in the spec; `bits-ui` sits in devDependencies (BH) | low | reject | The fix edits the spec; recorded in the Change Log. Every web package is bundled, so the section makes no difference (`@lucide/svelte` is a devDependency too). |
| 26 | The shortcut list is missing from Personal (EC) | false | reject | The frozen Decisions defer the list to Story 1.8 (EXPERIENCE Open item 13). |
| 27 | `nav.test.ts` and the `PANELS` assertion restate constants (AA) | low | reject | Harmless; `shell.spec.ts` asserts the rendered order. |
| 28 | Access answers a 401 with an error whose Try again cannot succeed (BH) | low | reject | The inline error shows the server's 401 envelope message; any navigation reruns the session guard and goes to `/sign-in`. |

### Closure (2026-12-04)

Closed under `_bmad/custom/story-lifecycle.md` step 5, in the unattended loop (change `nkrrqxzq`).

- Review: Build review layers (28 findings: 19 patched, 1 deferred, 8 rejected). Risk `normal`, so no separate Code Review. No required finding is open; the deferred item is in `deferred-work.md`.
- Local gate: `mise run check` exit 0 on the final patch `ee35fec0` (2026-12-04, close stage), and again on the CodeQL fix `mrowspol`.
- Push: `jj push --bookmark develop` moved `develop` forward from `9364fac9` to `ee35fec0` (with the Story 1.5 CodeQL fix `c7b3b5cb` and closure record `88100759`); the pre-push fast checks passed.
- CI: run 47295008276 on `develop` commit `ee35fec0ef45`: `fast`, `cluster`, `e2e` and `ci-gate` succeeded (2026-12-04T08:20Z). https://github.com/Infantry-Cloud/Armoury/actions/runs/47295008276
- CodeQL: run 47295008515 failed with 26 results. 25 are the known Story 1.3/1.4 results in `auth` and its tests (`deferred-work.md`). The Story 1.5 `js/identity-replacement` result is gone. One is new: `js/incomplete-multi-character-sanitization` at `web/src/routes/(app)/surfaces.test.ts:122`. Change `mrowspol` removes it; the next `develop` push confirms it. CodeQL is outside `ci-gate`, so the story does not wait; the red run blocks the epic end.

## Design Notes

- `svelte/server` `render` works under the existing Vitest node environment (checked during planning), but `$app/state` throws there. Hence components take `pathname`, `user` and callbacks as props.
- `createQuery` needs a `QueryClient` in context, and its context key is private. `query-harness.svelte` calls `setQueryClientContext(client)` and renders the page under test; the test seeds data with `client.setQueryData`.
- `Loaded` is the shared cold-load and error pattern for this and every later surface:

```svelte
<Loaded query={config}>
  {#snippet skeleton()}<Skeleton class="h-6 w-48" />…{/snippet}
  {#snippet children(data)}<AuthConfigRows config={data} />{/snippet}
</Loaded>
```

## Verification

**Commands:**
- `mise run check` -- expected: exit 0 (`web` runs Prettier, ESLint, svelte-check, the build, Vitest with the guards and the new tests)
- `mise run e2e` (against `mise run dev`, `web/build` copied into the dev container) -- expected: `shell.spec.ts`, `sign-in.spec.ts`, `theme.spec.ts` and `smoke.spec.ts` pass

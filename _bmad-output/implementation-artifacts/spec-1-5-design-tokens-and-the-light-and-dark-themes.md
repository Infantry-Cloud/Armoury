---
title: 'Story 1.5: Design tokens and the Light and Dark themes'
type: 'feature'
created: '2026-12-04'
status: 'done'
baseline_commit: 'd130ef525176f8ee3d851fb1d87547d9c0ba727f'
route: 'dispatch'
risk: 'normal'
review_loop_iteration: 0
story_key: '1-5-design-tokens-and-the-light-and-dark-themes'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-1-context.md'
  - '{project-root}/_bmad-output/planning-artifacts/ux-designs/ux-Armoury-2026-11-06/DESIGN.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** The web app still has the shadcn neutral theme and Inter. There are no Armoury tokens, no Dark theme, no per-user theme preference, and nothing stops a component from using a raw colour, a stray size or a third font.

**Approach:** One theme stylesheet in `web/src/lib/theme/` holds every DESIGN.md token (Light in `:root`, Dark in `.dark`, the same variable names) and maps them onto the shadcn variables and the Tailwind v4 theme. The fonts come from npm Fontsource packages and are bundled into the build. A new `preferences` capability stores the theme and the single-key-shortcut switch per user behind `GET`/`PUT /api/v1/me/preferences`. Vitest guards compare the tokens with DESIGN.md, compute the contrast pairs, and scan `web/src` for banned colours, sizes, families and opacity.

## Boundaries & Constraints

**Always:**
- Token values are the exact DESIGN.md frontmatter hex values. Dark redefines the same variable names under `.dark`. No variable name ends in `-dark`. `print-*` tokens do not go into the web app.
- Only the theme stylesheet holds hex values, `font-size`, `font-family` and `font-weight` declarations.
- The Tailwind type scale has only the nine sizes (`text-12` … `text-40`), the weights 400/500/600 and the families sans and mono. The 22px Bold Italic wordmark is one `wordmark` utility in the theme stylesheet. `tabular-nums` is the base numeral style.
- The fonts are bundled from exact-pinned npm packages (`@fontsource-variable/ibm-plex-sans`, `@fontsource/ibm-plex-mono`). No CDN, so the app works air-gapped.
- Preferences: `user_preferences` keyed by `user_id` (`<issuer>#<sub>` or `bootstrap-admin`). A user without a row gets `{theme: light, single_key_shortcuts: true}`. Every role reads and writes only its own row. `PUT` replaces both fields.
- The app applies the theme by the `dark` class on `<html>` and never reads `prefers-color-scheme`.

**Never:**
- No theme picker or Settings page (Story 1.6), no shortcut behaviour (Story 1.8), no svelte-query (Story 1.6), no brand components in `lib/design/`.
- No theme in `localStorage` or a cookie: the server is the only store.
- No new shadcn primitive and no edit of generated code.
- No contrast or token rule for the Typst print palette (later reports story).

**Decisions (unattended, 2026-12-04):**
- The ban on opacity is static: every `opacity` below 1 and every text-colour alpha modifier (`text-x/50`) fails, except `disabled:opacity-45` and `opacity: 0.45` in a `:disabled` rule. Ceiling: it cannot see if an element holds text, so it is stricter than DESIGN.md.
- `tabular-nums` is set once on `html`, which covers every data role.
- Ponytail: before the first preferences answer, the blank page shows the light canvas. Ceiling: a short light flash for a dark user on a cold load. Upgrade path: an inline paint hint in `app.html`.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| New user | `GET /api/v1/me/preferences`, no row | 200 `{theme: "light", single_key_shortcuts: true}` | N/A |
| Save | `PUT` `{theme: "dark", single_key_shortcuts: true}` | 200 with the stored body; a later `GET` from another session of the same user gives `dark` | N/A |
| Any role | auditor or analyst `PUT` | 200; only its own row changes | N/A |
| Bad body | unknown theme, a missing field, not JSON | 400 `invalid_request` envelope; no row change | N/A |
| No session | `GET` or `PUT` without a cookie | 401 `unauthenticated` | N/A |
| Store down | the database fails | 500 `internal` envelope | error log without the session ID |
| OS dark | a new user, browser `prefers-color-scheme: dark` | the app shows Light | N/A |
| Signed out | the sign-in page | Light; no preferences call | N/A |

</frozen-after-approval>

## Code Map

- `api/openapi.yaml` -- new path `/api/v1/me/preferences`, tag `preferences`: `getMyPreferences` (GET, 200 `Preferences`, 401) and `updateMyPreferences` (PUT, required body `Preferences`, 200 `Preferences`, 400, 401). Both `x-armoury-role: auditor`, session security. Schemas `Theme` (enum `light`, `dark`) and `Preferences` (required `theme`, `single_key_shortcuts` boolean). Then `mise run gen:api`; it rewrites the Rust server, `web/src/lib/api/schema.d.ts` and `control-plane/src/auth/generated/operations.json`.
- `control-plane/migrations/0003_user_preferences.sql` -- `public.user_preferences (user_id text PK, theme text NOT NULL CHECK (theme IN ('light','dark')), single_key_shortcuts boolean NOT NULL, updated_at timestamptz NOT NULL DEFAULT now())`, `COMMENT ... 'User preferences: operational, not evidence.'`.
- `control-plane/src/postgres/migrate.rs:163` -- add `GRANT SELECT, INSERT, UPDATE, DELETE ON public.user_preferences TO {app}` beside the sessions grant.
- `control-plane/src/auth/session.rs` `touch` -- also return `user_id`. `auth/api.rs` `Claims` -- add `pub user_id: String`; update `Claims::new`, `Auth::sign_in` (`BOOTSTRAP_ADMIN_ID`) and the `rbac.rs:418` unit test.
- New `control-plane/src/preferences/mod.rs` -- capability: `Store { pool }` with `get(user_id)` (default when no row) and `put(user_id, &models::Preferences)` (upsert), and `impl armoury_httpapi::apis::preferences::Preferences for Api` (pattern of `auth/api.rs`; a store error logs and returns `Err(())`, which `ErrorHandler` turns into 500).
- `control-plane/src/httpapi/mod.rs` `Api`, `control-plane/src/main.rs` -- add the `preferences` field and wire it with the shared pool. Check the unit-test builders of `Api` in `httpapi/tests.rs` and `route_test.rs`.
- `control-plane/tests/` -- new `preferences.rs` (test-db, pattern of `roles.rs`: `Store::create`, `session_for`). `grants.rs` -- privileges and comment of `user_preferences`. `roles.rs` -- add both operation IDs to the expected list.
- `web/package.json` -- remove `@fontsource-variable/inter`; add `@fontsource-variable/ibm-plex-sans` `5.3.0` and `@fontsource/ibm-plex-mono` `5.3.0` (both OFL-1.1, registry-signed).
- New `web/src/lib/theme/theme.css` -- the font imports (`wght.css`, `wght-italic.css`, mono `400.css`); `:root` and `.dark` with every non-print DESIGN.md colour role as `--<role>` and the shadcn variables from the DESIGN.md "shadcn mapping" table as `var(--<role>)`; `color-scheme` light / dark; `@theme inline` with `--color-<role>` and the shadcn colours; `@theme` resets `--text-*`, `--font-weight-*`, `--font-*`, `--radius-*` to `initial` and sets only the DESIGN.md values, plus `--spacing-<name>` for each DESIGN.md layout token (same names); `@utility wordmark`; base layer: canvas and text, `tabular-nums`, `::selection` lime on ink, the focus ring. `web/src/routes/layout.css` imports it and drops the old tokens; `components.json` keeps `layout.css`.
- New `web/src/lib/theme/preferences.ts` -- `loadPreferences(fetch)` (401 gives null), `savePreferences(preferences)` (PUT, then `applyTheme`), `applyTheme(theme, root = document.documentElement)`. Same client pattern as `web/src/lib/auth/session.ts`.
- `web/src/routes/+layout.ts`, `+layout.svelte`, `layout.test.ts` -- load the preferences for a signed-in user; the layout applies `data.preferences?.theme ?? 'light'` in an `$effect`; mock the new module in the test.
- `web/src/routes/+page.svelte`, `web/src/routes/sign-in/+page.svelte` -- move to the token classes (`text-14`, `text-30`, `rounded-sm`, `border-input`, `text-destructive` and so on) so that the guards pass.
- New `web/src/lib/theme/design.ts` -- reads the DESIGN.md frontmatter (`colors`, `rounded`, `spacing`) with a small line parser (no YAML dependency) for the tests. Path: `../_bmad-output/planning-artifacts/ux-designs/ux-Armoury-2026-11-06/DESIGN.md` from `web/`.
- New `web/src/lib/theme/guards.ts` -- the source scanner (`web/src/**/*.{svelte,ts,css}`, without `lib/api/` and `theme.css`): raw hex, a `-dark` token reference, a size other than the nine or an arbitrary `text-[…]`, a `font-family` or `font-[…]` or a weight outside 400/500/600, and the opacity rule.

## Tasks & Acceptance

**Execution:**
- [x] T1 `api/openapi.yaml`, generated files -- the two preference operations and schemas, `mise run gen:api` -- contract first
- [x] T2 `control-plane/migrations/0003_user_preferences.sql`, `postgres/migrate.rs`, `auth/session.rs`, `auth/api.rs`, `auth/mod.rs`, `auth/rbac.rs`, new `preferences/mod.rs`, `httpapi/mod.rs`, `main.rs` -- table, grant, `Claims.user_id`, the capability and its wiring -- server
- [x] T3 `control-plane/tests/preferences.rs`, `grants.rs`, `roles.rs` -- each row of the I/O matrix on the server side (default, save, other session, auditor and analyst own row only, bad bodies, 401), grant and comment -- `check:test-db`
- [x] T4 `web/package.json`, `package-lock.json`, `web/src/lib/theme/theme.css`, `web/src/routes/layout.css` -- fonts and every token -- theme
- [x] T5 `web/src/lib/theme/preferences.ts`, `preferences.test.ts`, `+layout.ts`, `+layout.svelte`, `layout.test.ts` -- load, save and apply without reload; unit tests: default, `savePreferences` sets the class without navigation, 401 gives null, the layout loads preferences only with a user -- runtime
- [x] T6 `web/src/lib/theme/design.ts`, `tokens.test.ts`, `contrast.test.ts`, `guards.ts`, `guards.test.ts` -- tokens equal DESIGN.md (colours Light and Dark, shadcn mapping, radii, layout tokens, the nine sizes, the families); WCAG contrast of every DESIGN.md Contrast-table pair ≥ 4.5 in both themes (alpha composited) and ≥ 3 for `field-border` on canvas, paper and chip and the focus ring; the source scan with a self-check that a bad sample of each rule fails -- AC guards
- [x] T7 `web/src/routes/+page.svelte`, `sign-in/+page.svelte` -- token classes only -- existing pages
- [x] T8 `web/e2e/theme.spec.ts` -- Light for the admin under emulated OS dark; `PUT` dark, then a second browser context signs in and gets `html.dark` and the dark canvas; restore Light in `finally`; the body font is IBM Plex Sans and every font request is same-origin -- e2e

**Acceptance Criteria:**

**Given** the web app
**When** it renders
**Then** semantic colour tokens map onto shadcn-svelte CSS variables with the exact DESIGN.md values for Light (unsuffixed keys) and Dark (`-dark` keys), following the DESIGN.md "shadcn mapping" table — including the sidebar (`ink`, `ink-2`, `ink-line`, `side-text`, `side-muted`, `on-ink`), `lime*`, `forest*`, the severity roles (`clay`, `amber`, `slate`, `forest-ink`) and `field-border` — plus `--paper`, `--dq`, `--dq-muted` and `--dq-wash` as extra variables; the `print-*` tokens feed only the Typst template (UX-DR1)
**And** a lint/test fails if any component references a raw hex or a theme-suffixed variable instead of a semantic role.

**Given** typography, shape and spacing tokens
**When** components use them
**Then** IBM Plex Sans (variable 100–700), IBM Plex Sans Bold Italic (wordmark only) and IBM Plex Mono 400 (IDs, fingerprints, commands, keys only) are bundled locally (SIL OFL 1.1, no CDN; works air-gapped); only the nine sizes 12 · 13 · 14 · 15 · 17 · 20 · 24 · 30 · 40 are used, plus the 22px wordmark as the single exception; weights are 400 / 500 / 600; numerals use `tabular-nums` in every data role; a lint fails on any other size or a third family (UX-DR2, UX-DR3, NFR4)
**And** radii (xs 3, sm 4, md 6, lg 10, pill, full) and the layout tokens (sidebar 252, list column 376 / 500 / 420, list gutter 32, detail cell 30 × 34, row padding 17 / 14 / 12, nav item 54, tab 64, button 42 / 32 / 54, field 42, query 44, pager 32) match DESIGN.md; there is one density only.

**Given** a signed-in user
**When** their theme preference is set through `PUT /api/v1/me/preferences`
**Then** the web app applies it instantly without reload, it persists per user in the `user_preferences` table (keyed by OIDC issuer + `sub`, or the fixed bootstrap-admin ID) and follows them to another browser; every role can change its own preference; new users get Light; no OS-preference detection ([ASSUMPTION], EXPERIENCE Open item 3) (UX-DR4); the same preferences also hold the single-key shortcut switch (Story 1.8); the picker arrives in Story 1.6
**And** an automated contrast check confirms AA (4.5:1) for every text pair in the DESIGN.md Contrast table in Light and Dark (lowest 4.9:1), including the selection pairs on `forest`, text on `lime`, and `dq` / `dq-muted` on canvas, paper, chip and `dq-wash`, and ≥3:1 for `field-border` against canvas, paper and chip and for the focus ring; markers below 3:1 (`amber-dot`, `slate-dot`, the dark `forest` fill) are allowed only beside a word
**And** a lint/test fails if a component applies opacity below 1 to an element that contains text, except disabled controls at 0.45 (DESIGN.md); quieter states use `text-2` / `text-3`, and low data-quality grades use `dq-muted`.

## Implementation Notes

## Spec Change Log

- 2026-12-04 -- Build planning (change `yknxkrso`, `docs(story-1.5)`). The epic 1 context is current (no planning artifact is newer). Continuity from Story 1.4 (`done`): `Claims`, the session store, the RBAC policy table and the route test are reused. Risk `normal`: the story adds no authentication, authorisation, signing or tamper evidence; the preferences routes use the existing RBAC.
- 2026-12-04 -- Unattended: kept the full spec (about 3,600 tokens, above the 1,600 target). Reason: the ACs come from `epics.md`, and a split changes story scope, which needs Correct Course.
- 2026-12-04 -- Unattended: no Open Questions. The opacity rule, the global `tabular-nums` and the first-paint light canvas are recorded under Decisions.
- 2026-12-04 -- Out of scope, still open in `deferred-work.md`: the CodeQL gap for `.svelte` scripts (Story 1.1) and the 25 red CodeQL results (Story 1.4). They block the epic end, not this story.
- 2026-12-04 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue", the first option). Status `ready-for-dev`.
- 2026-12-04 -- Linear: tasks T1-T8 published under INF-27 (INF-149 to INF-156, Todo); INF-27 moved to In Progress. The local drift gate (`plan --check`) exits 3 for stories 1.1, 1.2, 2.12, 3.2 and 10.1 (block refresh only, no identity step), so Reconcile is still pending for them.
- 2026-12-04 -- Build: `theme.css` also resets `--color-*`, so the Tailwind palette (`bg-red-500` and so on) produces no CSS; only the roles and the shadcn colours remain.
- 2026-12-04 -- Build: the shadcn variables that the mapping table does not list (`--chart-4`, `--chart-5`, `--sidebar-accent-foreground`, `--destructive-foreground`) are not defined; no primitive is installed yet.
- 2026-12-04 -- Build: the body base size is the 15px body role, and each of the nine sizes carries the line height of its DESIGN.md role, so unstyled text is one of the nine.
- 2026-12-04 -- Build: a failed preferences read (not 401) gives `preferences: null` in the layout, so the app shows Light instead of failing on a display preference.
- 2026-12-04 -- Build: Prettier writes hex in lower case, so `tokens.test.ts` compares the colours case-insensitively.
- 2026-12-04 -- Build: the size guard reads only numbers of two digits or more, because `text-2` and `text-3` are colour role names. Ceiling of the hex guard: a link fragment of hex letters only (`#` + `add`) also fails.
- 2026-12-04 -- Build: verified on `mise run dev` after running `armoury migrate` (owner login) in the dev container and copying `web/build` into its web root; the dev image bakes the web build, and `cargo watch` does not run migrations.
- 2026-12-04 -- Build review (iteration 0): 38 findings; 19 patched, 3 deferred, 16 rejected (see the Review Triage Log). No intent gap or bad spec, so no loopback. Patches inside the plan: the guards also refuse colour functions, Tailwind palette and `*xl` radius classes, `prefers-color-scheme`, italic outside the wordmark and the `style:`, DOM and paren forms of size, family, weight and opacity, and they scan `app.html`; `--radius` moved into `@theme`; `font-synthesis: none` and a `text-3` placeholder; a failed preferences read keeps the current theme and is logged; `cssBlock` needs one block per head. Tests made stricter, none weaker: the e2e passes the cookie explicitly, restores the admin's own preferences, signs out of the Dark browser, checks a loaded Plex face, `tabular-nums` and no stored theme; `theme.spec.ts` joins the CI e2e list in `okteto.yaml`; the store-down test asserts both log lines.
- 2026-12-04 -- Correction to a review patch: the e2e storage check first required empty storage; SvelteKit keeps its scroll and snapshot state in `sessionStorage`, so it now refuses only an entry that names a theme.
- 2026-12-04 -- Verification after the review patches: `mise run check` exit 0 (`api`: generated code matches the spec); `mise run check:test-db` 26 of 26 passed (4 preferences tests); `mise run check:test-tasks` 40 passed; Vitest 119 passed; `mise run e2e` 10 passed plus `theme.spec.ts` passed on rerun after the storage correction, against the dev container with `web/build` copied in (`kubectl cp`, explicit context and namespace).
- 2026-12-04 -- Linear: INF-149 to INF-156 and INF-27 moved to In Review, each with an activity note (cycle `olymvsvw`). Spec `done` and sprint status `review`; the loop close stage pushes `develop` and closes the story after a green `ci-gate`.
- 2026-12-04 -- Closed (change `uxtunqws`): CI run 47284668481 green for `9364fac9`; sprint status and Linear INF-27 with INF-149 to INF-156 set to `done`. CodeQL run 47284668567 is red with 26 results: the 25 known Story 1.3/1.4 results and one new `js/identity-replacement` in `tokens.test.ts`, fixed in change `pnsnvzzn`. See "Closure".

## Review Triage Log

Build review, iteration 0 (layers: blind hunter BH, edge-case hunter EC, verification gap VG, acceptance auditor AA; model `anthropic/claude-fable-5-2`). The tool cannot re-engage the build worker, so Build applied the patches.

| # | Finding | Verdict | Route | Evidence |
| --- | --- | --- | --- | --- |
| 1 | `theme.spec.ts` is not in the CI e2e list (EC, VG) | high | patch | `okteto.yaml:80` named three specs. Added `e2e/theme.spec.ts`. |
| 2 | The e2e `page.request` PUTs lose the Secure cookie in-cluster (VG) | high | patch | Same cause as `sign-in.spec.ts:131`. The spec now passes the session cookie explicitly. |
| 3 | Opacity guard: `opacity: 50%` passes; `style:opacity`, `var()`, `opacity-(--o)` pass (BH, EC, VG, AA) | medium | patch | Confirmed with `scan()`. Values are now parsed as numbers or percentages; directives, DOM writes and the paren form are flagged. |
| 4 | Size, family and weight guard bypasses: `style:font-size`, `el.style.fontSize`, `text-(length:--x)`, `font-(--w)` (BH, EC, AA) | medium | patch | Confirmed with `scan()`. Rules extended; each form has a sample in `guards.test.ts`. |
| 5 | Disabled variants (`data-[disabled]:`, `aria-disabled:`) at 0.45 are refused (EC) | medium | patch | The opacity rule now reads the whole variant chain. |
| 6 | `inDisabledRule` with no `{` before the match spans the whole file (EC) | low | patch | Direct correction: no `{` means no rule. |
| 7 | Non-hex raw colours (`rgb()`, `oklch()`) pass; `app.html` is not scanned (BH, EC, AA) | medium | patch | New colour-function rule; `.html` and `.js` scanned. Named CSS colours stay unguarded (a word list for a rare form). |
| 8 | Tailwind palette and radius classes (`bg-black/50`, `text-white`, `rounded-xl`, bare `rounded`) compile to nothing silently (BH, EC, AA) | medium | patch | Guard rule for palette and `*xl` radius classes; `--radius: 4px` moved into `@theme`, so `rounded` is DESIGN.md `rounded.DEFAULT` (compile-checked). |
| 9 | No guard for `prefers-color-scheme` (BH) | medium | patch | New rule; the Never list forbids OS detection. |
| 10 | Italic outside the wordmark and synthesised mono bold are reachable (BH, AA) | medium | patch | Italic rule for markup files, `font-style` in the declaration rule, `font-synthesis: none` on `html`. `shadow-lg`: rejected, Story 1.9 owns the banned-pattern guards. |
| 11 | A failed preferences read flips a Dark user to Light and the error is swallowed (BH, EC) | medium | patch | The layout now keeps the current theme on `null` and goes Light only when signed out; `+layout.ts` logs the error; `layout.test.ts` asserts the log. |
| 12 | Preflight placeholders are half the text colour, below AA (EC) | medium | patch | `::placeholder` uses `text-3` (4.9:1 or more). |
| 13 | e2e resets the shared admin's own theme and fails if it starts Dark; the second context leaks on failure (BH, EC) | medium | patch | The spec reads the preferences first, sets Light, restores the original in `finally` and closes both contexts. |
| 14 | Sign-out of a Dark user returning to Light is untested (VG, AA) | medium | patch | e2e signs out of the Dark browser and asserts Light. |
| 15 | `document.fonts.check` is true without a matching face (BH) | medium | patch | e2e looks for a loaded `FontFace` of `IBM Plex Sans Variable`. |
| 16 | `tabular-nums` and "no theme in storage" are unasserted (AA) | medium | patch | e2e asserts the computed `font-variant-numeric`, empty storage and no JS cookie. `::selection` and focus styles: rejected, cosmetic. |
| 17 | The store-down test does not assert the read log (BH, VG, AA) | low | patch | Direct addition to `a_failing_store_answers_500_and_logs_no_session_id`. |
| 18 | `cssBlock` reads only the first block, so a second `.dark` block ships unchecked (AA) | medium | patch | `cssBlock` now needs exactly one block per head. |
| 19 | `scroll-thumb` on paper is missing from the contrast pairs (BH) | low | patch | Direct addition (DESIGN.md non-text list). Parsing the table instead: rejected, a second parser for a reviewed list. |
| 20 | shadcn variables outside the mapping table (`--sidebar-accent-foreground`, `--destructive-foreground`, `--chart-4/5`) are undefined (BH, EC, AA) | low | defer | No primitive uses them yet; DESIGN.md says unlisted tokens "inherit", which needs a design decision when Story 1.6 installs the sidebar. `deferred-work.md`. |
| 21 | The dev container does not run migrations and serves the baked web build (BH) | medium | defer | Pre-existing in the dev loop (every migration since 1.2); `deferred-work.md`. |
| 22 | AGENTS.md layout does not list `src/preferences/` (BH) | low | defer | Agent-context file; `deferred-work.md`. |
| 23 | Focus ring is forest on ink and forest in Light (BH) | low | reject | No ink or forest surface exists yet; the sidebar and the selection of Story 1.6 scope the lime ring (DESIGN.md Interaction). |
| 24 | Contrast helper composites over white in Dark; a missing role gives a bare `TypeError` (BH) | false | reject | Only `sel-chip` is translucent and it is always drawn `@forest`; a missing role still fails the test. |
| 25 | Letter-spacing and per-role line heights are not tokens; 40px line height 1 (BH) | low | reject | The roles apply in the brand components (Story 1.6); the ACs name sizes, weights, radii and layout tokens. 40px is reserved and unused. |
| 26 | Preferences are fetched on every navigation (BH) | low | reject | `/me` already reruns per navigation (Story 1.3); svelte-query caching arrives in Story 1.6 (ARCH26). |
| 27 | `savePreferences` does not refresh the layout data; a stale load can re-apply an old theme; PUT can overwrite another tab's switch (BH, EC, AA) | maybe-false | reject | `savePreferences` has no caller yet; the Story 1.6 picker owns the server-state cache (svelte-query). Settle with the picker's e2e. |
| 28 | `Preferences` accepts unknown fields (BH) | low | reject | A tolerant reader; no caller sends extra fields. |
| 29 | `Theme` enum and the migration `CHECK` are not tied by a test (BH) | low | reject | A new enum value without a migration fails loudly with 500 and a log. |
| 30 | No clean-up of `user_preferences`; `DELETE` granted but unused (BH) | low | reject | Same grant set as `sessions`; user removal is not in scope. |
| 31 | `session::touch` returns three positional strings (BH) | low | reject | One caller, which names them; a struct adds code for no failure seen. |
| 32 | `design.ts`/`guards.ts` import `node:fs` from `$lib`; DESIGN.md path outside `web/` (BH, EC) | low | reject | An app import fails the build loudly; Vitest runs only from a full checkout (`check:web`, CI `fast`). |
| 33 | SvelteKit's default `error.html` follows `prefers-color-scheme` when the root load throws (EC) | low | reject | Only on an API outage at load; error surfaces are Story 1.6/1.7 work. |
| 34 | `session_as` has one caller (AA) | false | reject | `session_for` calls it, so it is used; it keeps one insert statement. |
| 35 | Markers below 3:1 have no check (AA) | low | reject | No marker is used yet; "beside a word" is a component rule. |
| 36 | Tautological `defaults()` assertion; font-import test restates the source; tokens tests read source text (AA) | low | reject | Harmless; the e2e proves the shipped font, and #18 closes the drift case. |
| 37 | `-dark` rule flags any identifier ending in `-dark` (BH) | low | reject | Fails loudly; no such identifier exists. |
| 38 | Spec `in-review` while `sprint-status.yaml` says `in-progress`; flash not in `deferred-work.md` (BH) | false | reject | Step 5 syncs the sprint status; the flash is a recorded Decision in the spec. |

### Closure (2026-12-04)

Closed under `_bmad/custom/story-lifecycle.md` step 5, in the unattended loop (change `uxtunqws`).

- Review: Build review layers (38 findings: 19 patched, 3 deferred, 16 rejected). Risk `normal`, so no separate Code Review. No required finding is open; the 3 deferred items are in `deferred-work.md`.
- Local gate: `mise run check` exit 0 on the final patch `9364fac9` (2026-12-04, close stage).
- Push: `jj push --bookmark develop` moved `develop` forward from `528e5d45` to `9364fac9` (with the Story 1.4 closure record `db620843`); the pre-push fast checks passed.
- CI: run 47284668481 on `develop` commit `9364fac957de`: `fast`, `cluster`, `e2e` and `ci-gate` succeeded (2026-12-04T07:12Z). https://github.com/Infantry-Cloud/Armoury/actions/runs/47284668481
- CodeQL: run 47284668567 failed with 26 results. 25 are the known Story 1.3/1.4 results in `auth` and its tests (`deferred-work.md`). One is new: `js/identity-replacement` at `web/src/lib/theme/tokens.test.ts:13`, a no-op `.replace`. Change `pnsnvzzn` removes it (`mise run check:web` passed, Vitest 119 of 119); the next `develop` push confirms it. CodeQL is outside `ci-gate`, so the story does not wait; the red run blocks the epic end.

## Design Notes

- The Tailwind theme reset makes an unknown size or weight class produce no CSS, and the guard makes it fail the gate. Example: `text-sm` and `font-bold` both fail; `text-14 font-semibold` passes.
- The contrast test reads the token values from `theme.css`, not from DESIGN.md, so it checks what ships. `tokens.test.ts` separately proves that `theme.css` equals DESIGN.md.
- The DESIGN.md contrast pairs computed during planning all pass (lowest 4.86:1, `dq-muted` on `dq-wash`, Light). DESIGN.md rounds it to 4.9.

## Verification

**Commands:**
- `mise run check` -- expected: exit 0 (`web` includes the new Vitest guards; `api` compares the generated code)
- `mise run check:test-db` -- expected: exit 0, the preferences and grants tests included
- `mise run e2e` (against `mise run dev`) -- expected: the theme and sign-in specs pass

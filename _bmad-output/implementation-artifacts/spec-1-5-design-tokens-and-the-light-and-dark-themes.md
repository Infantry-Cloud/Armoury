---
title: 'Story 1.5: Design tokens and the Light and Dark themes'
type: 'feature'
created: '2026-12-04'
status: 'ready-for-dev'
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
- [ ] T1 `api/openapi.yaml`, generated files -- the two preference operations and schemas, `mise run gen:api` -- contract first
- [ ] T2 `control-plane/migrations/0003_user_preferences.sql`, `postgres/migrate.rs`, `auth/session.rs`, `auth/api.rs`, `auth/mod.rs`, `auth/rbac.rs`, new `preferences/mod.rs`, `httpapi/mod.rs`, `main.rs` -- table, grant, `Claims.user_id`, the capability and its wiring -- server
- [ ] T3 `control-plane/tests/preferences.rs`, `grants.rs`, `roles.rs` -- each row of the I/O matrix on the server side (default, save, other session, auditor and analyst own row only, bad bodies, 401), grant and comment -- `check:test-db`
- [ ] T4 `web/package.json`, `package-lock.json`, `web/src/lib/theme/theme.css`, `web/src/routes/layout.css` -- fonts and every token -- theme
- [ ] T5 `web/src/lib/theme/preferences.ts`, `preferences.test.ts`, `+layout.ts`, `+layout.svelte`, `layout.test.ts` -- load, save and apply without reload; unit tests: default, `savePreferences` sets the class without navigation, 401 gives null, the layout loads preferences only with a user -- runtime
- [ ] T6 `web/src/lib/theme/design.ts`, `tokens.test.ts`, `contrast.test.ts`, `guards.ts`, `guards.test.ts` -- tokens equal DESIGN.md (colours Light and Dark, shadcn mapping, radii, layout tokens, the nine sizes, the families); WCAG contrast of every DESIGN.md Contrast-table pair ≥ 4.5 in both themes (alpha composited) and ≥ 3 for `field-border` on canvas, paper and chip and the focus ring; the source scan with a self-check that a bad sample of each rule fails -- AC guards
- [ ] T7 `web/src/routes/+page.svelte`, `sign-in/+page.svelte` -- token classes only -- existing pages
- [ ] T8 `web/e2e/theme.spec.ts` -- Light for the admin under emulated OS dark; `PUT` dark, then a second browser context signs in and gets `html.dark` and the dark canvas; restore Light in `finally`; the body font is IBM Plex Sans and every font request is same-origin -- e2e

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

## Review Triage Log

## Design Notes

- The Tailwind theme reset makes an unknown size or weight class produce no CSS, and the guard makes it fail the gate. Example: `text-sm` and `font-bold` both fail; `text-14 font-semibold` passes.
- The contrast test reads the token values from `theme.css`, not from DESIGN.md, so it checks what ships. `tokens.test.ts` separately proves that `theme.css` equals DESIGN.md.
- The DESIGN.md contrast pairs computed during planning all pass (lowest 4.86:1, `dq-muted` on `dq-wash`, Light). DESIGN.md rounds it to 4.9.

## Verification

**Commands:**
- `mise run check` -- expected: exit 0 (`web` includes the new Vitest guards; `api` compares the generated code)
- `mise run check:test-db` -- expected: exit 0, the preferences and grants tests included
- `mise run e2e` (against `mise run dev`) -- expected: the theme and sign-in specs pass

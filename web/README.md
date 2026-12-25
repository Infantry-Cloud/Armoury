# Armoury web

The SvelteKit SPA (adapter-static, SSR off) served by the control plane. `mise run check:web` runs
the unit tests, svelte-check, ESLint, Prettier and the build; `mise run e2e` runs Playwright against
`mise run dev`. DESIGN.md (`_bmad-output/planning-artifacts/ux-designs/ux-Armoury-2026-11-06/`) is the
visual source of truth; this guide lists the UI bans that every surface inherits.

## Banned patterns (UX-DR36)

The guard rules live in `src/lib/theme/guards.ts` and run in `guards.test.ts` over every file in
`src/`, so a new route or component is covered without opting in. "Review" marks a ban with no
mechanical check yet.

| #   | Ban                                                                                   | Check                                                                                                                                                  |
| --- | ------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 1   | In-product notifications or toasts; failures use `InlineError` in the panel (UX-DR41) | guard `toast or in-product notification`                                                                                                               |
| 2   | Badge counts for _new_ findings (the Findings Needs-attention badge is allowed)       | review                                                                                                                                                 |
| 3   | An OIDC wizard (OIDC is set through Helm values only)                                 | review                                                                                                                                                 |
| 4   | Edit or delete of evidence or stored exports                                          | review                                                                                                                                                 |
| 5   | Infinite scroll                                                                       | review                                                                                                                                                 |
| 6   | A modal deeper than one (⌘K is the only modal) and drawers                            | guards `modal outside the shared Overlay`, `drawer or stacked modal`; `lib/design/overlay.test.ts`                                                     |
| 7   | Hover-only affordances                                                                | review                                                                                                                                                 |
| 8   | Celebratory animation                                                                 | guard `celebratory animation`                                                                                                                          |
| 9   | A second lime action in a view                                                        | `routes/(app)/surfaces.test.ts` and `routes/sign-in/view.test.ts` (one lime fill at most per view); guard `lime outside its agreed jobs`               |
| 10  | Red, red fills or severity-coloured backgrounds                                       | Tailwind's `red-*` palette and raw colours: guards `raw hex colour`, `raw colour function`, `colour or radius outside the tokens`; token fills: review |
| 11  | Status-coloured chips                                                                 | review                                                                                                                                                 |
| 12  | A combined risk or EPSS rating                                                        | review                                                                                                                                                 |
| 13  | Compact density or a density toggle                                                   | guard `density toggle`                                                                                                                                 |
| 14  | Eyebrows, kickers or tracked-caps labels                                              | review                                                                                                                                                 |
| 15  | Nested cards or shadows on in-page elements                                           | review                                                                                                                                                 |
| 16  | Type sizes outside the nine, plus the 22px wordmark                                   | guards `type size outside the nine`, `font declaration outside theme.css`, `third family or weight outside 400/500/600`, `italic outside the wordmark` |
| 17  | Opacity on elements with text, except disabled controls at 0.45                       | guards `opacity below 1`, `text colour with alpha`                                                                                                     |
| 18  | A dedicated licence dashboard                                                         | review                                                                                                                                                 |
| 19  | A data-quality grade in list rows, or a big data-quality numeral in the app           | guard `grade in a list row` (per file: a grade imported from another file needs review); the big numeral: review                                       |
| 20  | A separate graph-explorer screen                                                      | review                                                                                                                                                 |

Earlier guards also cover theme-suffixed tokens, OS colour-scheme reads, per-component motion
settings (`guards.ts`) and hard-coded copy (`lib/messages/copy-guard.ts`). ESLint refuses `eval`,
`new Function`, script URLs and HTML sinks in `src/`, because CodeQL does not read `.svelte` files.

## Lime jobs

Lime does only the jobs in `src/lib/theme/lime.ts` (DESIGN.md Accent and selection); any other
`*-lime*`, `*-primary`, `*-sidebar-primary`, `*-sidebar-ring`, `var(--lime…)` or `var(--primary)`
fails the guard:

- the one primary action per view: `bg-primary`, `hover:bg-lime-hover`, anywhere;
- the active nav item, the Findings badge and the logo: `bg-lime`, `text-lime`, `fill-lime`, in
  `lib/design/Sidebar.svelte` only (the logo awaits Daniel's confirmation);
- the focus ring on ink or forest: `focus-visible:` or `[&_*:focus-visible]:` `outline-lime` or
  `ring-lime`, in a class string that also holds `bg-ink` or `bg-forest`;
- the focus ring in dark and text selection (`::selection`): set once in `theme.css`, which the guard
  skips; a `selection:` variant is also allowed;
- the selected map node and its centre dot: in `*Map*.svelte` files under `lib/exposure/` or
  `routes/(app)/exposure/`;
- the all-clear tints `lime-wash` and `lime-ring`: in `lib/design/AllClear*.svelte` files.

While an error band shows, its Try again is the view's one lime action and the list column's primary
action turns grey. A test fails when an `(app)` page is missing from `CASES` in `surfaces.test.ts`;
add each new surface state (an error band, loaded data) there too, so its count runs.

## Focus ring and links in text

- `theme.css` draws the ring 2px outside. A full-width row, tab, segment or nav item draws it inside
  with `-outline-offset-2`, because its neighbours or the scrolling column would hide it. When the
  item has the forest fill, add `focus-visible:outline-lime`; on the lime nav item the ring is ink.
- An active segment or tab also has `dark:inset-ring dark:inset-ring-forest-2`: forest alone is too
  close to canvas in Dark.
- A link that shares a sentence or a line with text is always underlined
  (`underline underline-offset-2`). A link that stands alone is underlined on hover: on its own line,
  or an action at the end of a strip ("Sources" in the freshness strip).

`e2e/focus.spec.ts` checks these in both themes; add each new kind of item there.

## One modal

`src/lib/design/Overlay.svelte` is the one shared overlay: the centred dialog over the scrim, with no
side sheet or drawer variant. It is the only file that imports `$lib/components/ui/dialog`, and only
the ⌘K palette (`lib/command/Palette.svelte`) uses it; a native `<dialog>`, `role="dialog"` or
`aria-modal` elsewhere fails the guard. It claims the one-modal slot that the `(app)`
layout provides (`lib/design/overlay.ts`): a second Overlay, or one outside the layout, throws.

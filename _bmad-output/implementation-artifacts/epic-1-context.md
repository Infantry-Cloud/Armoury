# Epic 1 Context: Install, sign in, and the Armoury shell

<!-- Compiled from planning artifacts. Edit freely. Regenerate with compile-epic-context if planning docs change. -->

## Goal

Give a SecOps engineer a working, self-hosted Armoury in minutes. One `helm install` brings up the control plane with durable bundled storage. The engineer signs in with a bootstrap admin (OIDC and the three roles are optional, set only through Helm values) and lands in the Armoury shell: a labelled black sidebar, the ⌘K palette, Light (default) and Dark themes, and an honest empty Home page. The epic delivers no product FRs. It lays the floor that every later epic inherits: auth and RBAC, preferences, design tokens, accessibility, the message catalogue and the banned-pattern guards. Stories 1.1–1.8 are done. Story 1.9 (banned-pattern guards) is the last story, and it turns the remaining UI bans into automated checks so later surfaces cannot drift.

## Stories

- Story 1.1: Monorepo scaffold with an aggregate local gate and CI
- Story 1.2: Install the control plane with one Helm command, durable storage included
- Story 1.3: Sign in with the bootstrap admin
- Story 1.4: Declarative OIDC sign-in and role-based access
- Story 1.5: Design tokens and the Light and Dark themes
- Story 1.6: App shell, sidebar navigation and the empty Home page
- Story 1.7: Accessibility, message catalogue and responsive baseline
- Story 1.8: Command palette and keyboard map
- Story 1.9: Banned-pattern guards

## Requirements & Constraints

- **Bans become checks:** every banned UI pattern must fail `mise run check` through a lint or test, not depend on review. Checks must cover all of `web/src`, so later routes and components are included automatically and nobody has to opt in.
- **Full banned-pattern list (UX-DR36).** The frontend guide must list every item:
  - no in-product notifications or toasts
  - no badge counts for *new* findings (the Issues Needs-attention badge is allowed)
  - no OIDC wizard
  - no edit or delete of evidence or stored exports
  - no infinite scroll
  - no modal deeper than one (⌘K is the only modal) and no drawers
  - no hover-only affordances
  - no celebratory animation
  - no second lime action in a view
  - no red, red fills or severity-coloured backgrounds
  - no status-coloured chips
  - no combined risk or EPSS rating
  - no Compact density or density toggle
  - no eyebrows, kickers or tracked-caps labels
  - no nested cards or shadows on in-page elements
  - no type sizes outside the nine plus the wordmark
  - no opacity on elements with text, except disabled controls at 0.45
  - no dedicated licence dashboard
  - no data-quality grade in list rows and no big data-quality numeral in the app
  - no separate graph-explorer screen

  Earlier stories already guard raw hex, theme-suffixed tokens, sizes, families, weights, opacity, OS-scheme reads, per-component motion, retired labels and hard-coded strings. Extend that suite and do not duplicate it.
- **Story 1.9 must enforce:**
  - One shared overlay component that allows exactly one modal, the ⌘K dialog, and no drawer or stacked modal. A component test proves this.
  - The shadcn `Toast` is never used: not as an alert, not for new findings, and not for a failed save or start. A lint or test enforces this.
  - At most one lime primary action per view, besides the active nav item. While an error band shows, its Try again is the one lime action and the list column's primary action turns grey.
  - Lime only in its agreed jobs (see below).
  - No Compact density toggle, no data-quality grade in a list row and no celebratory animation classes.
- **Accessibility floor still applies:** WCAG 2.2 AA in both themes, keyboard operability with a visible focus ring, and reduced motion through one shared setting. Errors use `role="alert"`.

## Technical Decisions

- **Frontend layout:** brand-layer shared components (shell, inline error, live region, Kbd…) go in `lib/design/`. Palette and keymap code goes in `lib/command/`. Tokens and their guards go in `lib/theme/`. Catalogue and copy guard go in `lib/messages/`. Only shadcn primitives go in `lib/components/ui`. Organise by capability, with no `utils/`, `helpers/` or `common/`. Tests sit next to the code.
- **State and errors:** TanStack `svelte-query` handles server state and Svelte 5 runes handle local state. Errors show the API envelope's `message`. Use skeletons, never a bare spinner.
- **Gate:** `mise run check` is the fast handoff gate and needs no cluster. CI runs the cluster tier and e2e (axe and responsive checks run in Playwright). CodeQL runs on `develop`/`main` pushes outside `ci-gate`. A story is done when `ci-gate` is green. Story 1.9 is not a high-risk story: Build review layers only, with no ATDD or fresh-session code review.
- **Domain names stay technical in code and API** (`untriaged`, finding, triage). Plain UI labels come only from the catalogue.

## UX & Interaction Patterns

- **Lime has two main jobs:** the active nav item and the single primary action per view. The only other agreed uses are:
  - the selected graph node and its "Selected on the map" marker, including the centre dot of a moved Exposure map
  - the Issues nav badge count (lime on `ink-2`)
  - text selection (`::selection`, lime with ink text)
  - the focus ring on ink (sidebar), on forest selection and everywhere in dark
  - `lime-wash` and `lime-ring`, only in the all-clear illustration

  Nothing else is lime: never a chip, a list marker or text on the light canvas. Ink text sits on lime, and hover is `lime-hover`.
- **Selection is `forest`, not lime:** selected rows, the active tab, the active segment and the active palette result. Text switches to `on-forest`/`sage`/`sage-hi`, and chips go on `sel-chip`, because in dark the fill alone is too weak. No grade ever sits on a forest selection.
- **Focus:** a 2px ring with 2px offset, forest on light and lime on dark. On the sidebar and on forest selection it is always lime.
- **Inline error (the toast replacement):** a failed save or start (review panel, Export, Generate audit report, Check again, Settings panels) shows one full-width line in that panel:
  - `clay-wash` fill with a `clay` alert icon
  - a plain-words message and optional `text-2` detail
  - a grey small Try again

  Nothing advances or closes, and entered values stay. It is announced with `role="alert"` and clears on a successful retry. It has no border, shadow or red.
- **Error band:** an edge-to-edge `clay-wash` band in the affected view. Its Try again is the view's only lime button.
- **Elevation:** flat and tonal, with 1px rule lines. The only shadow is the ⌘K dialog over `scrim`. Bands run edge to edge, never as floating cards.
- **Motion:** quiet only: 0.16 s colour/background transitions and the skeleton pulse. The single authored moment is the Exposure centre-ring scale-in. All motion stops under reduced motion.
- **Density:** one density only. Compact was explored and rejected.

## Cross-Story Dependencies

- **Story 1.9 builds on:**
  - 1.5's token and guard suite (`lib/theme/guards.ts`)
  - 1.6's shell and inline error
  - 1.7's catalogue, copy guard and motion setting
  - 1.8's ⌘K `Dialog`, which must become the one modal the shared overlay allows
- **Carry-over for 1.9:** Svelte `transition:`/`in:`/`out:`/`animate:` directives use the Web Animations API, which the global reduced-motion CSS rule does not stop, and the motion guard does not ban them. Story 1.9 should either ban them or route them through the shared motion setting.
- **Later stories inherit these guards:**
  - Error bands (2.x, UX-DR29) and the all-clear state (UX-DR45) must fit the lime rules.
  - The review panel (5.x), Export and Generate audit report must use the inline error.
  - The Exposure map (6.x) uses the selected-node lime exception and the one motion moment.
- **Open gates on closing the epic:**
  - CodeQL does not scan `.svelte` script blocks (the compensating rule is still open).
  - CodeQL is red on `develop` with 25 known Story 1.3/1.4 Rust results.

  Both block the epic end, not Story 1.9.

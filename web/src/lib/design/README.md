# Design

Armoury brand-layer components that every surface uses (DESIGN.md Components): the sidebar and its
user menu (an icon rail below 1280px), the `Surface` layout (stacked below 1024px), `InlineError`,
`Loaded` (the cold-load and error pattern), the `Kbd` key cap, the polite `LiveRegion` with its announcer,
and `Overlay`, the one modal, which claims the one-modal slot in `overlay.ts` (`web/README.md`). They
take data and callbacks as props and never import `$app/*`, so `svelte/server` can render them in
tests.

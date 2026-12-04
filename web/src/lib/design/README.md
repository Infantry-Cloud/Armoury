# Design

Armoury brand-layer components that every surface uses (DESIGN.md Components): the sidebar and its
user menu (an icon rail below 1280px), the `Surface` layout (stacked below 1024px), `InlineError`,
`Loaded` (the cold-load and error pattern), the `Kbd` key cap and the polite `LiveRegion` with its announcer. They
take data and callbacks as props and never import `$app/*`, so `svelte/server` can render them in
tests.

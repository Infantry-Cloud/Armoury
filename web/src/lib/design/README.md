# Design

Armoury brand-layer components that every surface uses (DESIGN.md Components): the sidebar and its
user menu, the `Surface` layout, `InlineError` and `Loaded` (the cold-load and error pattern). They
take data and callbacks as props and never import `$app/*`, so `svelte/server` can render them in
tests.

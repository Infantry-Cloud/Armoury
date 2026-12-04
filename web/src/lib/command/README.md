# Command palette

The ⌘K palette, its one action registry and the fixed keyboard map (Story 1.8). A component adds
an action by calling `registerActions([{ id, label, group, keywords?, run }])` during setup and
passing the result to `onDestroy`, as `routes/(app)/settings/+layout.svelte` does for
`list.next` and `list.previous`; the action then shows in the palette under its group and, when
`keymap.ts` binds its id (`list.search`, `review.save-next`, `view.export`…), its key runs it.
A key never runs an action that is not registered, and `registry.test.ts` checks that every bound
action the keys run is listed in the palette.

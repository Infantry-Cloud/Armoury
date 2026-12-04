// Story 1.9 (UX-DR36): the one shared Overlay allows one modal, the ⌘K dialog; a second one or one without the slot throws.
import { render } from 'svelte/server';
import { expect, test } from 'vitest';
import Harness from './overlay-harness.svelte';

// NOTE: svelte/server renders lazily, on the first read of `body`.
const body = (props: { count: number; slot: boolean; open?: boolean }) =>
	render(Harness, { props }).body;

test('one Overlay under the slot renders, closed or open', () => {
	expect(body({ count: 1, slot: true })).toBeTypeOf('string');
	expect(body({ count: 1, slot: true, open: true })).toBeTypeOf('string');
});

test('a second Overlay under the same slot throws', () => {
	expect(() => body({ count: 2, slot: true })).toThrow(/one modal/);
	expect(() => body({ count: 2, slot: true, open: true })).toThrow(/one modal/);
});

test('an Overlay without the layout slot throws', () => {
	expect(() => body({ count: 1, slot: false })).toThrow(/one-modal slot/);
});

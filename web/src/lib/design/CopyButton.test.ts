// Story 2.11: the fingerprint's grey Copy button names what it copies.
import { render } from 'svelte/server';
import { expect, test } from 'vitest';
import CopyButton from './CopyButton.svelte';
import { controls } from './rendered';

test('a grey Copy button with its label', () => {
	const html = render(CopyButton, {
		props: { value: 'sha256:abc', label: 'Copy the fingerprint' }
	}).body;
	expect(controls(html)).toEqual(['button:Copy']);
	expect(html).toMatch(/<button[^>]*bg-chip[^>]*aria-label="Copy the fingerprint"/);
});

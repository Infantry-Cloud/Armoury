// Story 2.11 (DESIGN.md error-band): clay-wash edge to edge, the title in text, the lines in text-2, an alert.
import { createRawSnippet } from 'svelte';
import { render } from 'svelte/server';
import { expect, test } from 'vitest';
import ErrorBand from './ErrorBand.svelte';
import { text } from './rendered';

test('the band is an alert with its title, lines and actions', () => {
	const actions = createRawSnippet(() => ({ render: () => '<button>Try again</button>' }));
	const html = render(ErrorBand, {
		props: { title: 'We can’t reach r.example', lines: ['Last reached 14:02.'], actions }
	}).body;
	expect(html).toMatch(/^(?:<!--[^>]*-->)?<div role="alert" class="[^"]*bg-clay-wash/);
	expect(html).toContain('text-clay');
	expect(text(html)).toBe('We can’t reach r.example Last reached 14:02. Try again');
});

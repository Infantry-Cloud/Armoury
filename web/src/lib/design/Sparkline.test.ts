// Story 2.10 (DESIGN.md Gauges & charts): the sparkline is 56px of forest-ink with its start and end values and a name.
import { render } from 'svelte/server';
import { expect, test } from 'vitest';
import Sparkline from './Sparkline.svelte';
import { text } from './rendered';

test('the line spans the box, highest value at the top, with the start and end values', () => {
	const html = render(Sparkline, {
		props: { values: [1341, 1200, 1094], label: 'Open findings went from 1,341 to 1,094' }
	}).body;
	expect(html).toMatch(
		/<svg[^>]*class="h-14 w-full"[^>]*role="img"[^>]*aria-label="Open findings went from 1,341 to 1,094"/
	);
	expect(html).toContain('stroke-forest-ink');
	const points = html.match(/points="([^"]*)"/)?.[1].split(' ');
	expect(points).toEqual(['0.0,2.0', '100.0,31.7', '200.0,54.0']);
	expect(text(html.split('<figcaption')[1])).toContain('1,341 1,094');
});

test('a flat line sits in the middle', () => {
	const html = render(Sparkline, { props: { values: [5, 5], label: 'flat' } }).body;
	expect(html.match(/points="([^"]*)"/)?.[1]).toBe('0.0,28.0 200.0,28.0');
});

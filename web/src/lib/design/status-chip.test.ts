// Story 5.8 (UX-DR38): the status chip has the word of its status, or Mixed with how many places differ and a full accessible name.
import { render } from 'svelte/server';
import { expect, test } from 'vitest';
import { text } from './rendered';
import StatusChip from './StatusChip.svelte';

const chip = (mixed?: number, places?: number) =>
	render(StatusChip, { props: { status: 'accepted', mixed, places } }).body;

test.each<[number, number, string, string]>([
	[3, 14, 'Mixed · 3 of 14', 'Mixed: 3 of 14 places have a different status'],
	[1, 1200, 'Mixed · 1 of 1,200', 'Mixed: 1 of 1,200 places has a different status'],
	[14, 14, 'Mixed', 'All 14 places have their own status'],
	[1, 1, 'Mixed', 'The only place has its own status']
])('%i of %i places differ: "%s", read out as "%s"', (mixed, places, label, name) => {
	const html = chip(mixed, places);
	expect(html).toContain(`<span aria-hidden="true">${label}</span>`);
	expect(html).toContain(`<span class="sr-only">${name}</span>`);
	expect(html).toContain('lucide-layers');
	expect(html).not.toContain('Risk accepted');
});

test('no place differs: the word of the status alone', () => {
	for (const html of [chip(), chip(0, 14)]) {
		expect(text(html)).toBe('Risk accepted');
		expect(html).toContain('lucide-flag');
	}
});

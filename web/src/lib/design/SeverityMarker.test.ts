// Story 2.10 (UX-DR9, Q4): severity is a word and a 4-step marker; Negligible lights no bar, Not rated yet draws dashed bars.
import { render } from 'svelte/server';
import { expect, test } from 'vitest';
import SeverityMarker from './SeverityMarker.svelte';
import { text } from './rendered';

const marker = (level: string, selected = false) =>
	render(SeverityMarker, {
		props: { level: level as 'critical', selected }
	}).body;
const outer = (html: string) => html.match(/<span class="([^"]*)" data-severity/)?.[1] ?? '';
const bars = (html: string) => [...html.matchAll(/<span class="([^"]*)" data-lit="(true|false)"/g)];

test.each([
	['critical', 'Critical', 4, 'text-clay'],
	['high', 'High', 3, 'text-amber'],
	['medium', 'Medium', 2, 'text-slate'],
	['low', 'Low', 1, 'text-forest-ink']
])('%s lights its bars in its text colour', (level, word, lit, colour) => {
	const html = marker(level);
	expect(text(html)).toBe(word);
	expect(html).toContain(colour);
	const found = bars(html);
	expect(found).toHaveLength(4);
	expect(found.filter((bar) => bar[2] === 'true')).toHaveLength(lit);
	for (const bar of found)
		expect(bar[1]).toMatch(bar[2] === 'true' ? /\bbg-current\b/ : /bg-current\/22/);
	// The bars are decoration: the word carries the meaning.
	expect(html).toMatch(/<span class="[^"]*" aria-hidden="true" data-bars/);
});

test('Negligible lights no bar and draws its unlit bars in slate-dot; the word in text-3', () => {
	const html = marker('negligible');
	expect(text(html)).toBe('Negligible');
	expect(outer(html)).toContain('text-text-3');
	const found = bars(html);
	expect(found.every((bar) => bar[2] === 'false' && bar[1].includes('bg-slate-dot'))).toBe(true);
});

test('Not rated yet draws four empty bars with a 1px dashed text-3 edge', () => {
	const html = marker('unrated');
	expect(text(html)).toBe('Not rated yet');
	expect(outer(html)).toContain('text-text-3');
	const found = bars(html);
	expect(found).toHaveLength(4);
	for (const bar of found) {
		expect(bar[1]).toContain('border border-dashed border-text-3');
		expect(bar[1]).not.toMatch(/\bbg-/);
	}
});

test('on a selection the marker turns sage-hi, never its severity colour', () => {
	const html = marker('critical', true);
	expect(html).toContain('text-sage-hi');
	expect(html).not.toContain('text-clay');
});

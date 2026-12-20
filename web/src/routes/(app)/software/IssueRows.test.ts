// Story 4.13 (AC 2, FR11): an issue that OSV found, not Grype, says so on its row in quiet text.
import { render } from 'svelte/server';
import { expect, test } from 'vitest';
import { text } from '$lib/design/rendered';
import IssueRows from './IssueRows.svelte';
import { ISSUES } from './software-fixtures';

const [grype] = ISSUES.items;
const lines = (body: string) =>
	[...body.matchAll(/<p[^>]*data-found-by[^>]*>([\s\S]*?)<\/p>/g)].map(([, inner]) => text(inner));

test('an OSV-found issue has its Found by line in text-3; a Grype-only one has none', () => {
	const osv = { ...grype, id: 'i2', sources: ['osv' as const] };
	const both = { ...grype, id: 'i3', sources: ['grype_db' as const, 'osv' as const] };
	const { body } = render(IssueRows, { props: { rows: [grype, osv, both] } });
	expect(lines(body)).toEqual([
		'Found by Open source advisory · OSV',
		'Found by Open source advisory · OSV'
	]);
	expect(body).toMatch(/<p class="[^"]*\btext-text-3\b[^"]*" data-found-by/);
	expect(lines(render(IssueRows, { props: { rows: [grype] } }).body)).toEqual([]);
});

// Stories 4.13 (AC 2, FR11) and 5.2 (AC 8): an issue that OSV found, not Grype, says so on its row in quiet text; each row opens its issue in Findings.
import { render } from 'svelte/server';
import { expect, test } from 'vitest';
import { text } from '$lib/design/rendered';
import IssueRows from './IssueRows.svelte';
import { ISSUES } from './software-fixtures';

const [grype] = ISSUES.items;
const lines = (body: string) =>
	[...body.matchAll(/<p[^>]*data-found-by[^>]*>([\s\S]*?)<\/p>/g)].map(([, inner]) => text(inner));

test('an OSV-found finding has its Found by line in text-3; a Grype-only one has none', () => {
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

test('each row is a link to its finding in Findings, over every status', () => {
	const { body } = render(IssueRows, { props: { rows: [grype, { ...grype, id: 'i2' }] } });
	const links = [...body.matchAll(/<a [^>]*href="([^"]*)"/g)].map((match) => match[1]);
	expect(links).toEqual(['/findings?review=all&amp;issue=i1', '/findings?review=all&amp;issue=i2']);
	expect(body).not.toContain('aria-current');
});

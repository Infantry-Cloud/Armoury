// Story 5.2 (ARCH38, UX-DR38, UX-DR45): the URL grammar of the Findings filters, the call they make, the counts beside them, the scope and empty sentences and the rows of each group.
import { afterEach, expect, test, vi } from 'vitest';
import { ApiError } from '$lib/envelope';
import type { SeverityGroup } from '$lib/messages/issues';
import {
	cleanSearch,
	emptyWords,
	groupRows,
	issuesKey,
	issuesQuery,
	loadIssues,
	parseFilters,
	REVIEWS,
	reviewCount,
	reviewWords,
	scopeWords,
	type Filters,
	type MatchingCounts
} from './filters';
import { abortable, settled, type FindingGroup } from './issues';

const parse = (query: string) => parseFilters(new URLSearchParams(query));
const DEFAULTS: Filters = { review: 'not-reviewed', kind: undefined, group: undefined, q: '' };

const groups = (more: Partial<Record<SeverityGroup, number>>): MatchingCounts['groups'] => ({
	licence: 0,
	critical: 0,
	high: 0,
	medium: 0,
	low: 0,
	negligible: 0,
	unrated: 0,
	...more
});
const MATCHING: MatchingCounts = {
	groups: groups({}),
	kinds: { all: 9, vulnerability: 7, licence: 2 },
	statuses: { untriaged: 5, not_affected: 1, mitigated: 2, accepted: 3, fix_planned: 4 },
	decided: 10
};

test('the URL gives the filters; an absent or unknown value is the default', () => {
	expect(parse('')).toEqual(DEFAULTS);
	expect(parse('review=foo&type=licence&group=bar&q=%20%20')).toEqual(DEFAULTS);
	expect(parse('review=toString&type=constructor')).toEqual(DEFAULTS);
	expect(parse('review=risk-accepted&type=licences&group=high&q=+log4j-core+2.17+')).toEqual({
		review: 'risk-accepted',
		kind: 'licence',
		group: 'high',
		q: 'log4j-core 2.17'
	});
});

test('each set of filters survives its own link, and the defaults need no query', () => {
	expect(issuesQuery(DEFAULTS)).toBe('');
	expect(issuesQuery({ review: 'needs-attention' })).toBe('?review=needs-attention');
	expect(issuesQuery({ review: 'all' }, 'abc')).toBe('?review=all&issue=abc');
	// The software is for the review of an issue, so it never stands alone (Story 5.8).
	expect(issuesQuery({}, 'abc', 's1')).toBe('?issue=abc&software=s1');
	expect(issuesQuery({}, undefined, 's1')).toBe('');
	for (const review of REVIEWS) {
		const filters: Filters = { review, kind: 'vulnerability', group: 'low', q: 'a&b=c %_“é”' };
		expect(parse(issuesQuery(filters, 'abc'))).toEqual(filters);
	}
});

test('a search is trimmed and cut to what the API takes', () => {
	expect(cleanSearch('  x  ')).toBe('x');
	expect(cleanSearch('a'.repeat(300))).toHaveLength(200);
	expect(cleanSearch('a\0b')).toBe('');
});

// Node's Request needs an absolute URL; the browser resolves the client's relative paths itself.
class OriginRequest extends Request {
	constructor(input: RequestInfo | URL, init?: RequestInit) {
		super(typeof input === 'string' ? new URL(input, 'http://armoury.test') : input, init);
	}
}
afterEach(() => vi.unstubAllGlobals());

test('loadIssues sends only the filters that are set; a non-200 answer throws ApiError', async () => {
	vi.stubGlobal('Request', OriginRequest);
	const asked: string[] = [];
	const answering = (status: number, body: unknown) =>
		(async (request: Request) => {
			asked.push(new URL(request.url).search);
			const headers = { 'content-type': 'application/json' };
			return new Response(JSON.stringify(body), { status, headers });
		}) as unknown as typeof globalThis.fetch;
	const fetch = answering(200, { items: [] });
	await loadIssues(fetch, { review: 'all', q: '' });
	await loadIssues(fetch, { review: 'needs-attention', q: '' }, 'c1');
	await loadIssues(fetch, { review: 'not-impacted', kind: 'licence', group: 'high', q: 'a b' });
	expect(asked).toEqual([
		'?limit=25',
		'?limit=25&cursor=c1&needs_attention=true',
		'?limit=25&status=not_affected&kind=licence&group=high&q=a%20b'
	]);
	asked.length = 0;
	for (const review of ['not-reviewed', 'fix-planned', 'mitigated', 'risk-accepted'] as const)
		await loadIssues(fetch, { review, q: '' });
	expect(asked).toEqual(
		['untriaged', 'fix_planned', 'mitigated', 'accepted'].map(
			(status) => `?limit=25&status=${status}`
		)
	);
	const failure = { error: { code: 'invalid_request', message: 'No.' } };
	await expect(loadIssues(answering(400, failure), DEFAULTS)).rejects.toBeInstanceOf(ApiError);
});

test('a read carries the signal of its query, and one that is superseded while it settles is never sent', async () => {
	const fetch = vi.fn(async () => new Response());
	vi.stubGlobal('fetch', fetch);
	const query = new AbortController();
	await abortable(query.signal)('/x');
	await settled(query.signal)('/y');
	expect(fetch.mock.calls).toEqual([
		['/x', { signal: query.signal }],
		['/y', { signal: query.signal }]
	]);
	const late = settled(query.signal)('/z');
	query.abort();
	await expect(late).rejects.toThrow();
	expect(fetch).toHaveBeenCalledTimes(2);
});

test('the key names every filter, with the cursor last', () => {
	const key = issuesKey(DEFAULTS, 'c1');
	expect(key.at(-1)).toBe('c1');
	for (const change of [
		{ review: 'all' as const },
		{ kind: 'licence' as const },
		{ group: 'low' as const },
		{ q: 'x' }
	])
		expect(issuesKey({ ...DEFAULTS, ...change }).slice(0, -1)).not.toEqual(key.slice(0, -1));
});

test('the menu lists Needs attention, the five statuses and All statuses, each with its own count', () => {
	const licences: Filters = { ...DEFAULTS, kind: 'licence' };
	const menu = (filters: Filters) =>
		REVIEWS.map((review) => `${reviewWords(review)} ${reviewCount(review, filters, MATCHING, 12)}`);
	expect(menu(DEFAULTS)).toEqual([
		'Needs attention 12',
		'Not reviewed yet 5',
		'Not impacted 1',
		'Fix planned 4',
		'Mitigated 2',
		'Risk accepted 3',
		'All statuses 9'
	]);
	expect(menu(licences).at(0)).toBe('Needs attention 12');
	expect(menu(licences).at(-1)).toBe('All statuses 2');
	expect(reviewCount('all', DEFAULTS, undefined, 12)).toBeUndefined();
});

test('the scope line names the count and each active filter', () => {
	expect(scopeWords(312, DEFAULTS)).toBe('312 findings · Not reviewed yet');
	expect(
		scopeWords(1, { review: 'all', kind: 'vulnerability', group: 'unrated', q: 'log4j' })
	).toBe('1 finding · All statuses · Vulnerabilities · Not rated yet · “log4j”');
	expect(scopeWords(0, { ...DEFAULTS, kind: 'licence' })).toBe('Not reviewed yet · Licences');
	expect(scopeWords(0, { ...DEFAULTS, kind: 'vulnerability' })).toMatch(/^0 findings/);
});

test.each<[Partial<Filters>, string]>([
	[{}, 'No findings are waiting for review.'],
	[{ review: 'needs-attention' }, 'No findings need attention.'],
	[{ review: 'mitigated' }, 'No findings have the status Mitigated.'],
	[{ review: 'all' }, 'No findings.'],
	[{ review: 'all', group: 'low' }, 'No findings in Low.'],
	[{ kind: 'vulnerability' }, 'No vulnerabilities are waiting for review.'],
	[{ q: 'left-pad' }, 'No findings match “left-pad” with these filters.'],
	[{ kind: 'licence' }, 'Armoury does not check licences yet.'],
	[{ kind: 'licence', q: 'GPL' }, 'Armoury does not check licences yet.'],
	[{ group: 'licence' }, 'Armoury does not check licences yet.']
])('an empty list with %j reads "%s"', (more, words) => {
	expect(emptyWords({ ...DEFAULTS, ...more })).toBe(words);
});

test('each group has its rows here and the count of the others, Critical to Low also at 0; one open alone has no other; an empty list has none', () => {
	const rows = [
		{ id: 'a', group: 'critical' },
		{ id: 'b', group: 'high' },
		{ id: 'c', group: 'high' }
	] as FindingGroup[];
	const counts = groups({ critical: 1, high: 39, low: 169 });
	const shape = (open?: SeverityGroup) =>
		groupRows(rows, counts, open).map(({ group, count, rows, more }) => [
			group,
			count,
			rows.map((row) => row.id).join(''),
			more
		]);
	expect(shape()).toEqual([
		['critical', 1, 'a', 0],
		['high', 39, 'bc', 37],
		['medium', 0, '', 0],
		['low', 169, '', 169]
	]);
	expect(shape('high')).toEqual([['high', 39, 'bc', 0]]);
	expect(groupRows([], groups({}))).toEqual([]);
});

test('a row kept after its review always shows, and "N more" counts only the rows that still match (Story 5.4)', () => {
	const rows = [
		{ id: 'a', group: 'critical' },
		{ id: 'b', group: 'high' },
		{ id: 'c', group: 'high' }
	] as FindingGroup[];
	const shape = (counts: ReturnType<typeof groups>, matching: string[], open?: SeverityGroup) =>
		groupRows(rows, counts, open, matching).map(({ group, count, rows, more }) => [
			group,
			count,
			rows.length,
			more
		]);
	expect(shape(groups({ critical: 0, high: 38 }), ['c'])).toEqual([
		['critical', 0, 1, 0],
		['high', 38, 2, 37],
		['medium', 0, 0, 0],
		['low', 0, 0, 0]
	]);
	// The last issue is reviewed: only the groups with a kept row stay.
	expect(shape(groups({}), [])).toEqual([
		['critical', 0, 1, 0],
		['high', 0, 2, 0]
	]);
});

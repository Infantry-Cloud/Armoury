// Story 2.10 (FR12, UX-DR22, UX-DR38): the issue words — fix, trend delta and days, summary rows and line, places and the source date.
import { afterEach, expect, test, vi } from 'vitest';
import { ApiError } from '$lib/envelope';
import { issues } from '$lib/messages/issues';
import type { Posture } from '$lib/posture/posture';
import {
	deltaWords,
	findingKey,
	fixWords,
	issuesLine,
	loadFinding,
	loadFindings,
	selected,
	severityLine,
	summaryRows,
	trendDays,
	type FindingCounts,
	type FindingGroup
} from './issues';

function counts(more: Partial<FindingCounts> = {}): FindingCounts {
	return {
		groups: { licence: 0, critical: 2, high: 39, medium: 0, low: 169, negligible: 0, unrated: 0 },
		exploited: 0,
		statuses: { untriaged: 210, not_affected: 0, mitigated: 0, accepted: 0, fix_planned: 0 },
		open: 210,
		reviewed: 0,
		decided: 0,
		needs_attention: 2,
		...more
	};
}

test.each([
	[{ state: 'fixed', versions: ['2.17.1'] }, 'Fixed in 2.17.1'],
	[{ state: 'fixed', versions: ['2.17.1', '2.12.4'] }, 'Fixed in 2.17.1 or 2.12.4'],
	[{ state: 'fixed', versions: [] }, 'Not known'],
	[{ state: 'not-fixed', versions: [] }, 'No fix yet'],
	[{ state: 'wont-fix', versions: [] }, 'Will not be fixed'],
	[{ state: 'unknown', versions: [] }, 'Not known']
])('the fix %j reads %j', (fix, words) => {
	expect(fixWords(fix)).toBe(words);
});

const point = (at: string, open: number) => ({ at, open });

test('the delta chip compares the first and last points; one point has none', () => {
	const from = '2026-11-07T12:00:00Z';
	const to = '2026-12-07T12:00:00Z';
	expect(deltaWords([point(from, 1341), point(to, 1094)])).toBe('247 fewer');
	expect(deltaWords([point(from, 1082), point(to, 1094)])).toBe('12 more');
	expect(deltaWords([point(from, 5), point(to, 5)])).toBe('No change');
	expect(deltaWords([point(to, 5)])).toBeUndefined();
	expect(trendDays([point(from, 1), point(to, 1)])).toBe(30);
	expect(trendDays([point('2026-12-05T12:00:00Z', 1), point(to, 1)])).toBe(2);
	expect(issues.trendLabel(1341, 1094, 30)).toBe(
		'Open findings went from 1,341 to 1,094 over 30 days'
	);
	expect(issues.trendLabel(1, 2, 1)).toBe('Open findings went from 1 to 2 over 1 day');
});

test('summary rows hide Licences, Negligible and Not rated yet at 0, never the others', () => {
	expect(summaryRows(counts()).map((row) => row.group)).toEqual([
		'critical',
		'high',
		'medium',
		'low'
	]);
	const all = counts({
		groups: { licence: 1, critical: 0, high: 0, medium: 0, low: 0, negligible: 2, unrated: 3 }
	});
	expect(summaryRows(all).map((row) => `${row.group} ${row.count}`)).toEqual([
		'licence 1',
		'critical 0',
		'high 0',
		'medium 0',
		'low 0',
		'negligible 2',
		'unrated 3'
	]);
	expect(severityLine(all)).toBe('Licences 1 · Negligible 2 · Not rated yet 3');
});

test('the summary line: what needs attention, nothing, or the Story 2.9 line before any check', () => {
	const checked = {
		gaps: [],
		provenance: { coverage: { scanned: 6 }, freshness: [] }
	} as unknown as Posture;
	const unchecked = { provenance: { coverage: { scanned: 0 } } } as Posture;
	expect(issuesLine(checked, counts())).toBe('2 need attention today. 210 not reviewed yet.');
	expect(issuesLine(checked, counts({ needs_attention: 1 }))).toBe(
		'1 needs attention today. 210 not reviewed yet.'
	);
	expect(issuesLine(checked, counts({ needs_attention: 0 }))).toBe('Nothing needs you today.');
	expect(issuesLine(unchecked, counts())).toBeUndefined();
	// Story 4.7: a stale feed's caveat, or a never-loaded feed, scopes the claim to the data we have.
	const stale = {
		...checked,
		provenance: { ...checked.provenance, freshness: [{ feed: 'kev', stale: true, caveat: 'Old.' }] }
	} as Posture;
	expect(issuesLine(stale, counts({ needs_attention: 0 }))).toBe(
		'Nothing needs you in the data we have.'
	);
	const missing = {
		...checked,
		gaps: [{ kind: 'feed_missing', count: 0, feed: 'kev' }]
	} as Posture;
	expect(issuesLine(missing, counts({ needs_attention: 0 }))).toBe(
		'Nothing needs you in the data we have.'
	);
	const noDatabase = {
		...checked,
		gaps: [{ kind: 'no_database', count: 3 }]
	} as Posture;
	expect(
		issuesLine(noDatabase, counts({ needs_attention: 0 })),
		'no DB: its no_database gap hides the feed_missing gap'
	).toBe('Nothing needs you in the data we have.');
	const failedOnly = {
		...checked,
		provenance: { ...checked.provenance, freshness: [{ feed: 'kev', stale: true }] }
	} as Posture;
	expect(
		issuesLine(failedOnly, counts({ needs_attention: 0 })),
		'stale without a caveat: the air-gapped feeds'
	).toBe('Nothing needs you today.');
});

test('the words for places, more rows, the scope sentence, the badge and the source date', () => {
	expect(issues.places(1)).toBe('1 place');
	expect(issues.places(14)).toBe('14 places');
	expect(issues.moreNeedAttention(1)).toBe('1 more needs attention');
	expect(issues.moreNeedAttention(5)).toBe('5 more need attention');
	expect(issues.scope(6, 2)).toBe(
		'That covers the 6 pieces of software we’ve checked; 2 are still waiting their turn.'
	);
	expect(issues.scope(3176, 0)).toBe('That covers the 3,176 pieces of software we’ve checked.');
	expect(issues.scope(1, 1)).toBe(
		'That covers the 1 piece of software we’ve checked; 1 is still waiting its turn.'
	);
	expect(issues.badge('Findings', 3)).toBe('Findings, 3 need attention');
	expect(issues.retrieved('2026-12-06T23:59:00Z')).toBe('retrieved 6 Dec');
});

test('the selected finding is the one the URL names, else the first row', () => {
	const rows = [{ id: 'a' }, { id: 'b' }] as FindingGroup[];
	expect(selected(rows, 'b')?.id).toBe('b');
	expect(selected(rows, 'unknown')?.id).toBe('a');
	expect(selected(rows, null)?.id).toBe('a');
	expect(selected([], 'a')).toBeUndefined();
});

// Node's Request needs an absolute URL; the browser resolves the client's relative paths itself.
class OriginRequest extends Request {
	constructor(input: RequestInfo | URL, init?: RequestInit) {
		super(typeof input === 'string' ? new URL(input, 'http://armoury.test') : input, init);
	}
}
afterEach(() => vi.unstubAllGlobals());

test('loadFindings asks for the first 10 that need attention; a non-200 answer throws ApiError', async () => {
	vi.stubGlobal('Request', OriginRequest);
	const list = { items: [], page: { total: 0, counts: counts() } };
	const urls: URL[] = [];
	const answering = (status: number, body: unknown) =>
		vi.fn(async (request: Request) => {
			urls.push(new URL(request.url));
			const headers = { 'content-type': 'application/json' };
			return new Response(JSON.stringify(body), { status, headers });
		}) as unknown as typeof globalThis.fetch;
	await expect(loadFindings(answering(200, list))).resolves.toEqual(list);
	expect(urls[0].pathname).toBe('/api/v1/findings');
	expect(urls[0].searchParams.get('needs_attention')).toBe('true');
	expect(urls[0].searchParams.get('limit')).toBe('10');
	const failure = { error: { code: 'internal', message: 'Armoury cannot reach its database.' } };
	await expect(loadFindings(answering(500, failure))).rejects.toBeInstanceOf(ApiError);
});

test('loadFinding asks for one finding by its ID; a 404 throws ApiError (Story 5.1)', async () => {
	vi.stubGlobal('Request', OriginRequest);
	const asked: string[] = [];
	const answering = (status: number, body: unknown) =>
		(async (input: Request) => {
			asked.push(`${input.method} ${new URL(input.url).pathname}`);
			return new Response(JSON.stringify(body), {
				status,
				headers: { 'content-type': 'application/json' }
			});
		}) as unknown as typeof globalThis.fetch;
	const detail = { issue: {}, order: { words: '1 of 2 in High.' } };
	await expect(loadFinding(answering(200, detail), 'abc')).resolves.toEqual(detail);
	expect(asked).toEqual(['GET /api/v1/findings/abc']);
	const gone = { error: { code: 'not_found', message: 'No finding in scope has this ID.' } };
	await expect(loadFinding(answering(404, gone), 'abc')).rejects.toBeInstanceOf(ApiError);
});

test('a finding asks for its order again when what the row sorts on changes, and not otherwise', () => {
	const row = { id: 'a', group: 'high', kev: false, places: 2 } as FindingGroup;
	const key = JSON.stringify(findingKey(row));
	expect(JSON.stringify(findingKey({ ...row, needs_attention: true }))).toBe(key);
	const epss = { value: 0.5, vulnerability_id: 'CVE-1', version: 'v', retrieved_at: '' };
	for (const change of [
		{ id: 'b' },
		{ group: 'critical' as const },
		{ kev: true },
		{ places: 3 },
		{ details: { aliases: [], epss } }
	])
		expect(JSON.stringify(findingKey({ ...row, ...change }))).not.toBe(key);
});

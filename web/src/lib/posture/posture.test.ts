// Story 2.9 (FR16, UX-DR12, UX-DR13, UX-DR15): the posture words — ages from the server time, the estimate, the percent, the claim and the gap sentences.
import { describe, expect, test } from 'vitest';
import {
	age,
	claim,
	estimate,
	freshnessItems,
	gapLink,
	gapHeading,
	gapSentence,
	percent,
	pollInterval,
	summaryLine,
	type Posture
} from './posture';

const AS_OF = '2026-12-07T12:00:00Z';

/** A posture with `coverage` over the defaults; every other part empty. */
function posture(
	coverage: Partial<Posture['provenance']['coverage']> = {},
	more: Partial<Posture> = {}
): Posture {
	return {
		as_of: AS_OF,
		connections: 1,
		checking: { active: (coverage.waiting ?? 0) > 0 },
		gaps: [],
		issues_trend: [],
		provenance: {
			sources: [],
			coverage: {
				in_scope: 0,
				sbomd: 0,
				scanned: 0,
				failed: 0,
				unsupported: 0,
				no_database: 0,
				waiting: 0,
				...coverage
			},
			freshness: [],
			caveats: []
		},
		...more
	};
}

describe('ages and estimates', () => {
	test('an age is measured from the answer time, not the browser clock', () => {
		expect(age('2026-12-07T11:59:30Z', AS_OF)).toBe('just now');
		expect(age('2026-12-07T11:19:00Z', AS_OF)).toBe('41 min ago');
		expect(age('2026-12-07T09:00:00Z', AS_OF)).toBe('3 h ago');
		expect(age('2026-12-04T12:00:00Z', AS_OF)).toBe('3 days ago');
	});

	test('the estimate is in words, and none without one', () => {
		expect(estimate(7_200)).toBe('about 2 h left');
		expect(estimate(1_500)).toBe('about 25 min left');
		expect(estimate(30)).toBe('less than a minute left');
		expect(estimate(undefined)).toBeUndefined();
	});

	test('the estimate rounds before it picks the unit', () => {
		expect(estimate(3_569)).toBe('about 59 min left');
		expect(estimate(3_570)).toBe('about 1 h left');
		expect(estimate(3_599)).toBe('about 1 h left');
		expect(estimate(46.5 * 3_600 - 1)).toBe('about 46 h left');
		expect(estimate(47.5 * 3_600)).toBe('about 2 days left');
		expect(estimate(48 * 3_600 - 1)).toBe('about 2 days left');
	});

	test('the percent rounds down', () => {
		expect(percent(6, 10)).toBe(60);
		expect(percent(3_176, 3_847)).toBe(82);
		expect(percent(999, 1_000)).toBe(99);
		expect(percent(0, 0)).toBe(0);
	});

	test('Home polls while software waits and during a first enumeration', () => {
		expect(pollInterval(posture({ in_scope: 4, waiting: 4 }))).toBe(10_000);
		expect(pollInterval(posture())).toBe(10_000);
		expect(pollInterval(posture({ in_scope: 2, scanned: 2 }))).toBe(false);
		expect(pollInterval(posture({}, { connections: 0 }))).toBe(false);
		expect(pollInterval(undefined)).toBe(false);
	});
});

test('the summary line counts what is checked', () => {
	expect(summaryLine(posture({}, { connections: 0 }))).toBe('No sources are connected yet.');
	expect(summaryLine(posture())).toBe('No software found yet.');
	expect(summaryLine(posture({ in_scope: 10, scanned: 6 }))).toBe(
		'6 of 10 pieces of software checked.'
	);
	expect(summaryLine(posture({ in_scope: 3_847, scanned: 3_847 }))).toBe(
		'All 3,847 pieces of software checked.'
	);
});

describe('the uniformity claim', () => {
	const sources = (...entries: [string, string, number][]) =>
		entries.map(([name, version, count]) => ({
			name,
			version,
			count
		})) as Posture['provenance']['sources'];
	const withSources = (scanned: number, list: Posture['provenance']['sources']) => {
		const answer = posture({ in_scope: 10, scanned });
		answer.provenance.sources = list;
		return answer;
	};

	test('one Syft and one Grype version: All N, where N is the checked count', () => {
		const list = sources(['syft', '1.57.2', 6], ['grype', '0.122.1', 6], ['grype_db', 'v6', 6]);
		expect(claim(withSources(6, list))).toBe(
			'All 6 pieces of software checked the same way — Syft v1.57.2 · Grype v0.122.1'
		);
	});

	test('more versions are named, without All', () => {
		const list = sources(['syft', '1.57.2', 4], ['syft', '1.58.0', 2], ['grype', '0.122.1', 6]);
		expect(claim(withSources(6, list))).toBe(
			'6 pieces of software checked with Syft v1.57.2, v1.58.0 · Grype v0.122.1'
		);
	});

	test('nothing checked: no claim', () => {
		expect(claim(withSources(0, []))).toBeUndefined();
	});
});

test('each gap sentence names the count and where, and ends unknown, not absent, or as last known', () => {
	const source = (url: string, count: number) => ({ connection_id: 'c', url, count });
	const cases: [Posture['gaps'][number], string][] = [
		[
			{ kind: 'waiting', count: 4, source: source('https://prod-eu-west.example', 3) },
			'4 are waiting their turn, including 3 in prod-eu-west.example. Their issues are unknown, not absent.'
		],
		[
			{ kind: 'failed', count: 1, source: source('https://r.example', 1) },
			'1 could not be read, all in r.example. Their issues are unknown, not absent.'
		],
		[
			{ kind: 'unsupported', count: 2, source: source('https://r.example', 2) },
			'2 are of a type we can’t check yet, all in r.example. Their issues are unknown, not absent.'
		],
		[
			{ kind: 'no_database', count: 1, source: source('https://r.example', 1) },
			'1 waits for vulnerability data, which is not here yet, all in r.example. Their issues are unknown, not absent.'
		],
		[
			{
				kind: 'unreachable',
				count: 5,
				since: '2026-12-07T10:00:00Z',
				source: source('https://down.example:5000', 5)
			},
			'Armoury cannot read from down.example:5000 (last tried 2 h ago). They show what we knew when we last reached down.example:5000. Anything added since then is unknown, not absent.'
		],
		[
			{
				kind: 'unreachable',
				count: 0,
				since: '2026-12-07T11:59:30Z',
				source: source('https://new.example', 0)
			},
			'Armoury cannot read from new.example yet, so what it holds is not known. Their issues are unknown, not absent.'
		]
	];
	// DW-108: an unreachable connection's software shows what was known, not an unknown.
	for (const [gap, sentence] of cases) expect(gapSentence(gap, AS_OF)).toBe(sentence);
	expect(cases.map(([gap]) => gapHeading(gap))).toEqual([
		...Array(4).fill('Not checked yet'),
		'Can’t be updated right now',
		'Can’t be updated right now'
	]);
	expect(cases.map(([gap]) => gapLink(gap))).toEqual([
		'software',
		'software',
		'software',
		'sources',
		'connections',
		'connections'
	]);
});

test('freshness items carry the age from the server time, or none, and stale', () => {
	const answer = posture();
	answer.provenance.freshness = [
		{ feed: 'vulnerability_db', stale: true },
		{ feed: 'sbom_index', as_of: '2026-12-07T11:22:00Z', stale: false }
	];
	expect(freshnessItems(answer)).toEqual([
		{ label: 'Vulnerability data', term: 'Grype DB', age: 'not here yet', stale: true },
		{ label: 'Packages', term: 'SBOM index', age: '38 min ago', stale: false }
	]);
});

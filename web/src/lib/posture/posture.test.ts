// Stories 2.9 and 3.6 (FR16, UX-DR12, UX-DR13, UX-DR15): the posture words — ages from the server time, the estimate, the percent, the claim and the gap sentences.
import { describe, expect, test } from 'vitest';
import {
	age,
	claim,
	estimate,
	enrichmentLoaded,
	freshnessItems,
	gapLink,
	gapHeading,
	gapSentence,
	percent,
	pollInterval,
	staleCaveats,
	summaryLine,
	withCaveats,
	type Posture,
	type PostureGap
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
			'4 are waiting their turn, including 3 in prod-eu-west.example. Their findings are unknown, not absent.'
		],
		[
			{ kind: 'failed', count: 1, source: source('https://r.example', 1) },
			'1 could not be read, all in r.example. Their findings are unknown, not absent.'
		],
		[
			{ kind: 'unsupported', count: 2, source: source('https://r.example', 2) },
			'2 are of a type we can’t check yet, all in r.example. Their findings are unknown, not absent.'
		],
		[
			{ kind: 'no_database', count: 1, source: source('https://r.example', 1) },
			'1 waits for vulnerability data, which is not here yet, all in r.example. Their findings are unknown, not absent.'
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
			'Armoury cannot read from new.example yet, so what it holds is not known. Their findings are unknown, not absent.'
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

test('the strip draws each enrichment source in plain words with its term small (Stories 4.3, 4.4)', () => {
	const answer = posture();
	answer.provenance.freshness = [
		{ feed: 'vulnerability_db', as_of: '2026-12-07T11:19:00Z', stale: false },
		{ feed: 'sbom_index', as_of: '2026-12-07T11:22:00Z', stale: false },
		{ feed: 'kev', as_of: '2026-12-07T11:00:00Z', stale: false },
		{ feed: 'epss', stale: true, reason: 'the download: it answered HTTP 500' },
		{ feed: 'cve_list', as_of: '2026-12-07T09:00:00Z', stale: false },
		{ feed: 'osv', stale: true }
	];
	const items = freshnessItems(answer);
	expect(items.map((item) => `${item.label} ${item.term} ${item.age} ${item.stale}`)).toEqual([
		'Vulnerability data Grype DB 41 min ago false',
		'Packages SBOM index 38 min ago false',
		'Exploited list KEV 1 h ago false',
		'Exploit prediction EPSS not here yet true',
		'CVE records CVE List 3 h ago false',
		'Open source advisories OSV not here yet true'
	]);
	expect(enrichmentLoaded(answer)).toEqual({ kev: true, epss: false, cveList: true, osv: false });
	answer.provenance.freshness = [{ feed: 'kev', stale: true }];
	expect(freshnessItems(answer)).toEqual([
		{ label: 'Exploited list', term: 'KEV', age: 'not here yet', stale: true }
	]);
});

// Story 4.6 (AC 4, UX-DR30): air-gapped, the strip names the offline bundle's age beside the feed ages.
test('the strip names the bundle age in plain words, stale without an import', () => {
	const answer = posture();
	answer.provenance.freshness = [
		{ feed: 'vulnerability_db', as_of: '2026-12-07T11:19:00Z', stale: false },
		{ feed: 'bundle', as_of: '2026-12-05T12:00:00Z', stale: false }
	];
	expect(freshnessItems(answer)).toEqual([
		{ label: 'Vulnerability data', term: 'Grype DB', age: '41 min ago', stale: false },
		{ label: 'Offline update', term: 'feed bundle', age: '2 days ago', stale: false }
	]);
	answer.provenance.freshness = [
		{ feed: 'bundle', stale: true, reason: 'signed by a key that this instance does not trust' }
	];
	expect(freshnessItems(answer)).toEqual([
		{ label: 'Offline update', term: 'feed bundle', age: 'not imported yet', stale: true }
	]);
});

describe('runtime coverage (Story 3.6)', () => {
	const runtime = (reporting: number, stale: number, disconnected: number) => ({
		reporting,
		stale,
		disconnected,
		running: 40,
		matched: 3,
		unmatched: 37,
		unresolved: 0
	});

	test('freshness: clusters reporting', () => {
		const answer = posture({ runtime: runtime(2, 0, 0) });
		expect(freshnessItems(answer)).toEqual([
			{ label: '2 clusters reporting', term: 'agents', stale: false }
		]);
		answer.provenance.coverage.runtime = runtime(1, 0, 1);
		expect(freshnessItems(answer)).toEqual([
			{ label: '1 of 2 clusters reporting', term: 'agents', stale: true }
		]);
		answer.provenance.coverage.runtime = runtime(0, 1, 0);
		expect(freshnessItems(answer)[0].label).toBe('0 of 1 cluster reporting');
		answer.provenance.coverage.runtime = runtime(1, 0, 0);
		expect(freshnessItems(answer)[0].label).toBe('1 cluster reporting');
		// Before any agent has reported: no item.
		expect(freshnessItems(posture())).toEqual([]);
	});

	test('gap rows: a cluster not reporting and unmatched fingerprints', () => {
		const cluster = { cluster_id: 'c1', name: 'prod-eu-west' };
		const quiet = {
			kind: 'not_reporting' as const,
			count: 4,
			since: '2026-12-07T10:00:00Z',
			cluster
		};
		const never = { kind: 'not_reporting' as const, count: 0, cluster };
		const unmatched = { kind: 'unmatched' as const, count: 37 };
		expect(gapSentence(quiet, AS_OF)).toBe(
			'prod-eu-west has not reported for 2 h. Its 4 running copies show what we knew then. Anything started or stopped since then is unknown, not absent.'
		);
		expect(gapSentence(never, AS_OF)).toBe('prod-eu-west’s agent has not reported yet.');
		expect(gapSentence(unmatched, AS_OF)).toBe(
			'37 running fingerprints we can’t match to any connected source. Their findings are unknown, not absent.'
		);
		expect(gapSentence({ kind: 'unmatched', count: 1 }, AS_OF)).toMatch(
			/^1 running fingerprint we can’t match/
		);
		expect([quiet, unmatched].map(gapHeading)).toEqual([
			'Can’t be updated right now',
			'Running, not matched'
		]);
		expect([quiet, unmatched].map(gapLink)).toEqual(['connections', 'connections']);
	});
});

describe('Story 4.7: stale feeds and never-loaded ones', () => {
	test('each stale caveat follows the line unchanged, in the strip order', () => {
		const answer = posture();
		answer.provenance.freshness = [
			{ feed: 'vulnerability_db', as_of: AS_OF, stale: false },
			{ feed: 'kev', as_of: AS_OF, stale: true, caveat: 'KEV is old.' },
			{ feed: 'epss', stale: true },
			{ feed: 'osv', as_of: AS_OF, stale: true, caveat: 'OSV failed.' }
		];
		expect(staleCaveats(answer)).toEqual(['KEV is old.', 'OSV failed.']);
		expect(withCaveats('All 3 pieces of software checked.', answer)).toBe(
			'All 3 pieces of software checked. KEV is old. OSV failed.'
		);
		expect(withCaveats('No software found yet.', posture())).toBe('No software found yet.');
	});

	test.each([
		[
			'vulnerability_db',
			'Vulnerability data (Grype DB) is not here yet, so no software can be checked against it.'
		],
		[
			'kev',
			'The exploited list (KEV) is not here yet, so no finding can be marked Actively exploited.'
		],
		['epss', 'The exploit prediction (EPSS) is not here yet, so no finding shows an EPSS score.'],
		[
			'osv',
			'The open source advisories (OSV) are not here yet, so no finding shows its OSV advisory.'
		],
		[
			'bundle',
			'No offline update (feed bundle) has been imported yet, so there is no vulnerability data to check software against.'
		]
	] as const)(
		'a never-loaded %s is a gap row named in words, linked to Sources',
		(feed, sentence) => {
			const gap = { kind: 'feed_missing', count: 0, feed } as const;
			expect(gapSentence(gap, AS_OF)).toBe(sentence);
			expect(gapHeading(gap)).toBe('Not here yet');
			expect(gapLink(gap)).toBe('sources');
		}
	);
	test('a feed name newer than the catalogue reads as the generic sentence', () => {
		const gap = { kind: 'feed_missing', count: 0, feed: 'nvd' } as unknown as PostureGap;
		expect(gapSentence(gap, AS_OF)).toBe(
			'A feed is not here yet, so some finding details are missing.'
		);
	});
});

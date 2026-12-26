// Stories 4.3, 4.4 and 4.13 (FR12, UX-DR9): the technical details name every alias, what found it, KEV, each CVSS (Grype DB and CNA), the OSV severity and the raw EPSS value, each with its own source and retrieval day; a missing datum says so plainly.
import { render } from 'svelte/server';
import { expect, test } from 'vitest';
import type { FindingGroup, FindingOrder } from '$lib/issues/issues';
import TechnicalDetails from './TechnicalDetails.svelte';
import { text } from './rendered';

const issue = (
	details?: FindingGroup['details'],
	sources: FindingGroup['sources'] = ['grype_db']
): FindingGroup => ({
	id: 'i1',
	vulnerability_id: 'GHSA-hrxh-6v49-42gf',
	package: { name: 'google.golang.org/grpc', version: 'v1.58.2', type: 'go-module' },
	group: 'high',
	kev: false,
	places: 1,
	first_place: { name: 'podinfo' },
	triage_status: 'untriaged',
	mixed: 0,
	own_decisions: 0,
	needs_attention: false,
	fix: { state: 'fixed', versions: ['1.82.1'] },
	sources,
	details
});
const LOADED = { kev: true, epss: true, cveList: true, osv: true };
const NOTHING = { kev: false, epss: false, cveList: false, osv: false };
const block = (details?: FindingGroup['details'], loaded = LOADED) =>
	render(TechnicalDetails, { props: { issue: issue(details), loaded } }).body;
const rows = (html: string) =>
	[...html.matchAll(/<dt>([\s\S]*?)<\/dt>\s*<dd[^>]*>([\s\S]*?)<\/dd>/g)].map(
		(row) => `${text(row[1])}: ${text(row[2])}`
	);

test('every datum carries its source and retrieval day; the raw EPSS value names its CVE alias', () => {
	const html = block({
		aliases: ['CVE-2026-0042', 'GHSA-hrxh-6v49-42gf'],
		kev: { added: '2026-12-01', version: '2026.12.10', retrieved_at: '2026-12-11T08:00:00Z' },
		epss: {
			value: 0.00043,
			vulnerability_id: 'CVE-2026-0042',
			version: '2026-12-11',
			retrieved_at: '2026-12-11T09:00:00Z'
		},
		cvss: [
			{
				record: 'GHSA-hrxh-6v49-42gf',
				version: '4.0',
				vector: 'CVSS:4.0/AV:N/AC:L/AT:N/PR:N/UI:N/VC:N/VI:H/VA:H/SC:N/SI:N/SA:N',
				base_score: 8.8,
				retrieved_at: '2026-12-06T08:00:00Z'
			},
			{
				record: 'CVE-2026-0042',
				source: 'nvd@nist.gov',
				version: '3.1',
				vector: 'CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:N/I:N/A:H',
				base_score: 7.5,
				retrieved_at: '2026-12-06T08:00:00Z'
			}
		],
		cna: {
			cve_id: 'CVE-2026-0042',
			assigner: 'GitHub_M',
			cvss: [
				{
					version: '3.1',
					vector: 'CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H',
					base_score: 9.8
				}
			],
			version: '2026-12-12',
			retrieved_at: '2026-12-12T01:00:00Z'
		},
		osv: {
			id: 'GHSA-hrxh-6v49-42gf',
			severity: [
				{
					type: 'CVSS_V4',
					score: 'CVSS:4.0/AV:N/AC:L/AT:N/PR:N/UI:N/VC:N/VI:H/VA:H/SC:N/SI:N/SA:N'
				},
				{ type: 'database_specific', score: 'HIGH' }
			],
			version: '2026-12-10T08:15:30Z',
			retrieved_at: '2026-12-12T02:00:00Z'
		}
	});
	expect(text(html.split('<dl')[0])).toBe('Technical details');
	expect(rows(html)).toEqual([
		'Vulnerability: GHSA-hrxh-6v49-42gf',
		'Aliases: CVE-2026-0042',
		'Found by: Vulnerability data · Grype DB',
		'KEV: listed, added 2026-12-01 · KEV 2026.12.10 · retrieved 11 Dec',
		'CVSS 4.0: 8.8 · CVSS:4.0/AV:N/AC:L/AT:N/PR:N/UI:N/VC:N/VI:H/VA:H/SC:N/SI:N/SA:N · GHSA-hrxh-6v49-42gf · Grype DB · retrieved 6 Dec',
		'CVSS 3.1: 7.5 · CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:N/I:N/A:H · CVE-2026-0042 · scored by nvd@nist.gov · Grype DB · retrieved 6 Dec',
		// The CNA disagrees with the Grype record (9.8 against 7.5): both stay, each with its source.
		'CVE record: CVE-2026-0042 · assigned by GitHub_M · CVE List · retrieved 12 Dec',
		'CVSS 3.1: 9.8 · CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H · CVE-2026-0042 · scored by GitHub_M · CVE List · retrieved 12 Dec',
		'OSV: GHSA-hrxh-6v49-42gf · OSV · retrieved 12 Dec',
		'OSV CVSS_V4: CVSS:4.0/AV:N/AC:L/AT:N/PR:N/UI:N/VC:N/VI:H/VA:H/SC:N/SI:N/SA:N · GHSA-hrxh-6v49-42gf · OSV · retrieved 12 Dec',
		'OSV severity: HIGH · GHSA-hrxh-6v49-42gf · OSV · retrieved 12 Dec',
		'EPSS: 0.00043 · CVE-2026-0042 · EPSS 2026-12-11 · retrieved 11 Dec'
	]);
	// Mono 12px on text-2 under a rule (DESIGN.md technical-details); no hover text anywhere.
	expect(html).toMatch(/<section [^>]*class="[^"]*\bborder-t\b[^"]*\bborder-rule\b/);
	expect(html).toMatch(/<dl class="[^"]*\bfont-mono\b[^"]*\btext-12\b[^"]*\btext-text-2\b/);
	expect(html).not.toContain('title=');
});

test('scanned before CVSS was recorded, not listed and no score; an empty CVSS list is none in the record', () => {
	expect(rows(block({ aliases: ['GHSA-hrxh-6v49-42gf'] }))).toEqual([
		'Vulnerability: GHSA-hrxh-6v49-42gf',
		'Found by: Vulnerability data · Grype DB',
		'KEV: not listed',
		'CVSS: not recorded yet',
		'CVE record: no CVE record',
		'OSV: no OSV advisory',
		'EPSS: no score'
	]);
	const unscored = rows(
		block({
			aliases: [],
			cna: {
				cve_id: 'CVE-2026-0042',
				assigner: '',
				cvss: [],
				version: '2026-12-12',
				retrieved_at: '2026-12-12T01:00:00Z'
			},
			osv: {
				id: 'GHSA-hrxh-6v49-42gf',
				severity: [],
				version: 'v',
				retrieved_at: '2026-12-12T02:00:00Z'
			}
		})
	);
	expect(unscored).toContain(
		'CVE record: CVE-2026-0042 · no CVSS from the CNA · CVE List · retrieved 12 Dec'
	);
	expect(unscored).toContain('OSV: GHSA-hrxh-6v49-42gf · OSV · retrieved 12 Dec');
	expect(rows(block({ aliases: [], cvss: [] }))).toContain('CVSS: none in the record');
	expect(rows(block())).toContain('CVSS: not recorded yet');
});

test('with no enrichment snapshot yet (air-gapped, before the first fetch), no check is claimed', () => {
	const details = { aliases: ['GHSA-hrxh-6v49-42gf'] };
	expect(rows(block(details, NOTHING))).toEqual([
		'Vulnerability: GHSA-hrxh-6v49-42gf',
		'Found by: Vulnerability data · Grype DB',
		'KEV: no KEV data yet',
		'CVSS: not recorded yet',
		'CVE record: no CVE List data yet',
		'OSV: no OSV data yet',
		'EPSS: no EPSS data yet'
	]);
	const onlyKev = rows(block(details, { ...NOTHING, kev: true }));
	expect(onlyKev).toContain('KEV: not listed');
	expect(onlyKev).toContain('EPSS: no EPSS data yet');
});

test('Story 4.13: a finding that OSV found names that source; one both found names each', () => {
	const found = (sources: FindingGroup['sources']) =>
		rows(
			render(TechnicalDetails, {
				props: { issue: issue({ aliases: ['CVE-1', 'GHSA-x'] }, sources), loaded: LOADED }
			}).body
		).filter((row) => row.startsWith('Found by'));
	expect(found(['osv'])).toEqual(['Found by: Open source advisory · OSV']);
	const cvss = {
		record: 'GHSA-x',
		source: 'osv',
		version: '3.1',
		vector: 'CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H',
		base_score: 9.8,
		retrieved_at: '2026-12-12T02:00:00Z'
	};
	const html = render(TechnicalDetails, {
		props: { issue: issue({ aliases: ['CVE-1', 'GHSA-x'], cvss: [cvss] }, ['osv']), loaded: LOADED }
	}).body;
	expect(rows(html)).toContain(
		'CVSS 3.1: 9.8 · CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H · GHSA-x · OSV · retrieved 12 Dec'
	);
	expect(found(['grype_db', 'osv'])).toEqual([
		'Found by: Vulnerability data · Grype DB',
		'Found by: Open source advisory · OSV'
	]);
});

const RULE = 'Actively exploited findings come first, then the highest EPSS value.';
const order = (severity: Partial<FindingOrder['inputs'][number]>): FindingOrder => ({
	group: 'high',
	position: 3,
	group_size: 26,
	inputs: [
		{ input: 'epss', source: 'epss', words: 'No EPSS data is loaded' },
		{ input: 'severity', source: 'grype_db', words: 'High, from GHSA-x', ...severity }
	],
	words: `3 of 26 in High. ${RULE}`
});
const ordered = (more: { order?: FindingOrder; orderFailed?: boolean }) =>
	rows(
		render(TechnicalDetails, {
			props: { issue: issue({ aliases: ['GHSA-x'] }), loaded: LOADED, ...more }
		}).body
	).filter((row) => /^(Severity|Order):/.test(row));

test('Story 5.1: the severity names its record, source and retrieval day; the order says why the finding is there', () => {
	expect(ordered({ order: order({ retrieved_at: '2026-12-06T08:00:00Z' }) })).toEqual([
		'Severity: High, from GHSA-x · Grype DB · retrieved 6 Dec',
		`Order: 3 of 26 in High. ${RULE}`
	]);
	const osv = { source: 'osv', retrieved_at: '2026-12-12T02:00:00Z' } as const;
	expect(ordered({ order: order(osv) })[0]).toBe(
		'Severity: High, from GHSA-x · OSV · retrieved 12 Dec'
	);
	expect(ordered({ order: order({}) })[0]).toBe('Severity: High, from GHSA-x · Grype DB');
});

test('Story 5.1: no order is claimed while it loads; a failed read says so', () => {
	expect(ordered({})).toEqual([]);
	expect(ordered({ orderFailed: true })).toEqual(['Order: could not be read']);
	// A failed refetch keeps the last answer.
	expect(ordered({ order: order({}), orderFailed: true })[1]).toBe(
		`Order: 3 of 26 in High. ${RULE}`
	);
});

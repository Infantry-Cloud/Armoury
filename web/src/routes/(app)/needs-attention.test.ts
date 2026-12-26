// Story 2.10 (FR12, UX-DR9, UX-DR22, UX-DR38, UX-DR45): Home's Needs attention rows, the Open findings summary, the selected
// issue's Overview, the Open findings trend, All clear and a failed findings call.
import { QueryClient } from '@tanstack/svelte-query';
import type { Component } from 'svelte';
import { render } from 'svelte/server';
import { describe, expect, test, vi } from 'vitest';
import { controls, text } from '$lib/design/rendered';
import { ApiError } from '$lib/envelope';
import {
	findingKey,
	needsAttentionKey,
	type FindingDetail,
	type FindingGroup,
	type FindingList
} from '$lib/issues/issues';
import { postureKey, type Posture } from '$lib/posture/posture';
import { limeFills } from '$lib/theme/lime';
import {
	admin,
	answer,
	asPage,
	auditor,
	counts,
	NO_ISSUES,
	page,
	section,
	summary,
	view
} from './home-fixtures';
import Harness from './query-harness.svelte';
import AppLayout from './+layout.svelte';
import Home from './+page.svelte';

// The shell layout reads the route for the sidebar.
vi.mock('$app/state', () => ({ page: { url: new URL('http://localhost/') } }));

const checked = answer({ in_scope: 8, sbomd: 6, scanned: 6, waiting: 2 });
/** `checked` with every enrichment source loaded. */
const enriched: Posture = {
	...checked,
	provenance: {
		...checked.provenance,
		freshness: [
			...checked.provenance.freshness,
			{ feed: 'kev', as_of: '2026-12-07T11:00:00Z', stale: false },
			{ feed: 'epss', as_of: '2026-12-07T11:00:00Z', stale: false },
			{ feed: 'cve_list', as_of: '2026-12-07T11:00:00Z', stale: false },
			{ feed: 'osv', as_of: '2026-12-07T11:00:00Z', stale: false }
		]
	}
};

function issue(id: string, more: Partial<FindingGroup> = {}): FindingGroup {
	return {
		id,
		vulnerability_id: `CVE-2021-${id}`,
		package: { name: `pkg-${id}`, version: '2.17.0', type: 'java-archive' },
		group: 'critical',
		kev: false,
		places: 3,
		first_place: { name: 'payments-api', version: '3.4.1' },
		triage_status: 'untriaged',
		mixed: 0,
		own_decisions: 0,
		needs_attention: true,
		fix: { state: 'fixed', versions: ['2.17.1'] },
		sources: ['grype_db'],
		...more
	};
}

const COUNTS = counts({
	groups: { licence: 0, critical: 12, high: 3, medium: 0, low: 5, negligible: 0, unrated: 1 },
	statuses: { untriaged: 21, not_affected: 0, mitigated: 0, accepted: 0, fix_planned: 0 },
	open: 21,
	needs_attention: 12
});
const log4j = issue('a', {
	package: { name: 'log4j-core', version: '2.17.0', type: 'java-archive' },
	vulnerability_id: 'CVE-2021-44228',
	sentence: {
		text: 'Apache Log4j2 JNDI features do not protect against attacker-controlled LDAP endpoints.',
		source: 'grype_db',
		retrieved_at: '2026-12-06T08:00:00Z'
	}
});
const ROWS = [log4j, ...'bcdefghij'.split('').map((id) => issue(id, { places: 1 }))];
const LIST: FindingList = { items: ROWS, page: page(12, COUNTS) };

/** One `<section>` of the page, from its marker to its end. */
const part = (html: string, marker: string) => {
	const found = section(html, marker);
	return found.slice(0, found.indexOf('</section>'));
};
const rows = (html: string) =>
	[...html.matchAll(/<a [^>]*data-issue-row[^>]*>([\s\S]*?)<\/a>/g)].map((match) => match[0]);

describe('with findings that need attention', () => {
	test('the summary line counts what needs attention and what is not reviewed yet', () => {
		expect(summary(view(checked, admin, Home, LIST))).toEqual([
			'12 need attention today. 21 not reviewed yet.'
		]);
	});

	test('the first 10 rows: name and version, severity and where, places on the right; then "2 more"', () => {
		const list = section(view(checked, admin, Home, LIST), 'data-needs-attention');
		expect(text(list.split('<a ')[0])).toBe('Needs attention 12');
		const found = rows(list);
		expect(found).toHaveLength(10);
		expect(text(found[0])).toBe('log4j-core 2.17.0 Critical · payments-api 3.4.1 3 places');
		expect(text(found[1])).toBe('pkg-b 2.17.0 Critical · payments-api 3.4.1 1 place');
		expect(found[0]).toMatch(/^<a href="\/\?issue=a"/);
		// Until Epic 4 loads the exploited list, no row says Actively exploited.
		expect(text(list)).not.toContain('Actively exploited');
		expect(list).toMatch(
			/<a href="\/findings\?review=needs-attention"[^>]*data-more[^>]*>\s*2 more need attention/
		);
	});

	test('an exploited finding says "Actively exploited" in its row; a licence finding reads "Licences" with no severity marker', () => {
		const licence = issue('l', {
			group: 'licence',
			vulnerability_id: 'GPL-3.0-only',
			package: { name: 'readline', version: '8.2', type: 'deb' },
			places: 2
		});
		const items = [issue('k', { kev: true }), licence, issue('q')];
		const found = rows(
			section(view(checked, admin, Home, { ...LIST, items }, 'q'), 'data-needs-attention')
		);
		expect(found.map(text)).toEqual([
			'pkg-k 2.17.0 Critical · Actively exploited · payments-api 3.4.1 3 places',
			'readline 8.2 Licences · payments-api 3.4.1 2 places',
			'pkg-q 2.17.0 Critical · payments-api 3.4.1 3 places'
		]);
		expect(found[0]).toMatch(
			/<span class="[^"]*\bshrink-0\b[^"]*\btext-clay\b[^"]*" data-exploited="">[\s\S]*?lucide-activity[\s\S]*?Actively exploited<\/span>/
		);
		expect(found[1]).not.toMatch(/data-severity|Actively exploited/);
		expect(found[2]).toContain('data-severity="critical"');
		expect(found[2]).not.toMatch(/Actively exploited|lucide-activity/);
		// Selected, the marker turns sage-hi on the forest row, never clay.
		const [chosen] = rows(
			section(view(checked, admin, Home, { ...LIST, items }, 'k'), 'data-needs-attention')
		);
		const marker = chosen.match(/<span class="([^"]*)" data-exploited="">/)?.[1] ?? '';
		expect(marker).toMatch(/\btext-sage-hi\b/);
		expect(marker).not.toMatch(/\btext-clay\b/);
	});

	test('the first row is selected without ?issue= and with an unknown one; ?issue= selects its row', () => {
		const selectedRow = (issue: string | null) =>
			rows(view(checked, admin, Home, LIST, issue)).findIndex((row) =>
				row.includes('aria-current="true"')
			);
		expect(selectedRow(null)).toBe(0);
		expect(selectedRow('unknown')).toBe(0);
		expect(selectedRow('c')).toBe(2);
		const body = view(checked, admin, Home, LIST, 'c');
		expect(body.match(/aria-current="true"/g)).toHaveLength(1);
		expect(text(section(body, 'data-issue-overview'))).toContain('pkg-c 2.17.0');
	});

	test('?issue= opens the stacked detail with Back; without it the list stands alone', () => {
		expect(controls(view(checked, admin, Home, LIST, 'c'))).toContain('button:Back');
		expect(controls(view(checked, admin, Home, LIST))).not.toContain('button:Back');
	});

	test('below 1024px with no finding open, the detail column stacks under the list (DW-110)', () => {
		const detailTag = (body: string) => body.match(/<div [^>]*data-detail[^>]*>/)?.[0] ?? '';
		expect(detailTag(view(checked, admin, Home, LIST))).toMatch(/^<div /);
		expect(detailTag(view(checked, admin, Home, LIST))).not.toMatch(/\bmax-lg:hidden\b/);
	});

	test('Open findings: summary rows in order, hidden at 0 where allowed, then the review line, See all and Review all N', () => {
		const open = part(view(checked, admin, Home, LIST), 'data-open-issues');
		const groups = [...open.matchAll(/data-group="(\w+)"/g)].map((match) => match[1]);
		expect(groups).toEqual(['critical', 'high', 'medium', 'low', 'unrated']);
		expect(text(open)).toBe(
			'Open findings 21 Critical 12 High 3 Medium 0 Low 5 Not rated yet 1 21 not reviewed yet · 0 reviewed · See all Review all 12'
		);
		// Each row opens its group, over every status as its count is; See all opens every issue (Story 5.2).
		const links = [...open.matchAll(/<a href="([^"]*)"/g)].map((match) => match[1]);
		expect(links).toEqual([
			'/findings?review=all&amp;group=critical',
			'/findings?review=all&amp;group=high',
			'/findings?review=all&amp;group=medium',
			'/findings?review=all&amp;group=low',
			'/findings?review=all&amp;group=unrated',
			'/findings?review=all',
			'/findings?review=needs-attention'
		]);
		const exploited = view(checked, admin, Home, {
			...LIST,
			page: { ...LIST.page, counts: { ...COUNTS, exploited: 1 } }
		});
		expect(text(section(exploited, 'data-group="critical"'))).toMatch(
			/^Critical 1 actively exploited 12/
		);
	});

	test('the Overview: one tab, the title, the sentence and its source, severity and the facts', () => {
		const overview = part(view(enriched, admin, Home, LIST), 'data-issue-overview');
		const tabs = [...overview.matchAll(/role="tab"[^>]*>([\s\S]*?)<\/button>/g)];
		expect(tabs.map((tab) => text(tab[1]))).toEqual(['Overview']);
		expect(overview).toMatch(/role="tab"[^>]*aria-selected="true"/);
		expect(text(overview)).toBe(
			'Overview log4j-core 2.17.0 ' +
				'Apache Log4j2 JNDI features do not protect against attacker-controlled LDAP endpoints. ' +
				'Vulnerability data · Grype DB · retrieved 6 Dec Critical ' +
				'Vulnerability CVE-2021-44228 Found in 3 pieces of software The fix Fixed in 2.17.1 ' +
				'Review status Not reviewed yet Review ' +
				'Technical details Vulnerability CVE-2021-44228 Found by Vulnerability data · Grype DB ' +
				'KEV not listed CVSS not recorded yet ' +
				'CVE record no CVE record OSV no OSV advisory EPSS no score'
		);
		expect(overview).not.toMatch(/data-kev-tag|Actively exploited/);
		expect(overview).toMatch(/<dd class="font-mono[^"]*">CVE-2021-44228<\/dd>/);
		expect(overview).not.toMatch(/Exposure|How to fix|Details/);
		// No KEV or EPSS snapshot yet (air-gapped, before the first fetch): no check is claimed.
		const before = part(view(checked, admin, Home, LIST), 'data-issue-overview');
		expect(text(section(before, 'data-technical-details'))).toBe(
			'Technical details Vulnerability CVE-2021-44228 Found by Vulnerability data · Grype DB ' +
				'KEV no KEV data yet CVSS not recorded yet ' +
				'CVE record no CVE List data yet OSV no OSV data yet EPSS no EPSS data yet'
		);
		const quiet = section(view(checked, admin, Home, LIST, 'b'), 'data-issue-overview');
		expect(quiet).not.toContain('data-sentence');
		// Story 4.4 (Q2 precedence): the label names the source that gave the sentence.
		for (const [source, label] of [
			['cve_list', 'CVE record · CVE List · retrieved 12 Dec'],
			['osv', 'Open source advisory · OSV · retrieved 12 Dec']
		] as const) {
			const sentence = { text: 'A CNA sentence.', source, retrieved_at: '2026-12-12T01:00:00Z' };
			const items = [{ ...log4j, sentence }];
			const body = view(enriched, admin, Home, { ...LIST, items });
			const labelled = body.match(/<div[^>]*data-sentence[^>]*>([\s\S]*?)<\/div>/)?.[1] ?? '';
			expect(text(labelled)).toBe(`A CNA sentence. ${label}`);
		}
	});

	test('a KEV-listed finding: the pill with a grey KEV tag, and the technical details with every source (Story 4.3)', () => {
		const exploited = issue('x', {
			kev: true,
			vulnerability_id: 'CVE-2026-0042',
			details: {
				aliases: ['CVE-2026-0042', 'GHSA-hrxh-6v49-42gf'],
				kev: { added: '2026-12-01', version: '2026.12.10', retrieved_at: '2026-12-11T08:00:00Z' },
				epss: {
					value: 0.94358,
					vulnerability_id: 'CVE-2026-0042',
					version: '2026-12-11',
					retrieved_at: '2026-12-11T09:00:00Z'
				},
				cvss: [
					{
						record: 'CVE-2026-0042',
						source: 'nvd@nist.gov',
						version: '3.1',
						vector: 'CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H',
						base_score: 9.8,
						retrieved_at: '2026-12-06T08:00:00Z'
					}
				],
				cna: {
					cve_id: 'CVE-2026-0042',
					assigner: 'GitHub_M',
					cvss: [
						{
							version: '3.1',
							vector: 'CVSS:3.1/AV:N/AC:H/PR:N/UI:N/S:U/C:N/I:N/A:H',
							base_score: 5.9
						}
					],
					version: '2026-12-12',
					retrieved_at: '2026-12-12T01:00:00Z'
				},
				osv: {
					id: 'GHSA-hrxh-6v49-42gf',
					severity: [{ type: 'CVSS_V3', score: 'CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:N/I:N/A:H' }],
					version: '2026-12-10T08:15:30Z',
					retrieved_at: '2026-12-12T02:00:00Z'
				}
			}
		});
		const body = view(checked, admin, Home, { ...LIST, items: [exploited] }, 'x');
		const overview = part(body, 'data-issue-overview');
		expect(overview).toMatch(
			/rounded-pill bg-clay-wash[^"]*">[\s\S]*?lucide-activity[\s\S]*?Actively exploited<\/span>\s*<span class="[^"]*\bbg-chip\b[^"]*\bfont-mono\b[^"]*\btext-text-2\b[^"]*" data-kev-tag="">\s*KEV\s*<\/span>/
		);
		expect(text(section(overview, 'data-technical-details'))).toBe(
			'Technical details Vulnerability CVE-2026-0042 Aliases GHSA-hrxh-6v49-42gf ' +
				'Found by Vulnerability data · Grype DB ' +
				'KEV listed, added 2026-12-01 · KEV 2026.12.10 · retrieved 11 Dec ' +
				'CVSS 3.1 9.8 · CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H · CVE-2026-0042 · scored by nvd@nist.gov · Grype DB · retrieved 6 Dec ' +
				'CVE record CVE-2026-0042 · assigned by GitHub_M · CVE List · retrieved 12 Dec ' +
				'CVSS 3.1 5.9 · CVSS:3.1/AV:N/AC:H/PR:N/UI:N/S:U/C:N/I:N/A:H · CVE-2026-0042 · scored by GitHub_M · CVE List · retrieved 12 Dec ' +
				'OSV GHSA-hrxh-6v49-42gf · OSV · retrieved 12 Dec ' +
				'OSV CVSS_V3 CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:N/I:N/A:H · GHSA-hrxh-6v49-42gf · OSV · retrieved 12 Dec ' +
				'EPSS 0.94358 · CVE-2026-0042 · EPSS 2026-12-11 · retrieved 11 Dec'
		);
		// EPSS is only the raw value in the block: never a rating, tag, column or hover.
		expect(body.match(/0\.94358/g)).toHaveLength(1);
		expect(body.match(/EPSS/g)).toHaveLength(2);
		expect(body).not.toMatch(/title="[^"]*EPSS/);
	});

	test('the technical details say why the selected finding has its place, and nowhere else (Story 5.1)', () => {
		const words = '1 of 12 in Critical. Actively exploited findings come first.';
		const detail: FindingDetail = {
			issue: log4j,
			order: {
				group: 'critical',
				position: 1,
				group_size: 12,
				inputs: [
					{
						input: 'severity',
						value: 'critical',
						source: 'grype_db',
						record: 'GHSA-jfh8-c2jp-5v3q',
						retrieved_at: '2026-12-06T08:00:00Z',
						words: 'Critical, from GHSA-jfh8-c2jp-5v3q'
					}
				],
				words
			},
			decisions: [],
			vendor_claims: [],
			checked_at: new Date(Date.now() - 38.5 * 60_000).toISOString()
		};
		const client = new QueryClient();
		client.setQueryData(postureKey, enriched);
		client.setQueryData(needsAttentionKey, LIST);
		client.setQueryData(findingKey(log4j), detail);
		const body = render(Harness, {
			props: { client, page: asPage(Home), data: { user: admin, issue: null } }
		}).body;
		const block = text(section(part(body, 'data-issue-overview'), 'data-technical-details'));
		expect(block).toContain(
			'Severity Critical, from GHSA-jfh8-c2jp-5v3q · Grype DB · retrieved 6 Dec'
		);
		expect(block.endsWith(`Order ${words} Checked 38 min ago`)).toBe(true);
		expect(text(body).split(words)).toHaveLength(2);
	});

	test('a failed read of the order says so in the technical details (Story 5.1)', () => {
		const client = new QueryClient();
		client.setQueryData(postureKey, enriched);
		client.setQueryData(needsAttentionKey, LIST);
		client.setQueryDefaults(findingKey(log4j), { retryOnMount: false });
		const error = new ApiError(
			404,
			'No finding in scope has this ID.',
			'GET /api/v1/findings/{id}'
		);
		client
			.getQueryCache()
			.build(client, { queryKey: findingKey(log4j) })
			.setState({ status: 'error', error, fetchStatus: 'idle' });
		const body = render(Harness, {
			props: { client, page: asPage(Home), data: { user: admin, issue: null } }
		}).body;
		const block = text(section(part(body, 'data-issue-overview'), 'data-technical-details'));
		expect(block.endsWith('Order could not be read')).toBe(true);
	});

	test('Across all software adds Open findings with the sparkline, its label and the delta chip', () => {
		const trend = [
			{ at: '2026-12-05T12:00:00Z', open: 24 },
			{ at: '2026-12-06T12:00:00Z', open: 30 },
			{ at: '2026-12-07T12:00:00Z', open: 21 }
		];
		const band = section(
			view({ ...checked, issues_trend: trend }, admin, Home, LIST),
			'data-open-trend'
		);
		expect(text(band.split('<svg')[0])).toBe('Open findings 21 3 fewer');
		expect(band).toContain('aria-label="Open findings went from 24 to 21 over 2 days"');
		expect(band).toContain('bg-forest-wash');
		const one = section(
			view({ ...checked, issues_trend: [trend[2]] }, admin, Home, LIST),
			'data-open-trend'
		);
		expect(one).not.toMatch(/<svg|fewer|more|No change/);
		expect(text(one).startsWith('Open findings 21')).toBe(true);
	});

	test('Review opens the finding with the Needs attention filter, Review all 12 the filter alone; it is the one lime action (Story 5.4)', () => {
		for (const role of ['analyst', 'admin'] as const) {
			const body = view(checked, { username: 'ada', role }, Home, LIST, 'c');
			const review = body.match(/<a [^>]*data-review(?:=""|[ >])[\s\S]*?<\/a>/)?.[0] ?? '';
			expect(text(review)).toBe('Review');
			expect(review).toContain('href="/findings?review=needs-attention&amp;issue=c"');
			expect(review).toContain('bg-chip');
			const all = body.match(/<a [^>]*data-review-all[\s\S]*?<\/a>/)?.[0] ?? '';
			expect(text(all)).toBe('Review all 12');
			expect(all).toContain('href="/findings?review=needs-attention"');
			expect(limeFills(all)).toBe(1);
			expect(limeFills(body)).toBe(1);
			expect(body).not.toMatch(/animate-|spinner/);
		}
	});

	test('an auditor gets neither Review nor Review all (Story 5.4)', () => {
		const body = view(checked, auditor, Home, LIST);
		expect(body).toContain('data-issue-overview');
		expect(body).not.toMatch(/data-review(?:-all)?[=" >]/);
		expect(limeFills(body)).toBe(0);
	});
});

test('All clear: nothing needs you, scoped to what is checked; stats, severity line and a grey See open findings', () => {
	const clean: FindingList = {
		items: [],
		page: page(
			0,
			counts({
				groups: { licence: 0, critical: 0, high: 2, medium: 0, low: 1, negligible: 0, unrated: 0 },
				statuses: { untriaged: 3, not_affected: 0, mitigated: 0, accepted: 0, fix_planned: 0 },
				open: 3
			})
		)
	};
	const body = view(checked, admin, Home, clean);
	expect(summary(body)).toEqual(['Nothing needs you today.']);
	expect(body).not.toContain('data-needs-attention');
	const clear = section(body, 'data-all-clear');
	expect(text(clear)).toContain(
		'Nothing needs you today. That covers the 6 pieces of software we’ve checked; 2 are still waiting their turn.'
	);
	expect(text(clear)).toContain(
		'Need attention 0 Open 3 Checked 75% High 2 · Low 1 See open findings'
	);
	expect(clear).toMatch(
		/<a href="\/findings\?review=all" class="[^"]*bg-chip[^"]*">\s*See open findings/
	);
	expect(limeFills(body)).toBe(0);
	const all = answer({ in_scope: 6, sbomd: 6, scanned: 6 });
	expect(text(section(view(all, admin, Home, clean), 'data-all-clear'))).toContain(
		'That covers the 6 pieces of software we’ve checked. Need attention 0'
	);
});

test('before anything is checked, the Story 2.9 line stands and no finding count is claimed', () => {
	const body = view(answer({ in_scope: 4, waiting: 4 }), admin, Home, LIST);
	expect(summary(body)).toEqual(['0 of 4 pieces of software checked.']);
	expect(body).not.toMatch(/data-needs-attention|data-open-issues|data-all-clear|data-open-trend/);
});

test('a failed findings call shows the inline error with Try again and claims no finding', () => {
	const client = new QueryClient();
	client.setQueryData(postureKey, checked);
	client.setQueryDefaults(needsAttentionKey, { retryOnMount: false });
	const error = new ApiError(500, 'Armoury cannot reach its database.', 'GET /api/v1/findings');
	client.getQueryCache().build(client, { queryKey: needsAttentionKey }).setState({
		status: 'error',
		error,
		fetchStatus: 'idle'
	});
	const body = render(Harness, {
		props: { client, page: asPage(Home), data: { user: admin, issue: null } }
	}).body;
	expect(body).toContain('role="alert"');
	expect(text(body)).toContain('Armoury cannot reach its database. Try again');
	expect(summary(body)).toEqual(['6 of 8 pieces of software checked.']);
	expect(body).not.toMatch(/data-needs-attention|data-open-issues|data-all-clear|data-open-trend/);
});

test('a failed refetch keeps the last answer: the rows, All clear and the badge stay', () => {
	const failedRefetch = (findings: FindingList) => {
		const client = new QueryClient();
		client.setQueryData(postureKey, checked);
		client.setQueryData(needsAttentionKey, findings);
		const error = new ApiError(500, 'Armoury cannot reach its database.', 'GET /api/v1/findings');
		client
			.getQueryCache()
			.find({ queryKey: needsAttentionKey })
			?.setState({ status: 'error', error });
		const layout = AppLayout as unknown as Component<{ data: unknown; children: () => unknown }>;
		return render(Harness, {
			props: {
				client,
				page: asPage(Home),
				data: { user: admin, issue: null },
				layout,
				layoutData: { user: admin }
			}
		}).body;
	};
	const listed = failedRefetch(LIST);
	expect(rows(section(listed, 'data-needs-attention'))).toHaveLength(10);
	expect(listed).toContain('aria-label="Findings, 12 need attention"');
	expect(listed).toContain('data-badge');
	expect(listed).not.toContain('role="alert"');
	const clear = failedRefetch(NO_ISSUES);
	expect(summary(clear)).toEqual(['Nothing needs you today.']);
	expect(clear).toContain('data-all-clear');
	expect(text(section(clear, 'data-across-all'))).toContain('Open findings 0');
});

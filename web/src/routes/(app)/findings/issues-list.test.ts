// Story 5.2 (UX-DR9, UX-DR11, UX-DR26, UX-DR38, UX-DR45): the Findings surface as rendered: the summary, the filters and their counts, the groups and rows, the pager, the gap rows, the empty states and the Review tab.
import { QueryClient } from '@tanstack/svelte-query';
import { render } from 'svelte/server';
import { describe, expect, test } from 'vitest';
import { controls, text } from '$lib/design/rendered';
import { ApiError } from '$lib/envelope';
import { issuesKey, parseFilters } from '$lib/issues/filters';
import {
	findingKey,
	needsAttentionKey,
	type FindingGroup,
	type FindingList,
	type VendorClaim
} from '$lib/issues/issues';
import { placesKey } from '$lib/issues/places';
import { CLAIM } from '$lib/issues/vendor-claim-fixture';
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
	summary
} from '../home-fixtures';
import Harness from '../query-harness.svelte';
import Issues from './+page.svelte';

const checked = answer(
	{ in_scope: 8, sbomd: 6, scanned: 6, waiting: 2 },
	{
		gaps: [
			{
				kind: 'waiting',
				count: 2,
				source: { connection_id: 'c1', url: 'https://ghcr.io', count: 2 }
			}
		]
	}
);

function issue(id: string, more: Partial<FindingGroup> = {}): FindingGroup {
	return {
		id,
		vulnerability_id: `CVE-2026-${id}`,
		package: { name: `pkg-${id}`, version: '1.0.0', type: 'npm' },
		group: 'high',
		kev: false,
		places: 1,
		first_place: { name: 'payments-api', version: '3.4.1' },
		triage_status: 'untriaged',
		mixed: 0,
		own_decisions: 0,
		needs_attention: false,
		fix: { state: 'fixed', versions: ['1.0.1'] },
		sources: ['grype_db'],
		...more
	};
}

const FLEET = counts({
	groups: { licence: 0, critical: 1, high: 40, medium: 0, low: 169, negligible: 0, unrated: 0 },
	statuses: { untriaged: 210, not_affected: 0, mitigated: 0, accepted: 0, fix_planned: 0 },
	open: 210,
	needs_attention: 3
});
const ROWS = [
	issue('a', { group: 'critical', kev: true, places: 14, sources: ['osv'] }),
	issue('h0', { sources: ['grype_db', 'osv'] }),
	...Array.from({ length: 23 }, (_, at) => issue(`h${at + 1}`))
];
const LIST: FindingList = { items: ROWS, page: { ...page(210, FLEET), next_cursor: 'c2' } };
const NONE: FindingList = { items: [], page: { ...NO_ISSUES.page, counts: FLEET } };

/** Findings at `?query`, with `list` as the answer of its filters; `more` adds to the cache. */
function view(
	query = '',
	list: FindingList | undefined = LIST,
	posture: Posture = checked,
	more: (client: QueryClient) => void = () => {},
	user = admin
): string {
	const params = new URLSearchParams(query);
	const filters = parseFilters(params);
	const client = new QueryClient();
	client.setQueryData(postureKey, posture);
	client.setQueryData(needsAttentionKey, { ...LIST, items: [] });
	if (list) client.setQueryData(issuesKey(filters), list);
	more(client);
	const data = { user, filters, issue: params.get('issue') };
	return render(Harness, { props: { client, page: asPage(Issues), data } }).body;
}
const rows = (html: string) =>
	[...html.matchAll(/<a [^>]*data-issue-row[^>]*>[\s\S]*?<\/a>/g)].map((match) => match[0]);
const part = (html: string, marker: string, end: string) => {
	const found = section(html, marker);
	return found.slice(0, found.indexOf(end));
};
const group = (html: string, name: string) =>
	part(html, `data-issue-group="${name}"`, '</section>');

describe('the list', () => {
	test('the summary, the scope and the order in words, then the pager and the gap rows', () => {
		const body = view();
		expect(summary(body)).toEqual(['3 need attention today. 210 not reviewed yet.']);
		expect(text(part(body, 'data-scope', '</p>'))).toBe('210 findings · Not reviewed yet');
		expect(text(body)).toContain('Actively exploited sorts first in each group');
		expect(text(part(body, 'data-pager', '</p>'))).toBe('1–25 of 210 · page 1 of 9');
		expect(text(section(body, 'data-gap-row'))).toContain(
			'Their findings are unknown, not absent.'
		);
		expect(body.indexOf('data-pager')).toBeLessThan(body.indexOf('data-gap-row'));
		expect(body).toMatch(/<section[^>]*class="[^"]*\bw-list-width-issues\b/);
		// Save and next (Story 5.4).
		expect(limeFills(body)).toBe(1);
	});

	test('the groups are in order with their counts; at 0, Medium stays and Licences, Negligible and Not rated yet are hidden, as on Home', () => {
		const body = view();
		const names = [...body.matchAll(/data-issue-group="(\w+)"/g)].map((match) => match[1]);
		expect(names).toEqual(['critical', 'high', 'medium', 'low']);
		expect(text(group(body, 'medium'))).toBe('Medium 0');
		expect(text(part(group(body, 'high'), 'data-issue-group', '</h2>'))).toBe('High 40');
		expect(rows(group(body, 'critical'))).toHaveLength(1);
		expect(rows(group(body, 'high'))).toHaveLength(24);
	});

	test('a row: name and version, severity, Actively exploited, where, the key ID, the source when only OSV found it, and the chip', () => {
		const [exploited, plain] = rows(view());
		expect(text(exploited)).toBe(
			'pkg-a 1.0.0 Critical · Actively exploited · 14 places CVE-2026-a Found by Open source advisory · OSV Not reviewed yet'
		);
		expect(text(plain)).toBe('pkg-h0 1.0.0 High · payments-api 3.4.1 CVE-2026-h0 Not reviewed yet');
		expect(exploited).toContain('aria-current="true"');
		expect(part(exploited, 'data-status-chip', '</span>')).toContain('bg-sel-chip text-sage-hi');
		expect(plain).not.toContain('aria-current');
		expect(part(plain, 'data-status-chip', '</span>')).toContain('bg-chip text-text-2');
	});

	test('a long group ends in "16 more High", one with no row here is "Show all 169 Low"; both open it alone', () => {
		const body = view('review=all&q=pkg');
		const more = [...body.matchAll(/<a href="([^"]*)"[^>]*data-more[^>]*>([\s\S]*?)<\/a>/g)];
		expect(more.map(([, href, inner]) => [href, text(inner)])).toEqual([
			['/findings?review=all&amp;q=pkg&amp;group=high', '16 more High'],
			['/findings?review=all&amp;q=pkg&amp;group=low', 'Show all 169 Low']
		]);
		const alone = view('group=high', { ...LIST, items: ROWS.slice(1) });
		expect(alone.match(/data-issue-group/g)).toHaveLength(1);
		expect(alone).not.toContain('data-more');
		expect(controls(alone)).toContain('a:Show all groups');
		expect(text(part(alone, 'data-scope', '</p>'))).toBe('210 findings · Not reviewed yet · High');
	});

	test('each row keeps the filters in its link', () => {
		expect(rows(view('review=all&type=vulnerabilities'))[0]).toMatch(
			/href="\/findings\?review=all&amp;type=vulnerabilities&amp;issue=a"/
		);
	});
});

describe('Review decisions (VEX) (Story 5.6)', () => {
	const block = (html: string) => section(html, 'data-vex-export').split('</section>')[0];
	const decided = (count: number, query?: string, list?: FindingList, user = auditor) =>
		block(
			view(
				query,
				list,
				checked,
				(client) =>
					client.setQueryData(needsAttentionKey, {
						items: [],
						page: page(3, { ...FLEET, decided: count })
					}),
				user
			)
		);

	test('under the pager, the fleet’s count, both formats with OpenVEX first and Download, for every role and filter', () => {
		const body = decided(1782);
		expect(text(body)).toBe(
			'Review decisions (VEX) The decisions on 1,782 findings, for scanners and auditors. ' +
				'A finding is in the file only for the software where it is reviewed. OpenVEX CycloneDX Download'
		);
		expect(controls(body)).toEqual(['button:OpenVEX', 'button:CycloneDX', 'button:Download']);
		expect(body.match(/aria-pressed="(true|false)"/g)).toEqual([
			'aria-pressed="true"',
			'aria-pressed="false"'
		]);
		const plain = (html: string) => controls(html).concat(text(html));
		expect(plain(decided(1782, 'q=nothing', NONE, admin))).toEqual(plain(body));
		const whole = view();
		expect(whole.indexOf('data-pager')).toBeLessThan(whole.indexOf('data-vex-export'));
	});

	test('with nothing reviewed it says so and has no controls', () => {
		const body = decided(0);
		expect(text(body)).toBe(
			'Review decisions (VEX) No finding is reviewed yet, so there is no file to download.'
		);
		expect(controls(body)).toEqual([]);
	});
});

describe('the filters', () => {
	test('the types and the statuses have their counts; Licences 0 and Needs attention stay', () => {
		const filters = part(view(), 'data-issue-filters', '</form>');
		expect(controls(filters).slice(0, 3)).toEqual([
			'button:All 210',
			'button:Vulnerabilities 210',
			'button:Licences 0'
		]);
		expect(filters.match(/aria-pressed="true"/g)).toHaveLength(1);
		const options = [...filters.matchAll(/<option[^>]*>([\s\S]*?)<\/option>/g)];
		expect(options.map((option) => text(option[1]))).toEqual([
			'Needs attention 3',
			'Not reviewed yet 210',
			'Not impacted 0',
			'Fix planned 0',
			'Mitigated 0',
			'Risk accepted 0',
			'All statuses 210'
		]);
		expect(filters).toMatch(/<option value="not-reviewed" selected/);
		expect(filters).toContain('placeholder="Find a package or vulnerability"');
	});

	test('the summary and the Needs attention option read the entry of Home and the badge, not the list', () => {
		const other = { ...LIST, page: { ...LIST.page, counts: { ...FLEET, needs_attention: 99 } } };
		const body = view('', other);
		expect(summary(body)).toEqual(['3 need attention today. 210 not reviewed yet.']);
		expect(text(body)).toContain('Needs attention 3');
		expect(text(body)).not.toContain('99');
	});

	test('while a filter change loads, skeleton rows show and no old scope line', () => {
		const body = view('review=mitigated', null as unknown as undefined);
		expect(body).toContain('data-slot="skeleton"');
		expect(rows(body)).toEqual([]);
		expect(text(part(body, 'data-scope', '</p>'))).toBe('');
	});

	test('an unknown value in the URL is the default filter', () => {
		expect(text(part(view('review=foo&group=bar'), 'data-scope', '</p>'))).toBe(
			'210 findings · Not reviewed yet'
		);
	});
});

describe('an empty list', () => {
	const COVERED =
		'That covers the 6 pieces of software we’ve checked; 2 are still waiting their turn.';
	test.each([
		[
			'',
			`No findings are waiting for review. ${COVERED} Show all statuses`,
			'/findings?review=all'
		],
		[
			'review=needs-attention',
			`No findings need attention. ${COVERED} Show all statuses`,
			'/findings?review=all'
		],
		[
			'review=mitigated&q=left-pad',
			`No findings match “left-pad” with these filters. ${COVERED} Clear search`,
			'/findings?review=mitigated'
		],
		['type=licences', 'Armoury does not check licences yet. Show all types', '/findings']
	])('?%s says what was checked and gives a way out', (query, words, href) => {
		const empty = part(view(query, NONE), 'data-empty', '</div>');
		expect(text(empty)).toBe(words);
		expect(empty).toContain(`href="${href}"`);
		expect(empty).toContain('bg-chip');
	});

	test('before anything is checked: the Home line and the gap rows, no filter, no list and no zero', () => {
		const waiting = answer({ in_scope: 4, waiting: 4 }, { gaps: checked.gaps });
		const body = view('', NONE, waiting);
		expect(summary(body)).toEqual(['0 of 4 pieces of software checked.']);
		expect(body).toContain('data-gap-row');
		expect(body).not.toMatch(/data-issue-filters|data-empty|data-issue-list|data-pager/);
	});
});

describe('the detail', () => {
	test('the tabs Review, open, and History, with the position and its keys at the end of the bar', () => {
		const overview = section(view('issue=h3'), 'data-issue-overview');
		const tabs = [...overview.matchAll(/role="tab"[^>]*>([\s\S]*?)<\/button>/g)];
		expect(tabs.map((tab) => text(tab[1]))).toEqual(['Review', 'History']);
		const [review, history] = overview.match(/<button[^>]*role="tab"[^>]*>/g) ?? [];
		expect(review).toMatch(/aria-selected="true".*tabindex="0"/);
		expect(history).toMatch(/aria-selected="false".*tabindex="-1"/);
		expect(text(part(overview, 'data-position', '</p>'))).toBe('5 of 210 J K');
		expect(text(overview)).toContain('pkg-h3 1.0.0');
		expect(overview).toContain('data-technical-details');
	});

	const DECIDED = issue('d', {
		package: { name: '@acme/log4j', version: '2.17.0', type: 'npm' },
		kev: true,
		places: 14,
		triage_status: 'accepted',
		details: { aliases: ['CVE-2026-d', 'GHSA-d'] },
		decision: {
			id: '019b4f3a-0000-7000-8000-000000000001',
			status: 'accepted',
			justification: 'Known.\nSee <b>OPS-12</b>.',
			scope: 'all_places',
			vulnerability_id: 'CVE-2026-d',
			author: 'priya',
			decided_at: '2026-12-24T10:00:00Z'
		}
	});
	const checkedAt = (minutes: number) => new Date(Date.now() - minutes * 60_000).toISOString();
	const reviewTab = (row: FindingGroup, user = admin, claims: VendorClaim[] = []) =>
		section(
			view(
				'review=all',
				{ ...LIST, items: [row] },
				checked,
				(client) =>
					client.setQueryData(findingKey(row), {
						issue: row,
						order: { group: 'high', position: 1, group_size: 1, inputs: [], words: 'First.' },
						decisions: [],
						vendor_claims: claims,
						checked_at: checkedAt(38.5)
					}),
				user
			),
			'data-issue-overview'
		);

	test('the Review tab: the pill and the tag, the places with See the map, What to do, who decided and why, then the block with the check time (Story 5.4)', () => {
		for (const user of [admin, auditor]) {
			const tab = reviewTab(DECIDED, user);
			expect(tab).toContain('data-kev-tag');
			const facts = text(part(tab, '<dl', '</dl>'));
			expect(facts).toBe(
				'Vulnerability CVE-2026-d Exposure 14 pieces of software See the map ' +
					'What to do Update @acme/log4j to 1.0.1 ' +
					'Review status Risk accepted All places priya · 24 Dec Known. See &lt;b>OPS-12&lt;/b>.'
			);
			expect(tab).toContain('href="/exposure?q=%40acme%2Flog4j@2.17.0"');
			const block = text(part(tab, 'data-technical-details', '</section>'));
			expect(block).toContain('Aliases GHSA-d');
			expect(block.endsWith('Order First. Checked 38 min ago')).toBe(true);
		}
		const open = text(
			part(reviewTab(issue('n', { fix: { state: 'not-fixed', versions: [] } })), '<dl', '</dl>')
		);
		expect(open).toMatch(/What to do No fix yet Review status Not reviewed yet$/);
	});

	test('the panel stands between the facts and the details, the scope first (Story 5.8); Save and next waits for an answer (Story 5.4)', () => {
		const tab = reviewTab(DECIDED);
		const panel = part(tab, 'data-review-panel', '</form>');
		expect(text(panel)).toBe(
			'Where does this decision apply? All 14 places Only this software ' +
				'Changes 14 places now, and covers software found later. ' +
				'Risk accepted All places — priya, 24 Dec 2026 ' +
				'Does this vulnerability impact us? No, not impacted Our software doesn’t use the vulnerable code. ' +
				'Not impacted Yes Why? (shown in the audit report) Save and next ⌘↵ Decide later ' +
				'Saved with your name in the audit trail.'
		);
		expect(panel).toMatch(/<button type="submit" disabled/);
		expect(tab.indexOf('data-review-status')).toBeLessThan(tab.indexOf('data-review-panel'));
		expect(tab.indexOf('data-review-panel')).toBeLessThan(tab.indexOf('data-technical-details'));
		expect(tab).not.toMatch(/places keep|data-own-decisions|Mixed/);
	});

	test('what vendors say stands between the facts and the questions for every role, and only when a claim is current (Story 5.7)', () => {
		const tab = reviewTab(DECIDED, admin, [CLAIM]);
		expect(tab.indexOf('data-review-status')).toBeLessThan(tab.indexOf('data-vendor-claims'));
		expect(tab.indexOf('data-vendor-claims')).toBeLessThan(tab.indexOf('data-review-panel'));
		expect(reviewTab(DECIDED, auditor, [CLAIM])).toContain('data-vendor-claims');
		expect(reviewTab(DECIDED)).not.toContain('data-vendor-claims');
		// The claim leaves the facts, the person's decision among them, as they are.
		const facts = (html: string) => text(part(html, '<dl', '</dl>'));
		expect(facts(tab)).toBe(facts(reviewTab(DECIDED)));
	});

	test('places that differ: the Mixed chip, the finding-wide decision, and the first five places with their own for every role (Story 5.8)', () => {
		const wide = DECIDED.decision!;
		const mixed = { ...DECIDED, mixed: 6, own_decisions: 7 };
		const reviews = Array.from({ length: 14 }, (_, at) => ({
			artifact_id: `s${at}`,
			name: `app-${at}`,
			version: '1.0',
			digest: `sha256:${at}`,
			triage_status: at < 7 ? ('not_affected' as const) : wide.status,
			...(at < 7
				? {
						decision: {
							...wide,
							status: 'not_affected' as const,
							scope: 'artifact' as const,
							justification: `Unused in ${at}.`
						}
					}
				: {})
		}));
		for (const user of [admin, auditor]) {
			const body = view(
				'review=all',
				{ ...LIST, items: [mixed] },
				checked,
				(client) => client.setQueryData(placesKey(mixed), reviews),
				user
			);
			expect(rows(body)[0]).toContain('Mixed: 6 of 14 places have a different status');
			const facts = text(part(body, 'data-review-status', '</dl>'));
			expect(facts).toMatch(
				/Mixed · 6 of 14 Mixed: 6 of 14 places have a different status All places Risk accepted priya · 24 Dec Known\./
			);
			expect(facts).toContain(
				'Only this software app-0 1.0 Not impacted priya · 24 Dec Unused in 0. app-1 1.0'
			);
			expect(facts).toMatch(/Unused in 4\. 2 more places have their own status\.$/);
		}
	});

	test('an auditor has no review panel (Story 5.4)', () => {
		const tab = reviewTab(DECIDED, auditor);
		expect(tab).toContain('data-technical-details');
		expect(tab).not.toContain('data-review-panel');
		expect(controls(tab)).toEqual(['button:Review', 'button:History', 'a:See the map']);
	});

	test('a finding that is not on the page shows by its ID: no row is current and there is no position', () => {
		const other = issue('zz', { kev: true });
		const body = view('issue=zz', LIST, checked, (client) =>
			client.setQueryData(['findings', 'detail', 'zz'], { issue: other, order: undefined })
		);
		const overview = section(body, 'data-issue-overview');
		expect(text(overview)).toContain('pkg-zz 1.0.0');
		expect(overview).toContain('data-kev-tag');
		expect(body).not.toMatch(/aria-current|data-position/);
	});

	/** The read of issue `zz` failed with `status`. */
	const failed = (status: number, message: string) => (client: QueryClient) => {
		const queryKey = ['findings', 'detail', 'zz'];
		client.setQueryDefaults(queryKey, { retryOnMount: false });
		const error = new ApiError(status, message, 'GET /api/v1/findings');
		client
			.getQueryCache()
			.build(client, { queryKey })
			.setState({ status: 'error', error, fetchStatus: 'idle' });
	};

	test('a finding that could not be read says so, and no other finding takes its place', () => {
		const body = view('issue=zz', LIST, checked, failed(500, 'The server failed.'));
		expect(text(section(body, 'role="alert"'))).toContain('The server failed.');
		expect(body).not.toMatch(/aria-current|data-issue-overview/);
	});

	test('a finding that is gone (404) gives the first row, and nothing beside an empty list', () => {
		const missing = failed(404, 'No finding in scope has this ID.');
		const empty = view('issue=zz', NONE, checked, missing);
		expect(empty).toContain('data-empty');
		expect(empty).not.toContain('role="alert"');
		const body = view('issue=zz', LIST, checked, missing);
		expect(text(section(body, 'data-issue-overview'))).toContain('pkg-a 1.0.0');
		expect(rows(body)[0]).toContain('aria-current="true"');
	});
});

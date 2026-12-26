// Story 5.3 (AC 2, AC 5; FR14): an issue with a decision shows the same review status on Home, Findings and Software, in plain words, and each surface counts issues by it.
import { QueryClient } from '@tanstack/svelte-query';
import { render } from 'svelte/server';
import { expect, test, vi } from 'vitest';
import { text } from '$lib/design/rendered';
import { issuesKey, parseFilters } from '$lib/issues/filters';
import {
	findingKey,
	needsAttentionKey,
	type FindingCounts,
	type FindingGroup,
	type FindingList
} from '$lib/issues/issues';
import { CLAIM } from '$lib/issues/vendor-claim-fixture';
import { REVIEW_STATUSES } from '$lib/messages/catalogue';
import { postureKey } from '$lib/posture/posture';
import { admin, answer, asPage, counts, page, section, summary, view } from './home-fixtures';
import Home from './+page.svelte';
import Issues from './findings/+page.svelte';
import Harness from './query-harness.svelte';
import IssueRows from './software/IssueRows.svelte';

vi.mock('$app/state', () => ({ page: { url: new URL('http://localhost/') } }));

const checked = answer({ in_scope: 1, sbomd: 1, scanned: 1 });
const DECIDED = ['not_affected', 'mitigated', 'accepted', 'fix_planned'] as const;

function issue(status: FindingGroup['triage_status']): FindingGroup {
	return {
		id: status,
		vulnerability_id: `CVE-${status}`,
		package: { name: `pkg-${status}`, version: '1.0.0', type: 'npm' },
		group: 'critical',
		kev: false,
		places: 14,
		first_place: { name: 'payments-api', version: '3.4.1' },
		triage_status: status,
		mixed: 0,
		own_decisions: 0,
		needs_attention: status === 'untriaged',
		...(status !== 'untriaged' && {
			decision: {
				id: '019b4f3a-0000-7000-8000-000000000001',
				status,
				justification: 'As agreed.',
				scope: 'all_places',
				vulnerability_id: `CVE-${status}`,
				author: 'ana',
				decided_at: '2026-12-07T10:00:00Z'
			}
		}),
		fix: { state: 'fixed', versions: ['1.0.1'] },
		sources: ['grype_db']
	};
}

const ROWS = [issue('untriaged'), ...DECIDED.map(issue)];
// Six issues of 14 places each: two not reviewed yet, one of each decision.
const FLEET: FindingCounts = counts({
	groups: { licence: 0, critical: 6, high: 0, medium: 0, low: 0, negligible: 0, unrated: 0 },
	statuses: { untriaged: 2, not_affected: 1, mitigated: 1, accepted: 1, fix_planned: 1 },
	open: 6,
	reviewed: 4,
	needs_attention: 2
});
const LIST: FindingList = { items: ROWS, page: page(6, FLEET) };

const chips = (html: string) =>
	[...html.matchAll(/<a [^>]*data-issue-row[^>]*>([\s\S]*?)<\/a>/g)].map(([, row]) =>
		text(section(row, 'data-status-chip'))
	);
const LABELS = ['Not reviewed yet', 'Not impacted', 'Mitigated', 'Risk accepted', 'Fix planned'];

function issuesPage(query: string): string {
	const params = new URLSearchParams(query);
	const filters = parseFilters(params);
	const client = new QueryClient();
	client.setQueryData(postureKey, checked);
	client.setQueryData(needsAttentionKey, { ...LIST, items: [ROWS[0]] });
	client.setQueryData(issuesKey(filters), LIST);
	const data = { user: admin, filters, issue: params.get('issue') };
	return render(Harness, { props: { client, page: asPage(Issues), data } }).body;
}

test('Findings and Software show the status of each decision on its row', () => {
	expect(chips(issuesPage('review=all'))).toEqual(LABELS);
	expect(chips(render(IssueRows, { props: { rows: ROWS, software: 's1' } }).body)).toEqual(LABELS);
});

test('the selected finding shows its status on Findings and on Home', () => {
	for (const row of ROWS) {
		const label = REVIEW_STATUSES[row.triage_status];
		const onIssues = section(issuesPage(`review=all&issue=${row.id}`), 'data-issue-overview');
		expect(text(onIssues)).toContain(`Review status ${label}`);
		const home = view(checked, admin, undefined, LIST, row.id);
		expect(text(section(home, 'data-issue-overview'))).toContain(`Review status ${label}`);
	}
});

test('Home and Findings give the same counts, of findings and not of places', () => {
	const home = view(checked, admin, undefined, { ...LIST, items: [ROWS[0]] });
	const issues = issuesPage('review=all');
	const words = '2 need attention today. 2 not reviewed yet.';
	expect(summary(home)).toEqual([words]);
	expect(summary(issues)).toEqual([words]);
	expect(text(section(home, 'data-review-line'))).toMatch(/^2 not reviewed yet · 4 reviewed/);
	const options = [...issues.matchAll(/<option[^>]*>([\s\S]*?)<\/option>/g)].map(([, inner]) =>
		text(inner)
	);
	for (const [status, label] of Object.entries(REVIEW_STATUSES)) {
		expect(options).toContain(`${label} ${FLEET.statuses[status as keyof typeof REVIEW_STATUSES]}`);
	}
});

test('the claims of vendors show in the Review tab of Findings and not on Home (Story 5.7)', () => {
	const [row] = ROWS;
	const filters = parseFilters(new URLSearchParams());
	const client = new QueryClient();
	client.setQueryData(postureKey, checked);
	client.setQueryData(needsAttentionKey, LIST);
	client.setQueryData(issuesKey(filters), LIST);
	client.setQueryData(findingKey(row), { issue: row, decisions: [], vendor_claims: [CLAIM] });
	const shown = (surface: unknown, data: object) =>
		render(Harness, { props: { client, page: asPage(surface), data: { user: admin, ...data } } })
			.body;
	expect(shown(Issues, { filters, issue: row.id })).toContain('data-vendor-claims');
	const home = shown(Home, { issue: row.id });
	expect(home).toContain('data-issue-overview');
	expect(home).not.toContain('data-vendor-claims');
});

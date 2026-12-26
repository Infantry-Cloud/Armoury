// Story 5.5 (AC 4): the trail of one item: what never happens to an entry, the link to the same entries in Reports, each decision with its status, reason, author and time.
import type { CreateQueryResult } from '@tanstack/svelte-query';
import { render } from 'svelte/server';
import { expect, test } from 'vitest';
import { controls, text } from '$lib/design/rendered';
import { history } from '$lib/messages/trail';
import ItemTrail from './ItemTrail.svelte';
import { entry, listOf } from './trail-fixtures';
import { timeWords, type AuditEntry, type AuditEntryList } from './trail';

const view = (items: AuditEntry[]) =>
	render(ItemTrail, {
		props: {
			query: { isPending: false, data: listOf(items) } as CreateQueryResult<AuditEntryList, Error>,
			subject: 'finding:0f',
			empty: history.none
		}
	}).body;
const decided = (more: Partial<AuditEntry>) =>
	entry({ entry_type: 'triage.decision_recorded', actor: 'Priya', ...more });

test('the decisions of a finding, newest first, both of a corrected pair', () => {
	const html = view([
		decided({
			decision: { status: 'mitigated', reason: 'Firewall <b>rule</b> 12.' },
			supersedes: 'a'
		}),
		decided({ decision: { status: 'fix_planned' }, superseded_by: ['b'] })
	]);
	const at = timeWords(entry().recorded_at);
	expect(text(html.replaceAll('&lt;', '‹'))).toBe(
		'Entries are never edited or removed. See these entries in Reports ' +
			`Review decision recorded Mitigated Firewall ‹b>rule‹/b> 12. Priya · ${at} Replaces an earlier entry ` +
			`Review decision recorded Fix planned Priya · ${at} Replaced by a newer entry ` +
			'1–2 of 2 · page 1 of 1'
	);
	expect(html).toContain('href="/reports/audit-trail?subject=finding%3A0f"');
	// Nothing edits or removes an entry (NFR11, UX-DR36).
	expect(controls(html)).toEqual([
		'a:See these entries in Reports',
		'a:Replaces an earlier entry',
		'a:Replaced by a newer entry'
	]);
	expect(html).toContain('href="/reports/audit-trail?entry=a"');
	expect(html).toContain('href="/reports/audit-trail?entry=b"');
});

test('a decision about one piece of software names it, between its status and its reason (Story 5.8)', () => {
	const software = { name: 'payments-api', version: '3.4.1' };
	const html = view([
		decided({ decision: { status: 'not_affected', reason: 'Unused.', software } }),
		decided({ decision: { status: 'accepted', software: { name: 'billing' } } }),
		decided({ decision: { status: 'accepted' } })
	]);
	expect(text(html)).toContain('Not impacted Only payments-api 3.4.1 Unused. Priya');
	expect(text(html)).toContain('Risk accepted Only billing Priya');
	expect(html.match(/data-only/g)).toHaveLength(2);
});

test('no decision says so and keeps the link', () => {
	expect(text(view([]))).toBe(
		'Entries are never edited or removed. See these entries in Reports No decisions yet.'
	);
});

// Story 5.5 (AC 1, AC 2; D9, UX-DR27, UX-DR36): the rows, the filters, the open entry with its links, and no control that changes an entry.
import { QueryClient, type CreateQueryResult } from '@tanstack/svelte-query';
import { render } from 'svelte/server';
import { expect, test } from 'vitest';
import { controls, text } from '$lib/design/rendered';
import { ApiError } from '$lib/envelope';
import type { TrailFilters } from '$lib/trail/filters';
import { PAYMENTS, entry, listOf } from '$lib/trail/trail-fixtures';
import {
	entriesKey,
	entryKey,
	timeWords,
	zonedTimeWords,
	type AuditEntry,
	type AuditEntryDetail,
	type AuditEntryList
} from '$lib/trail/trail';
import { asPage, section } from '../../home-fixtures';
import Harness from '../../query-harness.svelte';
import AuditTrail from './+page.svelte';
import EntryDetail from './EntryDetail.svelte';

const ID = entry().id;
const NEWER = '019b0000-0000-7000-8000-000000000013';
const AT = timeWords(entry().recorded_at);

type More = { filters?: TrailFilters; open?: AuditEntryDetail };
function view(list: AuditEntryList, { filters = {}, open }: More = {}) {
	const client = new QueryClient();
	client.setQueryData(entriesKey(filters), list);
	if (open) client.setQueryData(entryKey(ID), open);
	const data = { filters, entry: open ? ID : null };
	return render(Harness, { props: { client, page: asPage(AuditTrail), data } }).body;
}
const rows = (html: string) =>
	[...html.matchAll(/<a [^>]*data-entry-row[^>]*>([\s\S]*?)<\/a>/g)].map((row) => text(row[1]));

test('a row says what happened and its subject, the technical ID, who, when, the versions and the type', () => {
	const odd = { subject: 'größe:✓', subject_kind: 'other', subject_name: undefined } as const;
	const html = view(
		listOf(
			[
				entry({ tool_versions: { grype: '0.122.1' }, superseded_by: [NEWER] }),
				entry({ entry_type: 'fixture.fact', actor: 'ada', supersedes: ID, ...odd })
			],
			1_234
		)
	);
	expect(rows(html)).toEqual([
		`Checked for findings · payments-api 3.4.1 ${PAYMENTS} armoury · ${AT} · Grype 0.122.1 Replaced by a newer entry scan. completed`,
		`fixture.fact größe:✓ ada · ${AT} Replaces an earlier entry fixture. fact`
	]);
	expect(text(section(html, 'data-pager').split('</nav>')[0])).toBe('1–2 of 1,234 · page 1 of 50');
	expect(html).toContain(`href="/reports/audit-trail?entry=${ID}"`);
	expect(html).not.toContain('data-entry-gone');
});

test('a tampered ledger with one ID on two rows still shows both', () => {
	expect(rows(view(listOf([entry(), entry()])))).toHaveLength(2);
});

test('the filters show what the URL chose, and an empty list offers every entry', () => {
	const filters = { type: 'odd.type', subject: PAYMENTS, from: '2026-12-01' };
	const html = view(listOf([entry()]), { filters });
	const selects = controls(html).filter((control) => control.startsWith('select:'));
	expect(selects[0]).toMatch(/^select:All types Software found .* Signing key added odd\.type$/);
	expect(selects[1]).toBe(
		'select:All subjects payments-api 3.4.1 Software Findings Connections Clusters Vulnerability data Vendor statements Signature policy Audit trail and keys'
	);
	expect(html).toMatch(/<input[^>]*type="date"[^>]*value="2026-12-01"/);
	const none = view(listOf([]), { filters });
	expect(text(section(none, 'data-no-entries'))).toContain('No entries match these filters.');
	expect(controls(none)).toContain('a:Show all entries');
	expect(controls(view(listOf([])))).not.toContain('a:Show all entries');
});

const opened = (more: Partial<AuditEntry>, rest: Partial<AuditEntryDetail> = {}) => {
	const open = { entry: entry(more), ...rest };
	const filters = { type: 'scan.completed' };
	const html = view(listOf([open.entry]), { open, filters });
	return section(html, 'data-entry-detail').split('</section>')[0];
};

test('the open entry holds its facts and what was recorded as text', () => {
	const content =
		'{\n    "note": "<script>alert(1)</script>",\n    "count": 12345678901234567890\n}';
	const html = opened({ tool_versions: { grype: '0.122.1' } }, { content });
	expect(text(html)).toContain(
		`Subject payments-api 3.4.1 ${PAYMENTS} Show only this subject Who armoury When ${zonedTimeWords(entry().recorded_at)} ` +
			`Versions Grype 0.122.1 Number 12 Recorded as scan.completed Entry ID ${ID} What was recorded`
	);
	expect(html).toContain('"count": 12345678901234567890');
	expect(html).not.toContain('<script>');
	expect(html).toContain(
		`href="/reports/audit-trail?subject=${encodeURIComponent(PAYMENTS)}&amp;entry=${ID}"`
	);
	expect(controls(html)).toEqual(['a:Show only this subject', 'button:Copy']);

	const outside = opened({}, { content_digest: 'sha256:cd' });
	expect(text(outside)).toContain(
		'kept outside the audit trail, under this fingerprint: sha256:cd'
	);
	expect(outside).not.toContain('data-content');
});

test('an entry links to every entry that replaced it and to the one it replaced', () => {
	const one = opened({ superseded_by: [NEWER] });
	expect(controls(one)).toContain('a:Open the newer entry');
	expect(one).toContain(`href="/reports/audit-trail?type=scan.completed&amp;entry=${NEWER}"`);
	const middle = opened({
		superseded_by: [NEWER, ID],
		supersedes: NEWER,
		decision: { status: 'accepted', reason: 'Tested.' }
	});
	expect(controls(middle)).toEqual([
		'a:Show only this subject',
		'a:Open newer entry 1 of 2',
		'a:Open newer entry 2 of 2',
		'a:Open the earlier entry'
	]);
	expect(text(middle)).toContain('Decision Risk accepted Tested. Replaced by');
	// A decision for one piece of software names it (Story 5.8).
	const software = { name: 'payments-api', version: '3.4.1' };
	const own = opened({ decision: { status: 'not_affected', reason: 'Unused.', software } });
	expect(text(own)).toContain('Decision Not impacted Only payments-api 3.4.1 Unused.');
});

test('an entry that the ledger does not hold says so; one that was not read offers another try', () => {
	const detail = (error: Error) => {
		const query = { error, isPending: false } as CreateQueryResult<AuditEntryDetail, Error>;
		return render(EntryDetail, { props: { query, filters: {} } }).body;
	};
	const gone = detail(new ApiError(404, 'not found', 'GET entry'));
	expect(text(gone)).toBe('This entry is not in the audit trail.');
	expect(controls(detail(new Error('no answer')))).toEqual(['button:Try again']);
});

// Story 4.7 (NFR8, UX-DR15, UX-DR30): a stale feed's caveat follows Home's summary line unchanged, nothing is
// claimed for "today" on old data, and a never-loaded feed is a gap row that links to Settings → Sources.
import { describe, expect, test } from 'vitest';
import { text } from '$lib/design/rendered';
import type { FindingList } from '$lib/issues/issues';
import type { Posture } from '$lib/posture/posture';
import { admin, answer, counts, NO_ISSUES, section, summary, view } from './home-fixtures';
import Home from './+page.svelte';

const KEV = 'The exploited list (KEV) is 3 days old, so Actively exploited may be out of date.';
const checked = answer({ in_scope: 6, sbomd: 6, scanned: 6 });

/** `checked` with KEV 3 days old and its caveat, as the control plane writes it. */
const staleKev: Posture = {
	...checked,
	provenance: {
		...checked.provenance,
		freshness: [
			...checked.provenance.freshness,
			{ feed: 'kev', as_of: '2026-12-04T11:00:00Z', stale: true, caveat: KEV }
		],
		caveats: [KEV]
	}
};

describe('a stale feed', () => {
	test('its caveat follows the summary line, and nothing is claimed for today', () => {
		const body = view(staleKev);
		expect(summary(body)).toEqual([`Nothing needs you in the data we have. ${KEV}`]);
		const clear = text(section(body, 'data-all-clear'));
		expect(clear).toMatch(/^Nothing needs you in the data we have\. That covers/);
		expect(clear).not.toContain('today');
	});

	test('with issues the count stands, and the caveat follows it', () => {
		const some: FindingList = {
			items: [],
			page: {
				total: 2,
				counts: counts({
					needs_attention: 2,
					statuses: { untriaged: 2, not_affected: 0, mitigated: 0, accepted: 0, fix_planned: 0 }
				})
			}
		};
		expect(summary(view(staleKev, admin, Home, some))).toEqual([
			`2 need attention today. 2 not reviewed yet. ${KEV}`
		]);
	});

	test('the strip turns amber with the age in words', () => {
		const strip = section(view(staleKev), 'data-freshness');
		const items = strip.split('data-stale="true">').slice(1);
		expect(items).toHaveLength(1);
		expect(text(items[0].split('<a ')[0])).toContain('Exploited list KEV 3 days ago');
		expect(items[0]).toMatch(/bg-amber-dot/);
	});

	test('without a caveat the line claims today', () => {
		expect(summary(view(checked, admin, Home, NO_ISSUES))).toEqual(['Nothing needs you today.']);
	});
});

test('a never-loaded feed is a gap row that names it and links to Sources, with no age caveat', () => {
	const missing = answer(
		{ in_scope: 6, sbomd: 6, scanned: 6 },
		{ gaps: [{ kind: 'feed_missing', count: 0, feed: 'cve_list' }] }
	);
	missing.provenance.freshness.push({ feed: 'cve_list', stale: true });
	const body = view(missing);
	const row = section(body, 'data-gap-row');
	expect(text(row.split('</a>')[0])).toBe(
		'Not here yet The CVE records (CVE List) are not here yet, so no issue shows its CNA description or CVSS score. Open Sources'
	);
	expect(row).toMatch(/<a href="\/settings\/sources"/);
	// No age caveat follows the line, but nothing is claimed for today without the feed either.
	expect(summary(body)).toEqual(['Nothing needs you in the data we have.']);
});

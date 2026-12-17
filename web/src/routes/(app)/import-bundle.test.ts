// Story 4.6 (AC 4, UX-DR30): air-gapped, Home's freshness strip shows the bundle age and offers "Import bundle" to an admin.
import { expect, test } from 'vitest';
import { text } from '$lib/design/rendered';
import { admin, answer, auditor, section, view } from './home-fixtures';

const importLink = /<a href="\/settings\/sources"[^>]*>\s*Import bundle\s*<\/a>/;

test('the air-gapped strip shows the bundle age and Import bundle to an admin only', () => {
	const airGapped = answer({ in_scope: 1, sbomd: 1, scanned: 1 });
	airGapped.provenance.freshness.push({
		feed: 'bundle',
		as_of: '2026-12-05T12:00:00Z',
		stale: false
	});
	const strip = section(view(airGapped, admin), 'data-freshness');
	expect(text(strip)).toContain('Offline update feed bundle 2 days ago');
	expect(strip).toMatch(importLink);
	// Other roles see the age without the action; a connected answer has no bundle entry and no action.
	const audited = section(view(airGapped, auditor), 'data-freshness');
	expect(text(audited)).toContain('Offline update feed bundle 2 days ago');
	expect(audited).not.toMatch(importLink);
	const analysed = section(view(airGapped, { username: 'ada', role: 'analyst' }), 'data-freshness');
	expect(analysed).not.toMatch(importLink);
	const connected = section(
		view(answer({ in_scope: 1, sbomd: 1, scanned: 1 }), admin),
		'data-freshness'
	);
	expect(connected).not.toMatch(importLink);
	expect(text(connected)).not.toContain('Import bundle');
});

test('a stale or failed bundle still offers Import bundle to an admin', () => {
	const failed = answer({ in_scope: 1, sbomd: 1, scanned: 1 });
	failed.provenance.freshness.push({
		feed: 'bundle',
		as_of: '2026-11-20T12:00:00Z',
		stale: true,
		reason: 'signed by a key that this instance does not trust'
	});
	const strip = section(view(failed, admin), 'data-freshness');
	expect(strip).toMatch(importLink);
});

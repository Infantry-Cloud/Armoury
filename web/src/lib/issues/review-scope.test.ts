// Story 5.8 (UX-DR16, ARCH38): the scope control of the review panel, how many places a decision changes, the decision that applies now, and the names of the places.
import { render } from 'svelte/server';
import { expect, test } from 'vitest';
import { text } from '$lib/design/rendered';
import { reviewScope } from '$lib/messages/review';
import type { FindingGroup } from './issues';
import { placeNames, type PlaceReview } from './places';
import type { Decision, Scope } from './review';
import ReviewScope from './ReviewScope.svelte';

const ISSUE: FindingGroup = {
	id: 'i1',
	vulnerability_id: 'CVE-2021-44228',
	package: { name: 'log4j-core', version: '2.17.0', type: 'java-archive' },
	group: 'critical',
	kev: true,
	places: 14,
	first_place: { name: 'payments-api' },
	triage_status: 'fix_planned',
	mixed: 1,
	own_decisions: 2,
	needs_attention: false,
	fix: { state: 'fixed', versions: ['2.17.2'] },
	sources: ['grype_db']
};
const place = (n: number, name: string, version?: string): PlaceReview => ({
	artifact_id: `s${n}`,
	name,
	version,
	digest: `sha256:${String(n).repeat(64)}`,
	triage_status: 'fix_planned'
});
const PLACES = [place(1, 'billing', '2.0.0'), place(2, 'payments-api', '3.4.1')];
const decision = (status: Decision['status'], scope: Scope = 'artifact'): Decision => ({
	id: 'd1',
	status,
	scope,
	vulnerability_id: ISSUE.vulnerability_id,
	author: 'Priya',
	decided_at: '2026-11-03T09:00:00Z'
});

function control(scope: Scope, more: object = {}, issue = ISSUE) {
	const props = {
		issue,
		places: PLACES,
		scope,
		software: '',
		missing: false,
		busy: false,
		choose: () => {},
		...more
	};
	return render(ReviewScope, { props }).body;
}
const line = (html: string, name: string) =>
	text(new RegExp(`<(p|div)[^>]*${name}[^>]*>([\\s\\S]*?)</\\1>(?! *</div)`).exec(html)?.[0] ?? '');

test.each<[places: number, own: number, words: string]>([
	[
		14,
		2,
		'Changes 12 places now, and covers software found later. 2 places keep their own status.'
	],
	[14, 0, 'Changes 14 places now, and covers software found later.'],
	[2, 1, 'Changes 1 place now, and covers software found later. 1 place keeps its own status.'],
	[2, 2, 'Changes no place now, and covers software found later. 2 places keep their own status.']
])('All places: of %i places with %i own decisions: "%s"', (places, own, words) => {
	expect(reviewScope.changesAll(places, own)).toBe(words);
});

test('Only this software changes one place, whatever the others have', () => {
	const change = 'Changes 1 place now, this version only.';
	expect(reviewScope.changesOne(14)).toBe(`${change} The other 13 places keep their status.`);
	expect(reviewScope.changesOne(2)).toBe(`${change} The other place keeps its status.`);
	expect(reviewScope.changesOne(1)).toBe(change);
});

test('All places is the default: no select, how many keep theirs, and the finding-wide decision', () => {
	const html = control('all_places', { now: decision('fix_planned', 'all_places') });
	expect(html).toMatch(/aria-pressed="true"[^>]*>\s*All 14 places/);
	expect(html).toMatch(/aria-pressed="false"[^>]*>\s*Only this software/);
	expect(html).toMatch(/<p id="(scope-[^"]+)"[\s\S]*aria-labelledby="\1"/);
	expect(html).not.toContain('<select');
	expect(line(html, 'data-changes')).toContain('2 places keep their own status.');
	expect(text(html)).toMatch(/Fix planned All places — Priya, 3 Nov 2026$/);
	expect(text(control('all_places'))).toMatch(/No decision yet\.$/);
	expect(text(control('all_places', {}, { ...ISSUE, places: 1 }))).toContain(
		'All places Only this software'
	);
});

test('Only this software shows the places; its own decision says whether it differs', () => {
	const chosen = { software: 's2' };
	const own = control('artifact', { ...chosen, now: decision('not_affected') });
	expect(text(own)).toContain('Choose the software billing 2.0.0 payments-api 3.4.1');
	expect(text(own)).toMatch(
		/Not impacted Only this software — Priya, 3 Nov 2026\. It differs from the status for all places\.$/
	);
	const same = control('artifact', { ...chosen, now: decision('fix_planned') });
	expect(text(same)).toMatch(/It is the same as for all places\.$/);
	// Without its own, the one for all places applies there.
	const wide = control('artifact', { ...chosen, now: decision('fix_planned', 'all_places') });
	expect(text(wide)).toMatch(/Fix planned All places — Priya, 3 Nov 2026$/);
	expect(text(control('artifact', chosen))).toMatch(/No decision yet\.$/);
	// Before a choice there is no place to speak of.
	expect(control('artifact')).not.toContain('data-applies-now');
	expect(text(control('artifact', { places: undefined }))).toContain('Loading…');
});

test('a missing choice is asked for at the field', () => {
	const html = control('artifact', { missing: true });
	expect(html).toMatch(/<select[^>]*aria-invalid="true"/);
	const id = /aria-describedby="([^"]+)"/.exec(html)?.[1];
	expect(html).toMatch(new RegExp(`<p id="${id}"[^>]*>\\s*Choose the software\\.`));
	expect(control('artifact')).not.toContain('data-software-missing');
});

test('two places with one name also show the start of their fingerprint', () => {
	const twice = [...PLACES, place(3, 'billing', '2.0.0'), place(4, 'app')];
	expect([...placeNames(twice).values()]).toEqual([
		'billing 2.0.0 · 111111111111',
		'payments-api 3.4.1',
		'billing 2.0.0 · 333333333333',
		'app'
	]);
});

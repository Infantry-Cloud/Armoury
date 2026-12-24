// Stories 2.9, 3.6 and 4.2 (FR16, UX-DR12, UX-DR13, UX-DR15, UX-DR29): Home's summary and last check, the Checking band, the Checked gauge and claim,
// the gap rows (also on Software), the freshness strip, the empty Home and a failed answer.
import { readFileSync } from 'node:fs';
import { QueryClient } from '@tanstack/svelte-query';
import { render } from 'svelte/server';
import { describe, expect, test } from 'vitest';
import { controls, text } from '$lib/design/rendered';
import { ApiError } from '$lib/envelope';
import { postureKey } from '$lib/posture/posture';
import { limeFills } from '$lib/theme/lime';
import { admin, answer, asPage, auditor, section, summary, view } from './home-fixtures';
import Harness from './query-harness.svelte';
import Home from './+page.svelte';
import Software from './software/+page.svelte';

const HELM = 'application/vnd.cncf.helm.config.v1+json';

describe('while software waits its turn', () => {
	const checking = answer(
		{ in_scope: 10, sbomd: 8, scanned: 6, waiting: 4 },
		{ checking: { active: true, estimate_seconds: 7_200 } }
	);

	test('the summary and last check, the band with progress, estimate and the keep-working line', () => {
		const body = view(checking);
		// Story 2.10: once software is checked, the line speaks of issues (needs-attention.test.ts).
		expect(summary(body)).toEqual(['Nothing needs you today.']);
		expect(text(body)).toContain('Last checked 5 min ago');
		const band = section(body, 'data-checking-band');
		expect(band).toMatch(/^<div class="[^"]*" data-checking-band="">/);
		expect(text(band)).toContain(
			'Checking 4 more pieces of software… about 2 h left 6 of 10 checked (60%) You can keep working: numbers update as each one finishes.'
		);
		expect(band).toMatch(
			/role="progressbar" aria-label="Checking progress"[^>]*aria-valuemax="10"[^>]*aria-valuenow="6"/
		);
		// Only the progress line is live, so a poll does not re-read the heading and the static line.
		const live = [...band.matchAll(/<p role="status" aria-live="polite"[^>]*>([^<]*)<\/p>/g)];
		expect(live.map((match) => match[1])).toEqual(['6 of 10 checked (60%)']);
		expect(band.match(/role="status"/g)).toHaveLength(1);
		expect(band).toContain('width: 60%');
	});

	test('no spinner, no modal; the bar moves through theme.css, which stops it under reduced motion', () => {
		const body = view(checking);
		expect(body).not.toMatch(/animate-|spinner/);
		// The only roles are the band's status, its bar and the gauge: nothing modal.
		const roles = new Set([...body.matchAll(/\srole="([\w-]+)"/g)].map((match) => match[1]));
		expect(roles).toEqual(new Set(['status', 'progressbar', 'img']));
		expect(section(body, 'data-checking-band')).toContain('transition-[width]');
		const theme = readFileSync(new URL('../../lib/theme/theme.css', import.meta.url), 'utf8');
		// Split, as in guards.test.ts: only theme.css may name the setting.
		const reduced = new RegExp(
			`prefers-reduced${'-motion'}: reduce\\)[\\s\\S]*transition: none !important`
		);
		expect(theme).toMatch(reduced);
	});

	test('the estimate is left out when the server has none', () => {
		const body = view({ ...checking, checking: { active: true } });
		expect(text(section(body, 'data-checking-band'))).not.toContain('left');
	});

	test('Across all software shows Checked as a gauge with those waiting, and the claim under it', () => {
		const band = text(section(view(checking), 'data-across-all'));
		expect(band).toContain('Across all software Checked 60% 4 are waiting their turn');
		expect(band).toContain(
			'All 6 pieces of software checked the same way — Syft v1.57.2 · Grype v0.122.1'
		);
		expect(view(checking)).toContain('aria-label="60% checked"');
	});
});

test('a re-evaluation keeps the band up with its own words, never hidden', () => {
	const all = { in_scope: 10, sbomd: 10, scanned: 10 };
	const rechecking = answer(all, {
		checking: { active: true, reevaluating: 3, estimate_seconds: 600 }
	});
	expect(text(section(view(rechecking), 'data-checking-band'))).toContain(
		'Checking 3 pieces of software again against new vulnerability data… about 10 min left 10 of 10 checked (100%)'
	);
	const finishing = answer(all, { checking: { active: true, reevaluating: 0 } });
	expect(text(section(view(finishing), 'data-checking-band'))).toContain(
		'Finishing the check against new vulnerability data…'
	);
	// Software waiting its turn is named first.
	const both = answer(
		{ in_scope: 10, sbomd: 9, scanned: 9, waiting: 1 },
		{ checking: { active: true, reevaluating: 3 } }
	);
	expect(text(section(view(both), 'data-checking-band'))).toContain(
		'Checking 1 more piece of software…'
	);
});

test('all checked: no band, no waiting line, and no summary until the findings answer', () => {
	const body = view(answer({ in_scope: 3, sbomd: 3, scanned: 3 }), admin, Home, null);
	// Story 2.10: one line once the issue counts answer, not the Story 2.9 line before it.
	expect(summary(body)).toEqual([]);
	expect(body).not.toContain('data-checking-band');
	expect(text(body)).not.toContain('waiting their turn');
});

describe('coverage gaps', () => {
	const source = (url: string, count: number) => ({ connection_id: url, url, count });
	const gaps = answer(
		{ in_scope: 8, sbomd: 5, scanned: 5, failed: 1, unsupported: 2 },
		{
			gaps: [
				{ kind: 'failed', count: 1, source: source('https://r.example', 1) },
				{
					kind: 'unsupported',
					count: 2,
					source: source('https://r.example', 2),
					media_types: [HELM]
				},
				{ kind: 'no_database', count: 5, source: source('https://r.example', 5) },
				{
					kind: 'unreachable',
					count: 5,
					since: '2026-12-07T11:00:00Z',
					source: source('https://prod-eu-west.example', 5)
				},
				{
					kind: 'unreachable',
					count: 0,
					since: '2026-12-07T11:59:00Z',
					source: source('https://new.example', 0)
				}
			]
		}
	);
	const rows = (html: string) =>
		html
			.split('data-gap-row')
			.slice(1)
			// A row ends at its link, or before the next row when it has none.
			.map((row) => text(`<div ${row.split('</a>')[0].split('<div')[0]}`));

	const softwareRows = [
		'Not checked yet 1 1 could not be read, all in r.example. Their findings are unknown, not absent.',
		`Not checked yet 2 2 are of a type we can’t check yet, all in r.example. Their findings are unknown, not absent. ${HELM}`
	];
	const otherRows = [
		'Not checked yet 5 5 wait for vulnerability data, which is not here yet, all in r.example. Their findings are unknown, not absent. Open Sources',
		'Can’t be updated right now 5 Armoury cannot read from prod-eu-west.example (last tried 1 h ago). They show what we knew when we last reached prod-eu-west.example. Anything added since then is unknown, not absent. Open connection settings',
		'Can’t be updated right now Armoury cannot read from new.example yet, so what it holds is not known. Their findings are unknown, not absent. Open connection settings'
	];
	const otherLinks = ['/settings/sources', '/settings/connections', '/settings/connections'];

	test.each([
		[
			'Home',
			Home,
			softwareRows.map((row) => `${row} See them in Software`),
			['/software', '/software']
		],
		['Software', Software, softwareRows, []]
	])(
		'%s shows each gap as a plain row that links to its cause, not to itself',
		(_name, page, rowsHere, linksHere) => {
			const body = view(gaps, auditor, page);
			expect(rows(body)).toEqual([...rowsHere, ...otherRows]);
			const links = [
				...body.matchAll(/<a href="([^"]*)"[^>]*>\s*(?:See them|Open (?:Sources|connection))/g)
			].map((match) => match[1]);
			expect(links).toEqual([...linksHere, ...otherLinks]);
			// Not dismissible or collapsible: the rows hold links only.
			expect(controls(body).filter((control) => control.startsWith('button'))).toEqual([]);
			expect(body).not.toMatch(/<details\b|aria-expanded/);
			// The media type is the small technical term.
			expect(body).toMatch(
				new RegExp(
					`class="[^"]*text-12[^"]*text-text-3[^"]*">${HELM.replaceAll('.', '\\.').replaceAll('+', '\\+')}`
				)
			);
		}
	);

	test('a stale source turns amber with a dot and its age in words; the term is small in text-3', () => {
		const stale = structuredClone(gaps);
		stale.provenance.freshness = [
			{ feed: 'vulnerability_db', stale: true },
			{ feed: 'sbom_index', as_of: '2026-12-07T10:00:00Z', stale: true }
		];
		const strip = section(view(stale), 'data-freshness');
		expect(text(strip)).toBe(
			'Vulnerability data Grype DB not here yet out of date · Packages SBOM index 2 h ago out of date Sources'
		);
		const items = strip.split('data-stale="true">').slice(1);
		expect(items).toHaveLength(2);
		expect(text(items[1].split('<a ')[0])).toContain('Packages SBOM index 2 h ago');
		for (const item of items) {
			// Not by colour alone: a clock beside the amber dot, and the words for a screen reader.
			expect(item).toMatch(/^(?:<!--[^>]*-->)?\s*<span class="[^"]*bg-amber-dot/);
			expect(item).toMatch(/<svg[^>]*lucide-clock[^>]*>/);
			expect(item.match(/<svg[^>]*lucide-clock[^>]*>/)?.[0]).toContain('aria-hidden="true"');
			expect(item).toMatch(/<span class="sr-only">out of date<\/span>/);
		}
		const fresh = structuredClone(gaps);
		const freshStrip = section(view(fresh), 'data-freshness');
		expect(freshStrip).toMatch(/data-stale="false"/);
		expect(freshStrip).not.toMatch(/lucide-clock|sr-only/);
		expect(strip).toMatch(/<span class="text-12 text-text-3">Grype DB<\/span>/);
		expect(strip).toMatch(/<a href="\/settings\/sources"[^>]*>\s*Sources\s*<\/a>/);
	});
});

test('the freshness strip lists each source with its age', () => {
	const strip = text(
		section(view(answer({ in_scope: 1, sbomd: 1, scanned: 1 })), 'data-freshness')
	);
	expect(strip).toBe(
		'Vulnerability data Grype DB 41 min ago · Packages SBOM index 38 min ago Sources'
	);
});

// Story 3.6 (FR16, UX-DR15): the clusters that report, without a heartbeat; amber with the dot and clock while one is quiet.
test('the freshness strip says how many clusters report', () => {
	const runtime = { running: 2, matched: 1, unmatched: 1, unresolved: 0 };
	const reporting = answer(
		{
			in_scope: 1,
			sbomd: 1,
			scanned: 1,
			runtime: { reporting: 2, stale: 0, disconnected: 0, ...runtime }
		},
		{}
	);
	const strip = section(view(reporting), 'data-freshness');
	expect(text(strip)).toBe(
		'Vulnerability data Grype DB 41 min ago · Packages SBOM index 38 min ago · 2 clusters reporting agents Sources'
	);
	const quiet = structuredClone(reporting);
	quiet.provenance.coverage.runtime = { reporting: 1, stale: 0, disconnected: 1, ...runtime };
	const amber = section(view(quiet), 'data-freshness').split('data-stale="true">');
	expect(amber).toHaveLength(2);
	expect(text(amber[1].split('<a ')[0])).toBe('1 of 2 clusters reporting agents out of date');
	expect(amber[1]).toMatch(/^(?:<!--[^>]*-->)?\s*<span class="[^"]*bg-amber-dot/);
	expect(amber[1]).toMatch(/<svg[^>]*lucide-clock[^>]*>/);
	// Before any agent reports, the strip is as before.
	expect(
		text(section(view(answer({ in_scope: 1, sbomd: 1, scanned: 1 })), 'data-freshness'))
	).not.toContain('cluster');
});

test('a quiet cluster and unmatched fingerprints are gap rows that link to Settings → Connections', () => {
	const body = view(
		answer(
			{ in_scope: 1, sbomd: 1, scanned: 1 },
			{
				gaps: [
					{
						kind: 'not_reporting',
						count: 4,
						since: '2026-12-07T10:00:00Z',
						cluster: { cluster_id: 'c1', name: 'prod-eu-west' }
					},
					{ kind: 'unmatched', count: 37 }
				]
			}
		),
		auditor
	);
	const rows = body
		.split('data-gap-row')
		.slice(1)
		.map((row) => text(`<div ${row.split('</a>')[0]}`));
	expect(rows).toEqual([
		'Can’t be updated right now 4 prod-eu-west has not reported for 2 h. Its 4 running copies show what we knew then. Anything started or stopped since then is unknown, not absent. Open connection settings',
		'Running, not matched 37 37 running fingerprints we can’t match to any connected source. Their findings are unknown, not absent. Open connection settings'
	]);
});

// Story 3.2 (AC 6, UX-DR29): exactly two setup actions; the agent action names a cluster in place, then shows its one-liner.
test('the empty Home has the title and, for an admin, two setup actions; no illustration', () => {
	const empty = answer({}, { connections: 0, last_checked_at: undefined });
	const body = view(empty);
	expect(summary(body)).toEqual(['No sources are connected yet.']);
	expect(controls(body)).toEqual(['a:Connect a registry', 'button:Install a cluster agent']);
	expect(body).not.toMatch(/<img\b|<svg\b|data-across-all|data-freshness/);
	expect(controls(view(empty, auditor))).toEqual([]);
	expect(limeFills(body)).toBe(1);
});

test('a loaded Home has no lime action before Story 5.4', () => {
	expect(limeFills(view(answer({ in_scope: 2, scanned: 1, waiting: 1 })))).toBe(0);
});

test('Home claims nothing while the posture loads, and a failure shows the inline error with Try again', () => {
	const cold = view(undefined);
	expect(cold).not.toMatch(/data-summary|Connect a registry/);
	expect(cold).toContain('aria-busy="true"');

	const client = new QueryClient();
	// A cached failure without data would otherwise count as a fetch on mount (pending).
	client.setQueryDefaults(postureKey, { retryOnMount: false });
	const error = new ApiError(500, 'Armoury cannot reach its database.', 'GET /api/v1/posture');
	client.getQueryCache().build(client, { queryKey: postureKey }).setState({
		status: 'error',
		error,
		fetchStatus: 'idle'
	});
	const failed = render(Harness, {
		props: { client, page: asPage(Home), data: { user: admin } }
	}).body;
	expect(failed).toContain('role="alert"');
	expect(text(failed)).toContain('Armoury cannot reach its database. Try again');
	expect(failed).not.toMatch(/data-summary|data-across-all|data-checking-band/);
});

// Shared fixtures of the Home tests (home.test.ts, needs-attention.test.ts): posture and findings answers, and a server render.
import { QueryClient } from '@tanstack/svelte-query';
import type { Component } from 'svelte';
import { render } from 'svelte/server';
import type { User } from '$lib/auth/session';
import { text } from '$lib/design/rendered';
import { needsAttentionKey, type FindingCounts, type FindingList } from '$lib/issues/issues';
import { postureKey, type Posture } from '$lib/posture/posture';
import Harness from './query-harness.svelte';
import Home from './+page.svelte';

export const admin: User = { username: 'ada', role: 'admin' };
export const auditor: User = { username: 'ada', role: 'auditor' };
export const AS_OF = '2026-12-07T12:00:00Z';

type Coverage = Posture['provenance']['coverage'];

/** One connection's answer with `coverage` over zero counts, and `more` on top. */
export function answer(coverage: Partial<Coverage> = {}, more: Partial<Posture> = {}): Posture {
	const counts = {
		in_scope: 0,
		sbomd: 0,
		scanned: 0,
		failed: 0,
		unsupported: 0,
		no_database: 0,
		waiting: 0
	};
	return {
		as_of: AS_OF,
		connections: 1,
		last_checked_at: '2026-12-07T11:55:00Z',
		checking: { active: (coverage.waiting ?? 0) > 0 },
		gaps: [],
		issues_trend: [],
		provenance: {
			sources: [
				{ name: 'syft', version: '1.57.2', count: coverage.scanned ?? 0 },
				{ name: 'grype', version: '0.122.1', count: coverage.scanned ?? 0 }
			],
			coverage: { ...counts, ...coverage },
			freshness: [
				{ feed: 'vulnerability_db', as_of: '2026-12-07T11:19:00Z', stale: false },
				{ feed: 'sbom_index', as_of: '2026-12-07T11:22:00Z', stale: false }
			],
			caveats: []
		},
		...more
	};
}

export const asPage = (component: unknown) => component as Component<{ data: unknown }>;

/** Zero counts with `more` on top. */
export function counts(more: Partial<FindingCounts> = {}): FindingCounts {
	return {
		groups: { licence: 0, critical: 0, high: 0, medium: 0, low: 0, negligible: 0, unrated: 0 },
		exploited: 0,
		statuses: { untriaged: 0, not_affected: 0, mitigated: 0, accepted: 0, fix_planned: 0 },
		open: 0,
		reviewed: 0,
		decided: 0,
		needs_attention: 0,
		...more
	};
}

/** The counts beside the filters when no filter narrows them: those of `fleet`. */
export const matching = (fleet: FindingCounts): FindingList['page']['matching'] => ({
	groups: fleet.groups,
	kinds: {
		all: fleet.open,
		vulnerability: fleet.open - fleet.groups.licence,
		licence: fleet.groups.licence
	},
	statuses: fleet.statuses,
	decided: fleet.decided
});

/** One page answer of the findings call. */
export const page = (total: number, fleet: FindingCounts): FindingList['page'] => ({
	total,
	counts: fleet,
	matching: matching(fleet)
});

/** No issue found: the findings answer once everything checked is clean. */
export const NO_ISSUES: FindingList = { items: [], page: page(0, counts()) };

/** Server-renders `page` for `user` with `posture` and `findings` in the cache (none or null: a cold load). */
export function view(
	posture: Posture | undefined,
	user: User = admin,
	page: unknown = Home,
	findings: FindingList | null = NO_ISSUES,
	issue: string | null = null
): string {
	const client = new QueryClient();
	if (posture) client.setQueryData(postureKey, posture);
	if (posture && findings) client.setQueryData(needsAttentionKey, findings);
	return render(Harness, { props: { client, page: asPage(page), data: { user, issue } } }).body;
}

export const summary = (html: string) =>
	[...html.matchAll(/<p\b[^>]*data-summary[^>]*>([\s\S]*?)<\/p>/g)].map((match) => text(match[1]));
export const section = (html: string, marker: string) => {
	const start = html.indexOf(marker);
	return start < 0 ? '' : html.slice(html.lastIndexOf('<', start));
};

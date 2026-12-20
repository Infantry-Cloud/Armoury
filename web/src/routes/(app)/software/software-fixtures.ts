// Shared fixtures of the Software tests (software.test.ts, surfaces.test.ts): a list, a detail, issues, a trail and a failing connection, seeded into a QueryClient.
import { QueryClient } from '@tanstack/svelte-query';
import { render } from 'svelte/server';
import type { User } from '$lib/auth/session';
import { postureKey, type Posture } from '$lib/posture/posture';
import {
	artifactKey,
	artifactPartKey,
	artifactsKey,
	bandConnectionsKey,
	type Artifact,
	type ArtifactDetail,
	type ArtifactList,
	type AuditEntryList,
	type Connection,
	type FindingList
} from '$lib/software/software';
import { answer, asPage, counts } from '../home-fixtures';
import Harness from '../query-harness.svelte';
import Software from './+page.svelte';

export const GHCR = '01930000-0000-7000-8000-0000000000c1';
export const DOWN = '01930000-0000-7000-8000-0000000000c2';
export const PAYMENTS = '01930000-0000-7000-8000-000000000001';

const row = (n: number, more: Partial<Artifact>): Artifact => ({
	id: `01930000-0000-7000-8000-00000000000${n}`,
	name: 'app',
	version: '1.0.0',
	type: 'image',
	source: { kind: 'registry', connection_id: GHCR, host: 'ghcr.io' },
	state: 'checked',
	...more
});

/** Checked with 2 issues, reading its packages, waiting from a failing registry, and an empty npm package. */
export const LIST: ArtifactList = {
	items: [
		row(1, { name: 'payments-api', version: '3.4.1', issues: 2, package_count: 214 }),
		row(2, { name: 'billing', version: '2.0.0', state: 'waiting', step: 'reading_packages' }),
		row(3, {
			name: 'legacy-ftp',
			state: 'checked',
			issues: 0,
			package_count: 9,
			source: { kind: 'registry', connection_id: DOWN, host: 'registry.acme.internal' }
		}),
		row(4, {
			name: 'left-pad',
			type: 'package',
			package_count: 0,
			issues: 0,
			source: { kind: 'npm', connection_id: GHCR, host: 'registry.npmjs.org' }
		})
	],
	page: { total: 4 }
};

export const DETAIL: ArtifactDetail = {
	...LIST.items[0],
	digest: `sha256:${'a'.repeat(64)}`,
	tags: ['latest', '3.4.1'],
	built_at: '2026-11-29T12:00:00Z',
	last_checked_at: '2026-12-07T11:55:00Z',
	packages: { count: 214, direct: 37, indirect: 177 },
	issues_trend: [
		{ at: '2026-11-07T12:00:00Z', open: 9 },
		{ at: '2026-12-07T12:00:00Z', open: 2 }
	],
	provenance: {
		sources: [
			{ name: 'syft', version: '1.57.2', count: 1 },
			{ name: 'grype', version: '0.122.1', count: 1, at: '2026-12-07T11:55:00Z' },
			{ name: 'grype_db', version: 'v6.1.10_2026-12-05T06:20:24Z', count: 1, current: true }
		],
		coverage: {
			in_scope: 1,
			sbomd: 1,
			scanned: 1,
			failed: 0,
			unsupported: 0,
			no_database: 0,
			waiting: 0
		},
		freshness: [],
		caveats: []
	},
	signature: { state: 'pending' }
};

export const ISSUES: FindingList = {
	items: [
		{
			id: 'i1',
			vulnerability_id: 'CVE-2021-44228',
			package: { name: 'log4j-core', version: '2.14.1', type: 'java-archive' },
			group: 'critical',
			kev: false,
			places: 3,
			first_place: { name: 'payments-api', version: '3.4.1' },
			triage_status: 'untriaged',
			needs_attention: true,
			fix: { state: 'fixed', versions: ['2.17.1'] },
			sources: ['grype_db']
		}
	],
	page: { total: 1, counts: counts({ open: 1 }) }
};

export const TRAIL: AuditEntryList = {
	items: [
		{
			id: 't1',
			recorded_at: '2026-12-07T11:55:00Z',
			entry_type: 'scan.completed',
			actor: 'armoury',
			tool_versions: { grype: '0.122.1' },
			finding_count: 2
		},
		{
			id: 't2',
			recorded_at: '2026-12-07T11:50:00Z',
			entry_type: 'artifact.check_requested',
			actor: 'ada',
			tool_versions: {}
		}
	],
	page: { total: 2 }
};

/** The registry that cannot be reached, last reached at 14:02 UTC. */
export const FAILING: Connection = {
	id: DOWN,
	kind: 'registry',
	url: 'https://registry.acme.internal',
	auth_type: 'basic',
	discovery_mode: 'catalog',
	repositories: [],
	status: 'failing',
	last_success_at: '2026-12-07T14:02:00Z',
	last_error: { code: 'unreachable', message: 'connection refused', at: '2026-12-07T14:10:00Z' },
	images_found: 12,
	created_at: '2026-12-01T09:00:00Z'
};

/** Seeds the Software queries: the list (`LIST` unless given), the first row's detail, issues and trail, and the connections; `parts` holds a tab's first page by its key part. */
export function seed(
	client: QueryClient,
	more: {
		list?: ArtifactList;
		detail?: ArtifactDetail;
		connections?: Connection[];
		posture?: Posture;
		parts?: Record<string, unknown>;
	} = {}
): QueryClient {
	const detail = more.detail ?? DETAIL;
	client.setQueryData(postureKey, more.posture ?? answer({ in_scope: 4, sbomd: 3, scanned: 3 }));
	client.setQueryData(artifactsKey(), more.list ?? LIST);
	client.setQueryData(artifactKey(detail.id), detail);
	client.setQueryData(artifactPartKey(detail.id, 'first-issues'), ISSUES);
	client.setQueryData(artifactPartKey(detail.id, 'latest'), TRAIL);
	for (const [part, list] of Object.entries(more.parts ?? {})) {
		client.setQueryData(artifactPartKey(detail.id, part), list);
	}
	client.setQueryData(bandConnectionsKey, more.connections ?? []);
	return client;
}

/** Server-renders Software for `user` with the seeded queries. */
export function softwareView(
	user: User,
	more: Parameters<typeof seed>[1] & { software?: string; tab?: string } = {}
): string {
	const client = seed(new QueryClient(), more);
	const data = { user, software: more.software ?? null, tab: more.tab ?? 'overview' };
	return render(Harness, { props: { client, page: asPage(Software), data } }).body;
}

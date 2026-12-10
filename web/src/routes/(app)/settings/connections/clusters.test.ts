// Story 3.1: the clusters in Settings → Connections: each state in words, the token block that shows one time, and the admin-only controls.
// Story 3.2 (AC 6, UX-DR28): the agent's trust text and rules show before any token, to every role, one time.
// Story 3.3 (AC 3, UX-DR30): an enrolled cluster reads Reporting, Stale since or Disconnected since, amber with a clock.
// Story 3.4 (AC 3): an enrolled cluster shows the transport of its last heartbeat.
import { QueryClient } from '@tanstack/svelte-query';
import type { Component } from 'svelte';
import { render } from 'svelte/server';
import { expect, test } from 'vitest';
import type { User } from '$lib/auth/session';
import Harness from '../../query-harness.svelte';
import Page from './+page.svelte';
import { type Cluster, clusterQuiet, clusterState, clustersKey } from './clusters';
import { connectionsPageKey } from './connections';
import EnrollmentToken from './EnrollmentToken.svelte';
import { oneLiner } from '$lib/clusters/install';

/** `text` as a literal in a regular expression. */
const escape = (text: string) => text.replace(/[.*+?^${}()|[\]\\/]/g, '\\$&');

const pending: Cluster = {
	id: '01930000-0000-7000-8000-0000000000a1',
	name: 'prod-eu-west',
	state: 'pending',
	created_at: '2026-12-08T09:00:00Z'
};
const enrolled: Cluster = {
	...pending,
	id: pending.id.replace('a1', 'a2'),
	name: 'prod-us-east',
	state: 'enrolled',
	connection: 'reporting',
	last_seen_at: '2026-12-08T09:59:30Z'
};
const stale: Cluster = {
	...enrolled,
	id: pending.id.replace('a1', 'a4'),
	name: 'prod-ap-south',
	connection: 'stale',
	last_seen_at: '2026-12-08T09:40:00Z'
};
const revoked: Cluster = {
	...pending,
	id: pending.id.replace('a1', 'a3'),
	name: 'old-staging',
	state: 'revoked',
	revoked_at: '2026-12-08T10:00:00Z'
};
const TOKEN = `armoury-enroll-v1.${'A'.repeat(43)}.${'B'.repeat(42)}A`;
const TRUST =
	'Read-only on your workloads: list and watch only, never cluster-admin. It writes one Secret of its own.';
const RULE_LINES = [
	'list, watch on pods in every namespace',
	'list, watch on apps/replicasets in every namespace',
	'list, watch on batch/jobs in every namespace',
	'get, patch on secrets named armoury-agent-credentials in its own namespace'
];

/** The Connections page for `user`, with `items` as its clusters and no connection in the cache. */
function page(user: User, items: Cluster[] = [pending, enrolled, revoked, stale]): string {
	const client = new QueryClient();
	client.setQueryData(connectionsPageKey(), { items: [], page: { total: 0 } });
	client.setQueryData(clustersKey, { items });
	const { body } = render(Harness, {
		props: { client, page: Page as unknown as Component<{ data: unknown }>, data: { user } }
	});
	return body;
}
// NOTE: split on tags, not a regex replace: CodeQL flags that as incomplete HTML sanitisation.
const withoutTags = (html: string) =>
	html
		.split('<')
		.map((part, index) => (index === 0 ? part : part.slice(part.indexOf('>') + 1)))
		.join('')
		.trim();
const buttons = (html: string) =>
	[...html.matchAll(/<button\b[^>]*>([\s\S]*?)<\/button>/g)].map(([, inner]) => withoutTags(inner));

test('each cluster state has its own words, and a revoked cluster shows when', () => {
	const words = [pending, enrolled, revoked].map((cluster) => clusterState(cluster, 'UTC'));
	expect(words).toEqual([
		'Waiting for its agent to enrol',
		'Reporting',
		'Revoked 8 Dec 2026, 10:00'
	]);
});

test('an enrolled cluster reads its connection, and a quiet one since when', () => {
	const at = (connection: Cluster['connection'], last_seen_at?: string) =>
		clusterState({ ...enrolled, connection, last_seen_at }, 'UTC');
	expect(at('reporting', '2026-12-08T09:59:30Z')).toBe('Reporting');
	expect(at('stale', '2026-12-08T09:40:00Z')).toBe('Stale since 8 Dec 2026, 09:40');
	expect(at('disconnected', '2026-12-08T08:00:00Z')).toBe('Disconnected since 8 Dec 2026, 08:00');
	expect(at('disconnected')).toBe('Disconnected: no heartbeat yet');
	expect(
		[enrolled, stale, { ...stale, connection: 'disconnected' as const }].map(clusterQuiet)
	).toEqual([false, true, true]);
	expect([pending, revoked].map(clusterQuiet)).toEqual([false, false]);
});

test('a quiet cluster shows amber with a clock and its words, a reporting one neither', () => {
	const html = page({ username: 'ada', role: 'auditor' });
	const row = (name: string) => html.slice(html.indexOf(`aria-label="${name}"`)).split('</li>')[0];
	const quiet = row(stale.name);
	expect(quiet).toContain('text-amber');
	expect(quiet).toMatch(/<svg[^>]*lucide-clock/);
	expect(withoutTags(quiet)).toContain('Stale since 8 Dec 2026');
	const current = row(enrolled.name);
	expect(current).not.toContain('text-amber');
	expect(current).not.toMatch(/lucide-clock/);
	expect(withoutTags(current)).toContain('Reporting');
});

test('an enrolled cluster shows the transport of its last heartbeat', () => {
	// As `listClusters` answers: `transport` comes with the first heartbeat.
	const streamed = { ...enrolled, transport: 'grpc' as const };
	const polled = { ...stale, transport: 'long_poll' as const };
	const silent: Cluster = {
		...enrolled,
		id: pending.id.replace('a1', 'a5'),
		name: 'prod-new',
		connection: 'disconnected',
		last_seen_at: undefined
	};
	// A revoked cluster keeps its last heartbeat row, so the API may still send a transport.
	const once = { ...revoked, last_seen_at: '2026-12-08T09:50:00Z', transport: 'grpc' as const };
	const html = page({ username: 'ada', role: 'auditor' }, [
		pending,
		streamed,
		polled,
		silent,
		once
	]);
	const row = (cluster: Cluster) => {
		const start = html.indexOf(`aria-label="${cluster.name}"`);
		expect(start, `the row of ${cluster.name}`).toBeGreaterThanOrEqual(0);
		return withoutTags(html.slice(start).split('</li>')[0]);
	};
	// Under the state of the cluster, not above it.
	expect(row(streamed)).toMatch(/Reporting[\s\S]*Transport: gRPC stream/);
	expect(row(polled)).toMatch(/Stale since[\s\S]*Transport: HTTPS long-poll/);
	// No heartbeat yet, no agent yet, or revoked: there is no transport to show.
	for (const cluster of [silent, pending, once]) expect(row(cluster)).not.toContain('Transport');
});

test('the list shows each cluster with its state, to every role', () => {
	const body = withoutTags(page({ username: 'ada', role: 'auditor' }));
	for (const [cluster, state] of [
		[pending, 'Waiting for its agent to enrol'],
		[enrolled, 'Reporting'],
		[revoked, 'Revoked 8 Dec 2026']
	] as const) {
		expect(body).toContain(cluster.name);
		expect(body).toContain(state);
	}
});

test('analysts and auditors see no cluster control; an admin adds a cluster and revokes one', () => {
	for (const role of ['auditor', 'analyst'] as const) {
		expect(buttons(page({ username: 'ada', role }))).toEqual([]);
	}
	const controls = buttons(page({ username: 'ada', role: 'admin' }));
	expect(controls.filter((label) => /cluster/i.test(label))).toHaveLength(1);
	// Pending and enrolled clusters can be revoked; a revoked one has no second revocation.
	expect(controls.filter((label) => /revoke/i.test(label))).toHaveLength(3);
	// Each cluster can get a new token, also after a revocation.
	expect(controls.filter((label) => /token/i.test(label))).toHaveLength(4);
});

// Story 3.2: the token shows inside the agent install one-liner (lib/clusters/install.test.ts).
test('the token block shows the token one time, in the one-liner with a Copy control', () => {
	const address = 'armoury-agent-port.armoury.svc:8443';
	const { body } = render(EnrollmentToken, {
		props: { token: TOKEN, expiresAt: '2026-12-08T11:00:00Z', address }
	});
	const command = escape(oneLiner(address, TOKEN));
	expect(body).toMatch(new RegExp(`<code[^>]*>\\s*${command}\\s*</code>`));
	expect(body).toMatch(/<button[^>]*aria-label="[^"]*[Cc]opy[^"]*"/);
	expect(withoutTags(body)).toMatch(/one time/i);
	const named = render(EnrollmentToken, {
		props: { token: TOKEN, expiresAt: '2026-12-08T11:00:00Z', address, cluster: 'prod-eu-west' }
	});
	expect(withoutTags(named.body)).toContain('prod-eu-west');
	// The page itself never renders a token from the list.
	expect(page({ username: 'ada', role: 'admin' })).not.toContain('armoury-enroll-v1');
});

test('the trust text and the rules show when the page opens, one time, to every role', () => {
	for (const role of ['admin', 'analyst', 'auditor'] as const) {
		const body = page({ username: 'ada', role });
		expect(body.split(TRUST)).toHaveLength(2);
		for (const line of RULE_LINES) expect(body.split(`>${line}<`)).toHaveLength(2);
		// No token exists yet: the rules come without a command.
		expect(body).not.toContain('helm install');
	}
});

// NOTE: the panel's token state needs a click, which a server render has not; connections.spec.ts counts the page with a token.
test('the token block adds the command and no second copy of the trust text and the rules', () => {
	const { body } = render(EnrollmentToken, {
		props: { token: TOKEN, expiresAt: '2026-12-08T11:00:00Z', address: 'agents.example:8443' }
	});
	expect(body).toContain('helm install');
	expect(body).not.toContain(TRUST);
	for (const line of RULE_LINES) expect(body).not.toContain(line);
});

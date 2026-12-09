// Story 3.1: the clusters in Settings → Connections: each state in words, the token block that shows one time, and the admin-only controls.
import { QueryClient } from '@tanstack/svelte-query';
import type { Component } from 'svelte';
import { render } from 'svelte/server';
import { expect, test } from 'vitest';
import type { User } from '$lib/auth/session';
import Harness from '../../query-harness.svelte';
import Page from './+page.svelte';
import { type Cluster, clusterState, clustersKey } from './clusters';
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
	state: 'enrolled'
};
const revoked: Cluster = {
	...pending,
	id: pending.id.replace('a1', 'a3'),
	name: 'old-staging',
	state: 'revoked',
	revoked_at: '2026-12-08T10:00:00Z'
};
const TOKEN = `armoury-enroll-v1.${'A'.repeat(43)}.${'B'.repeat(42)}A`;

/** The Connections page for `user`, with three clusters and no connection in the cache. */
function page(user: User): string {
	const client = new QueryClient();
	client.setQueryData(connectionsPageKey(), { items: [], page: { total: 0 } });
	client.setQueryData(clustersKey, { items: [pending, enrolled, revoked] });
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
		'Enrolled',
		'Revoked 8 Dec 2026, 10:00'
	]);
});

test('the list shows each cluster with its state, to every role', () => {
	const body = withoutTags(page({ username: 'ada', role: 'auditor' }));
	for (const [cluster, state] of [
		[pending, 'Waiting for its agent to enrol'],
		[enrolled, 'Enrolled'],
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
	expect(controls.filter((label) => /revoke/i.test(label))).toHaveLength(2);
	// Each cluster can get a new token, also after a revocation.
	expect(controls.filter((label) => /token/i.test(label))).toHaveLength(3);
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

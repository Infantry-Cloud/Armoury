// Settings → Connections, the cluster agents: the cluster calls and each cluster's state in words.
import createClient from 'openapi-fetch';
import type { components, paths } from '$lib/api/schema';
import { apiError } from '$lib/envelope';
import {
	CLUSTER_STATES,
	disconnectedSince,
	noHeartbeatYet,
	reporting,
	revokedAt,
	staleSince,
	TRANSPORTS
} from '$lib/messages/catalogue';

type Schemas = components['schemas'];
export type Cluster = Schemas['Cluster'];
export type ClusterList = Schemas['ClusterList'];
export type ClusterEnrollment = Schemas['ClusterEnrollment'];

const LIST = '/api/v1/clusters';
const ENROLLMENTS = '/api/v1/clusters/{id}/enrollments';
const REVOCATIONS = '/api/v1/clusters/{id}/revocations';

/** The agent heartbeat interval: the list is read again this often while the page is open. */
export const CLUSTERS_REFRESH_MS = 30_000;

/** The cluster list; it has no pages (ten clusters at most at the scale anchor). */
export const clustersKey = ['clusters'] as const;

const client = (fetch: typeof globalThis.fetch) =>
	createClient<paths>({ fetch: (request) => fetch(request) });

export async function loadClusters(fetch: typeof globalThis.fetch): Promise<ClusterList> {
	const { data, error, response } = await client(fetch).GET(LIST);
	if (!data) throw apiError('GET', LIST, error, response);
	return data;
}

/** A pending cluster and its first token; the answer is the only place the token shows. */
export async function createCluster(name: string): Promise<ClusterEnrollment> {
	const { data, error, response } = await client(globalThis.fetch).POST(LIST, {
		body: { name: name.trim() }
	});
	if (!data) throw apiError('POST', LIST, error, response);
	return data;
}

/** A new token for a cluster; enrolling with it ends every earlier certificate. */
export async function newClusterToken(id: string): Promise<ClusterEnrollment> {
	const { data, error, response } = await client(globalThis.fetch).POST(ENROLLMENTS, {
		params: { path: { id } }
	});
	if (!data) throw apiError('POST', ENROLLMENTS, error, response);
	return data;
}

export async function revokeCluster(id: string): Promise<Cluster> {
	const { data, error, response } = await client(globalThis.fetch).POST(REVOCATIONS, {
		params: { path: { id } }
	});
	if (!data) throw apiError('POST', REVOCATIONS, error, response);
	return data;
}

/** A time as the Settings rows show it, for example "8 Dec 2026, 10:00". */
export const shownTime = (iso: string, timeZone?: string): string =>
	new Intl.DateTimeFormat('en-GB', { dateStyle: 'medium', timeStyle: 'short', timeZone }).format(
		new Date(iso)
	);

/** True for an enrolled cluster whose agent is stale or disconnected: its row shows amber with a clock. */
export const clusterQuiet = (cluster: Cluster): boolean =>
	cluster.connection === 'stale' || cluster.connection === 'disconnected';

/** The transport of an enrolled cluster's last heartbeat in words; none before the first. */
export const clusterTransport = (cluster: Cluster): string | undefined =>
	cluster.state === 'enrolled' && cluster.transport ? TRANSPORTS[cluster.transport] : undefined;

/** A cluster's state in words: a revoked cluster with its revocation time, an enrolled one by its connection. */
export function clusterState(cluster: Cluster, timeZone?: string): string {
	if (cluster.state === 'revoked' && cluster.revoked_at) {
		return revokedAt(shownTime(cluster.revoked_at, timeZone));
	}
	const seen = cluster.last_seen_at && shownTime(cluster.last_seen_at, timeZone);
	switch (cluster.connection) {
		case 'reporting':
			return reporting;
		case 'stale':
			return seen ? staleSince(seen) : noHeartbeatYet;
		case 'disconnected':
			return seen ? disconnectedSince(seen) : noHeartbeatYet;
		default:
			return CLUSTER_STATES[cluster.state];
	}
}

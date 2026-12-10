// The agent install one-liner (UX-DR28) and the agent address it dials, which Home and Settings → Connections share.
import createClient from 'openapi-fetch';
import type { paths } from '$lib/api/schema';
import { apiError } from '$lib/envelope';
// NOTE: the chart test renders the agent chart with these names and keys; Story 10.1 publishes the chart (DW-125).
import install from './agent-install.json';

const INSTANCE = '/api/v1/instance';

export const agentAddressKey = ['instance', 'agent-address'] as const;

/** The `helm install` command that installs the agent with `address` and the single-use `token`. */
export const oneLiner = (address: string, token: string): string =>
	`helm install ${install.release} ${install.chart} --namespace ${install.namespace} --create-namespace` +
	` --set ${install.values.address}=${address} --set ${install.values.token}=${token}`;

/** True for an in-cluster Service name, which an agent in another cluster cannot resolve (DW-127). */
export const inClusterOnly = (address: string): boolean => {
	const host = address.trim().replace(/:\d+$/, '');
	return host.endsWith('.svc') || host.endsWith('.svc.cluster.local');
};

/** The agent port address of the one-liner (`GET /api/v1/instance`). */
export async function loadAgentAddress(fetch: typeof globalThis.fetch): Promise<string> {
	const { data, error, response } = await createClient<paths>({
		fetch: (request) => fetch(request)
	}).GET(INSTANCE);
	if (!data) throw apiError('GET', INSTANCE, error, response);
	return data.agent_address;
}

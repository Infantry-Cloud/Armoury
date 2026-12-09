// The agent install one-liner (UX-DR28) and the agent address it dials, which Home and Settings → Connections share.
import createClient from 'openapi-fetch';
import type { paths } from '$lib/api/schema';
import { apiError } from '$lib/envelope';

const INSTANCE = '/api/v1/instance';
/** The chart that the one-liner installs; Story 10.1 publishes it (DW-125). */
const CHART = 'oci://ghcr.io/infantry-cloud/charts/armoury-agent';

export const agentAddressKey = ['instance', 'agent-address'] as const;

/** The `helm install` command that installs the agent with `address` and the single-use `token`. */
export const oneLiner = (address: string, token: string): string =>
	`helm install armoury-agent ${CHART} --namespace armoury-agent --create-namespace` +
	` --set controlPlane.address=${address} --set enrollment.token=${token}`;

/** The agent port address of the one-liner (`GET /api/v1/instance`). */
export async function loadAgentAddress(fetch: typeof globalThis.fetch): Promise<string> {
	const { data, error, response } = await createClient<paths>({
		fetch: (request) => fetch(request)
	}).GET(INSTANCE);
	if (!data) throw apiError('GET', INSTANCE, error, response);
	return data.agent_address;
}

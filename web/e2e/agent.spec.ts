// Story 3.2 (AC 7, AC 2, AC 3; the enrol half of DW-123, not renewal): the deployed agent, with the Role form of its rules
// (`agent.watch.scope=namespace`), enrols with a fresh token and reports the workloads of its namespace.
// Story 3.4 (AC 1, AC 3): the same agent forced to the HTTPS long-poll fallback reports the same rows, and each
// cluster shows the transport of its last heartbeat.
// Destructive: it restarts the agent Pod with a new token, so it refuses every namespace except armoury-ci-* and pr-<n>.
import { type APIRequestContext, expect, test } from '@playwright/test';
import type { components } from '../src/lib/api/schema';
import {
	SESSION_COOKIE as COOKIE,
	bootstrapAdmin,
	environment,
	kubectl,
	list,
	namespace,
	pods,
	requireDisposableNamespace,
	servingControlPlane,
	type Workload
} from './cluster';

// NOTE: the agent Pod restarts, enrols and syncs its reflectors; each step can take a minute on the dev cluster.
test.describe.configure({ timeout: 600_000 });

const CLUSTERS = '/api/v1/clusters';
const AGENT = 'app.kubernetes.io/name=armoury-agent';
const DIGEST = /sha256:[0-9a-f]{64}/;
/** The agent's transport setting (Helm `agent.transport`): `auto`, `grpc` or `long-poll`. */
const TRANSPORT = 'ARMOURY_AGENT_TRANSPORT';

type Row = components['schemas']['RunningContainer'];
type Page = components['schemas']['RunningContainerList'];
type Cluster = components['schemas']['Cluster'];
/** Every page's rows, with the heartbeat time of the last page. */
type Inventory = { rows: Row[] } & Pick<Page, 'last_heartbeat_at'>;
interface StatusPod {
	metadata: { name: string };
	status: { containerStatuses?: { name: string; imageID: string }[] };
}
/** What a check gets: the enrolled cluster as `listClusters` shows it now, and its reported rows. */
interface Reported {
	cluster: () => Promise<Cluster | undefined>;
	rows: Row[];
	here: string;
}

/**
 * Restarts the deployed agent with a new token and `variables` on top of its environment, waits until it
 * reports the control plane, itself and a heartbeat, runs `check`, then puts the Deployment back.
 */
async function withReportingAgent(
	request: APIRequestContext,
	variables: Record<string, string>,
	check: (reported: Reported) => Promise<void>
): Promise<void> {
	requireDisposableNamespace();
	const here = namespace();
	const agents = list<Workload>('deployments', AGENT);
	expect(agents, 'one agent Deployment').toHaveLength(1);
	const [agent] = agents;
	const container = agent.spec.template.spec.containers[0];
	const settings = environment(container, [
		'ARMOURY_CONTROL_PLANE_ADDRESS',
		'ARMOURY_WATCH_NAMESPACE',
		...Object.keys(variables)
	]);
	expect(settings.ARMOURY_WATCH_NAMESPACE, 'the deploy uses the Role form').toBe(here);
	expect(settings.ARMOURY_CONTROL_PLANE_ADDRESS, 'the deploy sets the agent address').toMatch(
		/:\d+$/
	);
	const deployment = `deployment/${agent.metadata.name}`;
	const secret = `${agent.metadata.name}-e2e-enrollment`;
	// Each changed variable goes back to the deployed value; one that the deploy does not set is removed.
	const restored = Object.keys(variables).map((name) =>
		name in settings ? `${name}=${settings[name]}` : `${name}-`
	);

	const admin = bootstrapAdmin();
	const signedIn = await request.post('/api/v1/sessions', {
		data: { username: admin.username, password: admin.password }
	});
	const session = new RegExp(`${COOKIE}=([0-9a-f]{64})`).exec(
		signedIn.headers()['set-cookie'] ?? ''
	)?.[1];
	const headers = { cookie: `${COOKIE}=${session}` };
	// Set once the cluster exists, so the cleanup revokes it and its unused token.
	let id: string | undefined;
	const cluster = async () => {
		const listed = await request.get(CLUSTERS, { headers });
		const clusters = (await listed.json()) as components['schemas']['ClusterList'];
		return clusters.items.find((item) => item.id === id);
	};
	try {
		expect(signedIn.status()).toBe(201);
		expect(session).toBeDefined();
		const created = await request.post(CLUSTERS, {
			headers,
			data: { name: `e2e-agent-${Date.now()}` }
		});
		expect(created.status()).toBe(201);
		const enrollment = (await created.json()) as components['schemas']['ClusterEnrollment'];
		id = enrollment.cluster.id;
		const changed = Object.entries(variables).map(([name, value]) => `${name}=${value}`);
		if (changed.length > 0) kubectl(['set', 'env', deployment, ...changed]);
		// The token reaches the agent as the chart hands it over: from a Secret, read at the start.
		kubectl(
			['apply', '-f', '-'],
			JSON.stringify({
				apiVersion: 'v1',
				kind: 'Secret',
				metadata: { name: secret },
				stringData: { token: enrollment.token }
			})
		);
		kubectl(['set', 'env', deployment, `--from=secret/${secret}`, '--prefix=ARMOURY_ENROLLMENT_']);

		await expect
			.poll(async () => (await cluster())?.state, { timeout: 240_000, intervals: [2_000] })
			.toBe('enrolled');

		// Every page of the running inventory, without a namespace filter.
		const inventory = async (): Promise<Inventory> => {
			const rows: Row[] = [];
			let cursor: string | undefined;
			let page: Page;
			do {
				const query = cursor ? `?cursor=${encodeURIComponent(cursor)}` : '';
				const answer = await request.get(`${CLUSTERS}/${id}/containers${query}`, { headers });
				expect(answer.status()).toBe(200);
				page = (await answer.json()) as Page;
				rows.push(...page.items);
				cursor = page.page.next_cursor;
			} while (cursor);
			return { rows, last_heartbeat_at: page.last_heartbeat_at };
		};
		const [pod] = pods(servingControlPlane());
		// NOTE: the first heartbeat is a later message than the snapshot, and the agent's own Pod can
		// arrive in a later delta, so one poll waits for all three.
		let latest: Inventory = { rows: [] };
		await expect
			.poll(
				async () => {
					latest = await inventory();
					return {
						reported: latest.rows.some(
							(row) => row.pod === pod.metadata.name && row.container === 'control-plane'
						),
						heartbeat: Boolean(latest.last_heartbeat_at),
						itself: latest.rows.some(
							(row) =>
								row.workload_kind === 'Deployment' && row.workload_name === agent.metadata.name
						)
					};
				},
				{
					message: 'the agent reports the control plane and itself, and sent a heartbeat',
					timeout: 240_000,
					intervals: [2_000]
				}
			)
			.toEqual({ reported: true, heartbeat: true, itself: true });
		await check({ cluster, rows: latest.rows, here });
	} finally {
		// Cleanup only warns, so it never hides the first failure.
		for (const args of [
			['set', 'env', deployment, 'ARMOURY_ENROLLMENT_TOKEN-', ...restored],
			['delete', 'secret', secret, '--ignore-not-found']
		]) {
			try {
				kubectl(args);
			} catch (error) {
				console.warn(`cleanup: kubectl ${args.join(' ')}: ${error}`);
			}
		}
		try {
			if (id !== undefined) {
				const revoked = await request.post(`${CLUSTERS}/${id}/revocations`, { headers });
				if (!revoked.ok()) console.warn(`cleanup: revoking ${id} answered ${revoked.status()}`);
			}
		} catch (error) {
			console.warn(`cleanup: revoking ${id}: ${error}`);
		}
		try {
			await request.delete('/api/v1/sessions/current', { headers });
		} catch (error) {
			console.warn(`cleanup: signing out: ${error}`);
		}
	}
}

/** The rows reach the agent's namespace only, and the control-plane container resolves to its Deployment and running digest. */
function expectOwnNamespaceRows({ rows, here }: Reported): void {
	// The Role form reaches its own namespace only.
	expect(new Set(rows.map((row) => row.namespace))).toEqual(new Set([here]));
	const controlPlane = servingControlPlane();
	const [pod] = pods(controlPlane);
	const live = JSON.parse(kubectl(['get', 'pod', pod.metadata.name, '-o', 'json'])) as StatusPod;
	const imageID = live.status.containerStatuses?.find(
		(status) => status.name === 'control-plane'
	)?.imageID;
	const row = rows.find(
		(candidate) => candidate.pod === pod.metadata.name && candidate.container === 'control-plane'
	);
	expect(row).toMatchObject({
		workload_kind: 'Deployment',
		workload_name: controlPlane.metadata.name,
		unresolved: false,
		digest: DIGEST.exec(imageID ?? '')?.[0]
	});
	expect(row?.digest).toMatch(DIGEST);
}

test('an agent in its own namespace enrols and reports its workloads', async ({ request }) => {
	await withReportingAgent(request, {}, async (reported) => {
		expectOwnNamespaceRows(reported);
		// Story 3.4 (AC 3): the deploy's `auto` transport reaches the port directly, so it stays on gRPC.
		expect(await reported.cluster()).toMatchObject({ connection: 'reporting', transport: 'grpc' });
	});
});

test('the agent forced to long-poll reports its workloads', async ({ request }) => {
	// The rows and the heartbeat that `withReportingAgent` waits for arrive over HTTPS long-poll only.
	await withReportingAgent(request, { [TRANSPORT]: 'long-poll' }, async (reported) => {
		expectOwnNamespaceRows(reported);
		expect(await reported.cluster()).toMatchObject({
			connection: 'reporting',
			transport: 'long_poll'
		});
	});
});

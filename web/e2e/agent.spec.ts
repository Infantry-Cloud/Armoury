// Story 3.2 (AC 7, AC 2, AC 3; the enrol half of DW-123, not renewal): the deployed agent, with the Role form of its rules
// (`agent.watch.scope=namespace`), enrols with a fresh token and reports the workloads of its namespace.
// Destructive: it restarts the agent Pod with a new token, so it refuses every namespace except armoury-ci-* and pr-<n>.
import { expect, test } from '@playwright/test';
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

type Row = components['schemas']['RunningContainer'];
type Page = components['schemas']['RunningContainerList'];
/** Every page's rows, with the heartbeat time of the last page. */
type Inventory = { rows: Row[] } & Pick<Page, 'last_heartbeat_at'>;
interface StatusPod {
	metadata: { name: string };
	status: { containerStatuses?: { name: string; imageID: string }[] };
}

test('an agent in its own namespace enrols and reports its workloads', async ({ request }) => {
	requireDisposableNamespace();
	const here = namespace();
	const agents = list<Workload>('deployments', AGENT);
	expect(agents, 'one agent Deployment').toHaveLength(1);
	const [agent] = agents;
	const container = agent.spec.template.spec.containers[0];
	const settings = environment(container, [
		'ARMOURY_CONTROL_PLANE_ADDRESS',
		'ARMOURY_WATCH_NAMESPACE'
	]);
	expect(settings.ARMOURY_WATCH_NAMESPACE, 'the deploy uses the Role form').toBe(here);
	expect(settings.ARMOURY_CONTROL_PLANE_ADDRESS, 'the deploy sets the agent address').toMatch(
		/:\d+$/
	);
	const secret = `${agent.metadata.name}-e2e-enrollment`;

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
		kubectl([
			'set',
			'env',
			`deployment/${agent.metadata.name}`,
			`--from=secret/${secret}`,
			'--prefix=ARMOURY_ENROLLMENT_'
		]);

		await expect
			.poll(
				async () => {
					const listed = await request.get(CLUSTERS, { headers });
					const clusters = (await listed.json()) as components['schemas']['ClusterList'];
					return clusters.items.find((item) => item.id === id)?.state;
				},
				{ timeout: 240_000, intervals: [2_000] }
			)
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
		const controlPlane = servingControlPlane();
		const [pod] = pods(controlPlane);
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

		const { rows } = latest;
		// The Role form reaches its own namespace only.
		expect(new Set(rows.map((row) => row.namespace))).toEqual(new Set([here]));
		// The control-plane container: its owner chain resolves to the Deployment, its digest to the running image.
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
	} finally {
		// Cleanup only warns, so it never hides the first failure.
		for (const args of [
			['set', 'env', `deployment/${agent.metadata.name}`, 'ARMOURY_ENROLLMENT_TOKEN-'],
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
});

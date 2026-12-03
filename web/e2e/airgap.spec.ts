// Acceptance test STORY-1.2 VAL-13 (AC-10, NFR4): with `airGapped: true`, the control-plane Pod reaches
// only its database and its object store.
// ATDD red phase: locked at contract approval. Task T9 activates it by removing `.skip` only.
// `ci:e2e` runs it after the air-gapped redeploy. It adds an ephemeral container to the control-plane
// Pod, so it refuses every namespace except armoury-ci-* and pr-<n>.
import { connect } from 'node:net';
import { expect, test } from '@playwright/test';
import {
	armouryContainer,
	controlPlane,
	environment,
	isReady,
	kubectl,
	list,
	namespace,
	pods,
	requireDisposableNamespace,
	selects,
	type Pod,
	type Selector
} from './cluster';

// Targets that the egress policy must block, as `host:port`.
const BLOCKED = ['1.1.1.1:80', '1.1.1.1:53', 'kubernetes.default.svc.cluster.local:443'];
const CONNECT_SECONDS = 5;

interface NetworkPolicy {
	spec: { podSelector: Selector; policyTypes?: string[] };
}

const split = (target: string): { host: string; port: number } => {
	const at = target.lastIndexOf(':');
	return { host: target.slice(0, at), port: Number(target.slice(at + 1)) };
};

// A TCP connection from this test container, which the egress policy does not select.
const connects = (target: string): Promise<boolean> =>
	new Promise((resolve) => {
		const socket = connect({ ...split(target), timeout: CONNECT_SECONDS * 1000 });
		const finish = (connected: boolean) => {
			socket.destroy();
			resolve(connected);
		};
		socket.once('connect', () => finish(true));
		socket.once('timeout', () => finish(false));
		socket.once('error', () => finish(false));
	});

// Tries each target from inside the Pod's network namespace with an ephemeral container.
// Returns `open` or `closed` and the seconds that each attempt took.
async function probeFrom(
	pod: Pod,
	image: string,
	targets: string[]
): Promise<Record<string, { state: string; seconds: number }>> {
	const name = `egress-${Date.now()}`;
	const script =
		`for t in ${targets.join(' ')}; do h=\${t%:*}; p=\${t##*:}; s=$(date +%s); ` +
		`if nc -z -w ${CONNECT_SECONDS} "$h" "$p" 2>/dev/null; then r=open; else r=closed; fi; ` +
		`echo "$t $r $(( $(date +%s) - s ))"; done`;
	const current = JSON.parse(kubectl(['get', 'pod', pod.metadata.name, '-o', 'json'])) as Pod;
	current.spec.ephemeralContainers = [
		...(current.spec.ephemeralContainers ?? []),
		{
			name,
			image,
			command: ['sh', '-c', script],
			// The control-plane Pod requires non-root containers.
			securityContext: {
				runAsUser: 65534,
				runAsNonRoot: true,
				allowPrivilegeEscalation: false,
				capabilities: { drop: ['ALL'] }
			}
		}
	];
	const path = `/api/v1/namespaces/${namespace()}/pods/${pod.metadata.name}/ephemeralcontainers`;
	kubectl(['replace', '--raw', path, '-f', '-'], JSON.stringify(current));

	await expect
		.poll(
			() => {
				const live = JSON.parse(kubectl(['get', 'pod', pod.metadata.name, '-o', 'json'])) as Pod;
				return live.status.ephemeralContainerStatuses?.find((status) => status.name === name)?.state
					.terminated?.exitCode;
			},
			{ message: `ephemeral container ${name} finishes`, timeout: 5 * 60_000 }
		)
		.toBe(0);
	const results: Record<string, { state: string; seconds: number }> = {};
	for (const line of kubectl(['logs', pod.metadata.name, '-c', name]).trim().split('\n')) {
		const [target, state, seconds] = line.split(' ');
		results[target] = { state, seconds: Number(seconds) };
	}
	return results;
}

test.skip('air-gapped control plane makes no outbound connections @VAL-13', async ({ request }) => {
	test.setTimeout(15 * 60_000);
	requireDisposableNamespace();
	// Pinned in okteto.yaml, where the pins check and Renovate see it.
	const image = process.env.ARMOURY_E2E_PROBE_IMAGE ?? '';
	expect(image, 'ARMOURY_E2E_PROBE_IMAGE is a busybox image pinned by digest').toMatch(
		/@sha256:[0-9a-f]{64}$/
	);

	const plane = controlPlane();
	const running = pods(plane).filter(isReady);
	expect(running, 'ready control-plane Pods').toHaveLength(1);
	const pod = running[0];

	const policies = list<NetworkPolicy>('networkpolicies').filter(
		(policy) =>
			(policy.spec.policyTypes ?? []).includes('Egress') &&
			selects(policy.spec.podSelector, pod.metadata.labels)
	);
	expect(policies.length, 'an egress NetworkPolicy selects the control-plane Pod').toBeGreaterThan(
		0
	);
	expect((await request.get('/api/v1/readyz')).status()).toBe(200);
	expect((await (await request.get('/api/v1/instance')).json()).air_gapped).toBe(true);

	// Control: the cluster itself can reach every blocked target, so a failure comes from the policy.
	for (const target of BLOCKED) {
		expect(await connects(target), `the test container reaches ${target}`).toBe(true);
	}

	const env = environment(armouryContainer(plane));
	const store = new URL(env.ARMOURY_S3_ENDPOINT);
	const allowed = [
		`${env.ARMOURY_DB_HOST}:${env.ARMOURY_DB_PORT}`,
		`${store.hostname}:${store.port || (store.protocol === 'https:' ? 443 : 80)}`
	];
	const results = await probeFrom(pod, image, [...allowed, ...BLOCKED]);
	for (const target of allowed) {
		expect(results[target]?.state, `the control-plane Pod reaches ${target}`).toBe('open');
	}
	for (const target of BLOCKED) {
		expect(results[target]?.state, `the control-plane Pod must not reach ${target}`).toBe('closed');
		expect(results[target].seconds, `${target} fails within 5 seconds`).toBeLessThanOrEqual(
			CONNECT_SECONDS + 1
		);
	}
});

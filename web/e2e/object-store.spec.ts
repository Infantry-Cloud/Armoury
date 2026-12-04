// Story 2.1 (AC 9, DW-18): a Pod without the control-plane labels reaches no port of the bundled
// SeaweedFS Pod, while the control plane still writes and reads through S3.
// `ci:e2e` runs it. It creates one probe Pod and deletes it by name, so it refuses every namespace
// except armoury-ci-* and pr-<n>. The cluster needs a CNI that enforces NetworkPolicy.
import { expect, test } from '@playwright/test';
import {
	SEAWEEDFS_IMAGE,
	isReady,
	kubectl,
	list,
	pods,
	requireDisposableNamespace,
	selects,
	servingControlPlane,
	statefulSet,
	type Selector
} from './cluster';

// Every port that `weed mini` 4.56 can listen on: S3, filer, WebDAV, master and volume, their gRPC
// ports (+10000), the Iceberg and Lance catalogues, and the admin interface with its gRPC and legacy ports.
const SEAWEEDFS_PORTS = [
	8333, 8888, 7333, 9333, 9340, 18333, 18888, 19333, 19340, 8181, 9101, 12535, 22535, 23646
];
const CONNECT_SECONDS = 5;
const PROBE_LABELS = { 'app.kubernetes.io/name': 'armoury-e2e-store-probe' };

interface NetworkPolicy {
	spec: {
		podSelector: Selector;
		policyTypes?: string[];
		ingress?: { from?: { podSelector?: Selector }[] }[];
	};
}

const podField = (pod: string, path: string): string =>
	kubectl(['get', 'pod', pod, '-o', `jsonpath={${path}}`]).trim();

// Runs a Pod that tries each `host:port` target once; returns `open` or `closed` for each.
async function probe(image: string, targets: string[]): Promise<Record<string, string>> {
	const name = `armoury-e2e-store-probe-${Date.now()}`;
	const script =
		`for t in ${targets.join(' ')}; do h=\${t%:*}; p=\${t##*:}; ` +
		`if nc -z -w ${CONNECT_SECONDS} "$h" "$p" 2>/dev/null; then r=open; else r=closed; fi; ` +
		`echo "$t $r"; done`;
	const manifest = {
		apiVersion: 'v1',
		kind: 'Pod',
		metadata: { name, labels: PROBE_LABELS },
		spec: {
			restartPolicy: 'Never',
			// Safety net: stops the Pod if the run dies without its cleanup.
			activeDeadlineSeconds: 600,
			automountServiceAccountToken: false,
			securityContext: {
				runAsUser: 65534,
				runAsNonRoot: true,
				seccompProfile: { type: 'RuntimeDefault' }
			},
			containers: [
				{
					name: 'probe',
					image,
					command: ['sh', '-c', script],
					securityContext: { allowPrivilegeEscalation: false, capabilities: { drop: ['ALL'] } },
					resources: { requests: { cpu: '10m', memory: '16Mi' }, limits: { memory: '64Mi' } }
				}
			]
		}
	};
	try {
		kubectl(['create', '-f', '-'], JSON.stringify(manifest));
		await expect
			.poll(() => podField(name, '.status.phase'), {
				message: `probe Pod ${name} finishes`,
				timeout: 5 * 60_000
			})
			.toBe('Succeeded');
		const results: Record<string, string> = {};
		for (const line of kubectl(['logs', name]).trim().split('\n')) {
			const [target, state] = line.split(' ');
			results[target] = state;
		}
		return results;
	} finally {
		// Only the Pod that this run created, by name.
		kubectl(['delete', 'pod', name, '--ignore-not-found', '--wait=false']);
	}
}

test('a probe without control-plane labels cannot read a stored object', async ({ request }) => {
	test.setTimeout(15 * 60_000);
	requireDisposableNamespace();
	// Pinned in okteto.yaml, where the pins check and Renovate see it.
	const image = process.env.ARMOURY_E2E_PROBE_IMAGE ?? '';
	expect(image, 'ARMOURY_E2E_PROBE_IMAGE is a busybox image pinned by digest').toMatch(
		/@sha256:[0-9a-f]{64}$/
	);

	const stores = pods(statefulSet(SEAWEEDFS_IMAGE, 'SeaweedFS')).filter(isReady);
	expect(stores, 'ready SeaweedFS Pods').toHaveLength(1);
	const store = stores[0];
	const planes = pods(servingControlPlane()).filter(isReady);
	expect(planes, 'ready control-plane Pods').toHaveLength(1);
	const plane = planes[0];

	const policies = list<NetworkPolicy>('networkpolicies').filter(
		(policy) =>
			(policy.spec.policyTypes ?? []).includes('Ingress') &&
			selects(policy.spec.podSelector, store.metadata.labels)
	);
	expect(policies, 'an ingress NetworkPolicy selects the SeaweedFS Pod').toHaveLength(1);
	const sources = (policies[0].spec.ingress ?? []).flatMap((rule) => rule.from ?? []);
	expect(sources.length, 'the policy names its sources').toBeGreaterThan(0);
	expect(
		sources.some((source) => source.podSelector && selects(source.podSelector, PROBE_LABELS)),
		'the policy does not admit the labels of the probe Pod'
	).toBe(false);

	// The control plane writes one object and reads it back through S3: an object is stored.
	const storeCheck = ['exec', plane.metadata.name, '-c', 'control-plane', '--'];
	kubectl([...storeCheck, '/usr/local/bin/armoury', 'store-check']);

	const storeAddress = podField(store.metadata.name, '.status.podIP');
	const planeAddress = podField(plane.metadata.name, '.status.podIP');
	expect(storeAddress, 'the SeaweedFS Pod has an address').not.toBe('');
	// Control: the probe Pod has a working network, so `closed` comes from the policy.
	const control = `${planeAddress}:8080`;
	// By address: a Service name that does not resolve in the probe Pod would also read `closed`.
	const serviceName = statefulSet(SEAWEEDFS_IMAGE, 'SeaweedFS').metadata.name;
	const serviceAddress = kubectl([
		'get',
		'service',
		serviceName,
		'-o',
		'jsonpath={.spec.clusterIP}'
	]);
	expect(serviceAddress.trim(), 'the SeaweedFS Service has a cluster address').toMatch(
		/^[0-9a-f.:]+$/
	);
	const service = `${serviceAddress.trim()}:8333`;
	const blocked = [...SEAWEEDFS_PORTS.map((port) => `${storeAddress}:${port}`), service];
	const results = await probe(image, [control, ...blocked]);
	expect(results[control], `the probe Pod reaches the control plane (${control})`).toBe('open');
	for (const target of blocked) {
		expect(results[target], `the probe Pod must not reach ${target}`).toBe('closed');
	}

	// The policy still admits the control plane.
	kubectl([...storeCheck, '/usr/local/bin/armoury', 'store-check']);
	expect((await request.get('/api/v1/readyz')).status()).toBe(200);
});

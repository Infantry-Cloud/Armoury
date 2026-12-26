// Acceptance test STORY-1.2 VAL-13 (AC-10, NFR4): with `airGapped: true`, the control-plane Pod reaches
// only its database and its object store.
// `ci:e2e` runs it after the air-gapped redeploy. It adds an ephemeral container to the control-plane
// Pod, so it refuses every namespace except armoury-ci-* and pr-<n>.
// Story 4.11: the redeploy keeps the generated signing key, so the earlier checkpoints still verify.
// Story 4.6: the posture names the offline bundle; Settings → Sources offers its import to an admin and shows a refusal.
import { connect } from 'node:net';
import { expect, test } from '@playwright/test';
import type { components } from '../src/lib/api/schema';
import {
	SESSION_COOKIE as COOKIE,
	armouryContainer,
	bootstrapAdmin,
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
import { closeAdmin, openAdmin } from './session';

// Targets that the egress policy must block, as `host:port`. The Sigstore hosts are the public
// Fulcio, Rekor and TUF repository, which a signature check must never call (Story 4.10, AC 4).
const BLOCKED = [
	'1.1.1.1:80',
	'1.1.1.1:53',
	'kubernetes.default.svc.cluster.local:443',
	'fulcio.sigstore.dev:443',
	'rekor.sigstore.dev:443',
	'tuf-repo-cdn.sigstore.dev:443'
];
const CONNECT_SECONDS = 5;
// One lost connect to a public host is not a finding, so the control tries each host for this long.
const CONTROL_SECONDS = 60;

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

test('air-gapped control plane makes no outbound connections @VAL-13', async ({ request }) => {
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
		await expect
			.poll(() => connects(target), {
				message: `the test container reaches ${target}`,
				timeout: CONTROL_SECONDS * 1000
			})
			.toBe(true);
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

test('the redeploy keeps the signing key, so the ledger and its checkpoints verify', async ({
	request
}) => {
	const admin = bootstrapAdmin();
	const signedIn = await request.post('/api/v1/sessions', {
		data: { username: admin.username, password: admin.password }
	});
	expect(signedIn.status()).toBe(201);
	const session = new RegExp(`${COOKIE}=([0-9a-f]{64})`).exec(
		signedIn.headers()['set-cookie'] ?? ''
	)?.[1];
	expect(session).toBeDefined();
	const headers = { cookie: `${COOKIE}=${session}` };
	try {
		const verification = await request.get('/api/v1/evidence/verification', { headers });
		expect(verification.status()).toBe(200);
		const report = (await verification.json()) as components['schemas']['EvidenceVerification'];
		expect(report.status, JSON.stringify(report)).toBe('intact');
		expect(report.latest_checkpoint, JSON.stringify(report)).toBeDefined();
	} finally {
		await request.delete('/api/v1/sessions/current', { headers });
	}
});

test('the posture names the bundle and Settings → Sources offers the import to an admin', async ({
	browser,
	baseURL,
	request
}) => {
	// Sign-in, two pages and an upload: the dev port-forward took 29 s for the upload steps alone.
	test.setTimeout(2 * 60_000);
	const session = await openAdmin(browser, baseURL, request);
	try {
		const answer = await session.page.request.get('/api/v1/posture', { headers: session.headers });
		expect(answer.status()).toBe(200);
		const posture = (await answer.json()) as components['schemas']['Posture'];
		const feeds: string[] = posture.provenance.freshness.map((entry) => entry.feed);
		expect(feeds, JSON.stringify(posture.provenance.freshness)).toContain('bundle');
		await session.page.goto('/settings/sources');
		// Story 4.7: the feed status lists the bundle with the six feeds.
		await expect(session.page.locator('[data-feed-status] [data-feed]')).toHaveCount(7);
		// The vendor statements below it have an import of their own (Story 5.7).
		const bundle = session.page.getByRole('region', { name: 'Offline feed bundle' });
		await expect(bundle.locator('input[type="file"]')).toHaveCount(1);
		await expect(bundle.getByRole('button', { name: 'Import', exact: true })).toBeVisible();
		// A file that is not a bundle is refused, and the page shows the API's reason.
		await bundle.locator('input[type="file"]').setInputFiles({
			name: 'not-a-bundle.tar',
			mimeType: 'application/x-tar',
			buffer: Buffer.from('not a bundle')
		});
		const refused = session.page.waitForResponse(
			(response) =>
				response.url().endsWith('/api/v1/feed-bundles') && response.request().method() === 'POST'
		);
		await bundle.getByRole('button', { name: 'Import', exact: true }).click();
		const response = await refused;
		expect(response.status()).toBe(400);
		const envelope = (await response.json()) as { error: { message: string } };
		await expect(bundle.getByRole('alert')).toHaveText(envelope.error.message);
	} finally {
		await closeAdmin(session);
	}
});

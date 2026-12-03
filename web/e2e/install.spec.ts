// Acceptance tests STORY-1.2 VAL-1 (AC-1, AC-12) and VAL-11 (AC-9): the installed chart is ready with
// bundled storage, and the web app and the API share one origin.
// ATDD red phase: locked at contract approval. Task T8 activates each test by removing `.skip` only.
// Both tests only read, so `mise run e2e` runs them against the `mise run dev` deployment too.
import { expect, test } from '@playwright/test';
import {
	AGE_IMAGE,
	SEAWEEDFS_IMAGE,
	isReady,
	kubectl,
	list,
	pods,
	statefulSet,
	type Workload
} from './cluster';

test.skip('fresh install is ready with bundled storage @VAL-1', async ({ request }) => {
	const readiness = await request.get('/api/v1/readyz');
	expect(readiness.status()).toBe(200);
	const body = await readiness.json();
	expect(body.status).toBe('ready');
	expect(body.schema_version).toBeGreaterThanOrEqual(1);

	// Both storage StatefulSets are ready, and every volume claim of their Pods is bound.
	for (const [image, name] of [
		[AGE_IMAGE, 'Postgres-AGE'],
		[SEAWEEDFS_IMAGE, 'SeaweedFS']
	] as const) {
		const storage = statefulSet(image, name);
		expect(storage.spec.replicas, `${name} replicas`).toBeGreaterThanOrEqual(1);
		expect(storage.status?.readyReplicas, `${name} ready replicas`).toBe(storage.spec.replicas);
		const running = pods(storage);
		expect(running.every(isReady), `${name} Pods are ready`).toBe(true);
		const claims = running.flatMap((pod) =>
			(pod.spec.volumes ?? []).flatMap((volume) => volume.persistentVolumeClaim?.claimName ?? [])
		);
		expect(claims.length, `${name} uses a PersistentVolumeClaim`).toBeGreaterThanOrEqual(1);
		for (const claim of claims) {
			const phase = kubectl(['get', 'pvc', claim, '-o', 'jsonpath={.status.phase}']);
			expect(phase, `PersistentVolumeClaim ${claim}`).toBe('Bound');
		}
	}

	// The newest Job that runs `armoury migrate` has succeeded.
	const migrations = list<Workload>('jobs')
		.filter((job) =>
			job.spec.template.spec.containers.some((container) =>
				[...(container.command ?? []), ...(container.args ?? [])].includes('migrate')
			)
		)
		.sort((a, b) => a.metadata.creationTimestamp.localeCompare(b.metadata.creationTimestamp));
	expect(migrations.length, 'a Job runs `armoury migrate`').toBeGreaterThanOrEqual(1);
	expect(migrations.at(-1)?.status?.succeeded, 'the migration Job succeeded').toBe(1);
});

test.skip('serves the web app and the API from one origin @VAL-11', async ({ page }) => {
	const response = await page.goto('/');
	expect(response?.status()).toBe(200);
	expect(response?.headers()['content-type']).toContain('text/html');
	await expect(page).toHaveTitle(/Armoury/);

	// Relative requests from the page: the browser sends them to the origin that served the SPA.
	const api = await page.evaluate(async () => {
		const answers: Record<string, { status: number; type: string | null; body: unknown }> = {};
		for (const path of ['/api/v1/healthz', '/api/v1/instance']) {
			const answer = await fetch(path);
			const type = answer.headers.get('content-type');
			const body = type?.includes('json') ? await answer.json() : await answer.text();
			answers[path] = { status: answer.status, type, body };
		}
		return answers;
	});
	expect(api['/api/v1/instance'].status).toBe(200);
	expect(api['/api/v1/instance'].type).toContain('application/json');
	expect(typeof (api['/api/v1/instance'].body as { air_gapped: unknown }).air_gapped).toBe(
		'boolean'
	);
	expect(api['/api/v1/healthz'].status).toBe(200);
	expect(api['/api/v1/healthz'].type).toContain('application/json');
	expect(api['/api/v1/healthz'].body).toEqual({ status: 'ok' });
});

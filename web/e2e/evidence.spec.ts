// Story 2.1 (AC 7, AC 10): the bootstrap admin verifies the evidence ledger and reads the storage
// health of a bundled install, where the database volume is the PersistentVolumeClaim of Postgres.
// NOTE: it signs in once per run; the address limit allows 20 attempts in 15 minutes.
import { expect, test } from '@playwright/test';
import {
	AGE_IMAGE,
	SESSION_COOKIE as COOKIE,
	bootstrapAdmin,
	kubectl,
	pods,
	statefulSet
} from './cluster';

// NOTE: reading the credential through kubectl can take 10-20 s against a remote cluster.
test.describe.configure({ timeout: 90_000 });

const VERIFICATION = '/api/v1/evidence/verification';
const HEALTH = '/api/v1/health';
const UNITS: Record<string, number> = { '': 1, Ki: 2 ** 10, Mi: 2 ** 20, Gi: 2 ** 30, Ti: 2 ** 40 };

// A Kubernetes quantity of storage in bytes (a whole number with a binary suffix, or plain bytes).
function bytes(quantity: string): number {
	const match = /^(\d+)(Ki|Mi|Gi|Ti)?$/.exec(quantity);
	if (!match) throw new Error(`not a storage quantity: ${quantity}`);
	return Number(match[1]) * UNITS[match[2] ?? ''];
}

// The requested and the provisioned size of the claim that holds the bundled database.
function databaseVolume(): number[] {
	const [pod] = pods(statefulSet(AGE_IMAGE, 'Postgres-AGE'));
	const claims = (pod?.spec.volumes ?? []).flatMap((volume) =>
		volume.persistentVolumeClaim ? [volume.persistentVolumeClaim.claimName] : []
	);
	if (claims.length !== 1) throw new Error(`expected one claim of the Postgres Pod: ${claims}`);
	const claim = JSON.parse(kubectl(['get', 'pvc', claims[0], '-o', 'json'])) as {
		spec: { resources: { requests: { storage: string } } };
		status: { capacity: { storage: string } };
	};
	return [bytes(claim.spec.resources.requests.storage), bytes(claim.status.capacity.storage)];
}

test('an admin verifies the ledger and reads the storage health of the bundled database', async ({
	request
}) => {
	const admin = bootstrapAdmin();
	const signedIn = await request.post('/api/v1/sessions', {
		data: { username: admin.username, password: admin.password }
	});
	expect(signedIn.status()).toBe(201);
	// The Secure cookie is passed explicitly: the request context runs over plain http.
	const session = new RegExp(`${COOKIE}=([0-9a-f]{64})`).exec(
		signedIn.headers()['set-cookie'] ?? ''
	)?.[1];
	expect(session).toBeDefined();
	const headers = { cookie: `${COOKIE}=${session}` };

	// A failed assertion must not leave the session in the deployment.
	try {
		const verification = await request.get(VERIFICATION, { headers });
		expect(verification.status()).toBe(200);
		const report = await verification.json();
		expect(report.status).toBe('intact');
		expect(Number.isInteger(report.entries) && report.entries >= 0, 'entries is a count').toBe(
			true
		);
		expect(report.first_broken ?? null).toBeNull();

		const response = await request.get(HEALTH, { headers });
		expect(response.status()).toBe(200);
		const health = await response.json();
		const storage = health.storage;
		expect(databaseVolume(), 'the capacity is the size of the Postgres claim').toContain(
			storage.capacity_bytes
		);
		expect(storage.note ?? null, 'a bundled database needs no note').toBeNull();
		for (const field of ['ledger_bytes', 'history_bytes', 'database_bytes']) {
			expect(Number.isInteger(storage[field]) && storage[field] >= 0, `storage.${field}`).toBe(
				true
			);
		}
		expect(storage.database_bytes).toBeGreaterThan(storage.ledger_bytes + storage.history_bytes);
		expect(storage.used_percent).toBeCloseTo(
			(storage.database_bytes * 100) / storage.capacity_bytes,
			0
		);
		// A fresh volume is far below the warning threshold, and migrate left three months of partitions.
		expect(health.warnings).toEqual([]);
		expect(health.status).toBe('ok');
	} finally {
		// A failed sign-out is reported, and it never hides the first failure.
		// Only the first line of a network error: the call log below it holds the session cookie.
		const signOut = await request.delete('/api/v1/sessions/current', { headers }).then(
			(response) => response.status(),
			(error: unknown) => String(error).split('\n', 1)[0]
		);
		expect.soft(signOut, 'sign-out').toBe(204);
	}
});

test('verification and storage health need a session', async ({ request }) => {
	for (const path of [VERIFICATION, HEALTH]) {
		const response = await request.get(path);
		expect(response.status(), path).toBe(401);
		expect((await response.json()).error.code, path).toBe('unauthenticated');
	}
	// The liveness probe stays public and shows no sizes.
	const probe = await request.get('/api/v1/healthz');
	expect(probe.status()).toBe(200);
	expect(await probe.json()).toEqual({ status: 'ok' });
});

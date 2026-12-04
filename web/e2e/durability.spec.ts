// Acceptance test STORY-1.2 VAL-10 (AC-8, NFR10): a row in Postgres, an object in the bucket and
// (Story 1.3) a sign-in session survive the deletion of the control-plane, Postgres and SeaweedFS Pods.
// Destructive: it deletes Pods, so it refuses every namespace except armoury-ci-* and pr-<n>.
import { createHash, createHmac, randomUUID } from 'node:crypto';
import { expect, test } from '@playwright/test';
import {
	AGE_IMAGE,
	SEAWEEDFS_IMAGE,
	SESSION_COOKIE,
	armouryContainer,
	bootstrapAdmin,
	controlPlane,
	environment,
	isReady,
	kubectl,
	pods,
	requireDisposableNamespace,
	statefulSet,
	type Workload
} from './cluster';

interface ObjectStore {
	endpoint: string;
	bucket: string;
	region: string;
	accessKeyId: string;
	secretAccessKey: string;
}

const sha256 = (data: string): string => createHash('sha256').update(data).digest('hex');
const hmac = (key: string | Buffer, data: string): Buffer =>
	createHmac('sha256', key).update(data).digest();

// One path-style S3 request with an AWS Signature Version 4 header (checked against SeaweedFS 4.56).
// The object store admits only Armoury Pods (Story 2.1), so curl sends it inside the SeaweedFS Pod to
// its loopback address, with the Host header that the signature covers.
function s3(
	store: ObjectStore,
	method: 'GET' | 'PUT',
	key: string,
	body = ''
): { status: number; text: string } {
	const url = new URL(`/${store.bucket}/${key}`, store.endpoint);
	const amzDate = new Date().toISOString().replace(/[-:]|\.\d{3}/g, '');
	const date = amzDate.slice(0, 8);
	const headers: Record<string, string> = {
		host: url.host,
		'x-amz-content-sha256': sha256(body),
		'x-amz-date': amzDate
	};
	const signedHeaders = Object.keys(headers).sort().join(';');
	const canonicalRequest = [
		method,
		url.pathname,
		'',
		...Object.keys(headers)
			.sort()
			.map((name) => `${name}:${headers[name]}`),
		'',
		signedHeaders,
		headers['x-amz-content-sha256']
	].join('\n');
	const scope = `${date}/${store.region}/s3/aws4_request`;
	const stringToSign = ['AWS4-HMAC-SHA256', amzDate, scope, sha256(canonicalRequest)].join('\n');
	const signingKey = [date, store.region, 's3', 'aws4_request'].reduce<string | Buffer>(
		hmac,
		`AWS4${store.secretAccessKey}`
	);
	const signature = createHmac('sha256', signingKey).update(stringToSign).digest('hex');
	const authorization = `AWS4-HMAC-SHA256 Credential=${store.accessKeyId}/${scope}, SignedHeaders=${signedHeaders}, Signature=${signature}`;
	const pod = pods(statefulSet(SEAWEEDFS_IMAGE, 'SeaweedFS'))[0].metadata.name;
	const output = kubectl([
		'exec',
		pod,
		'--',
		'curl',
		'-sS',
		'-X',
		method,
		...Object.entries({ ...headers, authorization }).flatMap(([name, value]) => [
			'-H',
			`${name}: ${value}`
		]),
		...(method === 'PUT' ? ['--data-binary', body] : []),
		'-w',
		'\n%{http_code}',
		`http://127.0.0.1:${url.port || '80'}${url.pathname}`
	]);
	const split = output.lastIndexOf('\n');
	return { status: Number(output.slice(split + 1)), text: output.slice(0, split) };
}

// The object store that the control plane uses, from its own environment.
function objectStore(): ObjectStore {
	const env = environment(armouryContainer(controlPlane()));
	return {
		endpoint: env.ARMOURY_S3_ENDPOINT,
		bucket: env.ARMOURY_S3_BUCKET,
		region: env.ARMOURY_S3_REGION,
		accessKeyId: env.ARMOURY_S3_ACCESS_KEY_ID,
		secretAccessKey: env.ARMOURY_S3_SECRET_ACCESS_KEY
	};
}

// Runs SQL as the superuser inside the Postgres Pod; the maintenance database keeps the product schema clean.
function sql(postgres: Workload, statement: string): string {
	const script =
		'if [ -n "${POSTGRES_PASSWORD_FILE:-}" ]; then PGPASSWORD="$(cat "$POSTGRES_PASSWORD_FILE")"; else PGPASSWORD="${POSTGRES_PASSWORD:-}"; fi; export PGPASSWORD; ' +
		'psql -v ON_ERROR_STOP=1 -U "${POSTGRES_USER:-postgres}" -d postgres -Atc "$1"';
	const pod = pods(postgres)[0].metadata.name;
	return kubectl(['exec', pod, '--', 'sh', '-c', script, 'sh', statement]).trim();
}

test('stored data survives pod deletion @VAL-10', async ({ request }) => {
	test.setTimeout(20 * 60_000);
	requireDisposableNamespace();

	const workloads = [
		controlPlane(),
		statefulSet(AGE_IMAGE, 'Postgres-AGE'),
		statefulSet(SEAWEEDFS_IMAGE, 'SeaweedFS')
	];
	const postgres = workloads[1];
	const store = objectStore();
	const marker = `durability-${randomUUID()}`;
	const key = `e2e/${marker}.txt`;

	sql(postgres, 'CREATE TABLE IF NOT EXISTS armoury_e2e_marker (value text PRIMARY KEY)');
	sql(postgres, `INSERT INTO armoury_e2e_marker (value) VALUES ('${marker}')`);
	expect(s3(store, 'PUT', key, marker).status, 'store the marker object').toBe(200);
	const signedIn = await request.post('/api/v1/sessions', { data: bootstrapAdmin() });
	expect(signedIn.status(), 'sign in as the bootstrap admin').toBe(201);
	const session = new RegExp(`(?:^|\\n)${SESSION_COOKIE}=([0-9a-f]{64});`).exec(
		signedIn.headers()['set-cookie'] ?? ''
	)?.[1];
	expect(session, 'the session cookie').toBeDefined();

	// Delete the one Pod of each workload by name, then wait for a new Pod (another UID) to be ready.
	const doomed = workloads.map((workload) => pods(workload));
	for (const [index, found] of doomed.entries()) {
		expect(found, `Pods of ${workloads[index].metadata.name}`).toHaveLength(1);
	}
	const deleted = doomed.flat().map((pod) => pod.metadata);
	kubectl(['delete', 'pod', ...deleted.map((pod) => pod.name), '--wait=false']);
	await expect
		.poll(
			() =>
				workloads.every((workload) => {
					const current = pods(workload);
					return (
						current.length === 1 &&
						isReady(current[0]) &&
						deleted.every((pod) => pod.uid !== current[0].metadata.uid)
					);
				}),
			{ message: 'every deleted Pod is replaced by a ready Pod', timeout: 10 * 60_000 }
		)
		.toBe(true);
	await expect
		.poll(
			async () =>
				request
					.get('/api/v1/readyz')
					.then((response) => response.status())
					.catch(() => 0),
			{ message: 'the control plane reports ready again', timeout: 5 * 60_000 }
		)
		.toBe(200);

	// Both markers read back unchanged.
	expect(sql(postgres, `SELECT value FROM armoury_e2e_marker WHERE value = '${marker}'`)).toBe(
		marker
	);
	const stored = s3(store, 'GET', key);
	expect(stored.status, 'read the marker object').toBe(200);
	expect(stored.text).toBe(marker);
	const me = await request.get('/api/v1/me', {
		headers: { cookie: `${SESSION_COOKIE}=${session}` }
	});
	expect(me.status(), 'the session survives the restart').toBe(200);
});

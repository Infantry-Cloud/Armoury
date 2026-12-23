// The in-cluster `perf:reeval` driver (Story 4.8, D3-D7): evaluates the fleet on DB A, moves the feed gate to B
// (online) or imports bundle B, then times enrichment and the re-check after a restart; prints one `RESULT {json}` line.
import { readFileSync } from 'node:fs';
import { get, request } from 'node:http';

import { dbActive, detailSeen, ENDPOINTS, evaluatedOn, FEEDS, feedSeen, noteRead, READ_TIMEOUT_MS, summarise, versionOf } from './measure.mjs';

const env = (name, fallback) => {
	const value = process.env[name] ?? fallback;
	if (value === undefined || value === '') throw new Error(`${name} is not set`);
	return value;
};
const number = (name, fallback) => {
	const value = Number(env(name, fallback));
	if (!Number.isFinite(value) || value < 0) throw new Error(`${name} is not a number`);
	return value;
};

const ARMOURY = env('ARMOURY_URL', 'http://armoury-control-plane:8080');
const FLEET = env('FLEET_URL', 'http://fleet-registry:5000');
const GATE = env('GATE_URL', 'http://feed-gate:8080');
const SOURCE = env('REEVAL_SOURCE', 'online');
const fleet = { repositories: number('SCALE_REPOSITORIES'), tags: number('SCALE_TAGS'), bases: number('SCALE_BASES', '30') };
fleet.expected = fleet.repositories * fleet.tags + fleet.bases;
const timing = {
	round_s: number('REEVAL_ROUND_S', '10'),
	initial_s: number('REEVAL_INITIAL_S', '86400'),
	phase_s: number('REEVAL_PHASE_S', '10800'),
	restart_s: number('REEVAL_RESTART_S', '3600'),
};
const { databases } = JSON.parse(readFileSync(new URL('./databases.json', import.meta.url), 'utf8'));
const versions = Object.fromEntries(Object.entries(databases).map(([name, db]) => [name, versionOf(db)]));

// The task's longest wait for the OSV pass before the restart.
const OSV_WAIT_S = 3600;

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const log = (line) => console.log(`${new Date().toISOString()} ${line}`);

let cookie = '';
let sampling = false;
const samples = Object.fromEntries(ENDPOINTS.map((endpoint) => [endpoint, { ms: [], errors: 0, lastError: '' }]));

async function signIn() {
	const response = await fetch(`${ARMOURY}/api/v1/sessions`, {
		method: 'POST',
		headers: { 'content-type': 'application/json' },
		body: JSON.stringify({ username: env('ARMOURY_USERNAME'), password: env('ARMOURY_PASSWORD') }),
		signal: AbortSignal.timeout(READ_TIMEOUT_MS),
	});
	if (response.status !== 201) throw new Error(`sign-in answered ${response.status}`);
	const session = response.headers.getSetCookie().find((value) => value.startsWith('armoury_session='));
	if (!session) throw new Error('sign-in set no armoury_session cookie');
	cookie = session.split(';')[0];
}

/** One timed read; a 401 signs in again and is not counted. */
async function read(path) {
	for (let attempt = 0; attempt < 2; attempt += 1) {
		const started = performance.now();
		try {
			const response = await fetch(`${ARMOURY}${path}`, { headers: { cookie }, signal: AbortSignal.timeout(READ_TIMEOUT_MS) });
			const body = await response.text();
			const ms = performance.now() - started;
			if (response.status === 401 && attempt === 0) {
				await signIn().catch(() => {});
				continue;
			}
			if (!response.ok) return { ms, error: `${path} answered ${response.status}` };
			return { ms, body: JSON.parse(body) };
		} catch (error) {
			return { ms: performance.now() - started, error: `${path}: ${error.message}`, timedOut: error.name === 'TimeoutError' };
		}
	}
	return { error: `${path}: still 401 after a new sign-in` };
}

async function waitReady() {
	for (let tries = 0; tries < 120; tries += 1) {
		const ready = await fetch(`${ARMOURY}/api/v1/readyz`, { signal: AbortSignal.timeout(READ_TIMEOUT_MS) }).catch(() => null);
		if (ready?.status === 200) return;
		await sleep(5000);
	}
	throw new Error('the control plane was not ready within 10 minutes');
}

async function gate(path, method = 'GET') {
	const response = await fetch(`${GATE}${path}`, { method, signal: AbortSignal.timeout(READ_TIMEOUT_MS) });
	if (!response.ok) throw new Error(`the feed gate answered ${response.status} to ${method} ${path}`);
	return response.json();
}

async function databaseBytes() {
	return (await read('/api/v1/health')).body?.storage?.database_bytes ?? null;
}

/** Page 1 and, when there is one, page 2 of a list; noted only on the evaluated fleet (DW-109). */
async function twoPages(endpoint, path, limit) {
	const first = await read(`${path}?limit=${limit}`);
	if (sampling) noteRead(samples[endpoint], first);
	const cursor = first.body?.page?.next_cursor;
	if (cursor && sampling) noteRead(samples[endpoint], await read(`${path}?limit=${limit}&cursor=${encodeURIComponent(cursor)}`));
}

/** One round of Home's reads; gives the posture, or null when it failed. */
async function round() {
	const posture = await read('/api/v1/posture');
	if (sampling) noteRead(samples.posture, posture);
	await twoPages('findings', '/api/v1/findings', 50);
	await twoPages('artifacts', '/api/v1/artifacts', 25);
	return posture.body ?? null;
}

/** Rounds every `round_s` until `done(posture)` (which may be async) holds or `capS` passes; gives the time it held (epoch ms) or null. */
async function until(label, capS, done) {
	const deadline = Date.now() + capS * 1000;
	for (let rounds = 1; ; rounds += 1) {
		const started = Date.now();
		const posture = await round();
		if (posture && (await done(posture))) {
			log(`${label}: reached`);
			return Date.now();
		}
		if (Date.now() >= deadline) {
			log(`${label}: not reached within ${capS} s`);
			return null;
		}
		if (rounds % 6 === 0) {
			const coverage = posture?.provenance?.coverage;
			log(`${label}: checked ${coverage?.scanned ?? '-'} of ${fleet.expected}, re-evaluating ${posture?.checking?.reevaluating ?? '-'}`);
		}
		await sleep(Math.max(0, timing.round_s * 1000 - (Date.now() - started)));
	}
}

async function connect() {
	const response = await fetch(`${ARMOURY}/api/v1/connections`, {
		method: 'POST',
		headers: { 'content-type': 'application/json', cookie },
		body: JSON.stringify({ url: FLEET, auth_type: 'anonymous', discovery_mode: 'catalog' }),
		signal: AbortSignal.timeout(READ_TIMEOUT_MS),
	});
	if (response.status !== 201) throw new Error(`connecting ${FLEET} answered ${response.status}: ${await response.text()}`);
}

/** Waits until the bundle server of `name` answers, then streams its tar into the import (D7). */
async function importBundle(name) {
	const url = `http://${name}:8080/bundle.tar`;
	const deadline = Date.now() + timing.phase_s * 1000;
	let head = null;
	while (head?.status !== 200) {
		head = await fetch(url, { method: 'HEAD', signal: AbortSignal.timeout(READ_TIMEOUT_MS) }).catch(() => null);
		if (head?.status === 200) break;
		if (Date.now() >= deadline) throw new Error(`${name} served no bundle within ${timing.phase_s} s`);
		await sleep(10_000);
	}
	const started = Date.now();
	let { status, body } = await upload(url);
	// A session lives 24 h: sign in again and upload once more, the tar fetched again.
	if (status === 401) {
		await signIn();
		({ status, body } = await upload(url));
	}
	if (status !== 201) throw new Error(`importing ${name} answered ${status}: ${body.slice(0, 300)}`);
	log(`${name} imported in ${Math.round((Date.now() - started) / 1000)} s`);
	return { upload_start: started, answered_at: Date.now(), bytes: Number(head.headers.get('content-length')) };
}

/** Streams the tar at `url` into the import; `node:http`, since fetch gives up on an answer after 300 s. */
function upload(url) {
	return new Promise((resolve, reject) => {
		const post = request(`${ARMOURY}/api/v1/feed-bundles`, { method: 'POST', headers: { 'content-type': 'application/octet-stream', cookie } }, (res) => {
			let body = '';
			res.setEncoding('utf8');
			res.on('data', (chunk) => {
				body += chunk;
			});
			res.on('end', () => resolve({ status: res.statusCode, body }));
		});
		post.setTimeout(timing.phase_s * 1000, () => post.destroy(new Error(`no answer within ${timing.phase_s} s`)));
		post.on('error', reject);
		get(url, (tar) => {
			if (tar.statusCode !== 200) return reject(new Error(`${url} answered ${tar.statusCode}`));
			tar.on('error', reject);
			tar.pipe(post);
		}).on('error', reject);
	});
}

/** Whether `feed`'s snapshot after the open is read: end of life on an artifact's detail, the others on the posture. */
async function joinedSince(posture, feed, openedAt, artifact) {
	if (feed !== 'end_of_life') return feedSeen(posture, feed, openedAt);
	if (artifact === undefined) return false;
	const detail = await read(`/api/v1/artifacts/${artifact}`);
	return detailSeen(detail.body, openedAt);
}

/** D6: opens every enrichment source at once; each closes again at its first read with an `as_of` (end of
 * life: the detail's source `at`, Story 4.9) from the open on. */
async function enrichment() {
	const artifact = (await read('/api/v1/artifacts?limit=1')).body?.items?.[0]?.id;
	for (const feed of FEEDS) await gate(`/admin/feeds/${feed}/open`, 'POST');
	const opened = (await gate('/admin/state')).feeds;
	const seen = {};
	await until('enrichment re-join', timing.phase_s, async (posture) => {
		for (const feed of FEEDS) {
			if (seen[feed] === undefined && (await joinedSince(posture, feed, opened[feed].opened_at, artifact))) {
				seen[feed] = Date.now();
				gate(`/admin/feeds/${feed}/close`, 'POST').catch((error) => log(`closing ${feed}: ${error.message}`));
			}
		}
		return FEEDS.every((feed) => seen[feed] !== undefined);
	});
	const state = await gate('/admin/state');
	// A closed feed is only ever refused, so the count at the open proves it was closed before (D6).
	return Object.fromEntries(
		FEEDS.map((feed) => [
			feed,
			{
				opened_at: opened[feed].opened_at,
				first_request_at: state.feeds[feed].first_request_at,
				seen_at: seen[feed] ?? null,
				refused_before_open: opened[feed].refused,
				...(feed === 'cve_list' ? { baseline_rerouted: state.baseline_rerouted ?? 0 } : {}),
			},
		]),
	);
}

async function verify() {
	const verified = await read('/api/v1/evidence/verification');
	return verified.body ? { ms: verified.ms, status: verified.body.status, entries: verified.body.entries } : null;
}

async function main() {
	await waitReady();
	await signIn();
	await gate('/admin/state');
	const result = { source: SOURCE, fleet, timing, databases: versions, storage: { before: await databaseBytes() } };
	if (SOURCE === 'bundle') result.bundle_a = await importBundle('bundle-a');
	if ((await until('DB A active', timing.phase_s, (posture) => dbActive(posture, versions.a))) === null) throw new Error('DB A never became active');

	await connect();
	const connectedAt = Date.now();
	log(`connected ${FLEET}; ${fleet.expected} artifacts expected`);
	const initial = await until('initial evaluation on A', timing.initial_s, (posture) => evaluatedOn(posture, versions.a, fleet.expected));
	result.initial = initial === null ? { done_s: null, stop: 'deadline' } : { done_s: (initial - connectedAt) / 1000, stop: 'done' };
	if (initial !== null) {
		sampling = true;
		result.storage.evaluated = await databaseBytes();
		result.checked_before = (await read('/api/v1/posture')).body?.provenance?.coverage?.scanned ?? null;
		await gate('/admin/listing/b', 'POST');
		if (SOURCE === 'bundle') {
			console.log('NEED bundle-b');
			result.bundle = await importBundle('bundle-b');
		} else {
			result.online = { listed_at: Date.now() };
		}
		const doneB = await until('fleet on B', timing.phase_s, (posture) => evaluatedOn(posture, versions.b, fleet.expected));
		(result.bundle ?? result.online).done_at = doneB;
		result.storage.reevaluated = await databaseBytes();
		// Enrichment and the re-check after a restart run even when B was not reached: each has its own bound.
		if (SOURCE !== 'bundle') result.enrichment = await enrichment();
		result.verification = await verify();
		sampling = false;
		if (SOURCE !== 'bundle') {
			// The task waits for the OSV pass, then lists C and deletes the Pod at once, so the old Pod never activates C (D5).
			console.log('NEED restart');
			const active = await until('DB C active', timing.phase_s + OSV_WAIT_S, (posture) => dbActive(posture, versions.c));
			const doneC = active === null ? null : await until('fleet on C after the restart', timing.restart_s, (posture) => evaluatedOn(posture, versions.c, fleet.expected));
			result.restart = { active_at: active, done_at: doneC, stopped_at: Date.now() };
		}
	}
	result.reads = Object.fromEntries(ENDPOINTS.map((endpoint) => [endpoint, summarise(samples[endpoint].ms, samples[endpoint].errors)]));
	console.log(`RESULT ${JSON.stringify(result)}`);
}

main().catch((error) => {
	console.log(`FAIL ${error.message}${error.cause?.message ? ` (${error.cause.message})` : ''}`);
	process.exit(1);
});

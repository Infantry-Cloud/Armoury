// The in-cluster scale-anchor driver (Story 2.13, D2, D4): connects the fleet, probes the reads every 10 s
// until its stop rule, then prints one `RESULT {json}` line (or `FAIL <reason>` and exit 1).
import { advance, ENDPOINTS, noteRead, READ_TIMEOUT_MS, START, summarise } from './measure.mjs';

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
const fleet = { repositories: number('SCALE_REPOSITORIES'), tags: number('SCALE_TAGS'), bases: number('SCALE_BASES', '30') };
fleet.expected = fleet.repositories * fleet.tags + fleet.bases;
const timing = {
	warmup_s: number('SCALE_WARMUP_S', '600'),
	window_s: number('SCALE_WINDOW_S', '3600'),
	deadline_s: number('SCALE_DEADLINE_S', '86400'),
	round_s: number('SCALE_ROUND_S', '10'),
};

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const now = () => performance.now();
const log = (line) => console.log(`${new Date().toISOString()} ${line}`);

let cookie = '';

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

/** One timed read; a 401 (the session's 24 h lifetime) signs in again and is not counted. */
async function read(path) {
	for (let attempt = 0; attempt < 2; attempt += 1) {
		const started = now();
		try {
			const response = await fetch(`${ARMOURY}${path}`, { headers: { cookie }, signal: AbortSignal.timeout(READ_TIMEOUT_MS) });
			const body = await response.text();
			const ms = now() - started;
			if (response.status === 401 && attempt === 0) {
				await signIn();
				continue;
			}
			if (!response.ok) return { ms, error: `${path} answered ${response.status}` };
			return { ms, body: JSON.parse(body) };
		} catch (error) {
			return { ms: now() - started, error: `${path}: ${error.message}`, timedOut: error.name === 'TimeoutError' };
		}
	}
	return { error: `${path}: still 401 after a new sign-in` };
}

async function waitReady() {
	for (let tries = 0; tries < 120; tries += 1) {
		try {
			const response = await fetch(`${ARMOURY}/api/v1/readyz`, { signal: AbortSignal.timeout(READ_TIMEOUT_MS) });
			if (response.status === 200) return;
		} catch {
			// The Service may not answer yet.
		}
		await sleep(5000);
	}
	throw new Error('the control plane was not ready within 10 minutes');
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

const samples = Object.fromEntries(ENDPOINTS.map((endpoint) => [endpoint, { ms: [], errors: 0, lastError: '' }]));

const note = (endpoint, outcome) => noteRead(samples[endpoint], outcome);

/** Page 1 and, when there is one, page 2 of a list. */
async function twoPages(endpoint, path, limit) {
	const first = await read(`${path}?limit=${limit}`);
	note(endpoint, first);
	const cursor = first.body?.page?.next_cursor;
	if (cursor) note(endpoint, await read(`${path}?limit=${limit}&cursor=${encodeURIComponent(cursor)}`));
}

/** One probe round in sequence (D4); returns the posture reading, or null when posture failed. */
async function round() {
	const posture = await read('/api/v1/posture');
	note('posture', posture);
	await twoPages('findings', '/api/v1/findings', 50);
	await twoPages('artifacts', '/api/v1/artifacts', 25);
	return posture.body ?? null;
}

async function main() {
	await waitReady();
	await signIn();
	await connect();
	const connectedAt = now();
	const at = () => (now() - connectedAt) / 1000;
	log(`connected ${FLEET}; ${fleet.expected} artifacts expected`);

	let state = START;
	let rounds = 0;
	while (state.stop === null) {
		const started = now();
		const posture = await round();
		const atS = at();
		rounds += 1;
		const before = state;
		state = advance(state, { at_s: atS, posture }, fleet, timing);
		if (!before.ten_percent && state.ten_percent) log(`10 % checked: estimate ${state.ten_percent.estimate_s ?? 'none'} s`);
		if (!before.window && state.window) {
			const { start_s: startS, end_s: endS, rate_per_h: rate } = state.window;
			log(`window ${Math.round(startS)}–${Math.round(endS)} s: ${rate.toFixed(1)}/h, projected ${state.projected_h.toFixed(2)} h`);
		}
		if (rounds % 6 === 0 || state.stop !== null) {
			const coverage = state.coverage;
			const errors = ENDPOINTS.map((endpoint) => `${endpoint} ${samples[endpoint].errors}${samples[endpoint].lastError ? ` (${samples[endpoint].lastError})` : ''}`);
			log(`t=${Math.round(atS)} s checked ${coverage?.scanned ?? '-'} of ${fleet.expected}, waiting ${coverage?.waiting ?? '-'}, in scope ${coverage?.in_scope ?? '-'}; errors ${errors.join(', ')}`);
		}
		const rest = timing.round_s * 1000 - (now() - started);
		if (state.stop === null && rest > 0) await sleep(rest);
	}
	const stoppedS = at();

	// DW-76: the ledger verification, timed once on the full ledger.
	const verified = await read('/api/v1/evidence/verification');
	const verification = verified.body ? { ms: verified.ms, status: verified.body.status, entries: verified.body.entries } : null;
	const result = {
		fleet,
		timing,
		enumerated_s: state.enumerated_s,
		window: state.window,
		projected_h: state.projected_h,
		stop: state.stop,
		stopped_s: stoppedS,
		done_s: state.done_s,
		estimate: state.estimate,
		reads: Object.fromEntries(ENDPOINTS.map((endpoint) => [endpoint, summarise(samples[endpoint].ms, samples[endpoint].errors)])),
		coverage: state.coverage,
		verification,
	};
	console.log(`RESULT ${JSON.stringify(result)}`);
}

main().catch((error) => {
	console.log(`FAIL ${error.message}`);
	process.exit(1);
});

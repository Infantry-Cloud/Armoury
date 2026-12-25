// Story 5.6 (FR15, UX-DR41): the file of each format and scope as the server wrote it, its name, why a download failed in words, and how many decisions it has. The rendered block is in the tests of Findings and Software.
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { vexExport } from '$lib/messages/review';
import { loadVex, reviewedCount, vexFilename, type VexSoftware } from './vex';

// Node's Request needs an absolute URL; the browser resolves the client's relative paths itself.
class OriginRequest extends Request {
	constructor(input: RequestInfo | URL, init?: RequestInit) {
		super(typeof input === 'string' ? new URL(input, 'http://armoury.test') : input, init);
	}
}
beforeEach(() => vi.stubGlobal('Request', OriginRequest));
afterEach(() => vi.unstubAllGlobals());

const PAYMENTS: VexSoftware = {
	id: '01930000-0000-7000-8000-000000000001',
	title: 'payments-api 3.4.1'
};
const FILE = '{"@context":"https://openvex.dev/ns/v0.2.0", "statements":[]}\n';
const failure = (code: string, message = 'No.') => JSON.stringify({ error: { code, message } });

type Reply = [status: number, body: string] | 'no answer';
/** A server that answers the export and the database check; `asked` keeps the query of each export. */
function server(vex: Reply, readyz: Reply = [200, '{"status":"ready"}']) {
	const asked: string[] = [];
	const fetch: typeof globalThis.fetch = async (input) => {
		const url = new URL((input as Request).url);
		if (url.pathname === '/api/v1/vex') asked.push(url.search);
		const reply = url.pathname === '/api/v1/vex' ? vex : readyz;
		if (reply === 'no answer') throw new TypeError('Failed to fetch');
		return new Response(reply[1], {
			status: reply[0],
			headers: { 'Content-Type': 'application/json' }
		});
	};
	return { asked, fetch };
}

test('the chosen format and the software are asked for, and the file is what the server wrote', async () => {
	const { asked, fetch } = server([200, FILE]);
	const file = await loadVex(fetch, 'openvex');
	expect(await file.text()).toBe(FILE);
	await loadVex(fetch, 'cyclonedx');
	await loadVex(fetch, 'cyclonedx', PAYMENTS);
	expect(asked).toEqual([
		'?format=openvex',
		'?format=cyclonedx',
		`?format=cyclonedx&artifact_id=${PAYMENTS.id}`
	]);
});

test.each<[string, Reply, Reply | undefined, string]>([
	[
		'the server failed',
		[500, failure('internal')],
		undefined,
		'something went wrong on the server.'
	],
	['no answer', 'no answer', 'no answer', 'the server did not answer.'],
	[
		'the session ended',
		[401, failure('unauthenticated')],
		undefined,
		'your session has ended. Sign in again.'
	],
	[
		'the database is down',
		[401, failure('unauthenticated')],
		[503, failure('database_unavailable')],
		'Armoury can’t reach its database.'
	],
	[
		'the software is gone',
		[404, failure('not_found')],
		undefined,
		'this software is no longer present.'
	],
	[
		'the last decision is gone',
		[409, failure('no_decisions', 'No finding is reviewed yet.')],
		undefined,
		'No finding is reviewed yet.'
	]
])('%s', async (_, vex, readyz, words) => {
	await expect(loadVex(server(vex, readyz).fetch, 'openvex')).rejects.toThrow(
		`The file wasn’t downloaded: ${words}`
	);
});

test('the file name says the software and the format, and is safe on every system', () => {
	const named = (title: string) => vexFilename('openvex', { ...PAYMENTS, title });
	expect(vexFilename('openvex')).toBe('review-decisions.openvex.json');
	expect(vexFilename('cyclonedx', PAYMENTS)).toBe('payments-api-3.4.1-review-decisions.cdx.json');
	expect(named('@acme/billing 2.3.1')).toBe('acme-billing-2.3.1-review-decisions.openvex.json');
	expect(named('../..')).toBe('review-decisions.openvex.json');
});

test('a finding counts as reviewed with any decision', () => {
	const statuses = { untriaged: 9, not_affected: 1, mitigated: 2, accepted: 3, fix_planned: 4 };
	expect(reviewedCount(statuses)).toBe(10);
});

test('the block says how many decisions the file has', () => {
	expect(vexExport.summary(1782)).toBe(
		'The decisions on 1,782 reviewed findings, for scanners and auditors. Findings that are not reviewed yet are not in the file.'
	);
	expect(vexExport.summary(1)).toMatch(/^The decision on 1 reviewed finding, for /);
});

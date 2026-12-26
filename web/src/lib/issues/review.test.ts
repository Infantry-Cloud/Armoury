// Stories 5.4 and 5.8 (FR13, FR14, UX-DR16, UX-DR41): the status that each answer gives, what a save sends, why it failed in words, and what a second person's decision does.
import { QueryClient } from '@tanstack/svelte-query';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { issuesKey, parseFilters } from './filters';
import { findingKey, needsAttentionKey, type FindingDetail, type FindingGroup } from './issues';
import { placesKey } from './places';
import {
	answeredStatus,
	exposureQuery,
	fixHint,
	needsReason,
	NotSaved,
	saveDecision,
	showIssue,
	whatToDo,
	type Answer,
	type Decision,
	type Impact,
	type Plan
} from './review';

// Node's Request needs an absolute URL; the browser resolves the client's relative paths itself.
class OriginRequest extends Request {
	constructor(input: RequestInfo | URL, init?: RequestInit) {
		super(typeof input === 'string' ? new URL(input, 'http://armoury.test') : input, init);
	}
}
beforeEach(() => vi.stubGlobal('Request', OriginRequest));
afterEach(() => vi.unstubAllGlobals());

const ISSUE: FindingGroup = {
	id: 'i1',
	vulnerability_id: 'CVE-2021-44228',
	package: { name: 'log4j-core', version: '2.17.0', type: 'java-archive' },
	group: 'critical',
	kev: true,
	places: 14,
	first_place: { name: 'payments-api' },
	triage_status: 'untriaged',
	mixed: 0,
	own_decisions: 0,
	needs_attention: true,
	fix: { state: 'fixed', versions: ['2.17.2'] },
	sources: ['grype_db']
};
const SEEN = '019b4f3a-0000-7000-8000-000000000001';
const decision = (more: Partial<Decision> = {}): Decision => ({
	id: '019b4f3a-0000-7000-8000-000000000002',
	status: 'accepted',
	justification: 'Known.',
	scope: 'all_places',
	vulnerability_id: ISSUE.vulnerability_id,
	author: 'priya',
	decided_at: new Date(Date.now() - 5.5 * 60_000).toISOString(),
	...more
});
const ANSWER: Answer = { status: 'accepted', why: ' Known.\n', seen: null };
const SOFTWARE = '01930000-0000-7000-8000-000000000001';
/** An answer about one piece of software (Story 5.8). */
const ONLY: Answer = { ...ANSWER, software: SOFTWARE };
/** The finding's state after a save, as the server answers it. */
const after = (more: object = {}) => ({
	triage_status: 'accepted',
	places: 14,
	mixed: 0,
	own_decisions: 0,
	reviewed: true,
	...more
});

type Reply = [status: number, body: unknown] | 'no answer';
const failure = (code: string, message = 'No.') => ({ error: { code, message } });
/** A server that gives each `method path` its reply; `calls` keeps what was asked, with its body. */
function server(replies: Record<string, Reply>) {
	const calls: [string, unknown][] = [];
	const fetch: typeof globalThis.fetch = async (input) => {
		const request = input as Request;
		const call = `${request.method} ${new URL(request.url).pathname}`;
		const body = await request.text();
		calls.push([call, body ? JSON.parse(body) : undefined]);
		const reply = replies[call] ?? [404, failure('not_found')];
		request.signal.throwIfAborted();
		if (reply === 'no answer') throw new TypeError('Failed to fetch');
		return new Response(JSON.stringify(reply[1]), {
			status: reply[0],
			headers: { 'Content-Type': 'application/json' }
		});
	};
	return { calls, fetch };
}
const POST = 'POST /api/v1/findings/i1/decisions';
const DETAIL = 'GET /api/v1/findings/i1';
const PLACES = 'GET /api/v1/findings/i1/places';
const READYZ = 'GET /api/v1/readyz';
const READY: Reply = [200, { status: 'ready', schema_version: 34 }];

const save = (fetch: typeof globalThis.fetch, answer = ANSWER) =>
	saveDecision(fetch, ISSUE, 'priya', answer);
async function refused(replies: Record<string, Reply>, answer = ANSWER): Promise<NotSaved> {
	const error = await save(server(replies).fetch, answer).catch((error: unknown) => error);
	expect(error).toBeInstanceOf(NotSaved);
	return error as NotSaved;
}

test.each<[Impact | undefined, Plan | undefined, string | undefined, boolean]>([
	[undefined, undefined, undefined, false],
	['yes', undefined, undefined, false],
	['no', undefined, 'not_affected', true],
	// A plan chosen before the first answer changed to No does not count.
	['no', 'fix', 'not_affected', true],
	['yes', 'fix', 'fix_planned', false],
	['yes', 'reduce', 'mitigated', true],
	['yes', 'accept', 'accepted', true]
])('impact %s and plan %s give %s; a reason is needed: %s', (impact, plan, status, reason) => {
	expect(answeredStatus(impact, plan)).toBe(status);
	expect(needsReason(answeredStatus(impact, plan))).toBe(reason);
});

test('a save sends the status, the reason as typed and the decision that the reader saw; the finding has its new status', async () => {
	const stored = decision();
	const { calls, fetch } = server({ [POST]: [201, { decision: stored, finding: after() }] });
	const saved = await save(fetch);
	expect(calls).toEqual([
		[
			POST,
			{ status: 'accepted', justification: ' Known.\n', scope: 'all_places', supersedes: null }
		]
	]);
	expect(saved).toEqual({
		...ISSUE,
		triage_status: 'accepted',
		decision: stored,
		needs_attention: false
	});
	await save(fetch, { status: 'fix_planned', why: ' \n', seen: SEEN });
	expect(calls[1]).toEqual([
		POST,
		{ status: 'fix_planned', scope: 'all_places', supersedes: SEEN }
	]);
});

test('a save for one piece of software names it, and the finding keeps its finding-wide decision with the counts of the server (Story 5.8)', async () => {
	const stored = decision({ scope: 'artifact', artifact_id: SOFTWARE });
	const finding = after({
		triage_status: 'untriaged',
		mixed: 1,
		own_decisions: 1,
		reviewed: false
	});
	const { calls, fetch } = server({ [POST]: [201, { decision: stored, finding }] });
	const saved = await save(fetch, { ...ONLY, seen: SEEN });
	expect(calls).toEqual([
		[
			POST,
			{
				status: 'accepted',
				justification: ' Known.\n',
				scope: 'artifact',
				artifact_id: SOFTWARE,
				supersedes: SEEN
			}
		]
	]);
	// A place still waits, so the finding needs attention as before.
	expect(saved).toEqual({ ...ISSUE, mixed: 1, own_decisions: 1 });
	const last = server({
		[POST]: [201, { decision: stored, finding: { ...finding, reviewed: true } }]
	});
	expect((await save(last.fetch, ONLY)).needs_attention).toBe(false);
	const calm = { ...ISSUE, needs_attention: false };
	const quiet = await saveDecision(fetch, calm, 'priya', ONLY);
	expect(quiet.needs_attention).toBe(false);
});

test('someone decided first for that software: the line names them, and the places say which decision it is (Story 5.8)', async () => {
	const theirs = decision({ author: 'Marta', scope: 'artifact', artifact_id: SOFTWARE });
	const now = { ...ISSUE, decision: decision({ id: SEEN, author: 'Ana' }) };
	const place = (more: object) => ({ artifact_id: SOFTWARE, name: 'payments-api', ...more });
	const replies = (places: object[]): Record<string, Reply> => ({
		[POST]: [409, failure('decision_changed')],
		[DETAIL]: [200, { issue: now }],
		[PLACES]: [200, { items: places }]
	});
	const other = { artifact_id: 'other', decision: decision() };
	const error = await refused(replies([other, place({ decision: theirs })]), ONLY);
	expect(error.message).toBe('Changed by Marta 5 min ago. Review again.');
	expect(error.now).toEqual(now);
	expect(error.decision).toEqual(theirs);
	const none = await refused(replies([other, place({})]), ONLY);
	expect(none.message).toMatch(/^The last decision no longer applies/);
	expect(none.decision).toBeUndefined();

	// A second try after a lost answer: the stored decision is this user's own.
	const mine = replies([place({ decision: decision({ artifact_id: SOFTWARE }) })]);
	await expect(save(server(mine).fetch, ONLY)).resolves.toEqual(now);
});

test.each<[string, Record<string, Reply>, string]>([
	[
		'the database is down: the session cannot be read either',
		{ [POST]: [401, failure('unauthenticated')], [READYZ]: [503, failure('database_unavailable')] },
		'Armoury can’t reach its database.'
	],
	[
		'the database went during the save',
		{ [POST]: [500, failure('internal')], [READYZ]: [503, failure('database_unavailable')] },
		'Armoury can’t reach its database.'
	],
	[
		'the server failed',
		{ [POST]: [500, failure('internal')], [READYZ]: READY },
		'something went wrong on the server.'
	],
	[
		'only the object store is down',
		{ [POST]: [500, failure('internal')], [READYZ]: [503, failure('not_ready')] },
		'something went wrong on the server.'
	],
	[
		'the session ended',
		{ [POST]: [401, failure('unauthenticated')], [READYZ]: READY },
		'your session has ended. Sign in again.'
	],
	['no answer', { [POST]: 'no answer', [READYZ]: 'no answer' }, 'the server did not answer.'],
	[
		'the finding is gone',
		{ [POST]: [404, failure('not_found')] },
		'this finding is no longer open.'
	],
	[
		'the server refuses the reason',
		{
			[POST]: [
				422,
				failure('invalid_decision', 'The justification has more than 4,000 characters.')
			]
		},
		'The justification has more than 4,000 characters.'
	],
	[
		'the finding is gone after someone else decided',
		{ [POST]: [409, failure('decision_changed')] },
		'this finding is no longer open.'
	]
])('%s', async (_, replies, words) => {
	const error = await refused(replies);
	expect(error.message).toBe(`Your decision wasn’t saved: ${words}`);
	expect(error.now).toBeUndefined();
});

test('a save that gets no answer in time ends, and says so', async () => {
	const { fetch } = server({ [POST]: [201, {}], [READYZ]: READY });
	vi.spyOn(AbortSignal, 'timeout').mockReturnValueOnce(AbortSignal.abort());
	await expect(save(fetch)).rejects.toThrow(
		'Your decision wasn’t saved: the server did not answer.'
	);
});

test('someone decided first: the line names them, and the finding comes with their decision', async () => {
	const theirs = decision({ author: 'Marta' });
	const now = { ...ISSUE, triage_status: 'accepted', decision: theirs };
	const changed: Record<string, Reply> = {
		[POST]: [409, failure('decision_changed')],
		[DETAIL]: [200, { issue: now }]
	};
	const error = await refused(changed);
	expect(error.message).toBe('Changed by Marta 5 min ago. Review again.');
	expect(error.now).toEqual(now);

	// This user's own decision is a change too, when it says something else.
	const own = { ...now, decision: decision() };
	const other = { ...changed, [DETAIL]: [200, { issue: own }] as Reply };
	for (const answer of [
		{ ...ANSWER, why: 'Another reason.' },
		{ ...ANSWER, status: 'mitigated' as const }
	])
		expect((await refused(other, answer)).message).toBe(
			'Changed by priya 5 min ago. Review again.'
		);

	const none = { ...changed, [DETAIL]: [200, { issue: ISSUE }] as Reply };
	expect((await refused(none)).message).toBe(
		'The last decision no longer applies to this finding. Review again.'
	);
});

test('a second try after a lost answer counts as saved: the stored decision is the same one', async () => {
	const now = { ...ISSUE, triage_status: 'accepted', decision: decision() };
	const { calls, fetch } = server({
		[POST]: [409, failure('decision_changed')],
		[DETAIL]: [200, { issue: now }]
	});
	await expect(save(fetch)).resolves.toEqual(now);
	expect(calls.map(([call]) => call)).toEqual([POST, DETAIL]);
});

test('a decided finding replaces its row in every cached list and detail, and the lists and the badge are asked again', () => {
	const client = new QueryClient();
	const other = { ...ISSUE, id: 'i2' };
	const lists = ['', 'review=all'].map((query) =>
		issuesKey(parseFilters(new URLSearchParams(query)))
	);
	for (const key of lists) client.setQueryData(key, { items: [ISSUE, other], page: {} });
	client.setQueryData(needsAttentionKey, { items: [ISSUE], page: {} });
	client.setQueryData(placesKey(ISSUE), []);
	const earlier = decision({ id: SEEN });
	client.setQueryData(findingKey(ISSUE), { issue: ISSUE, decisions: [earlier] });
	const now: FindingGroup = { ...ISSUE, triage_status: 'accepted', decision: decision() };
	showIssue(client, now);
	showIssue(client, now);
	for (const key of lists) {
		expect(client.getQueryData(key)).toEqual({ items: [now, other], page: {} });
		expect(client.getQueryState(key)?.isInvalidated).toBe(true);
	}
	expect(client.getQueryState(needsAttentionKey)?.isInvalidated).toBe(true);
	// An own decision that replaces one with the same status changes no count, so no key.
	expect(client.getQueryState(placesKey(ISSUE))?.isInvalidated).toBe(true);
	const detail = client.getQueryData<FindingDetail>(findingKey(ISSUE));
	expect(detail?.issue).toEqual(now);
	expect(detail?.decisions).toEqual([now.decision, earlier]);
});

test('What to do is the update, else the state of the fix; See the map asks for the package version', () => {
	expect(whatToDo(ISSUE)).toBe('Update log4j-core to 2.17.2');
	const fix = (state: string, versions: string[] = []) => ({ ...ISSUE, fix: { state, versions } });
	expect(whatToDo(fix('fixed', ['1.0', '2.0']))).toBe('Update log4j-core to 1.0 or 2.0');
	expect(whatToDo(fix('not-fixed'))).toBe('No fix yet');
	expect(whatToDo(fix('fixed'))).toBe('Not known');
	expect(exposureQuery(ISSUE)).toBe('?q=log4j-core@2.17.0');
	// "Fix it" never reads "Not known." or "Will not be fixed."
	expect(fixHint(ISSUE)).toBe('Update log4j-core to 2.17.2.');
	expect(
		[fix('not-fixed'), fix('wont-fix'), fix('unknown'), fix('fixed')].map((row) =>
			fixHint(row).slice(0, 24)
		)
	).toEqual([
		'There is no update yet. ',
		'This package will not ge',
		'We don’t know of an upda',
		'We don’t know of an upda'
	]);
});

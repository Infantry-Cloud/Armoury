// Reviewing an issue (Stories 5.4 and 5.8, FR13, FR14): the status that each answer gives, the call that records it for all places or one, with the decision that the reader saw, and why a save failed.
import type { QueryClient } from '@tanstack/svelte-query';
import createClient from 'openapi-fetch';
import type { components, paths } from '$lib/api/schema';
import { ApiError, apiError } from '$lib/envelope';
import { ageWords } from '$lib/messages/home';
import { notSaved, review, reviewFacts } from '$lib/messages/review';
import {
	fixWords,
	loadFinding,
	needsAttentionKey,
	type FindingDetail,
	type FindingGroup,
	type FindingList
} from './issues';
import { loadPlaces } from './places';

type Schemas = components['schemas'];
type Fetch = typeof globalThis.fetch;
export type DecisionStatus = Schemas['DecisionStatus'];
export type Decision = Schemas['TriageDecision'];
export type Scope = Schemas['DecisionScope'];
type Recorded = Schemas['RecordedDecision'];

/** "Does this vulnerability impact us?" */
export type Impact = 'no' | 'yes';
/** "What will we do?" */
export type Plan = 'fix' | 'reduce' | 'accept';

export const PLAN_STATUS: Record<Plan, DecisionStatus> = {
	fix: 'fix_planned',
	reduce: 'mitigated',
	accept: 'accepted'
};

/** The status that the answers give; none until they are complete ("Yes" alone is not). */
export function answeredStatus(impact?: Impact, plan?: Plan): DecisionStatus | undefined {
	if (impact === 'no') return 'not_affected';
	return impact === 'yes' && plan ? PLAN_STATUS[plan] : undefined;
}

/** A planned fix needs no reason; every other status does. */
export const needsReason = (status: DecisionStatus | undefined): boolean =>
	status !== undefined && status !== 'fix_planned';

/** What the panel sends; `why` as typed. */
export type Answer = {
	status: DecisionStatus;
	why: string;
	/** The ID of the one piece of software that it is about; absent for all places. */
	software?: string;
	/** The ID of the decision of that scope that the reader saw; null when there was none. */
	seen: string | null;
};

/** How the Findings list goes on around the panel (`routes/(app)/findings/walk.svelte.ts`). */
export type ReviewWalk = {
	/** The person began to answer: the page's rows stay where they are. */
	begin: () => void;
	/** A save started: moves wait for it. */
	saving: () => void;
	/** It was recorded: `issue` has its new status, and the next issue is selected. */
	saved: (issue: FindingGroup) => void;
	/** It was not; `now` is the issue when someone else decided first. */
	failed: (now?: FindingGroup) => void;
	/** Decide later. */
	later: () => void;
	/** Brings the detail into view where only the list shows (below 1024px). */
	show: () => void;
};

/** `issue` as it reads after a save; the server gives its status and its counts. */
export function decided(issue: FindingGroup, { decision, finding }: Recorded): FindingGroup {
	const { reviewed, ...state } = finding;
	return {
		...issue,
		...state,
		...(decision.scope === 'all_places' ? { decision } : {}),
		needs_attention: issue.needs_attention && !reviewed
	};
}

/** A decision that was not recorded: `message` is the panel's line. */
export class NotSaved extends Error {
	constructor(
		message: string,
		/** The issue as it is now, when another decision applies than the one that the reader saw. */
		readonly now?: FindingGroup,
		/** That decision, in the scope of the answer; absent when none applies any more. */
		readonly decision?: Decision
	) {
		super(message);
		this.name = 'NotSaved';
	}
}

const DECISIONS = '/api/v1/findings/{id}/decisions';
const READYZ = '/api/v1/readyz';
/** The server gives its database check 3 s and the bucket check some more. */
const READY_MS = 10_000;
/** Moves wait for the save, so it must end: the server gives up on its database after 10 s. A second try is safe (`isOwn`). */
const SAVE_MS = 30_000;

async function record(
	fetch: Fetch,
	id: string,
	{ status, why, software, seen }: Answer
): Promise<Recorded> {
	const api = createClient<paths>({ fetch: (request) => fetch(request) });
	const { data, error, response } = await api.POST(DECISIONS, {
		params: { path: { id } },
		body: {
			status,
			...(why.trim() ? { justification: why } : {}),
			...(software ? { scope: 'artifact', artifact_id: software } : { scope: 'all_places' }),
			supersedes: seen
		},
		signal: AbortSignal.timeout(SAVE_MS)
	});
	if (!data) throw apiError('POST', DECISIONS, error, response);
	return data;
}

/** Whether Armoury answers but its database does not. */
async function databaseDown(fetch: Fetch): Promise<boolean> {
	const api = createClient<paths>({ fetch: (request) => fetch(request) });
	try {
		const { error } = await api.GET(READYZ, { signal: AbortSignal.timeout(READY_MS) });
		return error?.error?.code === 'database_unavailable';
	} catch {
		return false;
	}
}

/** Why a call failed, in words. NOTE: without its database the server cannot read the session, so it answers 401. */
export async function failureReason(fetch: Fetch, error: unknown): Promise<string> {
	const status = error instanceof ApiError ? error.status : undefined;
	if (status === 404) return notSaved.gone;
	if (error instanceof ApiError && error.status !== 401 && error.status < 500) return error.message;
	if (await databaseDown(fetch)) return notSaved.database;
	if (status === 401) return notSaved.sessionEnded;
	return status === undefined ? notSaved.noAnswer : notSaved.serverFailed;
}

/** Whether `decision` is the one that `username` sent: its first answer was lost, and this is the second try. */
const isOwn = (decision: Decision | undefined, username: string, { status, why }: Answer) =>
	decision !== undefined &&
	decision.author === username &&
	decision.status === status &&
	(decision.justification ?? '') === why.trim();

const changedWords = (decision: Decision | undefined): string =>
	decision
		? notSaved.changed(
				decision.author,
				ageWords(Math.max(0, (Date.now() - Date.parse(decision.decided_at)) / 1_000))
			)
		: notSaved.noLongerDecided;

/** Records `answer` on `issue` and gives the issue with its new decision; throws `NotSaved` with the line to show. */
export async function saveDecision(
	fetch: Fetch,
	issue: FindingGroup,
	username: string,
	answer: Answer
): Promise<FindingGroup> {
	try {
		return decided(issue, await record(fetch, issue.id, answer));
	} catch (error) {
		if (!(error instanceof ApiError && error.status === 409))
			throw new NotSaved(notSaved.because(await failureReason(fetch, error)));
	}
	const { software } = answer;
	// These reads must end too, as moves wait for the save.
	const bounded: Fetch = (input, init) =>
		fetch(input, { ...init, signal: AbortSignal.timeout(SAVE_MS) });
	let now: FindingGroup;
	let decision: Decision | undefined;
	try {
		now = (await loadFinding(bounded, issue.id)).issue;
		decision = software
			? (await loadPlaces(bounded, issue.id)).find((place) => place.artifact_id === software)
					?.decision
			: now.decision;
	} catch (error) {
		throw new NotSaved(notSaved.because(await failureReason(fetch, error)));
	}
	if (isOwn(decision, username, answer)) return now;
	throw new NotSaved(changedWords(decision), now, decision);
}

/** Puts `now` into every cached list and detail, then asks for the lists and the Needs attention entry again. */
export function showIssue(client: QueryClient, now: FindingGroup): void {
	client.setQueriesData<FindingList>(
		{ queryKey: ['findings', 'list'] },
		(list) => list && { ...list, items: list.items.map((row) => (row.id === now.id ? now : row)) }
	);
	client.setQueriesData<FindingDetail>({ queryKey: ['findings', 'detail', now.id] }, (detail) => {
		if (!detail) return undefined;
		// NOTE: only an All places decision comes with the finding; an own one is among the places, read again below.
		const { decision } = now;
		const isNew = decision && detail.decisions.every(({ id }) => id !== decision.id);
		return {
			...detail,
			issue: now,
			decisions: isNew ? [decision, ...detail.decisions] : detail.decisions
		};
	});
	readAnew(client);
}

/** Asks for the lists, the Needs attention entry, the places and the audit trail again. */
export function readAnew(client: QueryClient): void {
	void client.invalidateQueries({ queryKey: ['findings', 'list'] });
	void client.invalidateQueries({ queryKey: needsAttentionKey });
	void client.invalidateQueries({ queryKey: ['findings', 'places'] });
	void client.invalidateQueries({ queryKey: ['evidence', 'entries'] });
}

/** "What to do": the update when a fix is known, else the state of the fix. */
export const whatToDo = ({ fix, package: { name } }: FindingGroup): string =>
	fix.state === 'fixed' && fix.versions.length > 0
		? reviewFacts.update(name, fix.versions)
		: fixWords(fix);

/** What "Fix it" means for the issue; without a known update it says so and what to plan. */
export function fixHint(issue: FindingGroup): string {
	const { state, versions } = issue.fix;
	if (state === 'fixed' && versions.length > 0) return `${whatToDo(issue)}.`;
	if (state === 'not-fixed') return review.fixLater;
	return state === 'wont-fix' ? review.fixNever : review.fixUnknown;
}

/** The Exposure query of the issue's package version (EXPERIENCE: `?q=log4j-core@2.17.0`). */
export const exposureQuery = ({ package: { name, version } }: FindingGroup): string =>
	`?q=${encodeURIComponent(name)}@${encodeURIComponent(version)}`;

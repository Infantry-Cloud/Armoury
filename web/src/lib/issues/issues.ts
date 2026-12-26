// The findings call (`GET /api/v1/findings?needs_attention=true`) that Home, Findings and the sidebar badge share, the call for one issue and its order (Story 5.1), the summary line and their words.
import createClient from 'openapi-fetch';
import type { components, paths } from '$lib/api/schema';
import { apiError } from '$lib/envelope';
import { number } from '$lib/messages/home';
import { GROUP_WORDS, issues, type SeverityGroup } from '$lib/messages/issues';
import { staleCaveats, summaryLine, withCaveats, type Posture } from '$lib/posture/posture';

type Schemas = components['schemas'];
export type FindingGroup = Schemas['FindingGroup'];
export type FindingList = Schemas['FindingGroupList'];
export type FindingDetail = Schemas['FindingDetail'];
export type VendorClaim = Schemas['VendorClaim'];
export type FindingOrder = Schemas['FindingOrder'];
export type FindingCounts = Schemas['FindingCounts'];
export type TrendPoint = Schemas['TrendPoint'];

const FINDINGS = '/api/v1/findings';
const FINDING = '/api/v1/findings/{id}';
/** Home lists the first 10 issues that need attention, then an "N more" row (EXPERIENCE Home). */
export const HOME_ROWS = 10;

/** One cache entry for Home and the layout, so Home's poll also refreshes the badge. */
export const needsAttentionKey = ['findings', 'needs-attention'] as const;

export async function loadFindings(fetch: typeof globalThis.fetch): Promise<FindingList> {
	const api = createClient<paths>({ fetch: (request) => fetch(request) });
	const { data, error, response } = await api.GET(FINDINGS, {
		params: { query: { needs_attention: true, limit: HOME_ROWS } }
	});
	if (!data) throw apiError('GET', FINDINGS, error, response);
	return data;
}

/** `fetch` that stops with the query, so a superseded read does not hold one of the browser's connections; the server still finishes it (DW-109). */
export const abortable =
	(signal: AbortSignal): typeof globalThis.fetch =>
	(input, init) =>
		globalThis.fetch(input, { ...init, signal });

const SETTLE_MS = 250;
/** `abortable` after a short rest: a held `J` selects many rows, and only the one it stops at is read. */
export const settled =
	(signal: AbortSignal): typeof globalThis.fetch =>
	async (input, init) => {
		await new Promise((resolve) => setTimeout(resolve, SETTLE_MS));
		signal.throwIfAborted();
		return abortable(signal)(input, init);
	};

/** One issue's entry; it holds what the row sorts on, so a row that changed asks for its order again. */
export const findingKey = (issue: FindingGroup) =>
	[
		'findings',
		'detail',
		issue.id,
		issue.group,
		issue.kev,
		issue.places,
		issue.details?.epss?.value
	] as const;

export async function loadFinding(
	fetch: typeof globalThis.fetch,
	id: string
): Promise<FindingDetail> {
	const api = createClient<paths>({ fetch: (request) => fetch(request) });
	const { data, error, response } = await api.GET(FINDING, { params: { path: { id } } });
	if (!data) throw apiError('GET', FINDING, error, response);
	return data;
}

/** The status at the software that the list is about, else the finding-wide one. */
export const statusAt = (issue: FindingGroup): FindingGroup['triage_status'] =>
	issue.artifact_status ?? issue.triage_status;

/** The selected issue: the one `?issue=` names, else the first row. */
export const selected = (rows: FindingGroup[], id: string | null): FindingGroup | undefined =>
	rows.find((row) => row.id === id) ?? rows[0];

const HIDDEN_AT_ZERO: readonly SeverityGroup[] = ['licence', 'negligible', 'unrated'];
/** Whether Home and Findings show a group with this count: Licences, Negligible and Not rated yet only above 0 (UX-DR11). */
export const shownAt = (group: SeverityGroup, count: number): boolean =>
	count > 0 || !HIDDEN_AT_ZERO.includes(group);

/** The summary rows of Open findings. */
export function summaryRows(counts: FindingCounts): { group: SeverityGroup; count: number }[] {
	return (Object.keys(GROUP_WORDS) as SeverityGroup[])
		.map((group) => ({ group, count: counts.groups[group] }))
		.filter(({ group, count }) => shownAt(group, count));
}

/** The severity line of All clear: each group with issues, "Critical 23 · Low 589". */
export const severityLine = (counts: FindingCounts): string =>
	(Object.keys(GROUP_WORDS) as SeverityGroup[])
		.filter((group) => counts.groups[group] > 0)
		.map((group) => `${GROUP_WORDS[group]} ${number(counts.groups[group])}`)
		.join(' · ');

/** The fix in words (spec Decisions). */
export function fixWords(fix: FindingGroup['fix']): string {
	if (fix.state === 'fixed' && fix.versions.length > 0) return issues.fixed(fix.versions);
	if (fix.state === 'not-fixed') return issues.noFixYet;
	if (fix.state === 'wont-fix') return issues.willNotBeFixed;
	return issues.fixNotKnown;
}

/** The delta chip from the first to the last point: "247 fewer", "12 more", "No change". */
export function deltaWords(trend: TrendPoint[]): string | undefined {
	if (trend.length < 2) return undefined;
	const change = trend[trend.length - 1].open - trend[0].open;
	if (change < 0) return issues.fewer(-change);
	if (change > 0) return issues.more(change);
	return issues.noChange;
}

/** Whole days from the first to the last point. */
export const trendDays = (trend: TrendPoint[]): number =>
	trend.length < 2
		? 0
		: Math.round((Date.parse(trend[trend.length - 1].at) - Date.parse(trend[0].at)) / 86_400_000);

/** Nothing needs attention: "today" only when every feed is loaded and fresh, else scoped to the data we have (Story 4.7). */
export function nothingNeedsYou(posture: Posture): string {
	// A `no_database` gap stands in for the DB's `feed_missing` gap, so it scopes the claim too.
	const missing = posture.gaps.some(
		(gap) => gap.kind === 'feed_missing' || gap.kind === 'no_database'
	);
	const scoped = missing || staleCaveats(posture).length > 0;
	return scoped ? issues.nothingNeedsYouInData : issues.nothingNeedsYou;
}

/** The summary line once something is checked; before that, the Story 2.9 line stands. */
export function issuesLine(posture: Posture, counts: FindingCounts): string | undefined {
	if (posture.provenance.coverage.scanned === 0) return undefined;
	if (counts.needs_attention === 0) return nothingNeedsYou(posture);
	return issues.summary(counts.needs_attention, counts.statuses.untriaged);
}

/**
 * The summary line that Home and Findings share, with each stale feed's caveat (Story 4.7). Nothing is claimed until the
 * posture answers; with software checked, until the counts do (`waiting`), so the line is announced once.
 */
export function surfaceSummary(
	posture: Posture | undefined,
	counts: FindingCounts | undefined,
	waiting: boolean
): string | undefined {
	if (!posture) return undefined;
	if (!counts && waiting && posture.provenance.coverage.scanned > 0) return undefined;
	return withCaveats((counts && issuesLine(posture, counts)) ?? summaryLine(posture), posture);
}

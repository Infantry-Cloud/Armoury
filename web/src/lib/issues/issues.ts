// The findings call (`GET /api/v1/findings?needs_attention=true`) that Home and the sidebar badge share, the call for one issue and its order (Story 5.1), and their words.
import createClient from 'openapi-fetch';
import type { components, paths } from '$lib/api/schema';
import { apiError } from '$lib/envelope';
import { number } from '$lib/messages/home';
import { GROUP_WORDS, issues, type SeverityGroup } from '$lib/messages/issues';
import { staleCaveats, type Posture } from '$lib/posture/posture';

type Schemas = components['schemas'];
export type FindingGroup = Schemas['FindingGroup'];
export type FindingList = Schemas['FindingGroupList'];
export type FindingDetail = Schemas['FindingDetail'];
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

/** The selected issue: the one `?issue=` names, else the first row. */
export const selected = (rows: FindingGroup[], id: string | null): FindingGroup | undefined =>
	rows.find((row) => row.id === id) ?? rows[0];

/** The summary rows of Open issues: Licences, Negligible and Not rated yet only above 0. */
export function summaryRows(counts: FindingCounts): { group: SeverityGroup; count: number }[] {
	const hiddenAtZero: SeverityGroup[] = ['licence', 'negligible', 'unrated'];
	return (Object.keys(GROUP_WORDS) as SeverityGroup[])
		.map((group) => ({ group, count: counts.groups[group] }))
		.filter(({ group, count }) => count > 0 || !hiddenAtZero.includes(group));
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

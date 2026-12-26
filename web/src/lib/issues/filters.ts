// The filters of the Findings list (EXPERIENCE Findings, ARCH38): their URL grammar, the call and its query key, and the scope and empty sentences.
import createClient from 'openapi-fetch';
import type { components, paths } from '$lib/api/schema';
import { apiError } from '$lib/envelope';
import { REVIEW_STATUSES, type ReviewStatus } from '$lib/messages/catalogue';
import { GROUP_WORDS, issueList, issues, type SeverityGroup } from '$lib/messages/issues';
import { shownAt, type FindingGroup, type FindingList } from './issues';

type Schemas = components['schemas'];
export type FindingKind = Schemas['FindingKind'];
export type MatchingCounts = Schemas['MatchingCounts'];

/** The review statuses as the URL names them. */
const STATUSES = {
	'not-reviewed': 'untriaged',
	'not-impacted': 'not_affected',
	'fix-planned': 'fix_planned',
	mitigated: 'mitigated',
	'risk-accepted': 'accepted'
} as const satisfies Record<string, ReviewStatus>;
type Status = keyof typeof STATUSES;
export type Review = Status | 'needs-attention' | 'all';

/** The Review status menu, in its order (Q5). */
export const REVIEWS: readonly Review[] = [
	'needs-attention',
	...(Object.keys(STATUSES) as Status[]),
	'all'
];
const KINDS: Record<FindingKind, string> = {
	vulnerability: 'vulnerabilities',
	licence: 'licences'
};
const GROUPS = Object.keys(GROUP_WORDS) as SeverityGroup[];

export type Filters = {
	review: Review;
	kind?: FindingKind;
	group?: SeverityGroup;
	/** Trimmed; empty is no search. */
	q: string;
};

export const PAGE_SIZE = 25;
/** The longest search the API takes. */
export const MAX_SEARCH = 200;

const isStatus = (review: Review): review is Status => review in STATUSES;
const statusOf = (review: Review): ReviewStatus | undefined =>
	isStatus(review) ? STATUSES[review] : undefined;

/** A search the API can take: trimmed, at most 200 characters; a NUL is not text. */
export const cleanSearch = (text: string): string =>
	text.includes('\0') ? '' : [...text.trim()].slice(0, MAX_SEARCH).join('').trimEnd();

/** The filters the URL names; an unknown value is the default one. */
export function parseFilters(params: URLSearchParams): Filters {
	return {
		review: REVIEWS.find((review) => review === params.get('review')) ?? 'not-reviewed',
		kind: (Object.keys(KINDS) as FindingKind[]).find((kind) => KINDS[kind] === params.get('type')),
		group: GROUPS.find((group) => group === params.get('group')),
		q: cleanSearch(params.get('q') ?? '')
	};
}

/**
 * The query part of a Findings link ("?review=all&issue=…"); empty for the defaults alone.
 * `software` is the piece of software that the reader came from, for the review of `issue` (Story 5.8).
 */
export function issuesQuery(filters: Partial<Filters>, issue?: string, software?: string): string {
	const params = new URLSearchParams();
	if (filters.review && filters.review !== 'not-reviewed') params.set('review', filters.review);
	if (filters.kind) params.set('type', KINDS[filters.kind]);
	if (filters.q) params.set('q', filters.q);
	if (filters.group) params.set('group', filters.group);
	if (issue) params.set('issue', issue);
	if (issue && software) params.set('software', software);
	const query = params.toString();
	return query && `?${query}`;
}

/** One page of the list; the cursor is last, so `slice(0, -1)` names the list itself. */
export const issuesKey = (filters: Filters, cursor?: string) =>
	[
		'findings',
		'list',
		filters.review,
		filters.kind ?? null,
		filters.group ?? null,
		filters.q,
		cursor ?? null
	] as const;

export async function loadIssues(
	fetch: typeof globalThis.fetch,
	filters: Filters,
	cursor?: string
): Promise<FindingList> {
	const FINDINGS = '/api/v1/findings';
	const api = createClient<paths>({ fetch: (request) => fetch(request) });
	const { data, error, response } = await api.GET(FINDINGS, {
		params: {
			query: {
				limit: PAGE_SIZE,
				cursor,
				needs_attention: filters.review === 'needs-attention' ? true : undefined,
				status: statusOf(filters.review),
				kind: filters.kind,
				group: filters.group,
				q: filters.q || undefined
			}
		}
	});
	if (!data) throw apiError('GET', FINDINGS, error, response);
	return data;
}

/** An option of the Review status menu in words. */
export function reviewWords(review: Review): string {
	if (review === 'needs-attention') return issues.needsAttention;
	const status = statusOf(review);
	return status ? REVIEW_STATUSES[status] : issueList.allStatuses;
}

/** The count beside an option: Needs attention is always fleet-wide (UX-DR38), the others follow the type and the search. */
export function reviewCount(
	review: Review,
	filters: Filters,
	matching: MatchingCounts | undefined,
	needsAttention: number | undefined
): number | undefined {
	if (review === 'needs-attention') return needsAttention;
	const status = statusOf(review);
	return status ? matching?.statuses[status] : matching?.kinds[filters.kind ?? 'all'];
}

/** The active scope above the list: "312 issues · Not reviewed yet · High". */
export function scopeWords(total: number, filters: Filters): string {
	const parts = [reviewWords(filters.review)];
	// "0 issues" would say that licences were checked.
	if (total > 0 || !onlyLicences(filters)) parts.unshift(issueList.count(total));
	if (filters.kind) parts.push(issueList.types[filters.kind]);
	if (filters.group) parts.push(GROUP_WORDS[filters.group]);
	if (filters.q) parts.push(issueList.quoted(filters.q));
	return parts.join(' · ');
}

/** Whether the filters show only licences, which nothing checks before Epic 7. */
export const onlyLicences = (filters: Filters): boolean =>
	filters.kind === 'licence' || filters.group === 'licence';

/** The first sentence of an empty list; a zero for licences would claim a check that did not run. */
export function emptyWords(filters: Filters): string {
	if (onlyLicences(filters)) return issueList.licencesNotChecked;
	if (filters.q) return issueList.noMatch(filters.q);
	const what = issueList.what(filters.kind, filters.group);
	if (filters.review === 'needs-attention') return issueList.noneNeedAttention(what);
	if (filters.review === 'not-reviewed') return issueList.noneWaiting(what);
	const status = statusOf(filters.review);
	return status ? issueList.noneWithStatus(what, REVIEW_STATUSES[status]) : issueList.none(what);
}

export type GroupRows = {
	group: SeverityGroup;
	count: number;
	rows: FindingGroup[];
	/** The issues of the group that this page does not show; 0 while the group is open alone. */
	more: number;
};

/**
 * The groups in their order, each with its rows on this page; only the open one with `group`, none for an empty list.
 * `matching` has the rows that the last answer still lists: a row kept after its review (Story 5.4) always shows, but the counts leave it out.
 */
export function groupRows(
	rows: FindingGroup[],
	counts: MatchingCounts['groups'],
	open?: SeverityGroup,
	matching: readonly string[] = rows.map((row) => row.id)
): GroupRows[] {
	const empty = GROUPS.every((group) => counts[group] === 0);
	const shows = (group: SeverityGroup) => {
		const kept = rows.some((row) => row.group === group);
		if (open) return group === open && (kept || !empty);
		return kept || (!empty && shownAt(group, counts[group]));
	};
	return GROUPS.filter(shows).map((group) => {
		const shown = rows.filter((row) => row.group === group);
		const listed = shown.filter((row) => matching.includes(row.id)).length;
		return {
			group,
			count: counts[group],
			rows: shown,
			more: open ? 0 : Math.max(0, counts[group] - listed)
		};
	});
}

// The filters of Reports → Audit trail (Story 5.5): their URL grammar, the link to a filtered list or one entry, and the days as times.
import { resolve } from '$app/paths';
import { KIND_WORDS, type SubjectKind } from '$lib/messages/trail';

export type TrailFilters = {
	/** The recorded entry type. */
	type?: string;
	kind?: SubjectKind;
	/** One exact subject, which a link or "Show only this subject" chose; it takes the place of the kind. */
	subject?: string;
	/** The first and the last day, `YYYY-MM-DD` in the reader's time zone; both are in. */
	from?: string;
	to?: string;
};

/** The kinds of the Subject menu. A subject of no known kind shows in the list, but nobody looks for one. */
export const KINDS = (Object.keys(KIND_WORDS) as SubjectKind[]).filter((kind) => kind !== 'other');
const MAX_TYPE = 200;
const MAX_SUBJECT = 1024;
const DAY = /^((?:19[7-9]|2\d\d)\d)-(\d\d)-(\d\d)$/;
const ENTRY_ID = /^[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}$/i;

/** The start of `day` in the reader's time zone, `plus` days on; undefined for text that is no day. */
function startOf(day: string, plus = 0): Date | undefined {
	const parts = DAY.exec(day)?.slice(1).map(Number);
	if (!parts) return undefined;
	const [year, month, date] = parts;
	// "31 February" would become a day in March.
	if (new Date(year, month - 1, date).getDate() !== date || month < 1 || month > 12)
		return undefined;
	return new Date(year, month - 1, date + plus);
}

export const isDay = (text: string): boolean => startOf(text) !== undefined;

/** The filters as the API takes them: from the start of the first day to the end of the last. */
export const range = ({ from, to }: TrailFilters): { from?: string; to?: string } => ({
	from: startOf(from ?? '')?.toISOString(),
	to: startOf(to ?? '', 1)?.toISOString()
});

/** Text that the API can take, else no filter. */
const text = (value: string | null, max: number): string | undefined =>
	value && !value.includes('\0') && [...value].length <= max ? value : undefined;

/** The filters that the URL names; an unknown value is no filter. */
export function parseTrail(params: URLSearchParams): TrailFilters {
	const day = (name: string) => {
		const value = params.get(name);
		return value && isDay(value) ? value : undefined;
	};
	const subject = text(params.get('subject'), MAX_SUBJECT);
	const [from, to] = [day('from'), day('to')];
	return {
		type: text(params.get('type'), MAX_TYPE),
		kind: subject ? undefined : KINDS.find((kind) => kind === params.get('kind')),
		subject,
		from,
		// The API refuses an end before the start; the days compare as text.
		to: from && to && to < from ? undefined : to
	};
}

/** The entry that the URL names, when it is an ID. */
export const parseEntry = (params: URLSearchParams): string | null => {
	const id = params.get('entry');
	return id && ENTRY_ID.test(id) ? id : null;
};

/** The address of the list with `filters`, with `entry` open. */
export function trailHref(filters: TrailFilters, entry?: string): string {
	const params = new URLSearchParams();
	for (const name of ['type', 'kind', 'subject', 'from', 'to'] as const) {
		const value = filters[name];
		if (value) params.set(name, value);
	}
	if (entry) params.set('entry', entry);
	const query = params.toString();
	return `${resolve('/reports/audit-trail')}${query && `?${query}`}`;
}

export const isFiltered = (filters: TrailFilters): boolean => Object.values(filters).some(Boolean);

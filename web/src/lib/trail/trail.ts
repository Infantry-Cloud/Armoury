// The audit trail calls (list, one entry, verification), their query keys and an entry in plain words; Reports, Software and Findings share them (Story 5.5).
import createClient from 'openapi-fetch';
import type { components, paths } from '$lib/api/schema';
import { apiError } from '$lib/envelope';
import { ageWords } from '$lib/messages/home';
import { dayWords } from '$lib/messages/issues';
import { ENTRY_WORDS, KIND_WORDS, VERSION_TERMS, trail } from '$lib/messages/trail';
import { range, type TrailFilters } from './filters';

type Schemas = components['schemas'];
export type AuditEntry = Schemas['AuditEntry'];
export type AuditEntryList = Schemas['AuditEntryList'];
export type AuditEntryDetail = Schemas['AuditEntryDetail'];
export type Verification = Schemas['EvidenceVerification'];

const ENTRIES = '/api/v1/evidence/entries';
const ENTRY = '/api/v1/evidence/entries/{id}';
const VERIFICATION = '/api/v1/evidence/verification';

export const PAGE_SIZE = 25;
/** A verification reads the whole ledger, so its answer is reused this long. */
export const VERIFIED_FOR_MS = 5 * 60_000;

/** One page of the list; the cursor is last, so `slice(0, -1)` names the list itself. */
export const entriesKey = (filters: TrailFilters, cursor?: string) =>
	[
		'evidence',
		'entries',
		filters.type ?? null,
		filters.kind ?? null,
		filters.subject ?? null,
		filters.from ?? null,
		filters.to ?? null,
		cursor ?? null
	] as const;
export const entryKey = (id: string) => ['evidence', 'entry', id] as const;
export const verificationKey = ['evidence', 'verification'] as const;

const client = (fetch: typeof globalThis.fetch) =>
	createClient<paths>({ fetch: (request) => fetch(request) });

export async function loadEntries(
	fetch: typeof globalThis.fetch,
	filters: TrailFilters,
	cursor?: string
): Promise<AuditEntryList> {
	const { data, error, response } = await client(fetch).GET(ENTRIES, {
		params: {
			query: {
				limit: PAGE_SIZE,
				cursor,
				entry_type: filters.type,
				subject_kind: filters.kind,
				subject: filters.subject,
				...range(filters)
			}
		}
	});
	if (!data) throw apiError('GET', ENTRIES, error, response);
	return data;
}

export async function loadEntry(
	fetch: typeof globalThis.fetch,
	id: string
): Promise<AuditEntryDetail> {
	const { data, error, response } = await client(fetch).GET(ENTRY, { params: { path: { id } } });
	if (!data) throw apiError('GET', ENTRY, error, response);
	return data;
}

export async function loadVerification(fetch: typeof globalThis.fetch): Promise<Verification> {
	const { data, error, response } = await client(fetch).GET(VERIFICATION);
	if (!data) throw apiError('GET', VERIFICATION, error, response);
	return data;
}

/** "Only payments-api 3.4.1" for a decision about one piece of software; none for all places. */
export const onlyWords = ({ decision }: AuditEntry): string | undefined => {
	const software = decision?.software;
	return software && trail.only([software.name, software.version].filter(Boolean).join(' '));
};

/** A recorded type in plain words, else as it is recorded. */
export const typeWords = (type: string): string =>
	Object.hasOwn(ENTRY_WORDS, type) ? ENTRY_WORDS[type] : type;

/** The subject in words: its name, else its kind where the technical ID beside it would say no more. */
export const subjectWords = (entry: AuditEntry): string | undefined =>
	entry.subject_name ??
	(entry.subject_kind === 'signature_policy' ? KIND_WORDS.signature_policy : undefined);

/** "Checked for findings · payments-api 3.4.1". */
export const headline = (entry: AuditEntry): string =>
	[typeWords(entry.entry_type), subjectWords(entry)].filter(Boolean).join(' · ');

const DAY_AND_TIME = {
	day: 'numeric',
	month: 'short',
	year: 'numeric',
	hour: '2-digit',
	minute: '2-digit'
} as const;

/** "24 Dec 2026, 08:31", in the reader's time zone, as the From and To days are. */
export const timeWords = (at: string, timeZone?: string): string =>
	new Intl.DateTimeFormat('en-GB', { ...DAY_AND_TIME, timeZone }).format(new Date(at));

/** "24 Dec 2026, 08:31 UTC": with its zone, where a reader copies the time or compares it. */
export const zonedTimeWords = (at: string, timeZone?: string): string =>
	new Intl.DateTimeFormat('en-GB', { ...DAY_AND_TIME, timeZone, timeZoneName: 'short' }).format(
		new Date(at)
	);

/** "5 min ago" */
export const agoWords = (at: string | number, now: number): string =>
	ageWords(Math.max(0, (now - new Date(at).getTime()) / 1_000));

/** "v6.1.10 (5 Dec)": the DB schema version and its build day, from `v6.1.10_2026-12-05T06:20:24Z`. */
export function dbWords(version: string): string {
	const [schema, built] = version.split('_');
	return built && !Number.isNaN(Date.parse(built)) ? `${schema} (${dayWords(built)})` : version;
}

/** "Grype 0.122.1 · Grype DB v6.1.10 (5 Dec)": the tool and feed versions of an entry; empty for none. */
export function versionWords(entry: AuditEntry): string {
	const versions: Record<string, string> = { ...entry.tool_versions };
	// `enrichment.kev.activated` names its feed.
	if (entry.feed_version) versions[entry.entry_type.split('.')[1]] = entry.feed_version;
	const terms = Object.keys(VERSION_TERMS);
	const place = (name: string) => (terms.includes(name) ? terms.indexOf(name) : terms.length);
	return Object.entries(versions)
		.sort(([left], [right]) => place(left) - place(right) || left.localeCompare(right))
		.map(([name, version]) =>
			[
				Object.hasOwn(VERSION_TERMS, name) ? VERSION_TERMS[name] : name,
				name === 'grype_db' ? dbWords(version) : version
			].join(' ')
		)
		.join(' · ');
}

/** Line 2 of a row in Reports: "armoury · 24 Dec 2026, 08:31 · Grype 0.122.1". */
export const factLine = (entry: AuditEntry, timeZone?: string): string =>
	[entry.actor, timeWords(entry.recorded_at, timeZone), versionWords(entry)]
		.filter(Boolean)
		.join(' · ');

/** What a correction says on both of its rows; an entry in the middle of a chain says both. */
export const linkWords = (entry: AuditEntry): string[] => [
	...(entry.superseded_by.length > 0 ? [trail.replaced] : []),
	...(entry.supersedes ? [trail.replaces] : [])
];

/** The offline check of a checkpoint with cosign, for the two objects as they are named in the object store. */
export function offlineCommand(objectKey: string): { folder: string; command: string } {
	const at = objectKey.lastIndexOf('/') + 1;
	const file = objectKey.slice(at);
	return {
		folder: objectKey.slice(0, at),
		command: [
			'cosign verify-blob --key signing.pub \\',
			`  --bundle '${file}.sigstore.json' \\`,
			'  --insecure-ignore-tlog=true \\',
			`  '${file}'`
		].join('\n')
	};
}

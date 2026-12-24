// The Software calls (list, detail, its issues, packages and audit trail, Check again, Try again), their query keys and the words of a row and the detail.
import createClient from 'openapi-fetch';
import type { components, paths } from '$lib/api/schema';
import { permits } from '$lib/command/registry';
import { ApiError, apiError } from '$lib/envelope';
import { dayWords } from '$lib/messages/issues';
import { ageWords, shortDuration } from '$lib/messages/home';
import { STATE_WORDS, STEP_WORDS, entries, software } from '$lib/messages/software';
import { clock, deploymentWords, type Line } from './deployment';

type Schemas = components['schemas'];
export type Artifact = Schemas['Artifact'];
export type ArtifactList = Schemas['ArtifactList'];
export type ArtifactDetail = Schemas['ArtifactDetail'];
export type PackageList = Schemas['ArtifactPackageList'];
export type AuditEntry = Schemas['AuditEntry'];
export type AuditEntryList = Schemas['AuditEntryList'];
export type FindingList = Schemas['FindingGroupList'];
export type Connection = Schemas['Connection'];
type Role = Schemas['Role'];

const LIST = '/api/v1/artifacts';
const ONE = '/api/v1/artifacts/{id}';
const PACKAGES = '/api/v1/artifacts/{id}/packages';
const TRAIL = '/api/v1/artifacts/{id}/audit-trail';
const CHECKS = '/api/v1/artifacts/{id}/checks';
const FINDINGS = '/api/v1/findings';
const CONNECTIONS = '/api/v1/connections';
const RETRIES = '/api/v1/connections/{id}/retries';

/** Every list shows 25 rows a page (EXPERIENCE pager). */
export const PAGE_SIZE = 25;
/** Overview shows the first issues and the newest audit-trail entries. */
export const OVERVIEW_ISSUES = 5;
export const OVERVIEW_ENTRIES = 3;

export type Tab = 'overview' | 'issues' | 'packages' | 'audit-trail';
export const TABS: readonly Tab[] = ['overview', 'issues', 'packages', 'audit-trail'];

/** The tab `?tab=` names; Overview for none or an unknown one. */
export const tabOf = (value: string | null): Tab => TABS.find((tab) => tab === value) ?? 'overview';

export const artifactsKey = (cursor?: string) => ['artifacts', cursor ?? null] as const;
export const artifactKey = (id: string) => ['artifact', id] as const;
export const artifactPartKey = (id: string, part: string, cursor?: string) =>
	['artifact', id, part, cursor ?? null] as const;
/** The connections the error band reads; Settings → Connections keeps its own pages. */
export const bandConnectionsKey = ['connections', 'band'] as const;

const client = (fetch: typeof globalThis.fetch) =>
	createClient<paths>({ fetch: (request) => fetch(request) });

export async function loadArtifacts(
	fetch: typeof globalThis.fetch,
	cursor?: string
): Promise<ArtifactList> {
	const { data, error, response } = await client(fetch).GET(LIST, {
		params: { query: { limit: PAGE_SIZE, ...(cursor ? { cursor } : {}) } }
	});
	if (!data) throw apiError('GET', LIST, error, response);
	return data;
}

export async function loadArtifact(
	fetch: typeof globalThis.fetch,
	id: string
): Promise<ArtifactDetail> {
	const { data, error, response } = await client(fetch).GET(ONE, { params: { path: { id } } });
	if (!data) throw apiError('GET', ONE, error, response);
	return data;
}

export async function loadPackages(
	fetch: typeof globalThis.fetch,
	id: string,
	cursor?: string
): Promise<PackageList> {
	const { data, error, response } = await client(fetch).GET(PACKAGES, {
		params: { path: { id }, query: { limit: PAGE_SIZE, ...(cursor ? { cursor } : {}) } }
	});
	if (!data) throw apiError('GET', PACKAGES, error, response);
	return data;
}

export async function loadAuditTrail(
	fetch: typeof globalThis.fetch,
	id: string,
	limit: number,
	cursor?: string
): Promise<AuditEntryList> {
	const { data, error, response } = await client(fetch).GET(TRAIL, {
		params: { path: { id }, query: { limit, ...(cursor ? { cursor } : {}) } }
	});
	if (!data) throw apiError('GET', TRAIL, error, response);
	return data;
}

/** The issues with a place on this software, in the issues order. */
export async function loadArtifactIssues(
	fetch: typeof globalThis.fetch,
	id: string,
	limit: number,
	cursor?: string
): Promise<FindingList> {
	const { data, error, response } = await client(fetch).GET(FINDINGS, {
		params: { query: { artifact_id: id, limit, ...(cursor ? { cursor } : {}) } }
	});
	if (!data) throw apiError('GET', FINDINGS, error, response);
	return data;
}

// ponytail: the band reads the first 100 connections; an install with more pages through Settings.
export async function loadBandConnections(fetch: typeof globalThis.fetch): Promise<Connection[]> {
	const { data, error, response } = await client(fetch).GET(CONNECTIONS, {
		params: { query: { limit: 100 } }
	});
	if (!data) throw apiError('GET', CONNECTIONS, error, response);
	return data.items;
}

export async function checkArtifact(id: string): Promise<void> {
	const { error, response } = await client(globalThis.fetch).POST(CHECKS, {
		params: { path: { id } }
	});
	if (!response.ok) throw apiError('POST', CHECKS, error, response);
}

export async function retryConnection(id: string): Promise<void> {
	const { error, response } = await client(globalThis.fetch).POST(RETRIES, {
		params: { path: { id } }
	});
	if (!response.ok) throw apiError('POST', RETRIES, error, response);
}

/** Check again and the band's Try again need analyst or admin (O4); below that they are absent. */
export const canCheck = (role: Role | undefined): boolean => permits(role, 'analyst');

/** The software the detail shows: the one `?software=` names, on this page or not, unless it is `gone` (404); else the first row. */
export const selectedId = (
	rows: Artifact[],
	wanted: string | null,
	gone: string | null
): string | undefined => (wanted && wanted !== gone ? wanted : rows[0]?.id);

export const isNotFound = (error: unknown): boolean =>
	error instanceof ApiError && error.status === 404;

/** True while a write for `id` is in flight: a second click must not append a second ledger entry. */
export const pendingFor = (
	mutation: { isPending: boolean; variables?: string },
	id: string
): boolean => mutation.isPending && mutation.variables === id;

/** The list and the detail poll while a step shows (Check again and the Checking band). */
export const stepping = (rows: { step?: Artifact['step'] }[]): boolean =>
	rows.some((row) => row.step !== undefined);

/** Line 2 of a row: its step, else the amber "As of" of a failing connection or a quiet cluster, else where it runs, else the source host. */

export function secondLine(
	row: Artifact,
	failing: Connection[],
	timeZone?: string,
	now: number = Date.now()
): Line {
	if (row.step) return { text: STEP_WORDS[row.step], asOf: false };
	const down = failing.find((connection) => connection.id === row.source.connection_id);
	if (down) {
		const at = down.last_success_at;
		return {
			text: at
				? software.asOf(clock(at, timeZone), row.source.host)
				: software.asOf(software.never, row.source.host),
			asOf: true
		};
	}
	if (row.deployment) {
		const where = deploymentWords(row.deployment, now);
		const quiet = row.deployment.copies > 0 ? row.deployment.as_of : undefined;
		return quiet
			? { text: software.asOf(clock(quiet, timeZone), where), asOf: true }
			: { text: where, asOf: false };
	}
	return { text: row.source.host, asOf: false };
}

/** The right column: the issue count of checked software (no packages is a gap), else its state in words. */
export function rightColumn(row: Pick<Artifact, 'state' | 'issues' | 'package_count'>): string {
	if (row.state !== 'checked') return STATE_WORDS[row.state];
	if (row.package_count === 0) return software.noPackages;
	return software.issues(row.issues ?? 0);
}

/** A row's title: the name and its version. */
export const title = (row: Pick<Artifact, 'name' | 'version'>): string =>
	row.version ? `${row.name} ${row.version}` : row.name;

/** "Registry · ghcr.io", "Package feed · npm". */
export const sourceWords = (source: Artifact['source']): string =>
	source.kind === 'registry'
		? `${software.registry} · ${source.host}`
		: `${software.packageFeed} · ${source.kind}`;

/** Seconds from `at` to `now`, never below 0. */
const since = (at: string, now: number) => Math.max(0, (now - Date.parse(at)) / 1_000);

/** "8 days ago", or Unknown. */
export const builtWords = (at: string | undefined, now: number): string =>
	at ? ageWords(since(at, now)) : software.unknown;

/** "v6.1.10 (5 Dec)": the DB schema version and its build day, from `v6.1.10_2026-12-05T06:20:24Z`. */
export function dbWords(version: string): string {
	const [schema, built] = version.split('_');
	return built && !Number.isNaN(Date.parse(built)) ? `${schema} (${dayWords(built)})` : version;
}

const withV = (value: string) => (value.startsWith('v') ? value : `v${value}`);

/** "How we know: Syft v1.57.2 · Grype DB v6.1.10 (5 Dec) · checked 5 min ago", when both are
 * known; the age is the Grype source's time, which a re-evaluation run advances (Story 4.2). */
export function howWeKnow(detail: ArtifactDetail, now: number): string | undefined {
	const source = (name: string) => detail.provenance.sources.find((item) => item.name === name);
	const syft = source('syft')?.version;
	const db = source('grype_db')?.version;
	const checkedAt = source('grype')?.at;
	const checked = checkedAt ? ageWords(since(checkedAt, now)) : undefined;
	return syft && db ? software.howWeKnow(withV(syft), dbWords(db), checked) : undefined;
}

/** What the Findings cell says instead of rows: the failure and its retry, a gap, or nothing. */
export function issuesGap(detail: ArtifactDetail, now: number): string | undefined {
	if (detail.failure) {
		const failure = detail.failure;
		const what = failure.stage === 'sbom' ? software.failedSbom : software.failedScan;
		const retry =
			failure.attempt && failure.next_attempt_at
				? software.retrying(failure.attempt, inWords(failure.next_attempt_at, now))
				: software.retryingSoon;
		return `${what} ${failure.reason}. ${retry}`;
	}
	if (detail.package_count === 0) return software.zeroPackages;
	if (detail.state === 'waiting') return software.waitingSentence;
	if (detail.state === 'unsupported') return software.unsupportedSentence;
	if (detail.state === 'no_database') return software.noDatabaseSentence;
	return undefined;
}

/** "in 12 min", or "now" once it is due. */
function inWords(at: string, now: number): string {
	const seconds = (Date.parse(at) - now) / 1_000;
	return seconds < 60 ? software.retryNow : software.retryIn(shortDuration(seconds));
}

/** The recorded entry types in plain words; another type shows as it is recorded. */
const ENTRY_WORDS: Record<string, string> = {
	'sbom.generated': entries.sbomGenerated,
	'scan.completed': entries.scanCompleted,
	'scan.reevaluated': entries.scanReevaluated,
	'scan.osv_evaluated': entries.osvEvaluated,
	'artifact.check_requested': entries.checkRequested,
	'artifact.signature_checked': entries.signatureChecked
};

/** A trail entry in plain words: its type, then who and when. */
export const entryWords = (entry: AuditEntry): string =>
	ENTRY_WORDS[entry.entry_type] ?? entry.entry_type;

export const entryLine = (entry: AuditEntry, now: number): string =>
	software.trailLine(entry.actor, ageWords(since(entry.recorded_at, now)));

/** The connections whose enumeration is failing, for the band and the amber rows. */
export const failingConnections = (connections: Connection[] | undefined): Connection[] =>
	(connections ?? []).filter((connection) => connection.status === 'failing');

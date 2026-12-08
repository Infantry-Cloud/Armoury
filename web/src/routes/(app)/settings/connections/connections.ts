// Settings → Connections: the registry and feed connection calls, the 422 test result, the feed URL default, and the status rows in words.
import createClient from 'openapi-fetch';
import type { components, paths } from '$lib/api/schema';
import { ApiError, apiError } from '$lib/envelope';
import {
	CONNECTION_FAILURES,
	CONNECTION_STATUSES,
	connections as words,
	softwareFound,
	useModeInstead,
	versionsFound
} from '$lib/messages/catalogue';

type Schemas = components['schemas'];
export type Connection = Schemas['Connection'];
export type ConnectionInput = Schemas['ConnectionInput'];
export type ConnectionKind = Schemas['ConnectionKind'];
export type TestResult = Schemas['ConnectionTestResult'];
export type ConnectionList = Schemas['ConnectionList'];
export type Role = Schemas['Role'];

const LIST = '/api/v1/connections';
const TEST = '/api/v1/connections/test';
const ONE = '/api/v1/connections/{id}';
const INSTANCE = '/api/v1/instance';
/** How often the list refreshes while a connection waits for, or retries, its enumeration. */
export const REFRESH_MS = 10_000;

/** Every connections entry: a page of this panel, and Software's error band. */
export const connectionsKey = ['connections'] as const;
export const connectionsPageKey = (cursor?: string) =>
	['connections', 'page', cursor ?? null] as const;
/** The panel lists 25 connections a page with the shared pager (DW-85). */
export const CONNECTIONS_PAGE = 25;
export const instanceKey = ['instance'] as const;

/** The public endpoints a new feed starts with; air-gapped mode has none (NFR4). */
const PUBLIC_FEEDS: Record<Exclude<ConnectionKind, 'registry'>, string> = {
	npm: 'https://registry.npmjs.org',
	pypi: 'https://pypi.org/simple',
	maven: 'https://repo1.maven.org/maven2',
	cargo: 'https://index.crates.io',
	go: 'https://proxy.golang.org'
};

/** Whether this instance is air-gapped (`GET /api/v1/instance`). */
export async function loadAirGapped(fetch: typeof globalThis.fetch): Promise<boolean> {
	const { data, error, response } = await client(fetch).GET(INSTANCE);
	if (!data) throw apiError('GET', INSTANCE, error, response);
	return data.air_gapped;
}

/** The URL a new connection of `kind` starts with: a public feed only when the instance is known
 * not to be air-gapped, else empty, so nothing reaches the internet implicitly. */
export const defaultUrl = (kind: ConnectionKind, airGapped: boolean | undefined): string =>
	kind === 'registry' || airGapped !== false ? '' : PUBLIC_FEEDS[kind];

/** The URL after a kind change: a default replaces only an empty URL or another kind's default. */
export function urlForKind(current: string, kind: ConnectionKind, airGapped: boolean | undefined) {
	const untouched = current.trim() === '' || Object.values(PUBLIC_FEEDS).includes(current.trim());
	return untouched ? defaultUrl(kind, airGapped) : current;
}

/** A package feed takes no credentials or a user name and password, and a package list. */
export const isFeed = (kind: ConnectionKind | undefined): boolean =>
	kind !== undefined && kind !== 'registry';

/** What the connection form holds: the list is one entry per line, credentials as typed. */
export type FormFields = {
	kind: ConnectionKind;
	url: string;
	authType: ConnectionInput['auth_type'];
	mode: ConnectionInput['discovery_mode'];
	repositories: string;
	username: string;
	password: string;
	accessKeyId: string;
	secretAccessKey: string;
	serviceAccountKey: string;
};

/** The request body of the form; empty credential fields are left out, so an edit keeps the stored ones. */
export function connectionBody(form: FormFields): ConnectionInput {
	const fields: Record<string, string> = {
		username: form.username,
		password: form.password,
		access_key_id: form.accessKeyId,
		secret_access_key: form.secretAccessKey,
		service_account_key: form.serviceAccountKey
	};
	const credentials = Object.fromEntries(
		Object.entries(fields).filter(([, value]) => value.trim() !== '')
	);
	const listed = form.repositories
		.split('\n')
		.map((line) => line.trim())
		.filter((line) => line !== '');
	const feed = isFeed(form.kind);
	const listMode = feed || form.mode === 'repository_list';
	return {
		kind: form.kind,
		url: form.url.trim(),
		auth_type: form.authType,
		discovery_mode: feed ? 'repository_list' : form.mode,
		...(listMode ? { repositories: listed } : {}),
		...(Object.keys(credentials).length > 0 ? { credentials } : {})
	};
}

/** A kind change: its default URL (none unless the instance is known not air-gapped) and a sign-in it allows. */
export function changedKind(
	next: ConnectionKind,
	url: string,
	authType: ConnectionInput['auth_type'],
	airGapped: boolean | undefined
): { url: string; authType: ConnectionInput['auth_type'] } {
	const allowed = !isFeed(next) || authType === 'anonymous' ? authType : 'basic';
	return { url: urlForKind(url, next, airGapped), authType: allowed };
}

/** A save that the registry test refused: the result says why. */
export class TestFailed extends Error {
	constructor(readonly result: TestResult) {
		super(words.saveFailed);
		this.name = 'TestFailed';
	}
}

const client = (fetch: typeof globalThis.fetch) =>
	createClient<paths>({ fetch: (request) => fetch(request) });

export async function loadConnections(
	fetch: typeof globalThis.fetch,
	cursor?: string
): Promise<ConnectionList> {
	const { data, error, response } = await client(fetch).GET(LIST, {
		params: { query: { limit: CONNECTIONS_PAGE, ...(cursor ? { cursor } : {}) } }
	});
	if (!data) throw apiError('GET', LIST, error, response);
	return data;
}

export async function testConnection(
	input: ConnectionInput,
	connectionId?: string
): Promise<TestResult> {
	const { data, error, response } = await client(globalThis.fetch).POST(TEST, {
		params: { query: connectionId ? { connection_id: connectionId } : {} },
		body: input
	});
	if (!data) throw apiError('POST', TEST, error, response);
	return data;
}

/** The test result in a 422 envelope (`error.details.test`). */
export function failedTest(error: unknown): TestResult | undefined {
	if (typeof error !== 'object' || error === null) return undefined;
	const test = (error as { error?: { details?: { test?: unknown } } }).error?.details?.test;
	if (typeof test !== 'object' || test === null || !('ok' in test)) return undefined;
	return test as TestResult;
}

/** Creates (no `id`) or replaces a connection; a refused test throws `TestFailed`. */
export async function saveConnection(input: ConnectionInput, id?: string): Promise<Connection> {
	const api = client(globalThis.fetch);
	const { data, error, response } = id
		? await api.PUT(ONE, { params: { path: { id } }, body: input })
		: await api.POST(LIST, { body: input });
	if (data) return data;
	const result = response.status === 422 ? failedTest(error) : undefined;
	if (result) throw new TestFailed(result);
	throw apiError(id ? 'PUT' : 'POST', id ? ONE : LIST, error, response);
}

export async function deleteConnection(id: string): Promise<void> {
	const { error, response } = await client(globalThis.fetch).DELETE(ONE, {
		params: { path: { id } }
	});
	if (!response.ok) throw apiError('DELETE', ONE, error, response);
}

/** The list refreshes while any connection is pending or failing, so its retry shows. */
export const refreshInterval = (list: Connection[] | undefined): number | false =>
	list?.some((item) => item.status !== 'ok') ? REFRESH_MS : false;

/** The words of a test result: passed, or the failure code's meaning (and the mode to use). */
export function testWords(result: TestResult): string {
	if (result.ok) return words.testPassed;
	if (result.code === 'no_catalog' && result.suggested_mode) {
		return useModeInstead(result.suggested_mode);
	}
	return result.code ? CONNECTION_FAILURES[result.code] : words.saveFailed;
}

/** The registry's own words under a failed test, for the person who fixes it (TLS, DNS, a body). */
export const testDetail = (result: TestResult): string | undefined =>
	result.ok ? undefined : result.message || undefined;

/** The words of a failed save: the test result, or the envelope message. */
export function saveError(error: unknown): string {
	if (error instanceof TestFailed) return testWords(error.result);
	return error instanceof ApiError ? error.message : words.saveFailed;
}

/** The registry's own words under a failed save's test result. */
export const saveDetail = (error: unknown): string | undefined =>
	error instanceof TestFailed ? testDetail(error.result) : undefined;

const when = (iso: string | undefined, timeZone?: string): string =>
	iso
		? new Intl.DateTimeFormat('en-GB', {
				dateStyle: 'medium',
				timeStyle: 'short',
				timeZone
			}).format(new Date(iso))
		: words.never;

/** A row's term and value, and the server's own words under the value when it has them. */
export type StatusRow = [term: string, value: string, detail?: string];

/** The status of one connection as rows: status, the last error, last success, next retry, software or versions found. */
export function statusRows(
	connection: Connection,
	timeZone?: string,
	now: number = Date.now()
): StatusRow[] {
	const rows: StatusRow[] = [[words.status, CONNECTION_STATUSES[connection.status]]];
	const error = connection.last_error;
	if (error) {
		rows.push([words.lastError, CONNECTION_FAILURES[error.code], error.message || undefined]);
	}
	rows.push([words.lastSuccess, when(connection.last_success_at, timeZone)]);
	if (connection.next_retry_at) {
		// A retry time that has passed means the job is due or running now.
		const due = Date.parse(connection.next_retry_at) <= now;
		rows.push([
			words.nextRetry,
			due ? words.retryingNow : when(connection.next_retry_at, timeZone)
		]);
	}
	rows.push(
		isFeed(connection.kind)
			? [words.versionsFound, versionsFound(connection.images_found)]
			: [words.softwareFound, softwareFound(connection.images_found)]
	);
	return rows;
}

/** Only an admin adds, edits and deletes connections; other roles see the status read-only. */
export const canManage = (role: Role | undefined): boolean => role === 'admin';

// Settings → Connections: the registry connection calls, the 422 test result, and the status rows in words.
import createClient from 'openapi-fetch';
import type { components, paths } from '$lib/api/schema';
import { ApiError, apiError } from '$lib/envelope';
import {
	CONNECTION_FAILURES,
	CONNECTION_STATUSES,
	connections as words,
	imagesFound,
	useModeInstead
} from '$lib/messages/catalogue';

type Schemas = components['schemas'];
export type Connection = Schemas['Connection'];
export type ConnectionInput = Schemas['ConnectionInput'];
export type TestResult = Schemas['ConnectionTestResult'];
export type Role = Schemas['Role'];

const LIST = '/api/v1/connections';
const TEST = '/api/v1/connections/test';
const ONE = '/api/v1/connections/{id}';
/** How often the list refreshes while a connection waits for, or retries, its enumeration. */
export const REFRESH_MS = 10_000;

export const connectionsKey = ['connections'] as const;

/** A save that the registry test refused: the result says why. */
export class TestFailed extends Error {
	constructor(readonly result: TestResult) {
		super(words.saveFailed);
		this.name = 'TestFailed';
	}
}

const client = (fetch: typeof globalThis.fetch) =>
	createClient<paths>({ fetch: (request) => fetch(request) });

// ponytail: the first 100 connections only; the pager arrives when an install has more.
export async function loadConnections(fetch: typeof globalThis.fetch): Promise<Connection[]> {
	const { data, error, response } = await client(fetch).GET(LIST, {
		params: { query: { limit: 100 } }
	});
	if (!data) throw apiError('GET', LIST, error, response);
	return data.items;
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

/** The status of one connection as rows: status, the last error, last success, next retry, images found. */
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
	rows.push([words.imagesFound, imagesFound(connection.images_found)]);
	return rows;
}

/** Only an admin adds, edits and deletes connections; other roles see the status read-only. */
export const canManage = (role: Role | undefined): boolean => role === 'admin';

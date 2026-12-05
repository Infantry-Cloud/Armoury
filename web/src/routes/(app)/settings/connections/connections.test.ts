// Story 2.2 (AC 4, AC 5): a connection's status in words, the 422 test result, the refresh while it retries, and the admin-only actions.
import { QueryClient } from '@tanstack/svelte-query';
import type { Component } from 'svelte';
import { render } from 'svelte/server';
import { expect, test } from 'vitest';
import type { User } from '$lib/auth/session';
import Harness from '../../query-harness.svelte';
import Page from './+page.svelte';
import {
	REFRESH_MS,
	TestFailed,
	canManage,
	connectionsKey,
	failedTest,
	refreshInterval,
	saveDetail,
	saveError,
	statusRows,
	testDetail,
	testWords,
	type Connection
} from './connections';

const failing: Connection = {
	id: '01930000-0000-7000-8000-000000000001',
	url: 'https://registry.example',
	auth_type: 'basic',
	discovery_mode: 'catalog',
	repositories: [],
	status: 'failing',
	last_success_at: '2026-12-05T09:30:00Z',
	last_error: { code: 'unreachable', message: 'connection refused', at: '2026-12-05T10:00:00Z' },
	next_retry_at: '2026-12-05T10:01:00Z',
	images_found: 12,
	created_at: '2026-12-04T08:00:00Z'
};

const BEFORE_RETRY = Date.parse('2026-12-05T10:00:30Z');

test('status shows the error, last success and next retry, with the server message', () => {
	expect(statusRows(failing, 'UTC', BEFORE_RETRY)).toEqual([
		['Status', 'Failing, retrying on its own'],
		[
			'Last error',
			'Armoury cannot reach the registry. Check the URL, and in air-gapped mode that the egress policy admits it.',
			'connection refused'
		],
		['Last success', '5 Dec 2026, 09:30'],
		['Next retry', '5 Dec 2026, 10:01'],
		['Images found', '12 images']
	]);
	const due = statusRows(failing, 'UTC', Date.parse('2026-12-05T10:05:00Z'));
	expect(due).toContainEqual(['Next retry', 'Retrying now']);
	const waiting: Connection = { ...failing, status: 'pending', images_found: 1 };
	delete waiting.last_error;
	delete waiting.last_success_at;
	delete waiting.next_retry_at;
	expect(statusRows(waiting, 'UTC')).toEqual([
		['Status', 'Waiting for its first check'],
		['Last success', 'Never'],
		['Images found', '1 image']
	]);
});

test('the list refreshes every 10 s while a connection waits or retries, and stops when all are connected', () => {
	expect(refreshInterval([failing])).toBe(REFRESH_MS);
	expect(refreshInterval([{ ...failing, status: 'pending' }])).toBe(REFRESH_MS);
	expect(refreshInterval([{ ...failing, status: 'ok' }])).toBe(false);
	expect(refreshInterval(undefined)).toBe(false);
});

test('a refused test names its cause, and no catalogue names the mode to use', () => {
	const envelope = {
		error: {
			code: 'connection_test_failed',
			message: 'The connection test failed, so nothing was saved.',
			details: {
				test: { ok: false, catalog: false, code: 'no_catalog', suggested_mode: 'provider' }
			}
		}
	};
	const result = failedTest(envelope);
	expect(result?.code).toBe('no_catalog');
	expect(saveError(new TestFailed(result!))).toBe(
		'The registry does not list its repositories. Choose Provider API (Amazon ECR, Google Cloud, Docker Hub) instead.'
	);
	expect(testWords({ ok: false, catalog: true, code: 'unauthorized' })).toContain(
		'refused the credentials'
	);
	expect(testWords({ ok: true, catalog: true })).toBe('The test passed.');
	const tls = {
		ok: false,
		catalog: false,
		code: 'unreachable',
		message: 'invalid peer certificate'
	} as const;
	expect(testDetail(tls)).toBe('invalid peer certificate');
	expect(saveDetail(new TestFailed(tls))).toBe('invalid peer certificate');
	expect(testDetail({ ok: true, catalog: true, message: 'x' })).toBeUndefined();
	expect(saveDetail(new Error('x'))).toBeUndefined();
	expect(failedTest({ error: { code: 'invalid_request', message: 'x' } })).toBeUndefined();
});

/** The page's buttons and links for `user`, with one connection in the cache. */
function controls(user: User): string[] {
	const client = new QueryClient();
	client.setQueryData(connectionsKey, [failing]);
	const { body } = render(Harness, {
		props: { client, page: Page as unknown as Component<{ data: unknown }>, data: { user } }
	});
	return [...body.matchAll(/<(button|a)\b[^>]*>([\s\S]*?)<\/\1>/g)].map(([, , inner]) =>
		withoutTags(inner)
	);
}
// NOTE: split on tags, not a regex replace: CodeQL flags that as incomplete HTML sanitisation.
const withoutTags = (html: string) =>
	html
		.split('<')
		.map((part, index) => (index === 0 ? part : part.slice(part.indexOf('>') + 1)))
		.join('')
		.trim();

test('analysts and auditors see no add, edit or delete control', () => {
	for (const role of ['auditor', 'analyst'] as const) {
		expect(controls({ username: 'ada', role })).toEqual([]);
		expect(canManage(role)).toBe(false);
	}
	expect(controls({ username: 'ada', role: 'admin' })).toEqual([
		'Add a registry',
		'Edit',
		'Delete'
	]);
});

test('a status row shows the server message in a details line', () => {
	const client = new QueryClient();
	client.setQueryData(connectionsKey, [failing]);
	const { body } = render(Harness, {
		props: {
			client,
			page: Page as unknown as Component<{ data: unknown }>,
			data: { user: { username: 'ada', role: 'auditor' } }
		}
	});
	expect(body).toMatch(/<span[^>]*font-mono[^>]*text-text-3[^>]*>connection refused<\/span>/);
});

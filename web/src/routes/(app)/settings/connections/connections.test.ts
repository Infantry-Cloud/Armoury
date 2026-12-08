// Stories 2.2 and 2.6: a connection's status in words, the 422 test result, the refresh while it retries, the admin-only actions, and no default feed URL in air-gapped mode.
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
	changedKind,
	connectionBody,
	connectionsPageKey,
	defaultUrl,
	failedTest,
	refreshInterval,
	saveDetail,
	saveError,
	statusRows,
	testDetail,
	testWords,
	urlForKind,
	type Connection,
	type FormFields
} from './connections';

const failing: Connection = {
	id: '01930000-0000-7000-8000-000000000001',
	kind: 'registry',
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
			'Armoury cannot reach the registry or feed. Check the URL, and in air-gapped mode that the egress policy admits it.',
			'connection refused'
		],
		['Last success', '5 Dec 2026, 09:30'],
		['Next retry', '5 Dec 2026, 10:01'],
		['Software found', '12 pieces of software']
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
		['Software found', '1 piece of software']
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
		'The registry does not list its repositories, or the feed cannot search a scope or list a group. Choose Provider API (Amazon ECR, Google Cloud, Docker Hub) instead.'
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
	client.setQueryData(connectionsPageKey(), { items: [failing], page: { total: 1 } });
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
	// Story 3.1: the cluster section adds its own control (clusters.test.ts covers its rows).
	expect(controls({ username: 'ada', role: 'admin' })).toEqual([
		'Add a connection',
		'Edit',
		'Delete',
		'Add a cluster'
	]);
});

test('a status row shows the server message in a details line', () => {
	const client = new QueryClient();
	client.setQueryData(connectionsPageKey(), { items: [failing], page: { total: 1 } });
	const { body } = render(Harness, {
		props: {
			client,
			page: Page as unknown as Component<{ data: unknown }>,
			data: { user: { username: 'ada', role: 'auditor' } }
		}
	});
	expect(body).toMatch(/<span[^>]*font-mono[^>]*text-text-3[^>]*>connection refused<\/span>/);
});

test('a feed counts versions, not images', () => {
	const feed: Connection = { ...failing, kind: 'npm', status: 'ok', images_found: 2 };
	expect(statusRows(feed, 'UTC')).toContainEqual(['Versions found', '2 versions']);
	expect(statusRows({ ...feed, images_found: 1 }, 'UTC')).toContainEqual([
		'Versions found',
		'1 version'
	]);
});

test('the feed URL has no default in air-gapped mode', () => {
	expect(defaultUrl('npm', false)).toBe('https://registry.npmjs.org');
	expect(defaultUrl('pypi', false)).toBe('https://pypi.org/simple');
	expect(defaultUrl('maven', false)).toBe('https://repo1.maven.org/maven2');
	expect(defaultUrl('cargo', false)).toBe('https://index.crates.io');
	expect(defaultUrl('go', false)).toBe('https://proxy.golang.org');
	for (const airGapped of [true, undefined]) {
		for (const kind of ['npm', 'pypi', 'maven', 'cargo', 'go'] as const) {
			expect(defaultUrl(kind, airGapped)).toBe('');
		}
	}
	expect(defaultUrl('registry', false)).toBe('');
	// A kind change replaces only an empty URL or another kind's default.
	expect(urlForKind('', 'pypi', false)).toBe('https://pypi.org/simple');
	expect(urlForKind('https://registry.npmjs.org', 'pypi', false)).toBe('https://pypi.org/simple');
	expect(urlForKind('https://registry.npmjs.org', 'pypi', true)).toBe('');
	expect(urlForKind('https://mirror.example/npm', 'pypi', false)).toBe(
		'https://mirror.example/npm'
	);
	expect(urlForKind('https://pypi.org/simple', 'registry', false)).toBe('');
	expect(urlForKind('https://index.crates.io', 'go', false)).toBe('https://proxy.golang.org');
});

const form: FormFields = {
	kind: 'npm',
	url: ' https://registry.npmjs.org ',
	authType: 'basic',
	mode: 'catalog',
	repositories: 'left-pad\n\n  @team/  \n',
	username: 'ci',
	password: 's3cr3t',
	accessKeyId: '',
	secretAccessKey: '',
	serviceAccountKey: ''
};

test('a feed body takes the repository-list mode and its package list', () => {
	expect(connectionBody(form)).toEqual({
		kind: 'npm',
		url: 'https://registry.npmjs.org',
		auth_type: 'basic',
		discovery_mode: 'repository_list',
		repositories: ['left-pad', '@team/'],
		credentials: { username: 'ci', password: 's3cr3t' }
	});
});

test('a registry body keeps its mode, and a list only in the repository-list mode', () => {
	const registry = { ...form, kind: 'registry', url: 'https://registry.example' } as const;
	expect(connectionBody({ ...registry, username: '', password: '' })).toEqual({
		kind: 'registry',
		url: 'https://registry.example',
		auth_type: 'basic',
		discovery_mode: 'catalog'
	});
	expect(connectionBody({ ...registry, mode: 'repository_list' })).toMatchObject({
		discovery_mode: 'repository_list',
		repositories: ['left-pad', '@team/']
	});
});

test("a kind change follows the instance's air_gapped value", () => {
	expect(changedKind('pypi', '', 'aws', true)).toEqual({ url: '', authType: 'basic' });
	expect(changedKind('pypi', '', 'anonymous', false)).toEqual({
		url: 'https://pypi.org/simple',
		authType: 'anonymous'
	});
	expect(changedKind('npm', '', 'basic', undefined).url).toBe('');
	expect(changedKind('registry', 'https://pypi.org/simple', 'google', false)).toEqual({
		url: '',
		authType: 'google'
	});
});

test('the list pages 25 at a time with the shared pager (DW-85)', () => {
	const client = new QueryClient();
	const items = Array.from({ length: 25 }, (_, index) => ({
		...failing,
		id: `01930000-0000-7000-8000-${String(index).padStart(12, '0')}`,
		url: `https://registry-${index}.example`
	}));
	client.setQueryData(connectionsPageKey(), {
		items,
		page: { total: 30, next_cursor: items[24].id }
	});
	const { body } = render(Harness, {
		props: {
			client,
			page: Page as unknown as Component<{ data: unknown }>,
			data: { user: { username: 'ada', role: 'auditor' } }
		}
	});
	const pager = body.slice(body.indexOf('data-pager'));
	expect(withoutTags(`<${pager}`)).toContain('1–25 of 30 · page 1 of 2');
	expect(pager).toContain('aria-label="Next"');
	expect(pager).not.toContain('aria-label="Previous"');
});
